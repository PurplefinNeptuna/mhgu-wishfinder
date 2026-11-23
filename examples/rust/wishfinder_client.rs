//! WishFinder example for a Rust Forge plugin (forge-rs).
//! Copyright (c) 2026 PurplefinNeptuna, MIT license.
//!
//! This module uses every call in WishFinder's table, for the same four jobs as the C++ example:
//!
//! - `keep` holds a list of the mod's own on the player's WishFinder, tagged `[EXA]` (sync).
//! - `toggle_armor_piece` adds or removes the armor piece under the Smithy's cursor (smithy_entry,
//!   search, protected, add, remove, smithy_sound).
//! - `add_armor_set` adds every piece of an armor set that isn't listed yet (armor_piece).
//! - `toggle_weapon_line` queues what the player still needs to reach the end of the weapon under
//!   the cursor, including the weapons it is derived from, with the last step as a chain target
//!   (smithy_node, weapon_owned, weapon_step, weapon_parent, target).
//!
//! Your plugin doesn't link against WishFinder. WishFinder r70 and later find the exported
//! `wishfinder_on_register` in your plugin and call it once, on their first `forge_onUpdate`, with
//! the table. Forge has run every plugin's `forge_onInit` by then, so load order doesn't matter.
//! Without WishFinder nothing calls it, and every function here does nothing.
//!
//! Copy this file into your plugin's `src/`. Rust exports a `#[unsafe(no_mangle)] pub extern "C"`
//! function without further setup; if your plugin checks its exports, add the name there.
//!
//! ```ignore
//! mod wishfinder_client;
//! use wishfinder_client::Entry;
//!
//! #[unsafe(no_mangle)]
//! pub extern "C" fn forge_onUpdate(_delta: f32) {
//!     let list = [
//!         Entry::new(1, &[(318, 5), (321, 5)], "Defender"),
//!         Entry::new(2, &[(323, 3)], "Defender II"),
//!     ];
//!     // Sends the list only when it changed since WishFinder last took it.
//!     wishfinder_client::keep(&list);
//!     // Once per update, so a button press can tell whether the Smithy row has settled.
//!     wishfinder_client::read_node();
//!     // On buttons of your own while the player is in the Smithy:
//!     // wishfinder_client::toggle_armor_piece();
//!     // wishfinder_client::add_armor_set(1);
//!     // wishfinder_client::toggle_weapon_line();
//! }
//! ```
//!
//! The WishFinder book (`wishfinder-book/index.html` in the API kit) has the full rules and the
//! key format.
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering};

/// The table version this module is written for. A later version only adds entries at the end; call
/// only the entries this module names.
pub const WISHFINDER_API_VERSION: u32 = 8;
/// The tag shown in WishFinder's panel: four ASCII bytes read as a little-endian word.
pub const OWNER: u32 = u32::from_le_bytes(*b"EXA\0");
/// The player's own list. A mod never syncs under it.
pub const PLAYER: u32 = 0;

/// One item on the list, WishFinder's `WishFinderEntry`: up to four materials and a name.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub key: u32,
    pub items: [u16; 4],
    pub counts: [u8; 4],
    /// Shown in the panel; NUL-terminated or cut at 47 bytes.
    pub name: [u8; 48],
}
const _: () = assert!(core::mem::size_of::<Entry>() == 64);
impl Entry {
    pub const EMPTY: Entry = Entry { key: 0, items: [0; 4], counts: [0; 4], name: [0; 48] };
    /// Takes up to four `(item ID, count)` pairs and ignores the rest. The name is cut at 47 bytes.
    pub fn new(key: u32, materials: &[(u16, u8)], name: &str) -> Entry {
        let mut entry = Entry { key, ..Entry::EMPTY };
        for (i, &(item, count)) in materials.iter().take(4).enumerate() {
            (entry.items[i], entry.counts[i]) = (item, count);
        }
        let len = name.len().min(47);
        entry.name[..len].copy_from_slice(&name.as_bytes()[..len]);
        entry
    }
}

/// The Smithy row the player is on, WishFinder's `WishFinderSmithyNode`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SmithyNode {
    pub state: u32,
    /// The equipment type: 1..5 armor, 6 talismans and decorations, 7..21 the weapon table + 7.
    pub category: u16,
    /// 0 for an empty row.
    pub number: u16,
    pub reserved: [u8; 2],
    /// Counts every fill since WishFinder loaded.
    pub frame: u16,
    pub reserved_tail: [u8; 4],
}
const _: () = assert!(core::mem::size_of::<SmithyNode>() == 16);

