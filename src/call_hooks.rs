//! Entry stubs for the gather-sound log (`work/wishfinder/SOUND_PLAN.md`, Phase 2b). Each stub
//! saves r0-r3, r4 and the return address, hands `wl_call_log` its site index and a pointer to
//! those six words (the caller's stack words follow them), restores every register and jumps to
//! the original, so the original sees its own arguments, stack and return address. The logger
//! runs only code before the original, so each site may stack on another plugin's Forge hook.
use crate::native;
use core::sync::atomic::{AtomicU32, Ordering};

/// Sites in stub order: the pouch add, the sound system's request functions, the pickup jingle by
/// kind, the sound update that takes the queued requests, then the realtime jingle request `0x4ef090(sound, n)`.
pub const SITES: [u32; 12] = [0x19b7fc, 0x4eeb78, 0x4eec94, 0x4ef2c4, 0x4eed04, 0x4eede8, 0x4eee68, 0x4ee980, 0x4f0be8, 0x4eef00, 0x4eb540, 0x4ef090];
/// `SITES` indexes the rare pickup jingle uses.
const POUCH_ADD: usize = 0;
const REALTIME_JINGLE: usize = 11;

/// Each site's continuation, in `SITES` order, read by its stub.
#[unsafe(no_mangle)]
pub static wl_call_originals: [AtomicU32; 12] = [const { AtomicU32::new(0) }; 12];

core::arch::global_asm!(
    ".hidden wl_call_originals\n.hidden wl_call_log",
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
    "bl wl_call_log",
    "pop {{r0-r4, lr}}",
    "ldr r12, 1f",
    "0: add r12, pc, r12",
    "ldr r12, [r12]",
    "bx r12",
    "1: .word wl_call_originals + 4 * \\index - (0b + 8)",
    ".size \\name, . - \\name",
    ".endm",
    "WL_CALL wl_pouch_add, 0",
    "WL_CALL wl_call_sys0, 1",
    "WL_CALL wl_call_sys1, 2",
    "WL_CALL wl_call_sys4, 3",
    "WL_CALL wl_call_sys6, 4",
    "WL_CALL wl_call_shop, 5",
    "WL_CALL wl_call_jingle, 6",
    "WL_CALL wl_call_tied, 7",
    "WL_CALL wl_call_play, 8",
    "WL_CALL wl_call_pickup, 9",
    "WL_CALL wl_call_update, 10",
    "WL_CALL wl_call_realtime_jingle, 11",
);

unsafe extern "C" {
    fn wl_pouch_add();
    fn wl_call_sys0();
    fn wl_call_sys1();
    fn wl_call_sys4();
    fn wl_call_sys6();
    fn wl_call_shop();
    fn wl_call_jingle();
    fn wl_call_tied();
    fn wl_call_play();
    fn wl_call_pickup();
    fn wl_call_update();
    fn wl_call_realtime_jingle();
}

/// The stubs' addresses, in `SITES` order.
pub fn detours() -> [u32; 12] {
    [
        wl_pouch_add as *const () as u32,
        wl_call_sys0 as *const () as u32,
        wl_call_sys1 as *const () as u32,
        wl_call_sys4 as *const () as u32,
        wl_call_sys6 as *const () as u32,
        wl_call_shop as *const () as u32,
        wl_call_jingle as *const () as u32,
        wl_call_tied as *const () as u32,
        wl_call_play as *const () as u32,
        wl_call_pickup as *const () as u32,
        wl_call_update as *const () as u32,
        wl_call_realtime_jingle as *const () as u32,
    ]
}

/// From a stub: `saved` holds r0-r3, r4, the return address, then the caller's stack words. A word written back
/// to r0-r3 is what the original gets: only the realtime jingle's r1 is ever changed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wl_call_log(index: u32, saved: *mut u32) {
    if !crate::hooks::wl_active.load(Ordering::Acquire) || index as usize >= SITES.len() {
        return;
    }
    // SAFETY: the stub's six pushed words, and the caller's stack above them, which every
    // AAPCS call has (its frame, at least the return path's).
    let mut words = unsafe { core::ptr::read_volatile(saved as *const [u32; 9]) };
    match index as usize {
        POUCH_ADD => native::pickup_add(words[0], words[1], words[2]),
        REALTIME_JINGLE => {
            let n = native::pickup_jingle(words[1]);
            if n != words[1] {
                // SAFETY: the stub's saved r1, popped into r1 before the original runs.
                unsafe { core::ptr::write_volatile(saved.add(1), n) };
                words[1] = n;
            }
        }
        _ => {}
    }
    native::sound_call(index as usize, &words);
}
