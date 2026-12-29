//! The arrival popup, the welcome trigger and the pad clearing while the welcome is open.
use super::*;
use alloc::{boxed::Box, vec::Vec};

/// Arrival popups, when the player turns them on: once the main hunter has stood in the village or hub for
/// `ARRIVAL_UPDATES`
/// updates, the first time after the game starts and after each quest (a quest hunter seen since the
/// last popup), not after a move between areas, every own entry that can be made now and is not
/// a step some chain target needs gets one line in the game's centre popup, `cUIOInfoWindow`
/// (UI object 1), up to six lines to a popup. The request is the game's type-2 one, `0x65ddc4(flags 0, DialogMsg 99,
/// text, 0)`:
/// message 99 is `<COL FF0000FF>%s</COL>` in every language and `text` is formatted into it when the
/// line is built, so it lives in a static buffer and closes the colour after the name. A request the
/// game refuses (-1, as while it loads) is tried again on the next update. Lines share a popup only
/// inside a group, `0x65dce4` (begin) .. `0x65dd24` (end), the pair the game's own lists use
/// (`0x3f0f24`); a group past six lines refuses the seventh. Facts and sources:
/// `work/wishfinder/NOTICES.md`.
pub(super) const ARRIVAL_UPDATES: u32 = 90;
/// Player vtable slot 0x360, the hunter's add-item: `0x28806c` for the village and hub hunter
/// (`uPlayerLobby`), `0x3015e0` for every `uPlayerQuestNN`.
pub(super) const ADD_ITEM_SLOT: u32 = 0x360;
pub(super) const TOWN_ADD_ITEM: u32 = 0x28806c;
pub(super) const QUEST_ADD_ITEM: u32 = 0x3015e0;
/// Set at start-up and whenever a quest hunter is seen; the next arrival uses it up.
pub(super) static NOTICE_ARMED: AtomicBool = AtomicBool::new(true);
pub static POPUP: AtomicBool = AtomicBool::new(true);
pub(super) const POPUP_LINES: u32 = 6;
pub(super) const NOTICE_MESSAGE: u32 = 99;
pub(super) const NOTICE_BYTES: usize = ROW_NAME_BYTES + 96;
pub(super) static TOWN_UPDATES: AtomicU32 = AtomicU32::new(0);
pub(super) static NOTICE_COUNT: AtomicU32 = AtomicU32::new(0);
pub(super) static NOTICE_NEXT: AtomicU32 = AtomicU32::new(0);
/// Wishlisted pickups since the last update, each item with its pouch-plus-box count before the add, from the
/// pouch-add hook (`pickup_add`).
pub(super) static PICKED: Queue<(u16, u32)> = Queue::new();
/// The popup's lines. Each keeps its address, which the game is given, and is used again once every line queued was
/// handed over. The game's main thread only.
static mut NOTICE_TEXT: Vec<Box<[u8; NOTICE_BYTES]>> = Vec::new();
fn notice_lines() -> &'static mut Vec<Box<[u8; NOTICE_BYTES]>> {
    // SAFETY: only `notices_update` uses it, on the game's main thread, and no caller keeps the reference.
    unsafe { &mut *core::ptr::addr_of_mut!(NOTICE_TEXT) }
}
/// A line after any still queued.
fn queue_notice(write: impl FnOnce(&mut [u8; NOTICE_BYTES])) {
    if NOTICE_NEXT.load(Ordering::Relaxed) >= NOTICE_COUNT.load(Ordering::Relaxed) {
        NOTICE_COUNT.store(0, Ordering::Relaxed);
        NOTICE_NEXT.store(0, Ordering::Relaxed);
    }
    let n = NOTICE_COUNT.load(Ordering::Relaxed);
    let lines = notice_lines();
    if lines.len() == n as usize {
        lines.push(Box::new([0; NOTICE_BYTES]));
    }
    write(&mut lines[n as usize]);
    NOTICE_COUNT.store(n + 1, Ordering::Relaxed);
}
/// A line for every own entry that is not a chain's step and that `ready` passes.
fn queue_ready(ready: impl Fn(&Row) -> bool) {
    for (i, row) in entries().iter().enumerate() {
        if !row.protected.load(Ordering::Relaxed)
            && ready(row)
            && let Some((_, _, _, name)) = list_row(0, i)
        {
            queue_notice(|out| notice_text(out, &name, row.key.load(Ordering::Relaxed)));
        }
    }
}
/// Set when the list could not be saved, once until a save works again; `notices_update` tells the player.
pub static SAVE_FAILED: AtomicBool = AtomicBool::new(false);
/// The whole line keeps the popup's own red.
fn queue_save_failure() {
    if !SAVE_FAILED.swap(false, Ordering::AcqRel) {
        return;
    }
    for line in words().save_failed.split('\n') {
        queue_notice(|out| {
            let n = line.len().min(NOTICE_BYTES - 1);
            out[..n].copy_from_slice(&line.as_bytes()[..n]);
            out[n] = 0;
        });
    }
}
/// The main hunter's add-item, main-relative: which kind of hunter it is.
pub(super) fn hunter_kind() -> Option<u32> {
    main_player()
        .and_then(memory::word)
        .and_then(|vtable| memory::word(vtable.checked_add(ADD_ITEM_SLOT)?))
        .map(|f| f.wrapping_sub(base()))
}
/// One popup line: the name and level in red, the rest in the popup's own colour.
pub(super) fn notice_text(out: &mut [u8; NOTICE_BYTES], name: &[u8], key: u32) {
    let mut named = [0; ROW_NAME_BYTES];
    label(&mut named, name, key, false);
    let (before, after) = words().notice;
    let named = &named[..named.iter().position(|&b| b == 0).unwrap_or(named.len())];
    let parts: [&[u8]; 7] = if before.is_empty() {
        [named, b"</COL>", after.as_bytes(), b"<COL FF0000FF>", b"", b"", b""]
    } else if after.is_empty() {
        [b"</COL>", before.as_bytes(), b"<COL FF0000FF>", named, b"", b"", b""]
    } else {
        [b"</COL>", before.as_bytes(), b"<COL FF0000FF>", named, b"</COL>", after.as_bytes(), b"<COL FF0000FF>"]
    };
    let mut len = 0;
    for part in parts {
        let n = part.len().min(NOTICE_BYTES - 1 - len);
        out[len..len + n].copy_from_slice(&part[..n]);
        len += n;
    }
    out[len] = 0;
}
/// Called from `forge_onUpdate`.
pub fn notices_update() {
    // How the last window closed, logged here because the render thread and the pad hook only set it.
    match WELCOME_CLOSED_BY.swap(0, Ordering::Relaxed) {
        CLOSED_BY_PLAYER => log::info!("WishFinder: welcome window closed by the player"),
        CLOSED_BY_STALL => {
            log::warn!("WishFinder: welcome window closed: no frame drawn for {STALLED_PAD_FRAMES} pad updates")
        }
        _ => {}
    }
    let kind = hunter_kind();
    if kind == Some(QUEST_ADD_ITEM) {
        TOWN_UPDATES.store(0, Ordering::Relaxed);
        // The first quest update after an arrival drops the lines that arrival left.
        if !NOTICE_ARMED.swap(true, Ordering::Relaxed) {
            NOTICE_NEXT.store(NOTICE_COUNT.load(Ordering::Relaxed), Ordering::Relaxed);
        }
        quest_notices();
        queue_save_failure();
        show_notices();
        return;
    }
    // Pickups outside a quest are the arrival's business.
    PICKED.drain();
    if kind != Some(TOWN_ADD_ITEM) {
        TOWN_UPDATES.store(0, Ordering::Relaxed);
        // Lines not yet taken when the hunter leaves are dropped, not carried into a quest.
        NOTICE_NEXT.store(NOTICE_COUNT.load(Ordering::Relaxed), Ordering::Relaxed);
        return;
    }
    let stayed = TOWN_UPDATES.load(Ordering::Relaxed);
    if stayed < ARRIVAL_UPDATES {
        TOWN_UPDATES.store(stayed + 1, Ordering::Relaxed);
        // Only while Forge's free-render pass runs (a frame drawn during this stay): nothing else could close
        // the window and end the block.
        let frames = RENDER_FRAMES.load(Ordering::Relaxed);
        if stayed == 0 {
            RENDER_SEEN.store(frames, Ordering::Relaxed);
        }
        let rendering = frames != RENDER_SEEN.load(Ordering::Relaxed);
        if stayed + 1 == ARRIVAL_UPDATES
            && rendering
            && SETTINGS_LOADED.load(Ordering::Acquire)
            && crate::welcome::ready()
            && WELCOME_PENDING.swap(false, Ordering::Relaxed)
            && WELCOME.load(Ordering::Acquire)
        {
            open_welcome("the arrival");
        }
        if stayed + 1 == ARRIVAL_UPDATES {
            cache_materials_titles();
        }
        if stayed + 1 == ARRIVAL_UPDATES && NOTICE_ARMED.swap(false, Ordering::Relaxed) && POPUP.load(Ordering::Acquire)
        {
            let held = Held::read();
            queue_ready(|row| craftable(row, &held));
        }
    }
    // The Help topic's request (`purple_lib`), whatever `[Welcome] show` says: after the arrival, with frames drawn
    // during this stay, and once the last window has closed and its input block ended.
    if WELCOME_ASKED.load(Ordering::Acquire) {
        let gates = [
            stayed >= ARRIVAL_UPDATES,
            !WELCOME_OPEN.load(Ordering::Acquire),
            !INPUT_BLOCKED.load(Ordering::Acquire),
            RENDER_FRAMES.load(Ordering::Relaxed) != RENDER_SEEN.load(Ordering::Relaxed),
            SETTINGS_LOADED.load(Ordering::Acquire),
            crate::welcome::ready(),
        ];
        if gates.iter().all(|&ok| ok) {
            WELCOME_ASKED.store(false, Ordering::Relaxed);
            open_welcome("the Help topic");
        }
    }
    queue_save_failure();
    // The popup waits for the welcome window, which sits over the same place.
    if !WELCOME_OPEN.load(Ordering::Acquire) {
        show_notices();
    }
}