/// The key the Smithy gives an item: kind 0 craft, 1 upgrade, 2 decoration; `level` counts from 0.
pub const fn key(kind: u8, category: u8, number: u16, level: u8) -> u32 {
    (kind as u32 & 3) << 30 | (level as u32 & 0x3f) << 24 | (category as u32) << 16 | number as u32
}

/// The Smithy's own tones, for `smithy_sound`.
pub const SOUND_ACCEPT: u8 = 0;
pub const SOUND_CANCEL: u8 = 1;
pub const SOUND_DENY: u8 = 2;

/// WishFinder's table, in the order of `wishfinder.h`. Each entry is the WishFinder function
/// `wishfinder_` plus the entry's name.
#[repr(C)]
pub struct Api {
    pub version: u32,
    pub add: unsafe extern "C" fn(*const Entry) -> bool,
    pub remove: unsafe extern "C" fn(u32) -> bool,
    pub sync: unsafe extern "C" fn(u32, *const Entry, u32) -> bool,
    pub search: unsafe extern "C" fn(u32, u32) -> bool,
    pub smithy_node: unsafe extern "C" fn(*mut SmithyNode) -> bool,
    pub weapon_owned: unsafe extern "C" fn(u32, u16) -> u8,
    pub weapon_step: unsafe extern "C" fn(u32, u16, u8, *mut Entry) -> bool,
    pub weapon_parent: unsafe extern "C" fn(u32, u16, u8, *mut u32) -> bool,
    pub smithy_sound: unsafe extern "C" fn(u8) -> bool,
    pub target: unsafe extern "C" fn(*const Entry) -> bool,
    pub protected: unsafe extern "C" fn(u32) -> bool,
    pub smithy_entry: unsafe extern "C" fn(*mut Entry) -> bool,
    pub armor_piece: unsafe extern "C" fn(u32, u16, *mut Entry) -> bool,
}
#[cfg(target_pointer_width = "32")]
const _: () = assert!(core::mem::size_of::<Api>() == 56);

static API: AtomicPtr<Api> = AtomicPtr::new(core::ptr::null_mut());

/// WishFinder calls this once with its table, which this module keeps.
/// # Safety
/// `api` is null or WishFinder's table, which stays valid for as long as the game runs.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wishfinder_on_register(api: *const Api) {
    // SAFETY: the caller's contract.
    if unsafe { api.as_ref() }.is_some_and(|api| api.version >= WISHFINDER_API_VERSION) {
        API.store(api.cast_mut(), Ordering::Release);
    }
}

/// WishFinder's table, once it has handed it over.
pub fn api() -> Option<&'static Api> {
    // SAFETY: only WishFinder's table is ever stored, and it lives for the whole run.
    unsafe { API.load(Ordering::Acquire).as_ref() }
}

pub fn connected() -> bool {
    api().is_some()
}

// The table's calls, each with what it needs from the caller. WishFinder copies what it is given,
// fills only what it is asked to fill, and never keeps a pointer.
fn search(api: &Api, owner: u32, key: u32) -> bool {
    // SAFETY: plain values.
    unsafe { (api.search)(owner, key) }
}
fn add(api: &Api, entry: &Entry) -> bool {
    // SAFETY: one readable entry for the call.
    unsafe { (api.add)(entry) }
}
fn remove(api: &Api, key: u32) -> bool {
    // SAFETY: plain value.
    unsafe { (api.remove)(key) }
}
fn protected(api: &Api, key: u32) -> bool {
    // SAFETY: plain value.
    unsafe { (api.protected)(key) }
}
fn sound(api: &Api, kind: u8) {
    // SAFETY: one of the three kinds above. The answer only says whether the kind was known.
    unsafe { (api.smithy_sound)(kind) };
}
fn weapon_step(api: &Api, category: u32, number: u16, level: u8) -> Option<Entry> {
    let mut out = Entry::EMPTY;
    // SAFETY: one writable entry; WishFinder fills it or answers false.
    unsafe { (api.weapon_step)(category, number, level, &mut out) }.then_some(out)
}

// ---- 1. A list of the mod's own ----------------------------------------------------------------

/// A checksum of the list WishFinder accepted last, 0 for none.
static SENT: AtomicU32 = AtomicU32::new(0);

