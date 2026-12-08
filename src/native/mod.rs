//! Everything the hooks do, one file per screen; this file holds the shared state and the
//! memory, call, sound and button guide helpers. They copy numbers, make native calls the game
//! itself makes on this path, and hand results to `forge_onUpdate` through atomics; no lock,
//! file access or retained game pointer enters this module.
mod equipment;
mod menu_width;
mod notes;
mod notes_materials;
mod notices;
mod pickup;
mod quest_info;
mod quest_page;
mod quest_pins;
mod smithy;
mod smithy_page;
mod smithy_picker;
mod smithy_remove;
mod smithy_top;
mod smithy_upgrade;
mod words;
pub use equipment::*;
use menu_width::*;
pub use notes::*;
use notes_materials::*;
pub use notices::*;
pub use pickup::*;
pub use quest_info::*;
pub use quest_page::*;
pub use quest_pins::*;
pub use smithy::*;
use smithy_page::*;
use smithy_picker::*;
use smithy_remove::*;
pub use smithy_top::*;
pub use smithy_upgrade::*;
pub use words::*;

use crate::{
    gui,
    memory::{self, BASE},
};
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering};
use wishfinder_core::{
    api::weapon_category,
    mailbox::Mailbox,
    quests::{BIT_WORDS, SOURCES, Table, bit_index, cycle, cycle_sources, event_on, shape, source_mask},
    store::{
        Entry, KIND_CRAFT, KIND_DECORATION, KIND_KINSECT, KIND_UPGRADE, MAX_ENTRIES, MAX_EXTERNAL, MAX_NEEDS, Material,
        OWN, key, name_from,
    },
    weapon_path,
};

const SMITHY_VTABLE: u32 = 0x177d988;
// sFestaPad; menu pressed bits at +0x6bfc.
const PAD_CELL: u32 = 0x188c670;
const PAD_PRESSED: u32 = 0x6bfc;
const R3: u32 = 0x4;
const L3: u32 = 0x2;
const POUCH_CELL: u32 = 0x18584b8;
const BOX_CELL: u32 = 0x1858438;
const EQUIP_CELL: u32 = 0x1856b18;
const ITEM_CELL: u32 = 0x18583a8;
const ITEM_TEXT_CELL: u32 = 0x18583ac;
/// The kinsect name message table (`cInsectData` +0x34 indexes it).
const KINSECT_TEXT_CELL: u32 = 0x1856b64;
/// sItem `+0x1c` holds `rItemData`. The game's record lookup `0x192530` (from `0x194228`) refuses an ID
/// at or past `[table + 0x64]` and reads 56-byte records at `[table + 0x6c]`: 2991 records in 1.4.0,
/// more when a mod appends items (MHGU Definitive Edition 2.0.0: 3055).
const ITEM_TABLE: u32 = 0x1c;
const ITEM_RECORDS: u32 = 0x64;
const VANILLA_ITEM_MAX: u32 = 0xbae;
/// Highest item ID the loaded item table holds, refreshed by `refresh_item_max` from `forge_onUpdate`
/// so hooks read one atomic instead of three mapping queries.
static ITEM_MAX: AtomicU32 = AtomicU32::new(VANILLA_ITEM_MAX);
/// The quest table build's progress for the overlay: quest files read, of `BUILD_TOTAL`. A total of
/// 0 means no build runs. Written by `forge_onUpdate`, read by the render thread.
pub static BUILD_DONE: AtomicU32 = AtomicU32::new(0);
pub static BUILD_TOTAL: AtomicU32 = AtomicU32::new(0);
pub fn item_max() -> u32 {
    ITEM_MAX.load(Ordering::Relaxed)
}
/// Once a second: the table's own count, or 1.4.0's while the table is not loaded yet. Item IDs
/// are 12 bits in the box and the obtained map, so a count past 4096 is not trusted.
pub fn refresh_item_max() {
    let count = cell(ITEM_CELL)
        .and_then(|items| memory::word(items.checked_add(ITEM_TABLE)?))
        .and_then(|table| memory::word(table.checked_add(ITEM_RECORDS)?));
    let max = match count {
        Some(count) if (VANILLA_ITEM_MAX + 1..=4096).contains(&count) => count - 1,
        _ => VANILLA_ITEM_MAX,
    };
    ITEM_MAX.store(max, Ordering::Relaxed);
}
// The main player's gear pack, found the way the game's `sPlayer::getMainPlayer` (main+0x276278)
// does; `param + 0x18` holds three 44-byte gear entries, the weapon in hand among them, which
// `wishfinder_weapon_owned` reads beside the box. Bytes: the mhgu-understanding reference
// equipment-box.md, the live gear in `nPlayer::cPlayerParam`.
// getMainPlayer's session; its first member holds the index.
const SESSION_CELL: u32 = 0x1838bb4;
// sPlayer member: the player-pointer array getMainPlayer indexes.
const PLAYER_ARRAY: u32 = 0x1c;
// the session member's player index, read by main+0x3f8398.
const PLAYER_INDEX: u32 = 0x30;
// uPlayerBase member mpPlParam.
const PLAYER_PARAM: u32 = 0x13c4;
// shortcut: the sPlayer player array's length is unread; 16 bounds the index it is applied to.
const PLAYER_SLOTS: u32 = 16;
const PARAM_GEAR: u32 = 0x18;
const BOX_RECORD_BYTES: u32 = 44;
const BOX_RECORDS_PER_READ: u32 = 64;
// sEquipBox member: the kind-0 records start here, 2000 of them or 4000 with Definitive Edition (`box_records`).
const BOX_KIND_LEVEL: u32 = 0x1c;
// Eight rows of 0x30 bytes on the smithy object.
const ROWS: u32 = 0x28d4;
const ROW_BYTES: u32 = 0x30;
const SOUND_ACCEPT: u32 = 1;
const SOUND_CANCEL: u32 = 2;
const SOUND_DENY: u32 = 3;
const SMITHY_FULL_PASS: u32 = 8;
// uUIBlackSmith UI object list at +0x34: the row list.
const MENU_SLOT: u32 = 2;
const ROWS_ON_PAGE: u32 = 8;
pub const OWNED_UNKNOWN: u32 = u32::MAX;

