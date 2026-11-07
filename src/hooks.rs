//! Four Forge-owned ordinary trampolines. Each detour only runs code before or
//! after the original, calling it once with its own arguments, so every site may
//! stack on another plugin's Forge hook. All four install at `forge_onInit`, before the
//! game runs, except the smithy update when My Weapon Tree or KatSmithy is installed.
//! Each of those mods hooks that entry itself and refuses a site whose first bytes are
//! not the game's own, so Wishlist installs last: at the first update where
//! `smithy_covered` shows the site taken, and after `SMITHY_WAIT_UPDATES` if it never
//! is. The update runs on the game's main thread, which is not inside the smithy update
//! at that point.
use crate::{memory, native, signatures::SIGNATURES};
use alloc::vec::Vec;
use core::{
    ffi::c_void,
    sync::atomic::{AtomicBool, AtomicU32, Ordering},
};
use forge::patch::Patch;
// Internal detour/state symbols are inspectable in the ELF, not loader callbacks.
core::arch::global_asm!(
    ".hidden wl_row\n.hidden wl_row_original\n.hidden wl_active\n.hidden wl_smithy\n.hidden wl_smithy_original\n.hidden wl_equipment_done\n.hidden wl_equipment_original\n.hidden wl_decoration_done\n.hidden wl_decoration_original"
);
#[unsafe(no_mangle)]
pub static wl_row_original: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
pub static wl_smithy_original: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
pub static wl_equipment_original: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
pub static wl_decoration_original: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
pub static wl_active: AtomicBool = AtomicBool::new(false);
#[cfg(target_pointer_width = "32")]
const _: () = assert!(core::mem::size_of::<forge::sys::hook::Hook>() == 24);
#[cfg(target_pointer_width = "32")]
const _: () = assert!(
    core::mem::offset_of!(forge::sys::hook::Hook, context) == 12
        && core::mem::offset_of!(forge::sys::hook::Hook, ctx_cell) == 16
        && core::mem::align_of::<forge::sys::hook::Hook>() == 4
);

type RowBuilder = unsafe extern "C" fn(u32, u32, u32, u32, u32, u32, u32);
/// main+0x616cb0, seven integer/pointer arguments in r0..r3 and three stack words.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wl_row(
    ui: u32,
    selected: u32,
    page: u32,
    new: u32,
    other: u32,
    cursor: u32,
    quests: u32,
) {
    let original = wl_row_original.load(Ordering::Acquire);
    if original == 0 {
        return;
    }
    let f: RowBuilder = unsafe { core::mem::transmute(original as usize) };
    unsafe { f(ui, selected, page, new, other, cursor, quests) };
    if wl_active.load(Ordering::Acquire) {
        native::rows(ui, quests);
    }
}
type OneArgument = unsafe extern "C" fn(u32);
fn forward(original: &AtomicU32, this: u32) {
    let original = original.load(Ordering::Acquire);
    if original != 0 {
        let f: OneArgument = unsafe { core::mem::transmute(original as usize) };
        unsafe { f(this) };
    }
}
/// main+0x6f1ae8, `uUIBlackSmith` vtable slot 0x24, one object argument.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wl_smithy(this: u32) {
    if wl_active.load(Ordering::Acquire) {
        native::smithy(this);
    }
    forward(&wl_smithy_original, this);
    if wl_active.load(Ordering::Acquire) {
        native::smithy_pins(this);
    }
}
/// main+0x6fbcfc pays and consumes for a confirmed weapon, armor or upgrade row.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wl_equipment_done(this: u32) {
    if wl_active.load(Ordering::Acquire) {
        native::finished(this, false);
    }
    forward(&wl_equipment_original, this);
}
/// main+0x6fdf14 pays, consumes and adds a confirmed decoration.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wl_decoration_done(this: u32) {
    if wl_active.load(Ordering::Acquire) {
        native::finished(this, true);
    }
    forward(&wl_decoration_original, this);
}

