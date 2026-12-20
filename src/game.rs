//! The handful of game addresses and wrappers the part loader and custom menus need.
//!
//! Addresses are RVAs in the Steam executable (image base `0x140000000`), selected at compile time
//! by the `1_151` / `1_163` feature.
//! The definitions of the 14 palettes themselves come from `palettes.rs`.

use std::ffi::{c_char, c_void, CString};
use std::ptr;

/// `DefineEditorParts` — destroys and rebuilds the 14 editor palettes from `ALL_PARTS`.
#[cfg(feature = "1_151")]
pub(crate) const DEFINE_EDITOR_PARTS: usize = 0x1_400c_bbb0;
#[cfg(not(feature = "1_151"))]
pub(crate) const DEFINE_EDITOR_PARTS: usize = 0x1_400d_0ac0;

/// Every `call DefineEditorParts` in the compiled image.
#[cfg(feature = "1_151")]
pub(crate) const DEFINE_EDITOR_PARTS_CALLS: [usize; 4] =
    [0x1_400b_ae94, 0x1_400b_b16e, 0x1_400b_b18b, 0x1_4024_eed2];
#[cfg(not(feature = "1_151"))]
pub(crate) const DEFINE_EDITOR_PARTS_CALLS: [usize; 4] =
    [0x1_400b_effa, 0x1_400b_f2ef, 0x1_400b_fbdc, 0x1_4027_0be2];

/// `LOAD_CONSTRUCTOR_OR_EDITOR`: non-zero while the constructor screen is being built.
#[cfg(feature = "1_151")]
const LOAD_CONSTRUCTOR_OR_EDITOR: usize = 0x1_403a_c96a;
#[cfg(not(feature = "1_151"))]
const LOAD_CONSTRUCTOR_OR_EDITOR: usize = 0x1_403e_f36a;

/// `PARTS_CONSTRUCTOR_SERIA`: the constructor row's library node global.
#[cfg(feature = "1_151")]
const CONSTRUCTOR_LIBRARY: usize = 0x1_403a_cad8;
#[cfg(not(feature = "1_151"))]
const CONSTRUCTOR_LIBRARY: usize = 0x1_403e_f4f8;

/// Global holding the `Node*` of `ALL_PARTS` (the campaign copy of `parts.seria`).
#[cfg(feature = "1_151")]
const ALL_PARTS_GLOBAL: usize = 0x1_4394_2568;
#[cfg(not(feature = "1_151"))]
const ALL_PARTS_GLOBAL: usize = 0x1_43a_139f0;

/// `ClickFunc(context, gui, button, value)` (contains the 14-name palette guard).
#[cfg(feature = "1_151")]
pub(crate) const CLICK_FUNC: usize = 0x1_4012_61d0;
#[cfg(not(feature = "1_151"))]
pub(crate) const CLICK_FUNC: usize = 0x1_4012_f120;
/// The `call ClickFunc` in `HandleClick`.
#[cfg(feature = "1_151")]
pub(crate) const CLICK_CALL_SITE: usize = 0x1_4012_4415;
#[cfg(not(feature = "1_151"))]
pub(crate) const CLICK_CALL_SITE: usize = 0x1_4012_d168;

/// `EditorLibraryHull`; the palette slot temporarily repointed for a custom flyout.
#[cfg(feature = "1_151")]
pub(crate) const HULL_SLOT: usize = 0x1_4038_d420;
#[cfg(not(feature = "1_151"))]
pub(crate) const HULL_SLOT: usize = 0x1_403b_d400;

#[cfg(feature = "1_151")]
const NEW: usize = 0x1_4030_9078;
#[cfg(not(feature = "1_151"))]
const NEW: usize = 0x1_4033_4094;
#[cfg(feature = "1_151")]
const NODE_CONSTRUCTOR: usize = 0x1_4025_cf50;
#[cfg(not(feature = "1_151"))]
const NODE_CONSTRUCTOR: usize = 0x1_4027_f200;
#[cfg(feature = "1_151")]
const COPY_STRING: usize = 0x1_4000_51c0;
#[cfg(not(feature = "1_151"))]
const COPY_STRING: usize = 0x1_4000_56e0;
#[cfg(feature = "1_151")]
const SET_LINK: usize = 0x1_4018_7120;
#[cfg(not(feature = "1_151"))]
const SET_LINK: usize = 0x1_4019_4de0;
#[cfg(feature = "1_151")]
const DEFINE_PART: usize = 0x1_401f_de40;
#[cfg(not(feature = "1_151"))]
const DEFINE_PART: usize = 0x1_4021_b190;

const NODE_SIZE: usize = 0x128;
const NODE_NAME_OFFSET: usize = 0xC8;
/// The `Link` sits immediately before the published `Node*` of each palette slot.
const LINK_BEFORE_SLOT: usize = 8;
/// `Node` vtable slot of the destructor.
const DESTROY_VTABLE_OFFSET: usize = 0x48;
/// `Node` child list sentinel pointer.
const CHILD_LIST_OFFSET: usize = 0x100;
/// Child-list entry payload (the body pointer).
const CHILD_PAYLOAD_OFFSET: usize = 0x10;
/// Per-part stock count inside a cloned body (1.151 Body is 0x38 bytes shorter than 1.163).
#[cfg(feature = "1_151")]
const COUNT_OFFSET: usize = 0x798;
#[cfg(not(feature = "1_151"))]
const COUNT_OFFSET: usize = 0x7a8;
const UNLIMITED: i32 = 999;

