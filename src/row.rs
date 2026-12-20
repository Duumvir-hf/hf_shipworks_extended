//! Widens the constructor palette row when it holds more than the screen's default cells.
//!
//! `ObjectList_SetupGridLayout` places `extentX / cellSize` cells; any further cells are laid out
//! past the element's right edge and never seen. The row is identified by its owner link
//! (`element+0xe78` pointing at the constructor library node, set by `DrawShipworksScreen`), and
//! its extent is widened to `cells * cellSize` with the game's own cell spacing left untouched.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};

/// `ObjectList` vtable slot of `ObjectList_SetupGridLayout`.
pub(crate) const LAYOUT_SLOT: usize = 0x1_4036_2050;
/// The vanilla target of that vtable slot.
pub(crate) const LAYOUT_ORIGINAL: usize = 0x1_4012_e1e0;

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
    // SAFETY: every ObjectList carries the owner link at +0xe78.
    let owner = unsafe { *(base.add(0xe78) as *const *mut c_void) };
    // SAFETY: the constructor library is loaded before the screen is drawn.
    let constructor = unsafe { crate::game::constructor_library_node() };
    if owner.is_null() || owner != constructor {
        return;
    }

    // SAFETY: the grid fields and cell vector are inline ObjectList state.
    let columns = unsafe { *(base.add(0xee0) as *const i32) };
    // SAFETY: same inline state.
    let rows = unsafe { *(base.add(0xee4) as *const i32) };
    // SAFETY: same inline state.
    let spacing = unsafe { *(base.add(0xee8) as *const f32) };
    // SAFETY: same inline state.
    let extent_x = unsafe { *(base.add(0x218) as *const f32) };
    // SAFETY: the cell vector is a standard begin/end pair at +0xeb8/+0xec0.
    let cells_begin = unsafe { *(base.add(0xeb8) as *const *mut u8) };
    // SAFETY: same vector.
    let cells_end = unsafe { *(base.add(0xec0) as *const *mut u8) };

    let cells = if !cells_begin.is_null()
        && !cells_end.is_null()
        && (cells_end as usize) > (cells_begin as usize)
    {
        (cells_end as usize - cells_begin as usize) / 0x18
    } else {
        0
    };

    let mut cell_size = 0.0f32;
    if cells > 0 {
        // SAFETY: each cell is 0x18 bytes and its GUI pointer sits at +8.
        let cell_gui = unsafe { *(cells_begin.add(8) as *const *mut u8) };
        if !cell_gui.is_null() {
            // SAFETY: the GUI element's extent is at +0x218.
            cell_size = unsafe { *(cell_gui.add(0x218) as *const f32) };
        }
    }

    log::info!(
        "hf_shipworks_extended: palette row: {cells} cells, grid {columns}x{rows}, cell \
         {cell_size}, extent {extent_x}, spacing {spacing}"
    );

    if cells > 1 && cell_size > 20.0 && cell_size < 400.0 {
        let needed = cells as f32 * cell_size;
        if needed > extent_x + 0.5 {
            // SAFETY: +0x218 is the element's own extent X.
            unsafe {
                *(base.add(0x218) as *mut f32) = needed;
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