/// Holds `list` as this mod's entries on WishFinder. It sends the list when it differs from the one
/// WishFinder accepted last, and tries again on the next call when WishFinder couldn't queue it.
/// Each send replaces everything sent before, and an empty list clears them. WishFinder doesn't
/// save these entries, so call this every update. Keys only need to be unique within `list`, and
/// all mods share 64 entries. Returns whether WishFinder has this list.
pub fn keep(list: &[Entry]) -> bool {
    let Some(api) = api() else { return false };
    // FNV-1a over the entries, never 0, so an empty list still gets sent once.
    let mut sum = 0x811c_9dc5u32;
    for entry in list {
        // SAFETY: `Entry` is 64 bytes with no padding.
        let bytes = unsafe { core::slice::from_raw_parts((entry as *const Entry).cast::<u8>(), 64) };
        for &b in bytes {
            sum = (sum ^ b as u32).wrapping_mul(0x0100_0193);
        }
    }
    let sum = sum.max(1);
    if SENT.load(Ordering::Relaxed) == sum {
        return true;
    }
    // SAFETY: `list.len()` readable entries for the call.
    let taken = unsafe { (api.sync)(OWNER, list.as_ptr(), list.len() as u32) };
    if taken {
        SENT.store(sum, Ordering::Relaxed);
    }
    taken
}

/// What a toggle did. The matching Smithy tone has already played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toggle {
    Added,
    Removed,
    /// WishFinder refused, a chain target still needs the item, or there was nothing to add.
    Refused,
}

fn finish(api: &Api, result: Toggle) -> Option<Toggle> {
    sound(api, match result {
        Toggle::Added => SOUND_ACCEPT,
        Toggle::Removed => SOUND_CANCEL,
        Toggle::Refused => SOUND_DENY,
    });
    Some(result)
}

// ---- 2. The armor piece under the cursor -------------------------------------------------------

/// Adds the piece under the Smithy's armor-list cursor to the player's list, or removes it when it's
/// already there. The entry carries the Smithy's own key, so crafting the piece takes it off the
/// list. `None` anywhere but an armor row, or without WishFinder.
pub fn toggle_armor_piece() -> Option<Toggle> {
    let api = api()?;
    let mut piece = Entry::EMPTY;
    // SAFETY: one writable entry; WishFinder fills it or answers false.
    if !unsafe { (api.smithy_entry)(&mut piece) } {
        return None;
    }
    let result = if !search(api, PLAYER, piece.key) {
        if add(api, &piece) { Toggle::Added } else { Toggle::Refused }
    } else if !protected(api, piece.key) && remove(api, piece.key) {
        Toggle::Removed
    } else {
        Toggle::Refused
    };
    finish(api, result)
}

// ---- 3. A whole armor set ----------------------------------------------------------------------

/// The five pieces of a set share one number across the armor types 1 (head) to 5 (legs). Adds each
/// piece that exists and isn't listed yet, and returns how many WishFinder queued.
pub fn add_armor_set(set: u16) -> u32 {
    let Some(api) = api() else { return 0 };
    let mut added = 0;
    for kind in 1..=5 {
        let mut piece = Entry::EMPTY;
        // SAFETY: one writable entry. A set with no piece of this type answers false.
        if unsafe { (api.armor_piece)(kind, set, &mut piece) } && !search(api, PLAYER, piece.key) && add(api, &piece) {
            added += 1;
        }
    }
    added
}

// ---- 4. A weapon's upgrade line ----------------------------------------------------------------

/// The row read last update: its state, its category and number, and its frame. A row counts as
/// settled when two reads in a row agree, so a mod that rewrites the list for one frame can't steer
/// a press. Only `forge_onUpdate` writes these, so plain atomics are enough.
static NODE_STATE: AtomicU32 = AtomicU32::new(0);
static NODE_ROW: AtomicU32 = AtomicU32::new(0);
static NODE_FRAME: AtomicU32 = AtomicU32::new(u32::MAX);
static SETTLED: AtomicBool = AtomicBool::new(false);

/// Call once per update.
pub fn read_node() {
    let mut now = SmithyNode::default();
    // SAFETY: one writable node; WishFinder fills it or answers false.
    let ok = api().is_some_and(|api| unsafe { (api.smithy_node)(&mut now) });
    // u32::MAX is never a frame (they are 16 bits), so a missing row never matches.
    let (state, row, frame) = if ok { (now.state, (now.category as u32) << 16 | now.number as u32, now.frame as u32) } else { (0, 0, u32::MAX) };
    let same = NODE_FRAME.load(Ordering::Relaxed) != u32::MAX
        && (NODE_STATE.load(Ordering::Relaxed), NODE_ROW.load(Ordering::Relaxed), NODE_FRAME.load(Ordering::Relaxed)) == (state, row, frame);
    NODE_STATE.store(state, Ordering::Relaxed);
    NODE_ROW.store(row, Ordering::Relaxed);
    NODE_FRAME.store(frame, Ordering::Relaxed);
    SETTLED.store(same, Ordering::Relaxed);
}

