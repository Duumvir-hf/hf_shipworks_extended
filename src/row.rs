//! Widens the constructor palette row when it holds more than the screen's default cells.
//!
//! `ObjectList_SetupGridLayout` places `extentX / cellSize` cells; any further cells are laid out
//! past the element's right edge and never seen. The row is identified by its owner link
//! (`element+offsets::OWNER_TARGET` pointing at the constructor library node, set by
//! `DrawShipworksScreen`), and its extent is widened to `cells * cellSize` with the game's own
//! cell spacing left untouched.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};

/// `ObjectList` vtable slot of `ObjectList_SetupGridLayout`.
#[cfg(feature = "1_151")]
pub(crate) const LAYOUT_SLOT: usize = 0x1_4033_5e60;
#[cfg(not(feature = "1_151"))]
pub(crate) const LAYOUT_SLOT: usize = 0x1_4036_2050;
/// The vanilla target of that vtable slot.
#[cfg(feature = "1_151")]
pub(crate) const LAYOUT_ORIGINAL: usize = 0x1_4012_52d0;
#[cfg(not(feature = "1_151"))]
pub(crate) const LAYOUT_ORIGINAL: usize = 0x1_4012_e1e0;

/// Inline `ObjectList` fields used to measure the palette row.
///
/// 1.151 is the same layout shifted down by 0x38 bytes (shorter `Body` and `Gui` bases); the cell
/// vector stride (0x18) and the cell's GUI pointer at element+8 are unchanged.
mod offsets {
    #[cfg(feature = "1_151")]
    pub(super) const OWNER_TARGET: usize = 0xe40;
    #[cfg(not(feature = "1_151"))]
    pub(super) const OWNER_TARGET: usize = 0xe78;

    #[cfg(feature = "1_151")]
    pub(super) const EXTENT_X: usize = 0x214;
    #[cfg(not(feature = "1_151"))]
    pub(super) const EXTENT_X: usize = 0x218;

    #[cfg(feature = "1_151")]
    pub(super) const COLUMNS: usize = 0xea8;
    #[cfg(not(feature = "1_151"))]
    pub(super) const COLUMNS: usize = 0xee0;

    #[cfg(feature = "1_151")]
    pub(super) const ROWS: usize = 0xeac;
    #[cfg(not(feature = "1_151"))]
    pub(super) const ROWS: usize = 0xee4;

    #[cfg(feature = "1_151")]
    pub(super) const SPACING: usize = 0xeb0;
    #[cfg(not(feature = "1_151"))]
    pub(super) const SPACING: usize = 0xee8;

    #[cfg(feature = "1_151")]
    pub(super) const CELLS_BEGIN: usize = 0xe80;
    #[cfg(not(feature = "1_151"))]
    pub(super) const CELLS_BEGIN: usize = 0xeb8;

    #[cfg(feature = "1_151")]
    pub(super) const CELLS_END: usize = 0xe88;
    #[cfg(not(feature = "1_151"))]
    pub(super) const CELLS_END: usize = 0xec0;

    pub(super) const CELL_STRIDE: usize = 0x18;
    pub(super) const CELL_GUI_OFFSET: usize = 8;
}

/// True only for the constructor screen's palette row.
///
/// `0x1403ef4f8` points at whichever editor library the current mode loaded: the constructor
/// palette row owns `constructor.seria` only while `LOAD_CONSTRUCTOR_OR_EDITOR` is non-zero.
/// In the extended editor the global points at `parts.seria`, so the same owner check would
/// mistake the LIBRARY grid for the palette row and widen its extent past the panel.
fn palette_row_owner_matches(constructor_mode: bool, owner: usize, library: usize) -> bool {
    constructor_mode && owner != 0 && owner == library
}

static ROW_FITTED: AtomicBool = AtomicBool::new(false);

/// Allows the row to be measured and widened again on the next screen build.
pub(crate) fn reset() {
    ROW_FITTED.store(false, Ordering::Relaxed);
}