/// Restore only our branch words (or a partially installed original/branch pair).
/// Foreign modifications retain their ownership; disabled snapshots never write
/// on Drop. Forge keeps allocated continuations reachable for process lifetime.
pub(crate) fn rollback(patch: &mut Patch) -> bool {
    let mut current = [0; 8];
    if !memory::copy(patch.addr(), &mut current) {
        return false;
    }
    let original: [u8; 8] = patch.original_bytes().try_into().unwrap();
    let branch: [u8; 8] = patch.patch_bytes().try_into().unwrap();
    if !(0..8)
        .step_by(4)
        .all(|i| current[i..i + 4] == original[i..i + 4] || current[i..i + 4] == branch[i..i + 4])
    {
        return false;
    }
    if current != original {
        patch.enable();
        patch.disable();
    }
    memory::sync_code(patch.addr(), 8)
        && memory::copy(patch.addr(), &mut current)
        && current == original
}
/// Index of the smithy update in the tables below.
pub const SMITHY: usize = 1;
/// The first word of a Forge hook, the mark of a site another plugin has taken.
const BRANCH: u32 = 0xe51ff004;
/// Whether another plugin's hook already covers the smithy update, so that installing
/// now snapshots their branch and runs it before ours. My Weapon Tree hooks that entry
/// in its `forge_onInit` and KatSmithy registers its window probe in its first
/// `forge_onUpdate`, both after Wishlist's `forge_onInit`, and each refuses a site whose
/// first words are not the game's own. Wishlist has to arrive last, and this is what
/// shows that it can.
pub fn smithy_covered() -> bool {
    memory::word(memory::BASE.load(Ordering::Relaxed) + 0x6f1ae8) == Some(BRANCH)
}
/// Check the program and every native window once, before anything is hooked.
pub fn prepare() -> Result<(), &'static str> {
    let base = forge::mem::text_addr();
    memory::BASE.store(base, Ordering::Relaxed);
    if base == 0 || base > 0xfe000000 || base & 3 != 0 || !memory::correct_program() {
        return Err("unsupported title/address");
    }
    windows()
}
fn windows() -> Result<(), &'static str> {
    let base = memory::BASE.load(Ordering::Relaxed);
    for &(offset, bytes) in SIGNATURES {
        let mut actual = [0; 32];
        if !memory::executable(base + offset, 32)
            || !memory::copy(base + offset, &mut actual)
            || !wishlist_core::window_matches(&actual, &bytes)
        {
            return Err("MHGU 1.4.0 code mismatch at a required function");
        }
    }
    Ok(())
}
/// Install the hooks in `set` together; on any failure none of them stays installed.
/// The first call activates the detours; a failure there deactivates them all.
pub fn install(set: &[usize]) -> Result<Vec<Patch>, &'static str> {
    let base = memory::BASE.load(Ordering::Relaxed);
    // A later set re-checks: another plugin may have hooked a window since start-up.
    windows()?;
    let targets = [
        base + 0x616cb0,
        base + 0x6f1ae8,
        base + 0x6fbcfc,
        base + 0x6fdf14,
    ];
    let detours = [
        wl_row as *const () as u32,
        wl_smithy as *const () as u32,
        wl_equipment_done as *const () as u32,
        wl_decoration_done as *const () as u32,
    ];
    let originals = [
        &wl_row_original,
        &wl_smithy_original,
        &wl_equipment_original,
        &wl_decoration_original,
    ];
    let mut patches = Vec::with_capacity(set.len());
    for &i in set {
        // Each prologue's first two instructions contain no PC-relative or
        // status-register operations. Forge copies those eight bytes to its pool.
        let mut branch = [0; 8];
        branch[..4].copy_from_slice(&0xe51ff004u32.to_le_bytes());
        branch[4..].copy_from_slice(&detours[i].to_le_bytes());
        patches.push(Patch::new(targets[i], &branch, false));
    }
    for (n, &i) in set.iter().enumerate() {
        let mut original = core::ptr::null();
        let hook = unsafe {
            forge::sys::hook::forge_hook_create(
                targets[i] as *const c_void,
                detours[i] as *const c_void,
                &mut original,
            )
        };
        let continuation = original as u32;
        let mut code = [0; 16];
        let valid = continuation != 0
            && continuation & 3 == 0
            && memory::executable(continuation, 16)
            && memory::copy(continuation, &mut code)
            // Compare with this target's pre-hook snapshot, which may be a foreign hook.
            && &code[..8] == patches[n].original_bytes()
            && code[8..12] == 0xe51ff004u32.to_le_bytes()
            && code[12..] == (targets[i] + 8).to_le_bytes();
        if valid {
            originals[i].store(continuation, Ordering::Release);
        }
        let mut actual = [0; 8];
        if !valid
            || hook.original != original
            || hook.target as u32 != targets[i]
            || hook.detour as u32 != detours[i]
            || !memory::copy(targets[i], &mut actual)
            || actual != patches[n].patch_bytes()
            || !memory::sync_code(targets[i], 8)
        {
            if set.contains(&0) {
                wl_active.store(false, Ordering::Release);
            }
            let mut restored = true;
            for patch in patches.iter_mut().rev() {
                restored &= rollback(patch);
            }
            return Err(if restored {
                "Forge hook failed; restored originals"
            } else {
                "hook rollback failed; restart required"
            });
        }
    }
    wl_active.store(true, Ordering::Release);
    Ok(patches)
}
