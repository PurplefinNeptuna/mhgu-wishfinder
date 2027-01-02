//! Twenty-five Forge-owned ordinary trampolines (two are `call_hooks`' stubs). Each detour runs code before or after
//! the original, calling it once with its own arguments, so every site may stack on another
//! plugin's Forge hook. Two exceptions skip the original. One is the Hunter's Notes page runner, which runs
//! WishFinder's page instead of the original for the row WishFinder added, and only that row. The resource stream,
//! installed only beside umhguex, creates nothing for WishFinder's own request (`umhguex`).
//! All install at `forge_onInit`, before the game runs, except the smithy update when
//! KatSmithy or Free Transmog is installed.
//! Each of those mods hooks that entry itself and refuses a site whose first bytes are
//! not the game's own, so WishFinder installs last: at the first update where
//! `smithy_covered` shows the site taken, and after `SMITHY_WAIT_UPDATES` if it never
//! is. The update runs on the game's main thread, which is not inside the smithy update
//! at that point.
use crate::{
    call_hooks::{self, wl_call_originals},
    memory, native,
    signatures::SIGNATURES,
    umhguex::{wl_resource_stream, wl_resource_stream_original},
};
use alloc::vec::Vec;
use core::{
    ffi::c_void,
    sync::atomic::{AtomicBool, AtomicU32, Ordering},
};
use forge::patch::Patch;
// Internal detour/state symbols are inspectable in the ELF, not loader callbacks.
core::arch::global_asm!(
    ".hidden wl_row",
    ".hidden wl_row_original",
    ".hidden wl_active",
    ".hidden wl_smithy",
    ".hidden wl_smithy_original",
    ".hidden wl_equipment_done",
    ".hidden wl_equipment_original",
    ".hidden wl_decoration_done",
    ".hidden wl_decoration_original",
    ".hidden wl_notes_fill_lobby",
    ".hidden wl_notes_fill_quest",
    ".hidden wl_notes_count_lobby",
    ".hidden wl_notes_count_quest",
    ".hidden wl_notes_page_lobby",
    ".hidden wl_notes_page_quest",
    ".hidden wl_notes_originals",
    ".hidden wl_notes_pouch",
    ".hidden wl_notes_help",
    ".hidden wl_notes_close_lobby",
    ".hidden wl_notes_close_quest",
    ".hidden wl_list",
    ".hidden wl_list_original",
    ".hidden wl_pad",
    ".hidden wl_pad_original",
    ".hidden wl_upgrade",
    ".hidden wl_upgrade_original",
    ".hidden wl_shop_list",
    ".hidden wl_shop_list_original",
    ".hidden wl_counter_detail",
    ".hidden wl_counter_detail_original",
    ".hidden wl_board_detail",
    ".hidden wl_board_detail_original",
    ".hidden wl_quest_info",
    ".hidden wl_quest_info_original",
    ".hidden wl_top_panel",
    ".hidden wl_top_panel_original",
    ".hidden wl_resource_stream",
    ".hidden wl_resource_stream_original",
);
#[unsafe(no_mangle)]
pub static wl_row_original: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
pub static wl_list_original: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
pub static wl_pad_original: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
pub static wl_smithy_original: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
pub static wl_equipment_original: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
pub static wl_decoration_original: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
pub static wl_upgrade_original: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
pub static wl_shop_list_original: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
pub static wl_counter_detail_original: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
pub static wl_board_detail_original: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
pub static wl_quest_info_original: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
pub static wl_top_panel_original: AtomicU32 = AtomicU32::new(0);
/// Continuations of the Hunter's Notes sites, in `NOTES_SITES` order.
#[unsafe(no_mangle)]
pub static wl_notes_originals: [AtomicU32; 10] = [const { AtomicU32::new(0) }; 10];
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
pub unsafe extern "C" fn wl_row(ui: u32, selected: u32, page: u32, new: u32, other: u32, cursor: u32, quests: u32) {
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
/// main+0x782af8, the quest counter's list draw (`uUIQuestCounter`, one object argument): it runs
/// the rank, star or quest row builder for the counter's page; the pins follow on rank and star rows.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wl_list(counter: u32) {
    forward(&wl_list_original, counter);
    if wl_active.load(Ordering::Acquire) {
        native::list_pages(counter);
    }
}
/// main+0xbaade4, `sPad::move` (one object argument), called each frame only from `sFestaPad::move`
/// 0x3ddf1c before it builds the game's input views: the welcome window's input block follows it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wl_pad(pad: u32) {
    forward(&wl_pad_original, pad);
    if wl_active.load(Ordering::Acquire) {
        native::clear_pads(pad);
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
        native::smithy_guide(this);
        native::smithy_menu(this);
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
/// main+0x70301c, the weapon and armor upgrade on one box record; the smithy object.
/// The game's Upgrade Equipment calls it, and so does KatSmithy from its own tree.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wl_upgrade(this: u32) {
    let active = wl_active.load(Ordering::Acquire);
    let before = if active { native::upgrade_record(this) } else { None };
    native::UPGRADING.store(true, Ordering::Relaxed);
    forward(&wl_upgrade_original, this);
    native::UPGRADING.store(false, Ordering::Relaxed);
    if active {
        native::upgraded(before);
    }
}
/// main+0x592ffc, the body of every shop's top panel update (`cUIOShopTopPanel`); the panel. On the smithy's top
/// menu, beside a plugin that draws it from its own copy of the labels, the body reads WishFinder's copy instead.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wl_top_panel(panel: u32) {
    let labels = if wl_active.load(Ordering::Acquire) { native::top_panel_before(panel) } else { 0 };
    forward(&wl_top_panel_original, panel);
    native::top_panel_after(panel, labels);
}
/// main+0x58b908, the update of every shop's list object (`cUIOFacilityShopMenu`); the list object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wl_shop_list(list: u32) {
    forward(&wl_shop_list_original, list);
    if wl_active.load(Ordering::Acquire) {
        native::shop_list(list);
    }
}
/// main+0x54d674, the quest counter's detail page dispatcher (village and hub, every frame): list, info, mode.
/// WishFinder's quest pages follow it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wl_counter_detail(list: u32, info: u32, flag: u32) {
    let original = wl_counter_detail_original.load(Ordering::Acquire);
    if original == 0 {
        return;
    }
    let f: unsafe extern "C" fn(u32, u32, u32) = unsafe { core::mem::transmute(original as usize) };
    unsafe { f(list, info, flag) };
    if wl_active.load(Ordering::Acquire) {
        native::counter_detail(list, info, flag);
    }
}
/// main+0x780bc4, the quest board's detail draw (`uUIQuestBoard`): board, show. WishFinder's quest pages follow
/// it when it shows.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wl_board_detail(board: u32, show: u32) {
    let original = wl_board_detail_original.load(Ordering::Acquire);
    if original == 0 {
        return;
    }
    let f: unsafe extern "C" fn(u32, u32) = unsafe { core::mem::transmute(original as usize) };
    unsafe { f(board, show) };
    if show != 0 && wl_active.load(Ordering::Acquire) {
        native::board_detail(board);
    }
}
/// main+0x614b14, the start menu Quest Info's draw (`cUIOQuestInfo`, one object argument, every frame the page is
/// open in the village, the hub or a quest). WishFinder's quest pages follow it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wl_quest_info(window: u32) {
    forward(&wl_quest_info_original, window);
    if wl_active.load(Ordering::Acquire) {
        native::quest_info(window);
    }
}
/// Start menu vtable slot 0x9c fills the submenu rows: lobby 0x7918d8, quest 0x6793d0.
fn notes_fill(original: &AtomicU32, this: u32) {
    forward(original, this);
    if wl_active.load(Ordering::Acquire) {
        native::notes_fill(this);
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wl_notes_fill_lobby(this: u32) {
    notes_fill(&wl_notes_originals[0], this);
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wl_notes_fill_quest(this: u32) {
    notes_fill(&wl_notes_originals[1], this);
}
/// Slot 0xb0, "has a submenu" for a top index, which also sizes the submenu cursor:
/// lobby 0x792490, quest 0x6786d0.
fn notes_count(original: &AtomicU32, this: u32, index: u32) -> u32 {
    let original = original.load(Ordering::Acquire);
    if original == 0 {
        return 0;
    }
    let f: unsafe extern "C" fn(u32, u32) -> u32 = unsafe { core::mem::transmute(original as usize) };
    let result = unsafe { f(this, index) };
    if wl_active.load(Ordering::Acquire) {
        native::notes_count(this, index);
    }
    result
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wl_notes_count_lobby(this: u32, index: u32) -> u32 {
    notes_count(&wl_notes_originals[2], this, index)
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wl_notes_count_quest(this: u32, index: u32) -> u32 {
    notes_count(&wl_notes_originals[3], this, index)
}
/// Slot 0x68 runs the open page each frame and returns 0 to stay, 2 to go back to the
/// submenu: lobby 0x790414, quest 0x677ee0. The original would turn row 6 into row 0.
fn notes_page(original: &AtomicU32, this: u32) -> u32 {
    if wl_active.load(Ordering::Acquire)
        && let Some(result) = native::notes_page(this)
    {
        return result;
    }
    let original = original.load(Ordering::Acquire);
    if original == 0 {
        return 2;
    }
    let f: unsafe extern "C" fn(u32) -> u32 = unsafe { core::mem::transmute(original as usize) };
    unsafe { f(this) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wl_notes_page_lobby(this: u32) -> u32 {
    notes_page(&wl_notes_originals[4], this)
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wl_notes_page_quest(this: u32) -> u32 {
    notes_page(&wl_notes_originals[5], this)
}
/// `cUIOItemPouch` vtable slot 0x4c, 0x5bb5ac: the pouch screen's per-frame row draw.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wl_notes_pouch(this: u32) {
    forward(&wl_notes_originals[6], this);
    if wl_active.load(Ordering::Acquire) {
        native::notes_pouch_drawn(this);
    }
}
/// Start menu slot 0x78, the open page's close, run by the menu's close-all on (+): lobby 0x79119c,
/// quest 0x6783bc. WishFinder's page closes first.
fn notes_close(original: &AtomicU32, this: u32) {
    if wl_active.load(Ordering::Acquire) {
        native::notes_close(this);
    }
    forward(original, this);
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wl_notes_close_lobby(this: u32) {
    notes_close(&wl_notes_originals[8], this);
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wl_notes_close_quest(this: u32) {
    notes_close(&wl_notes_originals[9], this);
}
/// Start menu slot 0x8c, the submenu's help line: 0x66fd7c (the lobby's slot is a branch to it).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wl_notes_help(this: u32) {
    forward(&wl_notes_originals[7], this);
    if wl_active.load(Ordering::Acquire) {
        native::notes_help(this);
    }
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
    if !(0..8).step_by(4).all(|i| current[i..i + 4] == original[i..i + 4] || current[i..i + 4] == branch[i..i + 4]) {
        return false;
    }
    if current != original {
        patch.enable();
        patch.disable();
    }
    memory::sync_code(patch.addr(), 8) && memory::copy(patch.addr(), &mut current) && current == original
}
/// Index of the smithy update in the tables below.
pub const SMITHY: usize = 1;
/// Index of the resource stream, hooked only beside umhguex.
pub const RESOURCE_STREAM: usize = 24;
/// The first word of a Forge hook, the mark of a site another plugin has taken.
const BRANCH: u32 = 0xe51ff004;
/// Whether another plugin's hook already covers the smithy update, so that installing
/// now snapshots their branch and runs it before ours. KatSmithy registers
/// its window probe in its first `forge_onUpdate`, after WishFinder's `forge_onInit`, and
/// refuses a site whose first words are not the game's own. WishFinder has to arrive last,
/// and this is what shows that it can.
pub fn smithy_covered() -> bool {
    memory::word(memory::BASE.load(Ordering::Relaxed) + 0x6f1ae8) == Some(BRANCH)
}
/// Every hook site, by hook index: the detours, originals and install sets below use the same order.
const SITES: [u32; 25] = [
    0x616cb0, 0x6f1ae8, 0x6fbcfc, 0x6fdf14, 0x7918d8, 0x6793d0, 0x792490, 0x6786d0, 0x790414, 0x677ee0, 0x5bb5ac,
    0x66fd7c, 0x79119c, 0x6783bc, 0x782af8, 0xbaade4, 0x70301c, 0x58b908, 0x54d674, 0x780bc4, 0x614b14, 0x19b7fc,
    0x4ef090, 0x592ffc, 0xbca65c,
];
/// The Hunter's Notes page runners and the resource stream can skip the original, so their bytes stay exact.
const EXACT: [usize; 3] = [8, 9, RESOURCE_STREAM];
const BUILD_NOTE: u32 = 0x172e52c;
const _: () = assert!(SITES[21] == call_hooks::SITES[0] && SITES[22] == call_hooks::SITES[1]);
/// Check the program, then the sites, once before anything is hooked.
pub fn prepare() -> Result<(), &'static str> {
    let base = forge::mem::text_addr();
    memory::BASE.store(base, Ordering::Relaxed);
    if base == 0 || base > 0xfe000000 || base & 3 != 0 || !memory::correct_program() {
        return Err("unsupported title/address");
    }
    check(&core::array::from_fn::<usize, RESOURCE_STREAM, _>(|i| i))
}
/// The window in `SIGNATURES` that holds `offset`'s `len` bytes, from there on.
fn expected(offset: u32, len: u32) -> Option<&'static [u8]> {
    let (start, bytes) = SIGNATURES.iter().find(|(start, _)| *start <= offset && offset + len <= start + 32)?;
    Some(&bytes[(offset - start) as usize..][..len as usize])
}
/// What WishFinder's writes depend on, and nothing more: the build ID and the 8 bytes each hook replaces.
/// `scripts/verify.py` checks every window against the pinned NSO, so another plugin's hook on code WishFinder
/// only calls, or next to a site, never turns it off. `set` names the sites.
fn check(set: &[usize]) -> Result<(), &'static str> {
    const MISMATCH: &str = "MHGU 1.4.0 code mismatch at a hook site";
    let base = memory::BASE.load(Ordering::Relaxed);
    let mut note = [0; 32];
    if !memory::copy(base + BUILD_NOTE, &mut note) || expected(BUILD_NOTE, 32) != Some(&note[..]) {
        return Err("MHGU 1.4.0 build ID not found");
    }
    for &i in set {
        let offset = SITES[i];
        let mut actual = [0; 8];
        let fits = memory::executable(base + offset, 8)
            && memory::copy(base + offset, &mut actual)
            && expected(offset, 8)
                .is_some_and(|bytes| wishfinder_core::site_matches(&actual, bytes, !EXACT.contains(&i)));
        if !fits {
            return Err(MISMATCH);
        }
    }
    Ok(())
}
/// Install the hooks in `set` together; on any failure none of them stays installed.
/// The first call activates the detours; a failure there deactivates them all.
pub fn install(set: &[usize]) -> Result<Vec<Patch>, &'static str> {
    let base = memory::BASE.load(Ordering::Relaxed);
    // A later set re-checks its own sites: another plugin may have hooked one since start-up.
    check(set)?;
    let targets = SITES.map(|offset| base + offset);
    let calls = call_hooks::detours();
    let detours = [
        wl_row as *const () as u32,
        wl_smithy as *const () as u32,
        wl_equipment_done as *const () as u32,
        wl_decoration_done as *const () as u32,
        wl_notes_fill_lobby as *const () as u32,
        wl_notes_fill_quest as *const () as u32,
        wl_notes_count_lobby as *const () as u32,
        wl_notes_count_quest as *const () as u32,
        wl_notes_page_lobby as *const () as u32,
        wl_notes_page_quest as *const () as u32,
        wl_notes_pouch as *const () as u32,
        wl_notes_help as *const () as u32,
        wl_notes_close_lobby as *const () as u32,
        wl_notes_close_quest as *const () as u32,
        wl_list as *const () as u32,
        wl_pad as *const () as u32,
        wl_upgrade as *const () as u32,
        wl_shop_list as *const () as u32,
        wl_counter_detail as *const () as u32,
        wl_board_detail as *const () as u32,
        wl_quest_info as *const () as u32,
        calls[0],
        calls[1],
        wl_top_panel as *const () as u32,
        wl_resource_stream as *const () as u32,
    ];
    let originals = [
        &wl_row_original,
        &wl_smithy_original,
        &wl_equipment_original,
        &wl_decoration_original,
        &wl_notes_originals[0],
        &wl_notes_originals[1],
        &wl_notes_originals[2],
        &wl_notes_originals[3],
        &wl_notes_originals[4],
        &wl_notes_originals[5],
        &wl_notes_originals[6],
        &wl_notes_originals[7],
        &wl_notes_originals[8],
        &wl_notes_originals[9],
        &wl_list_original,
        &wl_pad_original,
        &wl_upgrade_original,
        &wl_shop_list_original,
        &wl_counter_detail_original,
        &wl_board_detail_original,
        &wl_quest_info_original,
        &wl_call_originals[0],
        &wl_call_originals[1],
        &wl_top_panel_original,
        &wl_resource_stream_original,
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
            forge::sys::hook::forge_hook_create(targets[i] as *const c_void, detours[i] as *const c_void, &mut original)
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