unsafe fn fit_palette_row(element: *mut c_void) {
    if ROW_FITTED.load(Ordering::Relaxed) || element.is_null() {
        return;
    }

    let base = element as *mut u8;
    // SAFETY: every ObjectList carries the owner link target at `OWNER_TARGET`.
    let owner = unsafe { *(base.add(offsets::OWNER_TARGET) as *const *mut c_void) };
    // SAFETY: the constructor library is loaded before the screen is drawn.
    let constructor = unsafe { crate::game::constructor_library_node() };
    if !palette_row_owner_matches(
        crate::game::is_constructor_mode(),
        owner as usize,
        constructor as usize,
    ) {
        return;
    }

    // SAFETY: the grid fields and cell vector are inline ObjectList state.
    let columns = unsafe { *(base.add(offsets::COLUMNS) as *const i32) };
    // SAFETY: same inline state.
    let rows = unsafe { *(base.add(offsets::ROWS) as *const i32) };
    // SAFETY: same inline state.
    let spacing = unsafe { *(base.add(offsets::SPACING) as *const f32) };
    // SAFETY: same inline state.
    let extent_x = unsafe { *(base.add(offsets::EXTENT_X) as *const f32) };
    // SAFETY: the cell vector is a standard begin/end pair at `CELLS_BEGIN`/`CELLS_END`.
    let cells_begin = unsafe { *(base.add(offsets::CELLS_BEGIN) as *const *mut u8) };
    // SAFETY: same vector.
    let cells_end = unsafe { *(base.add(offsets::CELLS_END) as *const *mut u8) };

    let cells = if !cells_begin.is_null()
        && !cells_end.is_null()
        && (cells_end as usize) > (cells_begin as usize)
    {
        (cells_end as usize - cells_begin as usize) / offsets::CELL_STRIDE
    } else {
        0
    };

    let mut cell_size = 0.0f32;
    if cells > 0 {
        // SAFETY: each cell is 0x18 bytes and its GUI pointer sits at +8.
        let cell_gui = unsafe { *(cells_begin.add(offsets::CELL_GUI_OFFSET) as *const *mut u8) };
        if !cell_gui.is_null() {
            // SAFETY: the GUI element's extent X is at `EXTENT_X`.
            cell_size = unsafe { *(cell_gui.add(offsets::EXTENT_X) as *const f32) };
        }
    }

    log::info!(
        "hf_shipworks_extended: palette row: {cells} cells, grid {columns}x{rows}, cell \
         {cell_size}, extent {extent_x}, spacing {spacing}"
    );

    if cells > 1 && cell_size > 20.0 && cell_size < 400.0 {
        let needed = cells as f32 * cell_size;
        if needed > extent_x + 0.5 {
            // SAFETY: `EXTENT_X` is the element's own extent X.
            unsafe {
                *(base.add(offsets::EXTENT_X) as *mut f32) = needed;
            }
            log::info!(
                "hf_shipworks_extended: palette row: extent {extent_x} -> {needed} for {cells} \
                 cells"
            );
        }
        ROW_FITTED.store(true, Ordering::Relaxed);
    }
}

/// Replacement for `ObjectList_SetupGridLayout`: widens the constructor row, then forwards every
/// element to the game's own layout function.
pub(crate) unsafe extern "C" fn detour_layout(element: *mut c_void) -> usize {
    unsafe { fit_palette_row(element) };

    let original: unsafe extern "system" fn(*mut c_void) -> usize =
        unsafe { std::mem::transmute(LAYOUT_ORIGINAL) };
    unsafe { original(element) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_extended_editor_library_is_not_the_constructor_palette_row() {
        assert!(palette_row_owner_matches(true, 0x1000, 0x1000));
        assert!(!palette_row_owner_matches(false, 0x1000, 0x1000));
        assert!(!palette_row_owner_matches(true, 0, 0x1000));
        assert!(!palette_row_owner_matches(true, 0x2000, 0x1000));
    }

    #[test]
    fn the_row_hook_targets_the_compiled_images_object_list() {
        #[cfg(feature = "1_151")]
        {
            assert_eq!(LAYOUT_SLOT, 0x140335e60);
            assert_eq!(LAYOUT_ORIGINAL, 0x1401252d0);
            assert_eq!(offsets::OWNER_TARGET, 0xe40);
            assert_eq!(offsets::EXTENT_X, 0x214);
            assert_eq!(offsets::COLUMNS, 0xea8);
            assert_eq!(offsets::ROWS, 0xeac);
            assert_eq!(offsets::SPACING, 0xeb0);
            assert_eq!(offsets::CELLS_BEGIN, 0xe80);
            assert_eq!(offsets::CELLS_END, 0xe88);
        }
        #[cfg(not(feature = "1_151"))]
        {
            assert_eq!(LAYOUT_SLOT, 0x140362050);
            assert_eq!(LAYOUT_ORIGINAL, 0x14012e1e0);
            assert_eq!(offsets::OWNER_TARGET, 0xe78);
            assert_eq!(offsets::EXTENT_X, 0x218);
            assert_eq!(offsets::COLUMNS, 0xee0);
            assert_eq!(offsets::ROWS, 0xee4);
            assert_eq!(offsets::SPACING, 0xee8);
            assert_eq!(offsets::CELLS_BEGIN, 0xeb8);
            assert_eq!(offsets::CELLS_END, 0xec0);
        }
    }
}
