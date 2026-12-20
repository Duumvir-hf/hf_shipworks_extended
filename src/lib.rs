//! HighFleet Steam 1.163 - **shipworks extended**.
//!
//! Lets the constructor screen's 14 part palettes be extended or replaced from
//! `Modloader/config/Shipworks.json`, and adds custom palette menus from the same file.
//!
//! The game's own `DefineEditorParts` still builds the vanilla palettes. The mod hooks the four
//! `call DefineEditorParts` sites and, for the constructor screen only, appends the configured
//! parts to each palette that keeps its vanilla parts, or replaces a palette with a fresh node
//! when its vanilla flag is off. Custom menus are built as private nodes and injected as palette
//! buttons into the in-memory constructor library; hover and click are wrapped at the
//! `BottomMenu_`/`ClickFunc` call sites, and the palette row is widened past its default cell
//! count. The config is re-read on every shipworks entry.

highfleet_mod_api::export_logger!();

mod config;
mod game;
mod gui_hooks;
mod menus;
mod palettes;
mod row;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use patchy::{PatchSession, ReturnType};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleA;

const IMAGE_BASE: usize = 0x1_4000_0000;
const _: () = assert!(IMAGE_BASE == 0x140000000);

static SUPPORTED_VERSION: AtomicBool = AtomicBool::new(false);
/// True only when the loader named a *different* known version.
static KNOWN_OTHER_VERSION: AtomicBool = AtomicBool::new(false);
static INSTALLED: AtomicBool = AtomicBool::new(false);

/// Reads `Shipworks.json` and applies it to the palettes the game just built.
unsafe fn apply_configured_parts() {
    row::reset();

    let config = match config::load() {
        Ok(config) => config,
        Err(error) => {
            log::error!("hf_shipworks_extended: {error}; leaving the game's palettes untouched");
            menus::clear();
            return;
        }
    };

    for warning in config.warnings() {
        log::warn!("hf_shipworks_extended: {warning}");
    }
    let (custom_menus, menu_warnings) = config.custom_menus();
    for warning in menu_warnings {
        log::warn!("hf_shipworks_extended: {warning}");
    }

    for (index, palette) in palettes::ALL.iter().enumerate() {
        let node = if config.palette_keeps_vanilla(index) {
            // SAFETY: `slot` is one of the 14 fixed palette globals.
            unsafe { game::palette_node(palette.slot) }
        } else {
            log::info!(
                "hf_shipworks_extended: replacing {} because {} is false",
                palette.node_name,
                palette.vanilla_flag
            );
            // SAFETY: `slot` is one of the 14 fixed palette globals.
            unsafe { game::replace_palette_node(palette.slot, palette.node_name) }
        };
        if node.is_null() {
            log::error!(
                "hf_shipworks_extended: the {} palette node is null; skipped",
                palette.json_key
            );
            continue;
        }

        for oid in config.palette_parts(index) {
            // SAFETY: both the node and ALL_PARTS are live while DefineEditorParts runs.
            match unsafe { game::define_part_in(node, oid) } {
                Ok(_) => log::info!(
                    "hf_shipworks_extended: added \"{oid}\" to {} ({})",
                    palette.node_name,
                    palette.json_key
                ),
                Err(reason) => log::error!(
                    "hf_shipworks_extended: could not add \"{oid}\" to {} ({}): {reason}",
                    palette.node_name,
                    palette.json_key
                ),
            }
        }
    }

    // The constructor library is loaded and the private menu nodes are ours to build.
    menus::rebuild(&custom_menus);
}

/// Replaces a `call DefineEditorParts`: runs the game's own build first, then applies the config
/// while the constructor screen is being built. The menu-editor and shop paths set
/// `LOAD_CONSTRUCTOR_OR_EDITOR` to zero and are left vanilla.
unsafe extern "C" fn on_define_editor_parts() {
    // SAFETY: the game calls DefineEditorParts with no arguments from this call site.
    unsafe { game::define_editor_parts() };

    let guarded = catch_unwind(AssertUnwindSafe(|| {
        if game::is_constructor_mode() {
            // SAFETY: the palettes and constructor library are live on the game thread.
            unsafe { apply_configured_parts() };
        }
    }));
    if guarded.is_err() {
        log::error!(
            "hf_shipworks_extended: panicked while applying {}; palettes left as the game built \
             them",
            config::PATH
        );
    }
}