pub const fn is_weapon(category: u16) -> bool {
    category >= 7 && category <= 21 && category != 12
}

/// The weapon tables count levels from 1, and a line ends at the first level with no step.
const MAX_LEVEL: u8 = 15;
/// The player's list holds 64 items, so a longer line can't be queued anyway.
pub const MAX_STEPS: usize = 64;

/// What the player still needs for one weapon by the shortest route, oldest step first: its levels
/// above the one they own, starting at the highest of them the Forge list makes directly (a step
/// keyed as a craft, kind 0) when there is one. With none, and nothing owned, its first level is
/// derived from another weapon, so that weapon's levels up to the one it's derived from come first,
/// by the same rule. WishFinder follows derives six deep at most. Fills `out` and returns how many
/// steps it holds.
pub fn weapon_line(mut category: u32, mut number: u16, out: &mut [Entry; MAX_STEPS]) -> usize {
    let Some(api) = api() else { return 0 };
    // Levels `from` to `to` of one weapon, both counted from 1.
    let mut spans = [(0u32, 0u16, 0u8, 0u8); 7];
    let mut count = 0;
    let mut to = (1..=MAX_LEVEL).take_while(|&level| weapon_step(api, category, number, level).is_some()).count() as u8;
    while count < spans.len() && to > 0 {
        // SAFETY: plain values.
        let owned = unsafe { (api.weapon_owned)(category, number) };
        // A level the Forge list makes is where the line can start; levels below it are not needed.
        let forged = (owned + 1..=to)
            .rev()
            .find(|&level| weapon_step(api, category, number, level).is_some_and(|step| step.key >> 30 == 0));
        spans[count] = (category, number, forged.unwrap_or(owned + 1), to);
        count += 1;
        let mut parent = 0u32;
        // SAFETY: one writable word; WishFinder fills it or answers false.
        if forged.is_some() || owned > 0 || !unsafe { (api.weapon_parent)(category, number, 1, &mut parent) } {
            break;
        }
        // (category << 16) | (number << 8) | level, ready for weapon_step and weapon_owned.
        (category, number, to) = (parent >> 16, ((parent >> 8) & 0xff) as u16, parent as u8);
    }
    // The oldest weapon's steps go first, so the list reads in the order the player crafts.
    let steps = spans[..count]
        .iter()
        .rev()
        .flat_map(|&(category, number, from, to)| (from..=to).filter_map(move |level| weapon_step(api, category, number, level)));
    let mut filled = 0;
    for (slot, step) in out.iter_mut().zip(steps) {
        *slot = step;
        filled += 1;
    }
    filled
}

/// Queues the line for the weapon on the settled Smithy row, or takes it off when its last step is
/// already listed. The last step becomes a chain target: the player can't remove a step in the
/// middle by mistake, and removing the target later takes the whole line with it. `None` when the
/// row isn't a settled weapon row, or without WishFinder.
pub fn toggle_weapon_line() -> Option<Toggle> {
    let api = api()?;
    let row = NODE_ROW.load(Ordering::Relaxed);
    let (category, number) = ((row >> 16) as u16, row as u16);
    if !SETTLED.load(Ordering::Relaxed) || !is_weapon(category) || number == 0 {
        return None;
    }
    let mut steps = [Entry::EMPTY; MAX_STEPS];
    let count = weapon_line(category as u32, number, &mut steps);
    // Owned up to the top already, or the tables have no steps for it.
    let Some((last, before)) = steps[..count].split_last() else { return finish(api, Toggle::Refused) };
    if search(api, PLAYER, last.key) {
        // Another target that needs this step keeps it.
        let removed = !protected(api, last.key) && remove(api, last.key);
        return finish(api, if removed { Toggle::Removed } else { Toggle::Refused });
    }
    // Every call goes out even after a refusal, so as much of the line as fits gets listed.
    let mut all = true;
    for step in before {
        all &= search(api, PLAYER, step.key) || add(api, step);
    }
    // SAFETY: one readable entry for the call.
    all &= unsafe { (api.target)(last) };
    // A refusal usually means the list is full; the deny tone tells the player.
    finish(api, if all { Toggle::Added } else { Toggle::Refused })
}
