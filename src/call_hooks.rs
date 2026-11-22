//! Entry stubs for the rare pickup jingle (`work/wishfinder/SOUND_PLAN.md`, Phase 3). Each stub
//! saves r0-r3, r4 and the return address, hands `wl_call_entry` its site index and a pointer to
//! those six words (the caller's stack words follow them), restores every register and jumps to
//! the original, so the original sees its own arguments, stack and return address. The handler
//! runs only code before the original, so each site may stack on another plugin's Forge hook.
use crate::native;
use core::sync::atomic::{AtomicU32, Ordering};

/// Sites in stub order: the pouch add, then the realtime jingle request `0x4ef090(sound, n)`.
pub const SITES: [u32; 2] = [0x19b7fc, 0x4ef090];
const POUCH_ADD: usize = 0;
const REALTIME_JINGLE: usize = 1;

/// Each site's continuation, in `SITES` order, read by its stub.
#[unsafe(no_mangle)]
pub static wl_call_originals: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];

core::arch::global_asm!(
    ".hidden wl_call_originals\n.hidden wl_call_entry",
    ".macro WL_CALL name, index",
    ".global \\name",
    ".hidden \\name",
    ".type \\name, %function",
    ".arm",
    ".p2align 2",
    "\\name:",
    "push {{r0-r4, lr}}",
    "mov r0, #\\index",
    "mov r1, sp",
    "bl wl_call_entry",
    "pop {{r0-r4, lr}}",
    "ldr r12, 1f",
    "0: add r12, pc, r12",
    "ldr r12, [r12]",
    "bx r12",
    "1: .word wl_call_originals + 4 * \\index - (0b + 8)",
    ".size \\name, . - \\name",
    ".endm",
    "WL_CALL wl_pouch_add, 0",
    "WL_CALL wl_call_realtime_jingle, 1",
);

unsafe extern "C" {
    fn wl_pouch_add();
    fn wl_call_realtime_jingle();
}

/// The stubs' addresses, in `SITES` order.
pub fn detours() -> [u32; 2] {
    [wl_pouch_add as *const () as u32, wl_call_realtime_jingle as *const () as u32]
}

/// From a stub: `saved` holds r0-r3, r4 and the return address. A word written back to r0-r3 is what
/// the original gets: only the realtime jingle's r1 is ever changed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wl_call_entry(index: u32, saved: *mut u32) {
    if !crate::hooks::wl_active.load(Ordering::Acquire) || index as usize >= SITES.len() {
        return;
    }
    // SAFETY: the stub's six pushed words.
    let words = unsafe { core::ptr::read_volatile(saved as *const [u32; 6]) };
    match index as usize {
        POUCH_ADD => native::pickup_add(words[0], words[1], words[2]),
        REALTIME_JINGLE => {
            let n = native::pickup_jingle(words[1]);
            if n != words[1] {
                // SAFETY: the stub's saved r1, popped into r1 before the original runs.
                unsafe { core::ptr::write_volatile(saved.add(1), n) };
            }
        }
        _ => {}
    }
}