pub static CAPTURED: Mailbox<Entry, 4> = Mailbox::new();
pub static SYNC: Mailbox<wishfinder_core::api::Batch, 2> = Mailbox::new();
pub static REQUESTS: Mailbox<wishfinder_core::api::Request, { wishfinder_core::api::REQUEST_SLOTS }> = Mailbox::new();
/// `wishfinder_add` requests not yet applied, so a batch cannot promise more than the list has room for.
pub static ADDS_QUEUED: AtomicU32 = AtomicU32::new(0);
/// Which mod owns the smithy's lists, taken from the NRO it is installed as. The two
/// conflict with each other and are never both installed, so one value carries them.
pub const OWNER_NONE: u32 = 0;
pub const OWNER_MWT: u32 = 1;
pub const OWNER_KATSMITHY: u32 = 2;
pub static SMITHY_OWNER: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(OWNER_NONE);
pub static FINISHED: Mailbox<u32, 8> = Mailbox::new();
// Published by forge_onUpdate, read here: the player's keys, plugins' keys and summed needs.
pub static KEYS: [AtomicU32; MAX_ENTRIES] = [const { AtomicU32::new(0) }; MAX_ENTRIES];
pub static KEY_COUNT: AtomicU32 = AtomicU32::new(0);
/// Beside `KEYS`: the entry is a step a chain target needs, so the player cannot remove it.
/// Each own entry's stored name (`Entry::name`, 48 bytes as 12 little-endian words), published beside
/// `KEYS`. The game's equipment names are unavailable in a quest: their message table, cell
/// `0x1856b1c`, is 0 there, and the name getters (armor `0xd02c4`) read it.
pub static KEY_NAMES: [[AtomicU32; 12]; MAX_ENTRIES] = [const { [const { AtomicU32::new(0) }; 12] }; MAX_ENTRIES];
/// Each own entry's earlier chain steps on the list, as a 64-bit mask of list indices (low, high).
pub static KEY_BEFORE: [[AtomicU32; 2]; MAX_ENTRIES] = [const { [const { AtomicU32::new(0) }; 2] }; MAX_ENTRIES];
/// Each own entry's four materials, `item << 8 | count`, published beside `KEYS`.
pub static KEY_ITEMS: [[AtomicU32; 4]; MAX_ENTRIES] = [const { [const { AtomicU32::new(0) }; 4] }; MAX_ENTRIES];
/// Each own entry in a chain: a step a chain target needs, or a target with a listed step (the page's Y).
pub static CHAINED: [AtomicBool; MAX_ENTRIES] = [const { AtomicBool::new(false) }; MAX_ENTRIES];
/// Each own entry's glaive (`Entry::glaive`: equipment-box slot plus 1, 0 none), beside `KEYS`.
pub static KEY_GLAIVES: [AtomicU32; MAX_ENTRIES] = [const { AtomicU32::new(0) }; MAX_ENTRIES];
pub static PROTECTED: [AtomicBool; MAX_ENTRIES] = [const { AtomicBool::new(false) }; MAX_ENTRIES];
pub static EXT_KEYS: [AtomicU32; MAX_EXTERNAL] = [const { AtomicU32::new(0) }; MAX_EXTERNAL];
pub static EXT_OWNERS: [AtomicU32; MAX_EXTERNAL] = [const { AtomicU32::new(0) }; MAX_EXTERNAL];
pub static EXT_COUNT: AtomicU32 = AtomicU32::new(0);
pub static NEEDS: [AtomicU32; MAX_NEEDS] = [const { AtomicU32::new(0) }; MAX_NEEDS];
pub static NEED_COUNT: AtomicU32 = AtomicU32::new(0);
pub static GENERATION: AtomicU32 = AtomicU32::new(0);
/// Seconds counted by forge_onUpdate; a quest pin with several shapes shows the next one each step.
pub static STEP: AtomicU32 = AtomicU32::new(0);
pub static ENABLED: AtomicU32 = AtomicU32::new(0);
pub static COLORS: [AtomicU32; SOURCES] = [const { AtomicU32::new(0) }; SOURCES];
pub static TABLE: AtomicPtr<Table<'static>> = AtomicPtr::new(core::ptr::null_mut());
// Written by the refresh, read by the settings panel: pouch plus box.
pub static OWNED: [AtomicU32; MAX_NEEDS] = [const { AtomicU32::new(OWNED_UNKNOWN) }; MAX_NEEDS];
static SHORT: [AtomicU32; BIT_WORDS] = [const { AtomicU32::new(0) }; BIT_WORDS];
static SMITHY_SIGNATURE: AtomicU32 = AtomicU32::new(0);
static SMITHY_CALLS: AtomicU32 = AtomicU32::new(0);
static ERRORS: AtomicU32 = AtomicU32::new(0);
// The weapon-list node, published for another plugin to read (`API.md`). The fill happens in the
// smithy hook, before the R3 gate: under KatSmithy `our_screen` is false on that very screen.
pub static WEAPON_TABLE: AtomicPtr<weapon_path::Table<'static>> = AtomicPtr::new(core::ptr::null_mut());
pub static NODE_STATE: AtomicU32 = AtomicU32::new(0);
pub static NODE_CATEGORY: AtomicU32 = AtomicU32::new(0);
pub static NODE_NUMBER: AtomicU32 = AtomicU32::new(0);
pub static NODE_FRAME: AtomicU32 = AtomicU32::new(0);
/// An armor row's craft, as the R3 capture and the finish key build it: its key (0 for none) and its
/// four materials as `item << 8 | count`. Filled with the node.
pub static NODE_KEY: AtomicU32 = AtomicU32::new(0);
pub static NODE_ITEMS: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];
// Update clock, started at 1 so a stamp of 0 means "never filled".
pub static NODE_UPDATES: AtomicU32 = AtomicU32::new(1);
pub static NODE_FILL_TICK: AtomicU32 = AtomicU32::new(0);
/// A node is fresh while a fill happened in this many of the last `node_update` ticks. Two covers
/// the caller sampling the node on two consecutive updates.
pub const NODE_FRESH_TICKS: u32 = 2;