/// True when the five bytes at `site` are a `call` that resolves to `target`.
fn call_resolves_to(site: usize, target: usize) -> bool {
    // SAFETY: the .text section is always mapped readable while the game runs.
    let bytes = unsafe { std::slice::from_raw_parts(site as *const u8, 5) };
    if bytes[0] != 0xE8 {
        return false;
    }
    let displacement = i32::from_le_bytes([bytes[1], bytes[2], bytes[3], bytes[4]]);
    let destination = (site as i64) + 5 + (displacement as i64);
    destination == target as i64
}

/// Waits for the executable to finish unpacking, so the hook sites hold the expected bytes
/// before they are replaced. The packed Steam build decodes itself during loader start; this is
/// the same short retry window the other mods use.
fn wait_for_call_sites() -> Result<(), String> {
    let all_ready = || {
        menus::bottom_menu_ready()
            && game::DEFINE_EDITOR_PARTS_CALLS
                .iter()
                .all(|&site| call_resolves_to(site, game::DEFINE_EDITOR_PARTS))
    };

    for attempt in 0..=20 {
        if all_ready() {
            if attempt > 0 {
                log::info!("hf_shipworks_extended: hook sites decoded after {attempt} retr(ies)");
            }
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }

    for &site in &game::DEFINE_EDITOR_PARTS_CALLS {
        if !call_resolves_to(site, game::DEFINE_EDITOR_PARTS) {
            return Err(format!(
                "the call at {site:#x} does not resolve to DefineEditorParts {:#x}; this is not \
                 the Steam 1.163 image",
                game::DEFINE_EDITOR_PARTS
            ));
        }
    }
    Err(format!(
        "the entry bytes at BottomMenu_ {:#x} do not match the Steam 1.163 image",
        game::BOTTOM_MENU
    ))
}

#[no_mangle]
unsafe extern "C" fn version(version: *const std::ffi::c_char) -> bool {
    // SAFETY: the loader passes a live NUL-terminated version string (or null).
    let name = if version.is_null() {
        String::new()
    } else {
        unsafe { std::ffi::CStr::from_ptr(version) }
            .to_string_lossy()
            .into_owned()
    };

    let supported = name == "Steam 1.163";
    let unknown = name.is_empty() || name.eq_ignore_ascii_case("unknown");
    SUPPORTED_VERSION.store(supported, Ordering::Relaxed);
    KNOWN_OTHER_VERSION.store(!supported && !unknown, Ordering::Relaxed);

    !KNOWN_OTHER_VERSION.load(Ordering::Relaxed)
}

#[no_mangle]
unsafe extern "C" fn init() -> bool {
    // SAFETY: a null module name asks for the main module.
    let image_base = unsafe { GetModuleHandleA(std::ptr::null()) } as usize;

    let supported = SUPPORTED_VERSION.load(Ordering::Relaxed);
    log::info!(
        "hf_shipworks_extended v{}: image base {image_base:#x}, version {}",
        env!("CARGO_PKG_VERSION"),
        if supported {
            "Steam 1.163"
        } else if KNOWN_OTHER_VERSION.load(Ordering::Relaxed) {
            "a different known version"
        } else {
            "unreported (assuming Steam 1.163)"
        }
    );

    if KNOWN_OTHER_VERSION.load(Ordering::Relaxed) {
        log::error!(
            "hf_shipworks_extended: the loader reported a different known game version; not started"
        );
        return false;
    }
    if !supported {
        log::warn!(
            "hf_shipworks_extended: the Modloader could not identify the executable; continuing \
             with the compiled Steam 1.163 addresses"
        );
    }
    if image_base != IMAGE_BASE {
        log::error!(
            "hf_shipworks_extended: unexpected image base {image_base:#x} (want {IMAGE_BASE:#x}); \
             not started"
        );
        return false;
    }
    if INSTALLED.load(Ordering::Relaxed) {
        return true;
    }

    if let Err(error) = wait_for_call_sites() {
        log::error!("hf_shipworks_extended: not installed: {error}");
        return false;
    }

    let mut session = PatchSession::new();

    // Palette loader: run the game's own DefineEditorParts, then apply the config.
    for &site in &game::DEFINE_EDITOR_PARTS_CALLS {
        // SAFETY: each site is verified above to be the five-byte `call DefineEditorParts`.
        match unsafe {
            session.patch_call(
                site,
                on_define_editor_parts as *const (),
                5,
                false,
                ReturnType::None,
            )
        } {
            Ok(_) => {}
            Err(error) => {
                log::error!(
                    "hf_shipworks_extended: could not prepare the palette hook at {site:#x}: \
                     {error}"
                );
                return false;
            }
        }
    }

    // Custom menus: hover flyout on the BottomMenu_ entry.
    if let Err(error) = menus::prepare_hover_hook(&mut session) {
        log::error!("hf_shipworks_extended: {error}");
        return false;
    }

    // Custom menus: click guard. Prefer the shared GUI hook protocol adapted from mxtrnhf's CCU
    // branch when nothing else owns those seams; otherwise wrap the call site in HandleClick.
    let shared_owner = match gui_hooks::existing_owner() {
        Ok(owner) => owner,
        Err(error) => {
            log::warn!("hf_shipworks_extended: {error}; using the HandleClick call site");
            None
        }
    };
    let becomes_owner = shared_owner.is_none() && gui_hooks::seams_are_pristine();
    if becomes_owner {
        if let Err(error) = gui_hooks::stage(&mut session) {
            log::error!("hf_shipworks_extended: {error}");
            return false;
        }
    } else if let Err(error) = menus::prepare_click_fallback_hook(&mut session) {
        log::error!("hf_shipworks_extended: {error}");
        return false;
    }

    // Palette row widening: the ObjectList layout virtual is a plain data pointer in the vtable.
    let layout_hook = (row::detour_layout as *const () as usize).to_le_bytes();
    // SAFETY: `LAYOUT_SLOT` is the live vtable slot that normally holds `LAYOUT_ORIGINAL`.
    match unsafe { session.overwrite(row::LAYOUT_SLOT, &layout_hook) } {
        Ok(_) => {}
        Err(error) => {
            log::error!(
                "hf_shipworks_extended: could not prepare the row layout hook at {:#x}: {error}",
                row::LAYOUT_SLOT
            );
            return false;
        }
    }

    // SAFETY: every site was verified above and the session installs them as one batch.
    match unsafe { session.install_permanently() } {
        Ok(()) => {
            INSTALLED.store(true, Ordering::Relaxed);
            if becomes_owner {
                gui_hooks::mark_owner();
                log::info!(
                    "hf_shipworks_extended: shared GUI host installed ClickFunc and \
                     SomethingInputTask; click guard runs in the shared dispatcher"
                );
            } else if shared_owner.is_some() {
                log::info!(
                    "hf_shipworks_extended: shared GUI host already present; click guard uses the \
                     HandleClick call site"
                );
            } else {
                log::info!(
                    "hf_shipworks_extended: ClickFunc entry is already hooked; click guard uses \
                     the HandleClick call site"
                );
            }
            log::info!(
                "hf_shipworks_extended: installed: {} DefineEditorParts call site(s), hover, \
                 click, and row layout; part lists and custom menus come from {}",
                game::DEFINE_EDITOR_PARTS_CALLS.len(),
                config::PATH
            );
            true
        }
        Err(error) => {
            log::error!("hf_shipworks_extended: not installed: {error}");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_image_base_is_the_1163_one() {
        assert_eq!(IMAGE_BASE, 0x140000000);
    }
}
