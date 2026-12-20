//! Shared GUI hook protocol adapted from mxtrnhf's `ccu` branch (`shared/gui_hooks.rs`).
//!
//! `ClickFunc` and `SomethingInputTask` can each have only one native detour. The first enabled
//! participant to commit owns both. Other DLLs export `hf_allies_gui_host_v1` and register their
//! callbacks through that versioned, filename-independent C ABI (roles `ACES`, `CCU`, `ALLY`).
//!
//! This mod's click handler follows the same shape as CCU's: it receives the clicked GUI element,
//! checks its linked body (`element + 0xbc0`) and swallows the click by returning `true` instead
//! of renaming bodies around `ClickFunc`.
//!
//! When another mod owns `ClickFunc` outside this protocol (for example hf_cargo's own entry
//! detour), or `SomethingInputTask` is already hooked, this mod does not try to own the shared
//! seams; `menus.rs` then uses the free `call ClickFunc` site in `HandleClick` for its click guard.

use std::{
    mem::{size_of, size_of_val},
    sync::{
        atomic::{AtomicBool, Ordering},
        OnceLock,
    },
};

use patchy::{PatchSession, ReturnType, Trampoline};
use windows_sys::Win32::{
    Foundation::HMODULE,
    System::{
        LibraryLoader::GetProcAddress, ProcessStatus::K32EnumProcessModules,
        Threading::GetCurrentProcess,
    },
};

const INPUT_TASK: usize = 0x1_4018_dbf0;
const INPUT_TASK_PROLOGUE: [u8; 11] = [
    0x48, 0x8b, 0xc4, 0x48, 0x89, 0x58, 0x08, 0x48, 0x89, 0x70, 0x10,
];
const CLICK_ENTRY: usize = 0x1_4012_f120;
const CLICK_STOLEN: [u8; 26] = [
    0x40, 0x55, 0x53, 0x56, 0x57, 0x41, 0x54, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57, 0x48, 0x8d, 0xac,
    0x24, 0xf8, 0xd3, 0xff, 0xff, 0xb8, 0x08, 0x2d, 0x00, 0x00,
];

#[allow(dead_code)]
pub(crate) const ACES: usize = 0;
#[allow(dead_code)]
pub(crate) const CCU: usize = 1;
pub(crate) const ALLY: usize = 2;

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct Callbacks {
    pub tick: unsafe extern "C" fn(),
    pub click: unsafe extern "C" fn(usize, usize, usize, usize) -> bool,
    pub swap_mask: Option<extern "C" fn(u32) -> u32>,
}

#[repr(C)]
pub(crate) struct GuiHost {
    available: extern "C" fn(usize) -> bool,
    register: unsafe extern "C" fn(usize, *const Callbacks) -> bool,
    swap_mask: unsafe extern "C" fn(u32, *mut u32) -> bool,
}

static CALLBACKS: [OnceLock<Callbacks>; 3] = [const { OnceLock::new() }; 3];
static OWNER: AtomicBool = AtomicBool::new(false);
static LOCAL_HOST: GuiHost = GuiHost {
    available,
    register,
    swap_mask,
};

fn local_host() -> *const GuiHost {
    if OWNER.load(Ordering::Acquire) {
        &LOCAL_HOST
    } else {
        std::ptr::null()
    }
}

/// Exports the in-process GUI registration entry point while this DLL owns the shared seams.
#[no_mangle]
pub extern "C" fn hf_allies_gui_host_v1() -> *const GuiHost {
    local_host()
}

extern "C" fn available(role: usize) -> bool {
    CALLBACKS.get(role).is_some_and(|slot| slot.get().is_none())
}

unsafe extern "C" fn register(role: usize, callbacks: *const Callbacks) -> bool {
    // SAFETY: a v1 participant passes its initialized C table for this call.
    CALLBACKS
        .get(role)
        .is_some_and(|slot| !callbacks.is_null() && slot.set(unsafe { callbacks.read() }).is_ok())
}

unsafe extern "C" fn swap_mask(mask: u32, previous: *mut u32) -> bool {
    let Some(swap) = CALLBACKS[ALLY]
        .get()
        .and_then(|callbacks| callbacks.swap_mask)
    else {
        return false;
    };
    // SAFETY: a v1 participant passes a writable u32 on its own stack.
    unsafe { previous.write(swap(mask)) };
    true
}

