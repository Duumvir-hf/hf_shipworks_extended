//! Custom palette menus for the constructor screen.
//!
//! Each configured menu builds a private library node holding its parts and injects its button
//! body into the in-memory constructor library (never into `Libraries/constructor.seria` on disk),
//! so the game's own `DrawShipworksScreen` creates a palette cell for it with the button oid's
//! icon, label and sort position.
//!
//! `BottomMenu_` only knows the 14 vanilla `ITEM_*` names. For a custom button the hover hook
//! renames the hovered body's oid to `ITEM_HULL` for one call and points the hull palette slot at
//! the menu's node, so the game builds its usual flyout from our parts and both are restored
//! afterwards.
//!
//! Click handling follows CCU's approach: the clicked GUI element's linked body (`element+0xbc0`)
//! is inspected directly and the click is swallowed before `ClickFunc` runs. No body is renamed.
//! When this mod owns the shared GUI hooks (`gui_hooks.rs`) that check runs in the `ClickFunc`
//! dispatcher; otherwise it runs in a wrapper around the `call ClickFunc` in `HandleClick`, which
//! coexists with another mod's `ClickFunc` entry detour (hf_cargo) and any shared GUI host.
//!
//! Hooks: `BottomMenu_` is hooked at its function entry (the call site in `mainMap` is owned by
//! hf_cargo); the fallback click hook wraps the `call ClickFunc` in `HandleClick`.

use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};

use patchy::{PatchSession, ReturnType};

use crate::config::CustomMenu;
use crate::game;

struct MenuEntry {
    button: String,
    node: usize,
    opened: bool,
}

static MENUS: Mutex<Vec<MenuEntry>> = Mutex::new(Vec::new());

/// `Gui.gui_l1` link target: the body linked to a GUI element (`INV_SLOT` rows and palette cells).
const GUI_LINKED_BODY_OFFSET: usize = 0xbc0;

/// `BottomMenu_` prologue bytes: `mov rax, rsp; mov [rax+0x18], rbx`.
const BOTTOM_MENU_STOLEN: [u8; 7] = [0x48, 0x8b, 0xc4, 0x48, 0x89, 0x58, 0x18];
const BOTTOM_MENU_CONTINUATION: usize = game::BOTTOM_MENU + BOTTOM_MENU_STOLEN.len();

/// Entry trampoline stub: `sub rsp,0x28; call [wrapper]; add rsp,0x28; ret`.
const ENTRY_STUB_SIZE: usize = 25;

/// Callable thunk that replays the `BottomMenu_` prologue and jumps to its continuation.
static ORIGINAL_BOTTOM_MENU: AtomicUsize = AtomicUsize::new(0);

fn lock() -> MutexGuard<'static, Vec<MenuEntry>> {
    MENUS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Destroys every private menu node and forgets the menus.
pub(crate) fn clear() {
    let entries = std::mem::take(&mut *lock());
    for entry in entries {
        // SAFETY: the entry owns a live private Node created by `create_library_node`.
        unsafe { game::destroy_node(entry.node as *mut c_void) };
    }
}

/// Rebuilds every custom menu from the config. The constructor row itself is rebuilt by the game
/// on each entry, so the palette buttons are injected again every time this runs.
pub(crate) fn rebuild(definitions: &[CustomMenu]) {
    clear();

    // SAFETY: the constructor library is loaded before DefineEditorParts runs.
    let constructor = unsafe { game::constructor_library_node() };
    if constructor.is_null() {
        log::error!(
            "hf_shipworks_extended: the constructor library is not loaded; custom menus skipped"
        );
        return;
    }

    let mut entries = Vec::new();
    for definition in definitions {
        // SAFETY: creating a library node is the same call the palette loader uses.
        let node = unsafe { game::create_library_node(&definition.button) };
        if node.is_null() {
            log::error!(
                "hf_shipworks_extended: could not create a node for custom menu \"{}\"",
                definition.button
            );
            continue;
        }

        let mut added = 0;
        for oid in &definition.parts {
            // SAFETY: `node` is a live library node and ALL_PARTS is loaded.
            match unsafe { game::define_part_in(node, oid) } {
                Ok(_) => {
                    added += 1;
                    log::info!(
                        "hf_shipworks_extended: added \"{oid}\" to custom menu \"{}\"",
                        definition.button
                    );
                }
                Err(reason) => log::error!(
                    "hf_shipworks_extended: could not add \"{oid}\" to custom menu \"{}\": {reason}",
                    definition.button
                ),
            }
        }

        // Reuse a body already present in constructor.seria (for example from another mod) instead
        // of adding a duplicate button.
        let existing = unsafe { game::constructor_children() }
            .into_iter()
            .any(|child| {
                unsafe { game::oid_of(child) }.as_deref() == Some(definition.button.as_str())
            });

        if !existing {
            // SAFETY: the constructor library node and ALL_PARTS are live.
            if let Err(reason) = unsafe { game::define_part_in(constructor, &definition.button) } {
                log::error!(
                    "hf_shipworks_extended: could not add the palette button \"{}\": {reason}; \
                     custom menu skipped",
                    definition.button
                );
                // SAFETY: `node` was created above and is not published anywhere.
                unsafe { game::destroy_node(node) };
                continue;
            }
            log::info!(
                "hf_shipworks_extended: injected palette button \"{}\" ({added} custom part(s))",
                definition.button
            );
        } else {
            log::info!(
                "hf_shipworks_extended: using the existing palette button \"{}\" ({added} custom \
                 part(s))",
                definition.button
            );
        }

        entries.push(MenuEntry {
            button: definition.button.clone(),
            node: node as usize,
            opened: false,
        });
    }

    log::info!(
        "hf_shipworks_extended: {} custom menu(s) active",
        entries.len()
    );
    *lock() = entries;
}