/// In a quest: every own entry that is not a chain's step and that this update's wishlisted pickups made craftable
/// (it can be made now, and could not with the counts those items had before their first add) gets a popup line,
/// after any lines still queued.
fn quest_notices() {
    let mut picked: Vec<(u16, u32)> = Vec::new();
    for (item, count) in PICKED.drain() {
        // A second add of the same item keeps the first count, the one before this update's adds.
        if !picked.iter().any(|t| t.0 == item) {
            picked.push((item, count));
        }
    }
    if picked.is_empty() || !POPUP.load(Ordering::Acquire) {
        return;
    }
    let held = Held::read();
    let before = |item: u16| picked.iter().find(|t| t.0 == item).map_or_else(|| held.count(item), |t| t.1);
    queue_ready(|row| craftable(row, &held) && !craftable_with(row, before));
}

/// Hands the queued lines to the centre popup, up to `POPUP_LINES` in one group per update.
fn show_notices() {
    let (mut next, count) = (NOTICE_NEXT.load(Ordering::Relaxed), NOTICE_COUNT.load(Ordering::Relaxed));
    if next < count {
        call0(0x65dce4);
        let end = count.min(next + POPUP_LINES);
        while next < end {
            let text = notice_lines()[next as usize].as_ptr() as u32;
            if call4(0x65ddc4, 0, NOTICE_MESSAGE, text, 0) == u32::MAX {
                break;
            }
            next += 1;
        }
        // An empty group shows nothing (`0x5b4c44` skips a window with no lines).
        call0(0x65dd24);
        NOTICE_NEXT.store(next, Ordering::Relaxed);
    }
}

