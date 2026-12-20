//! HighFleet Steam 1.163 / 1.151 - **shipworks extended**.
//!
//! Lets the constructor screen's 14 part palettes be extended or replaced from
//! `Modloader/config/Shipworks.json`, and adds custom palette menus from the same file.
//!
//! The game's own `DefineEditorParts` still builds the vanilla palettes. The mod hooks the four
//! `call DefineEditorParts` sites and, for the constructor screen only, appends the configured
//! parts to each palette that keeps its vanilla parts, or replaces a palette with a fresh node
//! when its vanilla flag is off. Custom menus are built as private nodes and injected as palette
//! buttons into the in-memory constructor library; hover and click run as callbacks of the shared
//! GUI host (`gui_hooks.rs`, or its legacy hover/click fallbacks), and the palette row is widened
//! past its default cell count. The config is re-read on every shipworks entry.
//!
//! The target executable is selected at compile time: the default `1_163` feature builds for
//! Steam 1.163, and `--no-default-features --features 1_151` builds for Steam 1.151.

#[cfg(all(feature = "1_151", feature = "1_163"))]
compile_error!("select at most one of the `1_151` and `1_163` features");
#[cfg(not(any(feature = "1_151", feature = "1_163")))]
compile_error!("select the `1_163` (default) or `1_151` feature");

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

/// The game version this DLL was compiled for.
const TARGET_VERSION: &str = if cfg!(feature = "1_151") {
    "Steam 1.151"
} else {
    "Steam 1.163"
};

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
        game::DEFINE_EDITOR_PARTS_CALLS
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
                 the {TARGET_VERSION} image",
                game::DEFINE_EDITOR_PARTS
            ));
        }
    }
    Ok(())
}

/// Waits for the unpacker, then reports whether all shared GUI seams are still vanilla.
fn wait_for_shared_seams() -> bool {
    for attempt in 0..=20 {
        if gui_hooks::seams_are_pristine() {
            if attempt > 0 {
                log::info!(
                    "hf_shipworks_extended: shared GUI seams decoded after {attempt} retr(ies)"
                );
            }
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

#[derive(Clone, Copy)]
enum GuiPlan {
    Owner,
    Join(gui_hooks::HostRef),
    Legacy,
}

unsafe extern "C" fn noop_tick() {}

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

    let supported = name == TARGET_VERSION;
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
        "hf_shipworks_extended v{}: image base {image_base:#x}, version {} (built for \
         {TARGET_VERSION})",
        env!("CARGO_PKG_VERSION"),
        if supported {
            TARGET_VERSION
        } else if KNOWN_OTHER_VERSION.load(Ordering::Relaxed) {
            "a different known version"
        } else {
            "unreported"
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
             with the compiled {TARGET_VERSION} addresses"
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

    let existing_host = match gui_hooks::find_host() {
        Ok(host) => host,
        Err(error) => {
            log::warn!("hf_shipworks_extended: {error}");
            None
        }
    };
    let gui_plan = match existing_host {
        Some(host @ gui_hooks::HostRef::V2(_)) => GuiPlan::Join(host),
        Some(gui_hooks::HostRef::V1(_)) => GuiPlan::Legacy,
        None if wait_for_shared_seams() => GuiPlan::Owner,
        None => GuiPlan::Legacy,
    };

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

    // Custom menus: hover and click dispatch through the shared GUI host when possible.
    match gui_plan {
        GuiPlan::Owner => {
            if let Err(error) = unsafe { gui_hooks::stage_owner(&mut session) } {
                log::error!("hf_shipworks_extended: {error}");
                return false;
            }
        }
        GuiPlan::Join(_) => {}
        GuiPlan::Legacy => {
            if !gui_hooks::bottom_menu_ready() {
                log::error!(
                    "hf_shipworks_extended: the hover entry is already hooked by a mod that does \
                     not export the v2 shared GUI host; not installed"
                );
                return false;
            }
            if let Err(error) = unsafe { gui_hooks::stage_hover_only(&mut session) } {
                log::error!("hf_shipworks_extended: {error}");
                return false;
            }
            if let Err(error) = menus::prepare_click_fallback_hook(&mut session) {
                log::error!("hf_shipworks_extended: {error}");
                return false;
            }
        }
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
            let callbacks = gui_hooks::Callbacks {
                tick: noop_tick,
                click: menus::consume_click,
                swap_mask: None,
            };
            let activation = match gui_plan {
                GuiPlan::Owner => {
                    gui_hooks::mark_owner();
                    gui_hooks::register_local(
                        gui_hooks::SHIPWORKS,
                        callbacks,
                        Some(menus::handle_hover),
                    )
                    .map(|()| {
                        "shared GUI host v2 installed ClickFunc, SomethingInputTask and the hover \
                         entry; custom menu hooks run in the shared dispatcher"
                    })
                }
                GuiPlan::Join(host) => gui_hooks::register_with(
                    host,
                    gui_hooks::SHIPWORKS,
                    callbacks,
                    Some(menus::handle_hover),
                )
                .map(|()| {
                    "joined the existing shared GUI host; custom menu hooks run in its dispatcher"
                }),
                GuiPlan::Legacy => gui_hooks::register_local(
                    gui_hooks::SHIPWORKS,
                    callbacks,
                    Some(menus::handle_hover),
                )
                .map(|()| "legacy GUI hooks: hover entry and HandleClick click guard"),
            };
            if let Err(error) = activation {
                log::error!("hf_shipworks_extended: {error}");
                return false;
            }
            INSTALLED.store(true, Ordering::Relaxed);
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
    fn the_image_base_is_the_shared_one() {
        assert_eq!(IMAGE_BASE, 0x140000000);
    }

    #[test]
    fn the_target_version_matches_the_compiled_feature() {
        #[cfg(feature = "1_151")]
        assert_eq!(TARGET_VERSION, "Steam 1.151");
        #[cfg(not(feature = "1_151"))]
        assert_eq!(TARGET_VERSION, "Steam 1.163");
    }
}