/// True when the `BottomMenu_` entry still holds the expected prologue bytes.
pub(crate) fn bottom_menu_ready() -> bool {
    // SAFETY: the .text section is always mapped readable while the game runs.
    let bytes = unsafe { std::slice::from_raw_parts(game::BOTTOM_MENU as *const u8, 7) };
    bytes == BOTTOM_MENU_STOLEN
}

/// True when the clicked GUI element belongs to one of this mod's custom palette buttons.
///
/// Follows CCU's click callback shape: `gui` is the clicked element (arg 2 of `ClickFunc`), and
/// its linked body sits at `gui + 0xbc0`. Returning `true` swallows the click.
pub(crate) fn consume_click(_ctx: usize, gui: usize, _button: usize, _id: usize) -> bool {
    if gui == 0 {
        return false;
    }

    // SAFETY: `gui` is the live clicked GUI element handed to ClickFunc on the game thread.
    let body = unsafe { *((gui as *const u8).add(GUI_LINKED_BODY_OFFSET) as *const *mut c_void) };
    let Some(oid) = (unsafe { game::oid_of(body) }) else {
        return false;
    };

    let entries = lock();
    entries.iter().any(|entry| entry.button == oid)
}

/// Builds an entry trampoline: the stub at offset 0 calls `wrapper`, and the thunk at
/// `ENTRY_STUB_SIZE` replays `stolen` and jumps to `continuation`.
fn entry_trampoline(wrapper: usize, stolen: &[u8], continuation: usize) -> Vec<u8> {
    let mut code = Vec::with_capacity(ENTRY_STUB_SIZE + stolen.len() + 14);

    // SUB RSP,0x28 (shadow space + 16-byte alignment); CALL [RIP+2]; JMP +8; <wrapper>.
    code.extend_from_slice(&[0x48, 0x83, 0xEC, 0x28]);
    code.extend_from_slice(&[0xFF, 0x15, 0x02, 0x00, 0x00, 0x00, 0xEB, 0x08]);
    code.extend_from_slice(&(wrapper as u64).to_le_bytes());

    // ADD RSP,0x28; RET.
    code.extend_from_slice(&[0x48, 0x83, 0xC4, 0x28, 0xC3]);
    debug_assert_eq!(code.len(), ENTRY_STUB_SIZE);

    code.extend_from_slice(stolen);
    // JMP [RIP+0]; <continuation>.
    code.extend_from_slice(&[0xFF, 0x25, 0x00, 0x00, 0x00, 0x00]);
    code.extend_from_slice(&(continuation as u64).to_le_bytes());
    code
}

/// Prepares the `BottomMenu_` entry hook in the shared patch session.
pub(crate) fn prepare_hover_hook(session: &mut PatchSession) -> Result<(), String> {
    let trampoline = entry_trampoline(
        detour_bottom_menu as *const () as usize,
        &BOTTOM_MENU_STOLEN,
        BOTTOM_MENU_CONTINUATION,
    );
    let size = trampoline.len();

    // SAFETY: `game::BOTTOM_MENU` is the verified 1.163 entry; the stolen prologue bytes are
    // complete instructions and the trampoline preserves argument registers and return value.
    let patch = unsafe {
        session.detour_with(
            game::BOTTOM_MENU,
            BOTTOM_MENU_STOLEN.len(),
            size,
            move |_| Ok(trampoline.clone()),
        )
    }
    .map_err(|error| format!("hover hook not prepared: {error}"))?;

    let base = patch
        .trampoline_address()
        .ok_or_else(|| "hover hook has no trampoline".to_owned())?;
    ORIGINAL_BOTTOM_MENU.store(base + ENTRY_STUB_SIZE, Ordering::Relaxed);
    Ok(())
}

