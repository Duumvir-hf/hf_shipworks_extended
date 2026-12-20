//! Custom palette menus for the constructor screen.
//!
//! Each configured menu builds a private library node holding its parts and injects its button
//! body into the in-memory constructor library (never into `Libraries/constructor.seria` on disk),
//! so the game's own `DrawShipworksScreen` creates a palette cell for it with the button oid's
//! icon, label and sort position.
//!
//! `BottomMenu_` only knows the 14 vanilla `ITEM_*` names. For a custom button the hover callback
//! renames the hovered body's oid to `ITEM_HULL` for one call and points the hull palette slot at
//! the menu's node, so the game builds its usual flyout from our parts and both are restored
//! afterwards. The callback only acts in the constructor screen and only for a body that is a
//! direct child of the constructor library, so a city shop bar may reuse the same oid.
//!
//! Click handling follows CCU's approach: the clicked GUI element's linked body
//! (`element+GUI_LINKED_BODY_OFFSET`) is inspected directly and the click is swallowed before
//! `ClickFunc` runs. No body is renamed.
//! The shared GUI host (`gui_hooks.rs`) dispatches this callback when available; the fallback wraps
//! the `call ClickFunc` site in `HandleClick`.

use std::ffi::c_void;
use std::sync::{Mutex, MutexGuard};

use patchy::{PatchSession, ReturnType};

use crate::config::CustomMenu;
use crate::game;
use crate::gui_hooks;

struct MenuEntry {
    button: String,
    node: usize,
    opened: bool,
}

static MENUS: Mutex<Vec<MenuEntry>> = Mutex::new(Vec::new());

/// `Gui.gui_l1` link target: the body linked to a GUI element (`INV_SLOT` rows and palette cells).
#[cfg(feature = "1_151")]
const GUI_LINKED_BODY_OFFSET: usize = 0xb88;
#[cfg(not(feature = "1_151"))]
const GUI_LINKED_BODY_OFFSET: usize = 0xbc0;

fn lock() -> MutexGuard<'static, Vec<MenuEntry>> {
    MENUS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Finds a custom menu button only when the caller is in the constructor screen and the body
/// belongs to the constructor library.
fn menu_index_for(
    entries: &[MenuEntry],
    oid: &str,
    constructor_mode: bool,
    in_constructor_library: bool,
) -> Option<usize> {
    if !constructor_mode || !in_constructor_library {
        return None;
    }
    entries.iter().position(|entry| entry.button == oid)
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

/// Hover callback: intercepts a hovered custom palette button in the constructor screen.
///
/// Returns `-1` when the hover is not one of this mod's constructor palette buttons, so the
/// shared host or fallback trampoline calls the game's own `BottomMenu_` unchanged.
pub(crate) unsafe extern "C" fn handle_hover(hovered: usize, body: usize) -> i32 {
    if body == 0 || !game::is_constructor_mode() {
        return -1;
    }

    let body_ptr = body as *mut c_void;
    // SAFETY: `body` is the live hovered body.
    if !unsafe { game::constructor_contains_body(body_ptr) } {
        return -1;
    }
    let Some(oid) = (unsafe { game::oid_of(body_ptr) }) else {
        return -1;
    };

    let node = {
        let mut entries = lock();
        let Some(index) = menu_index_for(&entries, &oid, true, true) else {
            return -1;
        };
        let entry = &mut entries[index];
        if !entry.opened {
            entry.opened = true;
            log::info!(
                "hf_shipworks_extended: opened custom menu \"{}\"",
                entry.button
            );
        }
        entry.node
    };

    // SAFETY: `body` is the live hovered palette body.
    let Some(saved) = (unsafe { game::rename_oid_to_hull(body_ptr) }) else {
        log::warn!(
            "hf_shipworks_extended: custom menu button \"{oid}\" has an unusable body; falling \
             back to the game"
        );
        return -1;
    };

    // SAFETY: the hull slot is one of the 14 fixed palette globals.
    let saved_hull = unsafe { *(game::HULL_SLOT as *const usize) };
    unsafe {
        *(game::HULL_SLOT as *mut usize) = node;
    }

    let result = unsafe { gui_hooks::call_original(hovered, body) };

    unsafe {
        *(game::HULL_SLOT as *mut usize) = saved_hull;
    }
    // SAFETY: `saved` belongs to `body`, which is still alive.
    unsafe { game::restore_oid(saved) };

    i32::from(result)
}

/// Click callback: true when the clicked GUI element belongs to one of this mod's custom palette
/// buttons in the constructor screen, so the click is swallowed.
pub(crate) unsafe extern "C" fn consume_click(
    _ctx: usize,
    gui: usize,
    _button: usize,
    _id: usize,
) -> bool {
    if gui == 0 || !game::is_constructor_mode() {
        return false;
    }

    // SAFETY: `gui` is the live clicked GUI element handed to ClickFunc on the game thread.
    let body = unsafe { *((gui as *const u8).add(GUI_LINKED_BODY_OFFSET) as *const *mut c_void) };
    if body.is_null() {
        return false;
    }
    // SAFETY: `body` is the clicked element's linked body; constructor membership rejects a
    // shop or inventory row that happens to reuse the same oid.
    if !unsafe { game::constructor_contains_body(body) } {
        return false;
    }
    let Some(oid) = (unsafe { game::oid_of(body) }) else {
        return false;
    };

    let entries = lock();
    menu_index_for(&entries, &oid, true, true).is_some()
}

/// Prepares the fallback click guard at the `call ClickFunc` in `HandleClick`, used only when the
/// shared GUI host seams are owned by an incompatible mod.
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

/// Fallback click wrapper around `call ClickFunc`: swallows clicks on custom palette buttons and
/// forwards everything else to `ClickFunc` (including another mod's entry detour).
unsafe extern "C" fn detour_click(context: usize, gui: usize, button: u32, value: f32) {
    if unsafe { consume_click(context, gui, button as usize, value.to_bits() as usize) } {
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
    fn custom_menu_matching_requires_constructor_mode_and_the_constructor_library() {
        let entries = [MenuEntry {
            button: "ITEM_PAPERS".to_owned(),
            node: 0x1_0000,
            opened: false,
        }];

        assert_eq!(menu_index_for(&entries, "ITEM_PAPERS", true, true), Some(0));
        assert_eq!(menu_index_for(&entries, "ITEM_PAPERS", false, true), None);
        assert_eq!(menu_index_for(&entries, "ITEM_PAPERS", true, false), None);
        assert_eq!(menu_index_for(&entries, "ITEM_OTHER", true, true), None);
    }

    #[test]
    fn a_null_element_is_never_consumed() {
        assert!(!unsafe { consume_click(0, 0, 1, 0) });
    }

    #[test]
    fn the_linked_body_offset_matches_the_compiled_image() {
        #[cfg(feature = "1_151")]
        assert_eq!(GUI_LINKED_BODY_OFFSET, 0xb88);
        #[cfg(not(feature = "1_151"))]
        assert_eq!(GUI_LINKED_BODY_OFFSET, 0xbc0);
    }
}
