//! The handful of game addresses and wrappers the part loader needs.
//!
//! All addresses are RVAs in the Steam 1.163 executable (image base `0x140000000`).
//! The definitions of the 14 palettes themselves come from `palettes.rs`.

use std::ffi::{c_char, c_void, CString};
use std::ptr;

/// `DefineEditorParts` — destroys and rebuilds the 14 editor palettes from `ALL_PARTS`.
pub(crate) const DEFINE_EDITOR_PARTS: usize = 0x1_400d_0ac0;

/// Every `call DefineEditorParts` in the 1.163 image.
pub(crate) const DEFINE_EDITOR_PARTS_CALLS: [usize; 4] =
    [0x1_400b_effa, 0x1_400b_f2ef, 0x1_400b_fbdc, 0x1_4027_0be2];

/// `LOAD_CONSTRUCTOR_OR_EDITOR`: non-zero while the constructor screen is being built.
const LOAD_CONSTRUCTOR_OR_EDITOR: usize = 0x1_403e_f36a;

/// Global holding the `Node*` of `ALL_PARTS` (the campaign copy of `parts.seria`).
const ALL_PARTS_GLOBAL: usize = 0x1_43a_139f0;

const NEW: usize = 0x1_4033_4094;
const NODE_CONSTRUCTOR: usize = 0x1_4027_f200;
const COPY_STRING: usize = 0x1_4000_56e0;
const SET_LINK: usize = 0x1_4019_4de0;
const DEFINE_PART: usize = 0x1_4021_b190;

const NODE_SIZE: usize = 0x128;
const NODE_NAME_OFFSET: usize = 0xC8;
/// The `Link` sits immediately before the published `Node*` of each palette slot.
const LINK_BEFORE_SLOT: usize = 8;
/// `Node` vtable slot of the destructor.
const DESTROY_VTABLE_OFFSET: usize = 0x48;
/// Per-part stock count inside a cloned body.
const COUNT_OFFSET: usize = 0x7a8;
const UNLIMITED: i32 = 999;

type NewFn = unsafe extern "system" fn(usize) -> *mut c_void;
type NodeConstructorFn = unsafe extern "system" fn(*mut c_void) -> *mut c_void;
type CopyStringFn = unsafe extern "system" fn(*mut c_void, *const c_char, usize);
type SetLinkFn = unsafe extern "system" fn(*mut c_void, *mut c_void);
type DefinePartFn =
    unsafe extern "system" fn(*mut c_void, *const c_char, *mut c_void, i32) -> *mut c_void;
type DestroyNodeFn = unsafe extern "system" fn(*mut c_void);

/// Calls the game's own `DefineEditorParts`, exactly as the replaced call would have.
pub(crate) unsafe fn define_editor_parts() {
    let function: unsafe extern "system" fn() = unsafe { std::mem::transmute(DEFINE_EDITOR_PARTS) };
    unsafe { function() };
}

/// True while the constructor screen is being built; false in the menu editor and shop paths.
pub(crate) fn is_constructor_mode() -> bool {
    // SAFETY: fixed global in the game's data section, always mapped once the game is running.
    unsafe { *(LOAD_CONSTRUCTOR_OR_EDITOR as *const u8) != 0 }
}

/// The `Node*` currently published in a palette slot.
pub(crate) unsafe fn palette_node(slot: usize) -> *mut c_void {
    // SAFETY: `slot` is one of the 14 fixed palette globals.
    unsafe { *(slot as *const *mut c_void) }
}

/// Destroys a node through its vtable destructor, the same way the game does.
unsafe fn destroy_node(node: *mut c_void) {
    if node.is_null() {
        return;
    }

    // SAFETY: every game Node starts with its vtable pointer.
    let vtable = unsafe { *(node as *const *const *const c_void) };
    // SAFETY: slot +0x48 holds the node destructor pointer.
    let destroy_pointer = unsafe { *vtable.add(DESTROY_VTABLE_OFFSET / size_of::<usize>()) };
    let destroy: DestroyNodeFn = unsafe { std::mem::transmute(destroy_pointer) };
    unsafe { destroy(node) };
}

/// Allocates an empty library node with the game's own constructor and stores its name.
fn create_library_node(name: &str) -> *mut c_void {
    let new_fn: NewFn = unsafe { std::mem::transmute(NEW) };
    let raw = unsafe { new_fn(NODE_SIZE) };
    if raw.is_null() {
        return ptr::null_mut();
    }

    let constructor: NodeConstructorFn = unsafe { std::mem::transmute(NODE_CONSTRUCTOR) };
    let node = unsafe { constructor(raw) };
    if node.is_null() {
        return ptr::null_mut();
    }

    let copy_string: CopyStringFn = unsafe { std::mem::transmute(COPY_STRING) };
    unsafe {
        copy_string(
            (node as *mut u8).add(NODE_NAME_OFFSET) as *mut c_void,
            name.as_ptr() as *const c_char,
            name.len(),
        );
    }
    node
}

/// Replaces a palette slot with a fresh, empty node named `name`.
///
/// Used only for a palette whose vanilla parts are switched off: the configured list is then the
/// whole palette. The old node is destroyed through its vtable and the new one is published
/// through the game's `SetLink`, so the palette slot and its smart-ref link stay consistent.
pub(crate) unsafe fn replace_palette_node(slot: usize, name: &str) -> *mut c_void {
    let node = create_library_node(name);
    if node.is_null() {
        return ptr::null_mut();
    }

    let old = unsafe { palette_node(slot) };
    unsafe { destroy_node(old) };

    let set_link: SetLinkFn = unsafe { std::mem::transmute(SET_LINK) };
    unsafe {
        set_link((slot - LINK_BEFORE_SLOT) as *mut c_void, node);
    }
    node
}

/// Clones one part out of `ALL_PARTS` into `library` with unlimited stock.
///
/// Returns `Err` when the part id is empty, unknown, or the library is not loaded, so a bad
/// config entry is a logged skip and not a crash.
pub(crate) unsafe fn define_part_in(library: *mut c_void, oid: &str) -> Result<(), String> {
    if library.is_null() {
        return Err("the palette node is null".to_owned());
    }

    // SAFETY: fixed global holding the ALL_PARTS node pointer.
    let all_parts = unsafe { *(ALL_PARTS_GLOBAL as *const *mut c_void) };
    if all_parts.is_null() {
        return Err("ALL_PARTS is not loaded".to_owned());
    }

    let name = CString::new(oid).map_err(|_| "the part id contains a NUL byte".to_owned())?;
    let define_part: DefinePartFn = unsafe { std::mem::transmute(DEFINE_PART) };
    let clone = unsafe { define_part(all_parts, name.as_ptr(), library, 1) };
    if clone.is_null() {
        return Err("no such part id".to_owned());
    }

    // SAFETY: `definePart` returned a freshly cloned Body; +0x7a8 is its stock count.
    unsafe {
        *((clone as *mut u8).add(COUNT_OFFSET) as *mut i32) = UNLIMITED;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_addresses_are_in_the_163_image() {
        assert_eq!(DEFINE_EDITOR_PARTS, 0x1400d0ac0);
        assert_eq!(LOAD_CONSTRUCTOR_OR_EDITOR, 0x1403ef36a);
        assert_eq!(ALL_PARTS_GLOBAL, 0x143a139f0);
        for site in DEFINE_EDITOR_PARTS_CALLS {
            assert!(site > 0x1_4000_0000 && site < 0x1_4100_0000, "{site:#x}");
        }
    }
}