/// Prepares the fallback click guard at the `call ClickFunc` in `HandleClick`, used when the
/// shared GUI host seams are owned by another mod.
pub(crate) fn prepare_click_fallback_hook(session: &mut PatchSession) -> Result<(), String> {
    // SAFETY: the call site is the five-byte `call ClickFunc` in `HandleClick`; `detour_click`
    // keeps the site's arguments and `ClickFunc`'s caller ignores its return value.
    unsafe {
        session.patch_call(
            game::CLICK_CALL_SITE,
            detour_click as *const (),
            5,
            false,
            ReturnType::None,
        )
    }
    .map_err(|error| format!("click hook not prepared: {error}"))?;
    Ok(())
}

/// Replacement for the `BottomMenu_` entry. Returns the original function's bool result.
unsafe extern "C" fn detour_bottom_menu(hovered: usize, body: usize) -> u8 {
    let thunk = ORIGINAL_BOTTOM_MENU.load(Ordering::Relaxed);
    let original: unsafe extern "system" fn(usize, usize) -> u8 =
        unsafe { std::mem::transmute(thunk) };

    let Some(oid) = (unsafe { game::oid_of(body as *mut c_void) }) else {
        return unsafe { original(hovered, body) };
    };

    let node = {
        let mut entries = lock();
        match entries.iter_mut().find(|entry| entry.button == oid) {
            Some(entry) => {
                if !entry.opened {
                    entry.opened = true;
                    log::info!(
                        "hf_shipworks_extended: opened custom menu \"{}\"",
                        entry.button
                    );
                }
                Some(entry.node)
            }
            None => None,
        }
    };
    let Some(node) = node else {
        return unsafe { original(hovered, body) };
    };

    // SAFETY: `body` is the live hovered palette body.
    let Some(saved) = (unsafe { game::rename_oid_to_hull(body as *mut c_void) }) else {
        log::warn!(
            "hf_shipworks_extended: custom menu button \"{oid}\" has an unusable body; falling \
             back to the game"
        );
        return unsafe { original(hovered, body) };
    };

    // SAFETY: the hull slot is one of the 14 fixed palette globals.
    let saved_hull = unsafe { *(game::HULL_SLOT as *const usize) };
    unsafe {
        *(game::HULL_SLOT as *mut usize) = node;
    }

    let result = unsafe { original(hovered, body) };

    unsafe {
        *(game::HULL_SLOT as *mut usize) = saved_hull;
    }
    // SAFETY: `saved` belongs to `body`, which is still alive.
    unsafe { game::restore_oid(saved) };

    result
}

/// Fallback click wrapper around `call ClickFunc`: swallows clicks on custom palette buttons and
/// forwards everything else to `ClickFunc` (including another mod's entry detour).
unsafe extern "C" fn detour_click(context: usize, gui: usize, button: u32, value: f32) {
    if consume_click(context, gui, button as usize, value.to_bits() as usize) {
        return;
    }

    let original: unsafe extern "system" fn(usize, usize, u32, f32) =
        unsafe { std::mem::transmute(game::CLICK_FUNC) };
    unsafe { original(context, gui, button, value) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entry_trampoline_puts_the_thunk_right_after_the_stub() {
        let stolen = [0xAAu8; 7];
        let code = entry_trampoline(0x1122_3344_5566_7788, &stolen, 0x1_4020_d827);

        assert_eq!(&code[..4], &[0x48, 0x83, 0xEC, 0x28]);
        assert_eq!(&code[20..25], &[0x48, 0x83, 0xC4, 0x28, 0xC3]);
        assert_eq!(code.len(), ENTRY_STUB_SIZE + stolen.len() + 14);
        assert_eq!(&code[ENTRY_STUB_SIZE..ENTRY_STUB_SIZE + 7], &stolen);
        assert_eq!(
            &code[ENTRY_STUB_SIZE + 7..ENTRY_STUB_SIZE + 13],
            &[0xFF, 0x25, 0x00, 0x00, 0x00, 0x00]
        );
        assert_eq!(
            u64::from_le_bytes(code[ENTRY_STUB_SIZE + 13..].try_into().unwrap()),
            0x1_4020_d827
        );
    }

    #[test]
    fn a_null_element_is_never_consumed() {
        assert!(!consume_click(0, 0, 1, 0));
    }
}