pub fn take_errors() -> u32 {
    ERRORS.swap(0, Ordering::Relaxed)
}
fn error(code: u32) {
    ERRORS.fetch_or(code, Ordering::Relaxed);
}
fn base() -> u32 {
    BASE.load(Ordering::Relaxed)
}
fn cell(offset: u32) -> Option<u32> {
    memory::word(base().checked_add(offset)?).filter(|&value| value != 0)
}
fn byte(address: u32) -> Option<u8> {
    let mut out = [0];
    memory::copy(address, &mut out).then_some(out[0])
}
pub fn sound(code: u32) {
    let f: unsafe extern "C" fn(u32, u32) = unsafe { core::mem::transmute((base() + 0x54f260) as usize) };
    unsafe { f(0, code) };
}
pub fn listed(entry: u32) -> bool {
    let count = (KEY_COUNT.load(Ordering::Acquire) as usize).min(MAX_ENTRIES);
    KEYS[..count].iter().any(|k| k.load(Ordering::Relaxed) == entry)
}
pub fn protected(entry: u32) -> bool {
    let count = (KEY_COUNT.load(Ordering::Acquire) as usize).min(MAX_ENTRIES);
    KEYS[..count].iter().zip(&PROTECTED).any(|(k, p)| k.load(Ordering::Relaxed) == entry && p.load(Ordering::Relaxed))
}
/// Whether a listed entry is in a chain (`CHAINED`): its removal is the whole chain's.
pub(super) fn chained(entry: u32) -> bool {
    let count = (KEY_COUNT.load(Ordering::Acquire) as usize).min(MAX_ENTRIES);
    KEYS[..count].iter().zip(&CHAINED).any(|(k, c)| k.load(Ordering::Relaxed) == entry && c.load(Ordering::Relaxed))
}
fn write_byte(address: u32, value: u8) -> bool {
    memory::writable(address, 1) && {
        unsafe { core::ptr::write_volatile(address as *mut u8, value) };
        true
    }
}
fn write_half(address: u32, value: u16) -> bool {
    address & 1 == 0 && memory::writable(address, 2) && {
        unsafe { core::ptr::write_volatile(address as *mut u16, value) };
        true
    }
}
fn write_word(address: u32, value: u32) -> bool {
    address & 3 == 0 && memory::writable(address, 4) && {
        unsafe { core::ptr::write_volatile(address as *mut u32, value) };
        true
    }
}
/// The help bar's text: CommonMsg 14 is "%s", formatted with WishFinder's line, as 0x65e67c does.
fn help_line(text: &'static str) {
    let help: unsafe extern "C" fn(u32, u32, u32, u32, u32, u32, u32) =
        unsafe { core::mem::transmute((base() + 0x65e5bc) as usize) };
    unsafe { help(4, 0, 1, 14, 0, 1, text.as_ptr() as u32) };
}
/// The button guide (bottom right) is UI object 5 of the manager behind `GUIDE_CELL`, reached as every
/// guide wrapper (`0x65e794`, `0x65e8cc`) reaches it: `0x65cb3c(0x55d2b4(*cell, 0), 5)`. Besides the per-button
/// labels of its preset it has four extra entries at +0x228, {s32 icon, char* label}, icon -1 for a free one;
/// the icon is a `buttonName` message id (table 18), whose text is the glyph. `0x65e8cc(icon, label)` adds an
/// entry in the first free one (`0x644c34`, none when all four are taken) and re-lays the guide out; a preset
/// change (`0x643814`) clears all four. The game has no call that drops one entry: `0x6437d8` drops all four.
const GUIDE_CELL: u32 = 0x1899458;
const GUIDE_OBJECT: u32 = 5;
const GUIDE_EXTRAS: u32 = 0x228;
const GUIDE_FREE: u32 = u32::MAX;
const ICON_L: u32 = 4;
const ICON_R: u32 = 5;
const ICON_ZL: u32 = 128;
const ICON_ZR: u32 = 129;
// `<ICON ANALOG_RB>`, the right stick's click
const ICON_R3: u32 = 131;
// `<ICON ANALOG_LB>`, the left stick's click
const ICON_L3: u32 = 130;
// The Y button, as the guide presets' 0x800 flag draws it.
const ICON_Y: u32 = 0;
fn guide() -> Option<u32> {
    let manager = call2(0x55d2b4, cell(GUIDE_CELL)?, 0);
    (manager != 0).then(|| call2(0x65cb3c, manager, GUIDE_OBJECT)).filter(|&g| g != 0)
}
fn wishfinder_label(text: u32) -> bool {
    all_words().any(|w| [w.toggle, w.remove, w.guide[0], w.guide[1]].iter().any(|l| l.as_ptr() as u32 == text))
}
/// Leaves exactly `want` ({icon, label}) among the guide's extra entries that carry a WishFinder label, adding
/// missing ones in order and leaving the game's own entries alone. An unwanted WishFinder entry is freed by hand
/// (no game call drops one) and the guide re-laid out with its own preset, as the wrappers do (`0x6439ec`).
fn guide_sync(want: &[(u32, &'static str)]) {
    let Some(guide) = guide() else {
        return;
    };
    let mut slots = [(GUIDE_FREE, 0u32); 4];
    for (i, slot) in slots.iter_mut().enumerate() {
        let at = guide + GUIDE_EXTRAS + i as u32 * 8;
        let (Some(icon), Some(text)) = (memory::word(at), memory::word(at + 4)) else {
            return;
        };
        *slot = (icon, text);
    }
    let wanted = |(icon, text): (u32, u32)| want.iter().any(|&(i, l)| i == icon && l.as_ptr() as u32 == text);
    let mut freed = false;
    for (i, slot) in slots.iter_mut().enumerate() {
        if slot.0 != GUIDE_FREE && wishfinder_label(slot.1) && !wanted(*slot) {
            let at = guide + GUIDE_EXTRAS + i as u32 * 8;
            if write_word(at, GUIDE_FREE) && write_word(at + 4, 0) {
                *slot = (GUIDE_FREE, 0);
                freed = true;
            }
        }
    }
    if freed {
        let (Some(preset), Some(flags)) = (memory::word(guide + 0x4c), memory::word(guide + 0x50)) else {
            return;
        };
        call4(0x6439ec, guide, preset, flags, 1);
    }
    for &(icon, label) in want {
        let text = label.as_ptr() as u32;
        if slots.contains(&(icon, text)) {
            continue;
        }
        let Some(free) = slots.iter_mut().find(|s| s.0 == GUIDE_FREE) else {
            return;
        };
        call2(0x65e8cc, icon, text);
        *free = (icon, text);
    }
}
/// The game's L/R setting (`0x65f858`, byte +0x446e of its options) swaps L and R for ZL and ZR, as the
/// pouch's L/R reads (`0x65f8c4`, `0x65f914`) and the start menu's own R label (`0x678214`) follow it.
fn shoulder_icons() -> (u32, u32) {
    if call1(0x65f858, 0) & 1 != 0 { (ICON_ZL, ICON_ZR) } else { (ICON_L, ICON_R) }
}
fn call0(offset: u32) -> u32 {
    let f: unsafe extern "C" fn() -> u32 = unsafe { core::mem::transmute((base() + offset) as usize) };
    unsafe { f() }
}
fn call1(offset: u32, a: u32) -> u32 {
    let f: unsafe extern "C" fn(u32) -> u32 = unsafe { core::mem::transmute((base() + offset) as usize) };
    unsafe { f(a) }
}
fn call2(offset: u32, a: u32, b: u32) -> u32 {
    let f: unsafe extern "C" fn(u32, u32) -> u32 = unsafe { core::mem::transmute((base() + offset) as usize) };
    unsafe { f(a, b) }
}
fn call4(offset: u32, a: u32, b: u32, c: u32, d: u32) -> u32 {
    let f: unsafe extern "C" fn(u32, u32, u32, u32) -> u32 =
        unsafe { core::mem::transmute((base() + offset) as usize) };
    unsafe { f(a, b, c, d) }
}