/// Open the welcome window from `forge_onUpdate`, only while it is closed: the window starts
/// on its first page, and the pictures and names are read again in the window's language (`settings::read_imitation`).
pub(super) fn open_welcome(by: &str) {
    log::info!("WishFinder: welcome window opened by {by}");
    crate::welcome::reset();
    let old = IMITATION.swap(core::ptr::null_mut(), Ordering::AcqRel);
    if !old.is_null() {
        // SAFETY: published by `settings::read_imitation` with `Box::into_raw`; the render thread reads it only while
        // the window is open (`welcome::atlas_texture`, `welcome::render`), and it is closed.
        drop(unsafe { alloc::boxed::Box::from_raw(old) });
    }
    WELCOME_LANGUAGE.store(language() as u32, Ordering::Relaxed);
    INPUT_BLOCKED.store(true, Ordering::Release);
    WELCOME_OPENS.fetch_add(1, Ordering::Release);
    WELCOME_OPEN.store(true, Ordering::Release);
}
/// The Help topic was picked (`purple_lib`); `notices_update` opens the window when it can.
pub static WELCOME_ASKED: AtomicBool = AtomicBool::new(false);
/// How the last window closed: `CLOSED_BY_PLAYER` (`welcome::input`) or `CLOSED_BY_STALL` (`clear_pads`).
pub static WELCOME_CLOSED_BY: AtomicU32 = AtomicU32::new(0);
pub const CLOSED_BY_PLAYER: u32 = 1;
pub(super) const CLOSED_BY_STALL: u32 = 2;
/// Windows opened this launch, so `settings::read_imitation` reads the pictures once per opening.
pub static WELCOME_OPENS: AtomicU32 = AtomicU32::new(0);
/// The list file has been read (or found missing or damaged), so `WELCOME` holds the player's choice.
pub static SETTINGS_LOADED: AtomicBool = AtomicBool::new(false);
/// The welcome window setting (`[Welcome] show`).
pub static WELCOME: AtomicBool = AtomicBool::new(true);
/// Once per launch: the first arrival after start-up uses it up.
pub(super) static WELCOME_PENDING: AtomicBool = AtomicBool::new(true);
/// The window has been drawn at least once this launch (render thread), so closing it frees what it holds.
pub static WELCOME_SHOWN: AtomicBool = AtomicBool::new(false);
/// Set by the arrival, cleared by the window (render thread) when the player closes it.
pub static WELCOME_OPEN: AtomicBool = AtomicBool::new(false);
/// `language()` when the window opened, so the render thread reads no game memory.
pub static WELCOME_LANGUAGE: AtomicU32 = AtomicU32::new(0);
/// The window closed with "Never show again" ticked; `settings::update` saves `show = off`.
pub static WELCOME_NEVER: AtomicBool = AtomicBool::new(false);
/// The game reads no buttons or sticks: set with the window, cleared by the render thread once the
/// window is closed and Forge reads no button held, so the closing press never reaches the game.
pub static INPUT_BLOCKED: AtomicBool = AtomicBool::new(false);

