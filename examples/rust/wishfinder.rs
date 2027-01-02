//! WishFinder's API for a Rust Forge plugin (forge-rs): the Rust side of `wishfinder.h`.
//! Copyright (c) 2026 PurplefinNeptuna, MIT license.
//!
//! Copy this file into your plugin's `src/` and declare it in `lib.rs` with `mod wishfinder;`.
//! It builds without `std`.
//!
//! Your plugin doesn't link against WishFinder. WishFinder r72 and later find the exported
//! `wishfinder_on_register` in your plugin and call it once, on their first `forge_onUpdate`, with
//! the table. This module exports that function and keeps the table. `api()` returns it once
//! WishFinder has handed it over, and `None` without WishFinder.
//!
//! Each table call has a safe function here with the entry's name, taking the table first:
//! `add(api, &entry)` calls `api.add`. WishFinder copies what it is given, fills only what it is
//! asked to fill, and never keeps a pointer.
//!
//! The WishFinder book (`wishfinder-book/index.html` in the API kit) has the full rules and the
//! key format. `example.rs` beside this file uses every call.
use core::sync::atomic::{AtomicPtr, Ordering};

/// The table version this module is written for. A later version only adds entries at the end; call
/// only the entries this module names. WishFinder r181 and older have version 8, without
/// `weapon_parent_full`. To work with them too, accept 8 and call it only from 9 on.
pub const WISHFINDER_API_VERSION: u32 = 9;
/// The player's own list, as `search`'s owner. A mod never syncs under it.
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
    /// The equipment type: 1..5 armor, 6 talismans and decorations, 7 and up weapons.
    pub category: u16,
    /// 0 for an empty row.
    pub number: u16,
    pub reserved: [u8; 2],
    /// Counts every fill since WishFinder loaded.
    pub frame: u16,
    pub reserved_tail: [u8; 4],
}
const _: () = assert!(core::mem::size_of::<SmithyNode>() == 16);

/// One weapon at one level, WishFinder's `WishFinderWeapon`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Weapon {
    /// The equipment type.
    pub category: u16,
    pub number: u16,
    /// Counted from 1.
    pub level: u8,
    pub reserved: [u8; 3],
}
const _: () = assert!(core::mem::size_of::<Weapon>() == 8);

/// The key the Smithy gives an item: kind 0 craft, 1 upgrade, 2 decoration, 3 kinsect level-up.
/// `category` is the equipment type, and `level` counts from 0.
pub const fn key(kind: u8, category: u8, number: u16, level: u8) -> u32 {
    (kind as u32 & 3) << 30 | (level as u32 & 0x3f) << 24 | (category as u32) << 16 | number as u32
}

/// Key kinds: the Smithy screen that makes the item, in a key's top two bits.
pub const KIND_FORGE: u8 = 0;
pub const KIND_UPGRADE: u8 = 1;
pub const KIND_DECORATION: u8 = 2;
pub const KIND_KINSECT: u8 = 3;

/// The kind of a key: one of the `KIND_` values.
pub const fn key_kind(key: u32) -> u8 {
    (key >> 30) as u8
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
    pub reserved: usize,
    pub weapon_parent_full: unsafe extern "C" fn(u32, u16, u8, *mut Weapon) -> bool,
}
#[cfg(target_pointer_width = "32")]
const _: () = assert!(core::mem::size_of::<Api>() == 64);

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

// The table's calls. Each passes what WishFinder reads or fills, and nothing outlives the call.

/// Queues `entry` for the player's list. False when WishFinder did not take it.
pub fn add(api: &Api, entry: &Entry) -> bool {
    // SAFETY: one readable entry for the call.
    unsafe { (api.add)(entry) }
}
/// Queues the removal of `key` from the player's list.
pub fn remove(api: &Api, key: u32) -> bool {
    // SAFETY: a plain value.
    unsafe { (api.remove)(key) }
}
/// Replaces everything listed under `owner` with `entries`.
pub fn sync(api: &Api, owner: u32, entries: &[Entry]) -> bool {
    // SAFETY: `entries.len()` readable entries for the call.
    unsafe { (api.sync)(owner, entries.as_ptr(), entries.len() as u32) }
}
/// Whether `key` is listed: on the player's list for `PLAYER`, or synced under `owner`.
pub fn search(api: &Api, owner: u32, key: u32) -> bool {
    // SAFETY: plain values.
    unsafe { (api.search)(owner, key) }
}
/// The Smithy row the player is on.
pub fn smithy_node(api: &Api) -> Option<SmithyNode> {
    let mut out = SmithyNode::default();
    // SAFETY: one writable node, which WishFinder fills or leaves alone.
    unsafe { (api.smithy_node)(&mut out) }.then_some(out)
}
/// The highest level of a weapon the player owns, counted from 1. 0 for none.
pub fn weapon_owned(api: &Api, category: u32, number: u16) -> u8 {
    // SAFETY: plain values.
    unsafe { (api.weapon_owned)(category, number) }
}
/// The Smithy's step to one level of a weapon, `level` counted from 1.
pub fn weapon_step(api: &Api, category: u32, number: u16, level: u8) -> Option<Entry> {
    let mut out = Entry::EMPTY;
    // SAFETY: one writable entry, which WishFinder fills or leaves alone.
    unsafe { (api.weapon_step)(category, number, level, &mut out) }.then_some(out)
}
/// The weapon a level 1 is upgraded from, packed as `category << 16 | number << 8 | level`. `None` for a
/// parent number above 255; `weapon_parent_full` names those too.
pub fn weapon_parent(api: &Api, category: u32, number: u16, level: u8) -> Option<u32> {
    let mut out = 0;
    // SAFETY: one writable word, which WishFinder fills or leaves alone.
    unsafe { (api.weapon_parent)(category, number, level, &mut out) }.then_some(out)
}
/// The weapon a level 1 is upgraded from, whatever its number.
pub fn weapon_parent_full(api: &Api, category: u32, number: u16, level: u8) -> Option<Weapon> {
    let mut out = Weapon::default();
    // SAFETY: one writable record, which WishFinder fills or leaves alone.
    unsafe { (api.weapon_parent_full)(category, number, level, &mut out) }.then_some(out)
}
/// Plays one of the Smithy's tones. False for a kind it does not know.
pub fn smithy_sound(api: &Api, kind: u8) -> bool {
    // SAFETY: a plain value.
    unsafe { (api.smithy_sound)(kind) }
}
/// Queues `entry` for the player's list and marks it as a chain target.
pub fn target(api: &Api, entry: &Entry) -> bool {
    // SAFETY: one readable entry for the call.
    unsafe { (api.target)(entry) }
}
/// Whether `key` is on the player's list and a chain target still needs it.
pub fn protected(api: &Api, key: u32) -> bool {
    // SAFETY: a plain value.
    unsafe { (api.protected)(key) }
}
/// The armor piece on the Smithy row the player is on.
pub fn smithy_entry(api: &Api) -> Option<Entry> {
    let mut out = Entry::EMPTY;
    // SAFETY: one writable entry, which WishFinder fills or leaves alone.
    unsafe { (api.smithy_entry)(&mut out) }.then_some(out)
}
/// The craft of armor type `category` (1 head to 5 legs), set `number`.
pub fn armor_piece(api: &Api, category: u32, number: u16) -> Option<Entry> {
    let mut out = Entry::EMPTY;
    // SAFETY: one writable entry, which WishFinder fills or leaves alone.
    unsafe { (api.armor_piece)(category, number, &mut out) }.then_some(out)
}
