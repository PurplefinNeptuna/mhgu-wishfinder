//! WishFinder example for a Rust Forge plugin (forge-rs).
//! Copyright (c) 2026 PurplefinNeptuna, MIT license.
//!
//! It uses every call in `wishfinder.rs`, for the same five jobs as the C++ example. Each function
//! here has the same name, inputs and result as its C++ twin in example.cpp.
//!
//! - `keep` holds a list of the mod's own on the player's WishFinder, tagged `[EXA]` (sync).
//! - `toggle_armor_piece` adds or removes the armor piece under the Smithy's cursor (smithy_entry,
//!   search, protected, add, remove, smithy_sound).
//! - `add_armor_set` adds every piece of an armor set that isn't listed yet (armor_piece).
//! - `toggle_line` lists what the player still needs to reach a weapon level. That includes the
//!   weapons it is derived from, and the last step becomes a chain target (weapon_owned,
//!   weapon_step, weapon_parent_full, target). `toggle_weapon_line` does it for the weapon under the cursor
//!   (smithy_node).
//! - `add_weapon_forge` and `add_weapon_upgrade` add one weapon level the way the player picked it
//!   on the mod's own screen (weapon_step, add).
//!
//! Copy what you need into your plugin, beside `wishfinder.rs`. Without WishFinder, every function
//! here does nothing. A `forge_onUpdate` that uses it:
//!
//! ```ignore
//! mod wishfinder;
//! mod example;
//! use wishfinder::Entry;
//!
//! #[unsafe(no_mangle)]
//! pub extern "C" fn forge_onUpdate(_delta: f32) {
//!     let list = [
//!         Entry::new(1, &[(318, 5), (321, 5)], "Defender"),
//!         Entry::new(2, &[(323, 3)], "Defender II"),
//!     ];
//!     // Sends the list only when it changed since WishFinder last took it.
//!     example::keep(&list);
//!     // Once per update, so a button press can tell whether the Smithy row has settled.
//!     example::read_node();
//!     // On buttons of your own while the player is in the Smithy:
//!     // example::toggle_armor_piece();
//!     // example::add_armor_set(1);
//!     // example::toggle_weapon_line();
//!     // And from your own screen's buttons:
//!     // example::toggle_line(9, 5, 7);
//!     // example::add_weapon_forge(9, 38, 1);
//! }
//! ```
use crate::wishfinder::*;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

/// The tag shown in WishFinder's panel: four ASCII bytes read as a little-endian word.
pub const OWNER: u32 = u32::from_le_bytes(*b"EXA\0");

// ---- 1. A list of the mod's own ----------------------------------------------------------------

// ANCHOR: keep
/// A checksum of the list WishFinder took last, 0 for none.
static SENT: AtomicU32 = AtomicU32::new(0);

/// Keeps `list` as this mod's entries on WishFinder, and returns whether WishFinder has it. It sends
/// the list only when it changed since WishFinder took it last. If WishFinder can't queue it, the
/// next call tries again. WishFinder doesn't save these entries, so call this every update.
pub fn keep(list: &[Entry]) -> bool {
    let Some(api) = api() else { return false };
    // A checksum of the list's bytes (FNV-1a). It is never 0, so an empty list still goes out once.
    // SAFETY: `Entry` is 64 bytes with no padding, so the list is `64 * len` readable bytes.
    let bytes = unsafe { core::slice::from_raw_parts(list.as_ptr().cast::<u8>(), list.len() * 64) };
    let mut sum = 0x811c_9dc5u32;
    for &byte in bytes {
        sum ^= byte as u32;
        sum = sum.wrapping_mul(0x0100_0193);
    }
    if sum == 0 {
        sum = 1;
    }
    // The same list as last time: WishFinder has it already.
    if sum == SENT.load(Ordering::Relaxed) {
        return true;
    }
    let taken = sync(api, OWNER, list);
    if taken {
        SENT.store(sum, Ordering::Relaxed);
    }
    taken
}
// ANCHOR_END: keep

// ANCHOR: toggle
/// What a toggle did. The matching Smithy tone has already played, except for `Skipped`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toggle {
    /// No WishFinder, or nothing to toggle here.
    Skipped,
    Added,
    Removed,
    /// WishFinder refused, a chain target still needs the item, or there was nothing to add.
    Refused,
}

/// Plays the Smithy's tone for a toggle's result, and returns the result.
pub fn finish(result: Toggle) -> Toggle {
    let Some(api) = api() else { return result };
    match result {
        Toggle::Added => {
            smithy_sound(api, SOUND_ACCEPT);
        }
        Toggle::Removed => {
            smithy_sound(api, SOUND_CANCEL);
        }
        Toggle::Refused => {
            smithy_sound(api, SOUND_DENY);
        }
        Toggle::Skipped => {}
    }
    result
}
// ANCHOR_END: toggle