/// Free-render frames drawn (`welcome::render` counts every call), the window's heartbeat.
pub static RENDER_FRAMES: AtomicU32 = AtomicU32::new(0);
pub(super) static RENDER_SEEN: AtomicU32 = AtomicU32::new(0);
pub(super) static PAD_SEEN: AtomicU32 = AtomicU32::new(0);
pub(super) static PAD_STALLED: AtomicU32 = AtomicU32::new(0);
/// Two seconds of the game's 30 fps pad updates.
pub(super) const STALLED_PAD_FRAMES: u32 = 60;
/// `sFestaPad` (2896-byte `sPad::Pad` records: eight in `mPad` at +0x40, then `Handheld` at +0x5ac0, DTI).
pub(super) const PADS: u32 = 9;
pub(super) const PAD_FIRST: u32 = 0x40;
pub(super) const PAD_SIZE: u32 = 2896;
/// `On` +400, `Old` +408, `Trg` +416, `Rel` +424, `Chg` +432, `Rep` +440 (u64 each), then the sticks `Rx`,
/// `Ry`, `Lx`, `Ly` (s32) and the triggers `Rz/RT` +464, `Lz/LT` +465 (u8): 66 bytes from +400.
pub(super) const PAD_INPUT: u32 = 400;
pub(super) const PAD_INPUT_BYTES: usize = 66;
/// After `sPad::move` 0xbaade4, inside `sFestaPad::move` 0x3ddf1c and before it builds the gameplay view
/// (+0x6b98) and the menu view (+0x6bf0) from the selected pad's `On` (`0x3de064`): zeroing the records
/// here leaves both views empty, and `Old` zero means a button still held when the block ends reads as
/// a fresh press, which is why the block outlasts the window until every button is up.
pub fn clear_pads(pad: u32) {
    if !INPUT_BLOCKED.load(Ordering::Acquire) {
        return;
    }
    // A render pass that stops (Forge's graphics gone) would leave the game without input: after
    // `STALLED_PAD_FRAMES` pad updates with no rendered frame, the window closes and the block ends.
    let frames = RENDER_FRAMES.load(Ordering::Relaxed);
    if PAD_SEEN.swap(frames, Ordering::Relaxed) != frames {
        PAD_STALLED.store(0, Ordering::Relaxed);
    } else if PAD_STALLED.fetch_add(1, Ordering::Relaxed) + 1 >= STALLED_PAD_FRAMES {
        if WELCOME_OPEN.swap(false, Ordering::AcqRel) {
            WELCOME_CLOSED_BY.store(CLOSED_BY_STALL, Ordering::Relaxed);
        }
        INPUT_BLOCKED.store(false, Ordering::Release);
        return;
    }
    for i in 0..PADS {
        let Some(at) = pad.checked_add(PAD_FIRST + i * PAD_SIZE + PAD_INPUT) else { return };
        if memory::writable(at, PAD_INPUT_BYTES) {
            unsafe { core::ptr::write_bytes(at as *mut u8, 0, PAD_INPUT_BYTES) };
        }
    }
}