fn find_host() -> Result<Option<&'static GuiHost>, String> {
    let mut modules: Vec<HMODULE> = vec![std::ptr::null_mut(); 256];
    let mut needed = 0;
    loop {
        let bytes = size_of_val(modules.as_slice()) as u32;
        // SAFETY: the buffer is sized for `bytes` HMODULE entries and `needed` is writable.
        if unsafe {
            K32EnumProcessModules(
                GetCurrentProcess(),
                modules.as_mut_ptr(),
                bytes,
                &mut needed,
            )
        } == 0
        {
            return Err(format!(
                "cannot enumerate GUI hook participants: {}",
                std::io::Error::last_os_error()
            ));
        }
        if needed <= bytes {
            modules.truncate(needed as usize / size_of::<HMODULE>());
            break;
        }
        let count = needed as usize / size_of::<HMODULE>();
        if count > 4096 {
            return Err("too many loaded modules to locate the GUI hook owner".into());
        }
        modules.resize(count, std::ptr::null_mut());
    }

    for module in modules {
        // SAFETY: `module` is one of the current process's loaded modules.
        if let Some(address) =
            unsafe { GetProcAddress(module, c"hf_allies_gui_host_v1".as_ptr().cast()) }
        {
            // SAFETY: only protocol participants export this exact versioned name.
            let get_host: extern "C" fn() -> *const GuiHost =
                unsafe { std::mem::transmute(address) };
            // SAFETY: the owner keeps its host table alive for the process lifetime.
            if let Some(host) = unsafe { get_host().as_ref() } {
                return Ok(Some(host));
            }
        }
    }
    Ok(None)
}

/// Finds an existing protocol owner among the loaded modules, if any.
pub(crate) fn existing_owner() -> Result<Option<&'static GuiHost>, String> {
    find_host()
}

fn bytes_match(address: usize, expected: &[u8]) -> bool {
    // SAFETY: the .text section is always mapped readable while the game runs.
    let found = unsafe { std::slice::from_raw_parts(address as *const u8, expected.len()) };
    found == expected
}

/// True when both shared seams still hold the vanilla prologues, so this mod can own them.
pub(crate) fn seams_are_pristine() -> bool {
    bytes_match(CLICK_ENTRY, &CLICK_STOLEN) && bytes_match(INPUT_TASK, &INPUT_TASK_PROLOGUE)
}

/// Stages the shared `ClickFunc` and `SomethingInputTask` detours into `session`.
pub(crate) fn stage(session: &mut PatchSession) -> Result<(), String> {
    // At ClickFunc entry: retain all four arguments, call the dispatcher, then return for a
    // consumed click or replay the native prologue and resume.
    let mut code = vec![
        0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x48, 0x83, 0xec, 0x28, 0x48, 0xb8,
    ];
    code.extend((on_click as *const () as usize as u64).to_le_bytes());
    code.extend([
        0xff, 0xd0, 0x48, 0x83, 0xc4, 0x28, 0x84, 0xc0, 0x41, 0x59, 0x41, 0x58, 0x5a, 0x59,
    ]);
    code.extend([0x75, (CLICK_STOLEN.len() + 14) as u8]);
    code.extend(CLICK_STOLEN);
    code.extend([0xff, 0x25, 0, 0, 0, 0]);
    code.extend(((CLICK_ENTRY + CLICK_STOLEN.len()) as u64).to_le_bytes());
    code.push(0xc3);
    let mut click = Trampoline::new();
    click.bytes(&code);
    // SAFETY: the stolen prologue was verified pristine before staging.
    unsafe { session.detour_trampoline(CLICK_ENTRY, CLICK_STOLEN.len(), click) }
        .map_err(|error| format!("shared GUI click hook not prepared: {error}"))?;

    // Function entry has RSP at 8 mod 16; align before the preserved call.
    let mut frame = Trampoline::new();
    frame.bytes(&[0x48, 0x83, 0xec, 0x08]);
    frame.preserved_call(on_input_frame as *const (), &[], &[], ReturnType::None);
    frame.bytes(&[0x48, 0x83, 0xc4, 0x08]);
    frame.bytes(&INPUT_TASK_PROLOGUE);
    frame.relative_jump(INPUT_TASK + INPUT_TASK_PROLOGUE.len());
    // SAFETY: the stolen prologue was verified pristine before staging.
    unsafe { session.detour_trampoline(INPUT_TASK, INPUT_TASK_PROLOGUE.len(), frame) }
        .map_err(|error| format!("shared GUI input hook not prepared: {error}"))?;
    Ok(())
}

/// Publishes this DLL as the shared GUI hook owner after the patch session has installed.
pub(crate) fn mark_owner() {
    OWNER.store(true, Ordering::Release);
}

unsafe extern "C" fn on_input_frame() {
    for callbacks in CALLBACKS.iter().filter_map(OnceLock::get) {
        // SAFETY: the participant keeps its callback code alive for the process lifetime.
        unsafe { (callbacks.tick)() };
    }
}

unsafe extern "C" fn on_click(ctx: usize, gui: usize, button: usize, id: usize) -> bool {
    if gui != 0 && crate::menus::consume_click(ctx, gui, button, id) {
        return true;
    }
    gui != 0
        && CALLBACKS.iter().filter_map(OnceLock::get).any(|callbacks| {
            // SAFETY: the participant keeps its callback code alive for the process lifetime.
            unsafe { (callbacks.click)(ctx, gui, button, id) }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_roles_match_the_shared_protocol() {
        assert_eq!(ACES, 0);
        assert_eq!(CCU, 1);
        assert_eq!(ALLY, 2);
    }
}
