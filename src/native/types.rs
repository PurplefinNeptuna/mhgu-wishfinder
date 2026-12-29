//! Material types on the native side: the game's type table, their names, and what the player holds.
use super::*;
use alloc::{boxed::Box, vec, vec::Vec};
use wishfinder_core::{
    material_types::{Costs, ITEM_BYTES, TYPE_BYTES, Types, type_of},
    store::NAME_BYTES,
};

/// sItem `+0x28` holds `rItemCategoryTypeData`, read through `0x194fbc(sItem, type)`; its records are laid out as the
/// item table's are. The type name table is at `+0x3c`. The game loads both on entering a village (`0x1978f4`) and
/// frees both on leaving it (`0x193fe0`), and the cell `0x6fa648` reads the names from keeps the freed pointer. So
/// both are copied out while loaded, and nothing here reads that cell.
const TYPE_TABLE: u32 = 0x28;
const TYPE_TEXT: u32 = 0x3c;
const TABLE_RECORDS: u32 = 0x6c;
/// Far past the game's 338 types.
const MAX_TYPES: u32 = 4096;
/// The box's slots `{u16 item, s16 count}` at `+0x1a`, as many as `0x198f04()` answers: 2300 at most, 4600 with
/// Definitive Edition, which patches that function. The pouch's 50 have the same offset and layout.
const SLOTS_AT: u32 = 0x1a;
const BOX_SLOTS: u32 = 0x198f04;
const POUCH_SLOTS: u32 = 50;
const MAX_BOX_SLOTS: u32 = 16384;

struct Loaded {
    types: Types,
    names: Vec<[u8; NAME_BYTES]>,
}
static TYPES: AtomicPtr<Loaded> = AtomicPtr::new(core::ptr::null_mut());
static NO_TYPES: Loaded = Loaded { types: Types::EMPTY, names: Vec::new() };
/// The item count `TYPES` was read at, 0 before.
static TYPES_ITEMS: AtomicU32 = AtomicU32::new(0);
/// The types the smithy's recipes ask for, published with the weapon table.
pub static COSTS: AtomicPtr<Costs> = AtomicPtr::new(core::ptr::null_mut());

pub fn costs() -> Option<&'static Costs> {
    // SAFETY: published by `settings::publish_weapon_table` and never freed.
    unsafe { COSTS.load(Ordering::Acquire).as_ref() }
}
fn loaded() -> &'static Loaded {
    // SAFETY: published by `refresh_types` and never freed.
    unsafe { TYPES.load(Ordering::Acquire).as_ref() }.unwrap_or(&NO_TYPES)
}
pub fn types() -> &'static Types {
    &loaded().types
}
/// One loaded table's records copied out.
fn table(items: u32, member: u32, bytes: usize, most: u32) -> Option<Vec<u8>> {
    let table = memory::word(items.checked_add(member)?).filter(|&t| t != 0)?;
    let count = memory::word(table.checked_add(ITEM_RECORDS)?).filter(|&n| n != 0 && n <= most)?;
    let records = memory::word(table.checked_add(TABLE_RECORDS)?).filter(|&r| r != 0)?;
    let mut out = vec![0; count as usize * bytes];
    memory::copy(records, &mut out).then_some(out)
}
/// Once a second, after `refresh_item_max`: read the types in the first village and again when a mod has appended to
/// the item table. The old copy is never freed, because a hook may be reading it.
pub fn refresh_types() {
    let count = item_max() + 1;
    if TYPES_ITEMS.load(Ordering::Relaxed) == count {
        return;
    }
    let Some(items) = cell(ITEM_CELL) else { return };
    let (Some(kinds), Some(records)) =
        (table(items, TYPE_TABLE, TYPE_BYTES, MAX_TYPES), table(items, ITEM_TABLE, ITEM_BYTES, count))
    else {
        return;
    };
    let types = Types::read(&kinds, &records);
    let Some(text) = memory::word(items + TYPE_TEXT).filter(|&text| text != 0) else { return };
    let numbers = 0..(kinds.len() / TYPE_BYTES) as u16;
    let name = |number| {
        let pointer = types.get(number).map_or(0, |data| call2(0xb84114, text, data.text));
        if pointer == 0 { [0; NAME_BYTES] } else { name_at(pointer) }
    };
    let names: Vec<_> = numbers.map(name).collect();
    // Still loading.
    if names.iter().all(|name| name[0] == 0) {
        return;
    }
    TYPES.store(Box::into_raw(Box::new(Loaded { types, names })), Ordering::Release);
    TYPES_ITEMS.store(count, Ordering::Relaxed);
}

/// A type's name with its level: "Ore", "Ore (High)" or "Ore (G)".
pub(super) fn type_name(number: u16) -> Option<[u8; NAME_BYTES]> {
    let data = types().get(number)?;
    let mut name = loaded().names.get(number as usize).copied().filter(|name| name[0] != 0)?;
    let level = (data.level as usize).checked_sub(1).and_then(|i| words().type_levels.get(i));
    if let Some(level) = level {
        let len = name.iter().position(|&b| b == 0).unwrap_or(NAME_BYTES);
        let tail = [b" (", level.as_bytes(), b")"].concat();
        if len + tail.len() < NAME_BYTES {
            name[len..len + tail.len()].copy_from_slice(&tail);
        }
    }
    Some(name)
}
/// The name of a list ID: an item's, or a material type's.
pub fn need_name(id: u16) -> Option<[u8; NAME_BYTES]> {
    type_of(id).map_or_else(|| item_name(id), type_name)
}

/// Every item's pouch and box count from one pass, for code that asks about many. `owned` searches the whole box for
/// each item.
pub(super) struct Held(Vec<u32>);
impl Held {
    pub(super) fn read() -> Self {
        let mut held = Self(vec![0; item_max() as usize + 1]);
        if let Some(storage) = cell(BOX_CELL) {
            held.add(storage, call0(BOX_SLOTS).min(MAX_BOX_SLOTS), false);
        }
        if let Some(pouch) = cell(POUCH_CELL) {
            held.add(pouch, POUCH_SLOTS, true);
        }
        held
    }
    /// The pouch's own count `0x19c21c` stops at an item's first slot; the box's sums them all.
    fn add(&mut self, store: u32, slots: u32, first_only: bool) {
        let mut bytes = vec![0; slots as usize * 4];
        if !memory::copy(store + SLOTS_AT, &mut bytes) {
            return;
        }
        let item_at = |slot: &[u8]| u16::from_le_bytes([slot[0], slot[1]]);
        for (i, slot) in bytes.chunks_exact(4).enumerate() {
            let item = item_at(slot);
            if first_only && bytes[..i * 4].chunks_exact(4).any(|earlier| item_at(earlier) == item) {
                continue;
            }
            if let Some(count) = self.0.get_mut(item as usize).filter(|_| item != 0) {
                *count += i16::from_le_bytes([slot[2], slot[3]]).max(0) as u32;
            }
        }
    }
    pub(super) fn count(&self, item: u16) -> u32 {
        self.0.get(item as usize).copied().unwrap_or(0)
    }
}