/// The welcome window's imitation assets, read from the game by `settings::read_imitation` when the window opens and
/// published once (never freed). C layout: the adapter test reads `pixels` at offset 0.
#[repr(C)]
pub struct Imitation {
    /// The packed atlas, `imitation::ATLAS_WIDTH * ATLAS_HEIGHT * 4` bytes leaked; the render thread frees it as soon
    /// as a texture holds it. Null when the pieces could not be read.
    pub pixels: AtomicPtr<u8>,
    pub places: [wishfinder_core::texture::Rect; wishfinder_core::imitation::PIECES],
    /// The example names in the game's language; None when the game's tables could not be read.
    pub names: Option<wishfinder_core::imitation::Names>,
}
pub static IMITATION: AtomicPtr<Imitation> = AtomicPtr::new(core::ptr::null_mut());
impl Drop for Imitation {
    /// Pixels no texture took yet.
    fn drop(&mut self) {
        let pixels = *self.pixels.get_mut();
        if !pixels.is_null() {
            let bytes = wishfinder_core::imitation::ATLAS_WIDTH * wishfinder_core::imitation::ATLAS_HEIGHT * 4;
            // SAFETY: leaked as a boxed slice of `bytes` by `settings::read_imitation`, and not yet taken by a texture.
            drop(unsafe { alloc::boxed::Box::from_raw(core::ptr::slice_from_raw_parts_mut(pixels, bytes)) });
        }
    }
}