// ---- 2. The armor piece under the cursor -------------------------------------------------------

// ANCHOR: armor_piece
/// Adds the piece under the Smithy's armor-list cursor to the player's list, or removes it when it's
/// already there. The entry carries the Smithy's own key, so crafting the piece takes it off the
/// list. `Skipped` anywhere but an armor row, or without WishFinder.
pub fn toggle_armor_piece() -> Toggle {
    let Some(api) = api() else { return Toggle::Skipped };
    let Some(piece) = smithy_entry(api) else { return Toggle::Skipped };
    let result = if !search(api, PLAYER, piece.key) {
        if add(api, &piece) { Toggle::Added } else { Toggle::Refused }
    } else if !protected(api, piece.key) && remove(api, piece.key) {
        Toggle::Removed
    } else {
        Toggle::Refused
    };
    finish(result)
}
// ANCHOR_END: armor_piece

// ---- 3. A whole armor set ----------------------------------------------------------------------

// ANCHOR: armor_set
/// The five pieces of a set share one number across the armor types 1 (head) to 5 (legs). Adds each
/// piece that exists and isn't listed yet, and returns how many WishFinder queued.
pub fn add_armor_set(set: u16) -> u32 {
    let Some(api) = api() else { return 0 };
    let mut added = 0;
    for kind in 1..=5 {
        // A set with no piece of this type answers None.
        let Some(piece) = armor_piece(api, kind, set) else { continue };
        if !search(api, PLAYER, piece.key) && add(api, &piece) {
            added += 1;
        }
    }
    added
}
// ANCHOR_END: armor_set

// ---- 4. A weapon line ------------------------------------------------------------------------

// ANCHOR: read_node
/// The row read last update, packed as `state << 32 | category << 16 | number`, and its frame. A row
/// counts as settled when two reads in a row agree. So a mod that rewrites the list for one frame
/// can't steer a press.
static LAST_ROW: AtomicU64 = AtomicU64::new(0);
/// `u32::MAX` is never a frame (they are 16 bits), so it stands for no row.
static LAST_FRAME: AtomicU32 = AtomicU32::new(u32::MAX);
static SETTLED: AtomicBool = AtomicBool::new(false);

/// Call once per update.
pub fn read_node() {
    let now = api().and_then(smithy_node);
    let row = now.map_or(0, |n| (n.state as u64) << 32 | (n.category as u64) << 16 | n.number as u64);
    let frame = now.map_or(u32::MAX, |n| n.frame as u32);
    let same_row = LAST_ROW.swap(row, Ordering::Relaxed) == row;
    let same_frame = LAST_FRAME.swap(frame, Ordering::Relaxed) == frame;
    SETTLED.store(frame != u32::MAX && same_row && same_frame, Ordering::Relaxed);
}
// ANCHOR_END: read_node

/// The game's weapon types are 7 to 21 without 12. Other mods add theirs from 25 to 31.
pub const fn is_weapon(category: u32) -> bool {
    category >= 7 && category <= 21 && category != 12 || category >= 25 && category <= 31
}

/// The weapon tables count levels from 1, and a line ends at the first level with no step.
/// The equipment box has room for 32 levels.
const MAX_LEVEL: u8 = 32;

/// The highest level the tables have for a weapon, 0 when they have none.
pub fn top_level(category: u32, number: u16) -> u8 {
    let Some(api) = api() else { return 0 };
    (1..=MAX_LEVEL).take_while(|&level| weapon_step(api, category, number, level).is_some()).count() as u8
}

// ANCHOR: line
/// The longest line in the game has 15 steps. The rest is room for weapons other mods add.
pub const MAX_STEPS: usize = 64;
/// The game's lines span 5 weapons at most.
pub const MAX_WEAPONS: usize = 7;

/// The highest level from `to` down to just above `owned` that the Forge list makes. 0 for none.
pub fn highest_forge(category: u32, number: u16, owned: u8, to: u8) -> u8 {
    let Some(api) = api() else { return 0 };
    for level in (owned + 1..=to).rev() {
        let Some(step) = weapon_step(api, category, number, level) else { continue };
        if key_kind(step.key) == KIND_FORGE {
            return level;
        }
    }
    0
}