/// Body `m_oid` layout (`EscadraName`): inline buffer, length and capacity.
const OID_OFFSET: usize = 0x190;
const OID_LENGTH_OFFSET: usize = 0x1a0;
const OID_CAPACITY_OFFSET: usize = 0x1a8;
const INLINE_CAPACITY: u64 = 16;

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

/// The `Node*` of `PARTS_CONSTRUCTOR_SERIA` (the constructed row's source library).
pub(crate) unsafe fn constructor_library_node() -> *mut c_void {
    // SAFETY: fixed global in the game's data section.
    unsafe { *(CONSTRUCTOR_LIBRARY as *const *mut c_void) }
}

/// Destroys a node through its vtable destructor, the same way the game does.
pub(crate) unsafe fn destroy_node(node: *mut c_void) {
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
pub(crate) unsafe fn create_library_node(name: &str) -> *mut c_void {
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
    let node = unsafe { create_library_node(name) };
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
/// Returns the clone, or `Err` when the part id is empty, unknown, or the library is not loaded,
/// so a bad config entry is a logged skip and not a crash.
pub(crate) unsafe fn define_part_in(
    library: *mut c_void,
    oid: &str,
) -> Result<*mut c_void, String> {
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

    // SAFETY: `definePart` returned a freshly cloned Body; `COUNT_OFFSET` is its stock count.
    unsafe {
        *((clone as *mut u8).add(COUNT_OFFSET) as *mut i32) = UNLIMITED;
    }
    Ok(clone)
}

/// The bodies currently in the constructor row's library node.
pub(crate) unsafe fn constructor_children() -> Vec<*mut c_void> {
    let node = unsafe { constructor_library_node() };
    if node.is_null() {
        return Vec::new();
    }

    // SAFETY: Node+0x100 holds the sentinel pointer of the child list; each entry's first field
    // is the next pointer and +0x10 is the payload (body) pointer.
    let sentinel = unsafe { *((node as *const u8).add(CHILD_LIST_OFFSET) as *const *mut c_void) };
    let mut children = Vec::new();
    if sentinel.is_null() {
        return children;
    }

    let mut entry = unsafe { *(sentinel as *const *mut c_void) };
    while !entry.is_null() && entry != sentinel && children.len() < 256 {
        let payload =
            unsafe { *((entry as *const u8).add(CHILD_PAYLOAD_OFFSET) as *const *mut c_void) };
        if !payload.is_null() {
            children.push(payload);
        }
        entry = unsafe { *(entry as *const *mut c_void) };
    }
    children
}

/// True when `body` is one of the constructor row's direct child bodies.
///
/// Palette buttons and shop/inventory rows can reuse the same oid; only the constructor library
/// owns the custom palette buttons this mod handles.
pub(crate) unsafe fn constructor_contains_body(body: *mut c_void) -> bool {
    !body.is_null()
        && unsafe { constructor_children() }
            .iter()
            .any(|&child| child == body)
}

struct NameParts {
    text: *mut u8,
    length: *mut u64,
    capacity: u64,
}

/// Reads a body's `m_oid` (`EscadraName`) header.
unsafe fn name_parts(body: *mut c_void) -> Option<NameParts> {
    if body.is_null() {
        return None;
    }

    let base = body as *mut u8;
    // SAFETY: `body` is a live game Body; the oid fields are at the fixed offsets below.
    let capacity = unsafe { *(base.add(OID_CAPACITY_OFFSET) as *const u64) };
    // SAFETY: same Body header.
    let text = if capacity < INLINE_CAPACITY {
        unsafe { base.add(OID_OFFSET) }
    } else {
        // SAFETY: capacity >= 16 means the inline slot holds a heap pointer.
        unsafe { *(base.add(OID_OFFSET) as *const *mut u8) }
    };
    if text.is_null() {
        return None;
    }
    // SAFETY: the length field sits right after the inline buffer.
    let length = unsafe { base.add(OID_LENGTH_OFFSET) as *mut u64 };
    Some(NameParts {
        text,
        length,
        capacity,
    })
}

/// Reads a body's `m_oid` as text, or `None` when the header is unusable.
pub(crate) unsafe fn oid_of(body: *mut c_void) -> Option<String> {
    let parts = unsafe { name_parts(body) }?;
    // SAFETY: `parts.length` is inside the live Body.
    let length = unsafe { *parts.length };
    if length > 512 || parts.capacity < length {
        return None;
    }
    if length == 0 {
        return Some(String::new());
    }
    // SAFETY: the text buffer holds at least `length` readable bytes.
    let bytes = unsafe { std::slice::from_raw_parts(parts.text, length as usize) };
    Some(String::from_utf8_lossy(bytes).into_owned())
}

/// A body oid renamed to `ITEM_HULL` for the duration of one call.
pub(crate) struct SavedOid {
    text: usize,
    length: usize,
    saved_length: u64,
    saved: [u8; 16],
    size: usize,
}

const VANILLA_KEY: &[u8] = b"ITEM_HULL";

/// Renames `body`'s oid to `ITEM_HULL`, saving what was overwritten. Returns `None` when the
/// body's name buffer cannot hold the key.
pub(crate) unsafe fn rename_oid_to_hull(body: *mut c_void) -> Option<SavedOid> {
    let parts = unsafe { name_parts(body) }?;
    let size = VANILLA_KEY.len() + 1;
    if parts.capacity < size as u64 {
        return None;
    }

    // SAFETY: the name buffer holds at least `size` bytes.
    let saved_length = unsafe { *parts.length };
    let mut saved = [0u8; 16];
    // SAFETY: both ranges are valid for `size` bytes.
    unsafe {
        ptr::copy_nonoverlapping(parts.text, saved.as_mut_ptr(), size);
        ptr::copy_nonoverlapping(VANILLA_KEY.as_ptr(), parts.text, VANILLA_KEY.len());
        *parts.text.add(VANILLA_KEY.len()) = 0;
        *parts.length = VANILLA_KEY.len() as u64;
    }

    Some(SavedOid {
        text: parts.text as usize,
        length: parts.length as usize,
        saved_length,
        saved,
        size,
    })
}

/// Restores an oid saved by [`rename_oid_to_hull`].
pub(crate) unsafe fn restore_oid(saved: SavedOid) {
    // SAFETY: the addresses were live when saved and the body is still alive.
    unsafe {
        ptr::copy_nonoverlapping(saved.saved.as_ptr(), saved.text as *mut u8, saved.size);
        *(saved.length as *mut u64) = saved.saved_length;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "1_151")]
    #[test]
    fn all_addresses_are_in_the_151_image() {
        assert_eq!(DEFINE_EDITOR_PARTS, 0x1400cbbb0);
        assert_eq!(
            DEFINE_EDITOR_PARTS_CALLS,
            [0x1400bae94, 0x1400bb16e, 0x1400bb18b, 0x14024eed2]
        );
        assert_eq!(LOAD_CONSTRUCTOR_OR_EDITOR, 0x1403ac96a);
        assert_eq!(ALL_PARTS_GLOBAL, 0x143942568);
        assert_eq!(CONSTRUCTOR_LIBRARY, 0x1403acad8);
        assert_eq!(CLICK_FUNC, 0x1401261d0);
        assert_eq!(CLICK_CALL_SITE, 0x140124415);
        assert_eq!(HULL_SLOT, 0x14038d420);
        assert_eq!(CLICK_FUNC - CLICK_CALL_SITE, 0x1dbb);
        assert_eq!(NEW, 0x140309078);
        assert_eq!(NODE_CONSTRUCTOR, 0x14025cf50);
        assert_eq!(COPY_STRING, 0x1400051c0);
        assert_eq!(SET_LINK, 0x140187120);
        assert_eq!(DEFINE_PART, 0x1401fde40);
        assert_eq!(COUNT_OFFSET, 0x798);
        for site in DEFINE_EDITOR_PARTS_CALLS {
            assert!(site > 0x1_4000_0000 && site < 0x1_4100_0000, "{site:#x}");
        }
    }

    #[cfg(not(feature = "1_151"))]
    #[test]
    fn all_addresses_are_in_the_163_image() {
        assert_eq!(DEFINE_EDITOR_PARTS, 0x1400d0ac0);
        assert_eq!(
            DEFINE_EDITOR_PARTS_CALLS,
            [0x1400beffa, 0x1400bf2ef, 0x1400bfbdc, 0x140270be2]
        );
        assert_eq!(LOAD_CONSTRUCTOR_OR_EDITOR, 0x1403ef36a);
        assert_eq!(ALL_PARTS_GLOBAL, 0x143a139f0);
        assert_eq!(CONSTRUCTOR_LIBRARY, 0x1403ef4f8);
        assert_eq!(CLICK_FUNC, 0x14012f120);
        assert_eq!(CLICK_CALL_SITE, 0x14012d168);
        assert_eq!(HULL_SLOT, 0x1403bd400);
        assert_eq!(CLICK_FUNC - CLICK_CALL_SITE, 0x1fb8);
        assert_eq!(NEW, 0x140334094);
        assert_eq!(NODE_CONSTRUCTOR, 0x14027f200);
        assert_eq!(COPY_STRING, 0x1400056e0);
        assert_eq!(SET_LINK, 0x140194de0);
        assert_eq!(DEFINE_PART, 0x14021b190);
        assert_eq!(COUNT_OFFSET, 0x7a8);
        for site in DEFINE_EDITOR_PARTS_CALLS {
            assert!(site > 0x1_4000_0000 && site < 0x1_4100_0000, "{site:#x}");
        }
    }

    #[test]
    fn the_vanilla_key_fits_in_the_save_buffer() {
        assert!(VANILLA_KEY.len() + 1 <= 16);
    }
}