/// Fills `out` with what the player still needs to reach level `to`, by the shortest route, oldest
/// step first. Returns how many steps it holds.
pub fn weapon_line(mut category: u32, mut number: u16, mut to: u8, out: &mut [Entry; MAX_STEPS]) -> usize {
    let Some(api) = api() else { return 0 };
    // The levels `from` to `to` of one weapon that the player needs, both counted from 1.
    #[derive(Clone, Copy, Default)]
    struct Span {
        category: u32,
        number: u16,
        from: u8,
        to: u8,
    }
    let mut spans = [Span::default(); MAX_WEAPONS];
    let mut weapons = 0;
    // Walk back from the weapon the player wants, through the weapons it is derived from.
    while weapons < MAX_WEAPONS && to > 0 {
        let owned = weapon_owned(api, category, number);
        let forge = highest_forge(category, number, owned, to);
        let from = if forge != 0 { forge } else { owned + 1 };
        spans[weapons] = Span { category, number, from, to };
        weapons += 1;
        // A level the Forge list makes, or one the player owns, is where the line starts.
        if forge != 0 || owned > 0 {
            break;
        }
        // Otherwise level 1 is an upgrade from another weapon, whose steps come first.
        let Some(parent) = weapon_parent_full(api, category, number, 1) else { break };
        (category, number, to) = (parent.category as u32, parent.number, parent.level);
    }
    // The oldest weapon's steps go first, so the list reads in the order the player makes them.
    let mut filled = 0;
    for span in spans[..weapons].iter().rev() {
        for level in span.from..=span.to {
            if filled == MAX_STEPS {
                break;
            }
            if let Some(step) = weapon_step(api, span.category, span.number, level) {
                out[filled] = step;
                filled += 1;
            }
        }
    }
    filled
}
// ANCHOR_END: line

// ANCHOR: toggle_line
/// Lists the line to level `to` of one weapon, with its last step as the chain target. When that
/// target is already listed, it takes the line off instead. Plays the Smithy's tone for the result.
/// `Skipped` without WishFinder.
pub fn toggle_line(category: u32, number: u16, to: u8) -> Toggle {
    let Some(api) = api() else { return Toggle::Skipped };
    let mut steps = [Entry::EMPTY; MAX_STEPS];
    let count = weapon_line(category, number, to, &mut steps);
    // The player owns that level already, or the tables have no such level.
    let Some((last, before)) = steps[..count].split_last() else { return finish(Toggle::Refused) };
    if search(api, PLAYER, last.key) {
        // A step another target still needs can't be removed.
        let removed = !protected(api, last.key) && remove(api, last.key);
        return finish(if removed { Toggle::Removed } else { Toggle::Refused });
    }
    // Every call goes out even after a refusal, so as much of the line as fits gets listed.
    let mut all = true;
    for step in before {
        all &= search(api, PLAYER, step.key) || add(api, step);
    }
    all &= target(api, last);
    // A refusal usually means the list is full. The deny tone tells the player.
    finish(if all { Toggle::Added } else { Toggle::Refused })
}
// ANCHOR_END: toggle_line

/// The same for the weapon on the settled Smithy row, up to its top level. `Skipped` when the row
/// isn't a settled weapon row, or without WishFinder.
pub fn toggle_weapon_line() -> Toggle {
    let row = LAST_ROW.load(Ordering::Relaxed);
    let (category, number) = ((row >> 16) as u32 & 0xffff, row as u16);
    if api().is_none() || !SETTLED.load(Ordering::Relaxed) || !is_weapon(category) || number == 0 {
        return Toggle::Skipped;
    }
    toggle_line(category, number, top_level(category, number))
}

// ---- 5. One weapon level, forged or upgraded --------------------------------------------------

// ANCHOR: add_weapon_level
/// Adds one weapon level as a forge, the way the player picked it on your screen. `level` counts from
/// 1, as the player sees it. False when the Forge list doesn't make that level, or the tables have
/// no such level.
pub fn add_weapon_forge(category: u32, number: u16, level: u8) -> bool {
    let Some(api) = api() else { return false };
    let Some(entry) = weapon_step(api, category, number, level) else { return false };
    // weapon_step answers the forge whenever there is one, so an upgrade here means no forge.
    if key_kind(entry.key) != KIND_FORGE {
        return false;
    }
    add(api, &entry)
}

/// Adds one weapon level as an upgrade, the way the player picked it on your screen. `items` and
/// `counts` are the upgrade's materials from your screen, 0 for an empty slot.
pub fn add_weapon_upgrade(category: u32, number: u16, level: u8, items: &[u16; 4], counts: &[u8; 4]) -> bool {
    let Some(api) = api() else { return false };
    let Some(mut entry) = weapon_step(api, category, number, level) else { return false };
    // weapon_step gave the forge, so this level is made both ways. Make it the upgrade instead.
    // When the level is only an upgrade, weapon_step's own materials are already the right ones.
    if key_kind(entry.key) == KIND_FORGE {
        // The key's level counts from 0.
        entry.key = key(KIND_UPGRADE, category as u8, number, level - 1);
        entry.items = *items;
        entry.counts = *counts;
    }
    add(api, &entry)
}
// ANCHOR_END: add_weapon_level
