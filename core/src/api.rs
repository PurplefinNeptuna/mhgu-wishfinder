//! The C API other plugins call, version 9: types and conversion. The contract for callers, with
//! keys and examples, is `API.md`. Version 1's entry and calls are unchanged; version 2 added the
//! smithy node read, the weapon-step table read, the equipment-level read and the sound; version 3
//! rebuilt the weapon steps as the Smithy's own weapon-list steps, one per level, and added the
//! weapon each such level-1 step derives from; version 4 keys each step as the Smithy makes it, a
//! craft where a create row prices the level and an upgrade for every process step; version 5 adds
//! chain targets, whose steps the player cannot remove while the target is listed; version 6 adds
//! the armor node and the armor piece under the forge-list cursor; version 7 adds any armor piece's
//! craft from the shipped table; version 8 hands the calls to each plugin's `wishfinder_on_register`
//! as an `Api` table; version 9 adds the parent weapon as a record with room for any number, and
//! takes the weapon types a mod adds. The version rises only when an entry is appended. From r142, a
//! weapon step answers the forge at every level the Forge list makes. The smithy node reports no
//! level, because the game carries none on that screen.
use crate::store::{Entry, Material, OWN, name_from};
use alloc::vec::Vec;

pub const VERSION: u32 = 9;
/// What a plugin exports to be handed the `Api` table.
pub const CLIENT_EXPORT: &[u8] = b"wishfinder_on_register";

/// The calls as a table, passed to each plugin's `wishfinder_on_register`: every entry is the export
/// of that name with `wishfinder_` before it. It stays valid for the whole process. A later version
/// only adds entries at the end.
#[repr(C)]
pub struct Api {
    /// `VERSION`.
    pub version: u32,
    pub add: unsafe extern "C" fn(*const ApiEntry) -> bool,
    pub remove: extern "C" fn(u32) -> bool,
    pub sync: unsafe extern "C" fn(u32, *const ApiEntry, u32) -> bool,
    pub search: extern "C" fn(u32, u32) -> bool,
    pub smithy_node: unsafe extern "C" fn(*mut SmithyNode) -> bool,
    pub weapon_owned: extern "C" fn(u32, u16) -> u8,
    pub weapon_step: unsafe extern "C" fn(u32, u16, u8, *mut ApiEntry) -> bool,
    pub weapon_parent: unsafe extern "C" fn(u32, u16, u8, *mut u32) -> bool,
    pub smithy_sound: extern "C" fn(u8) -> bool,
    pub target: unsafe extern "C" fn(*const ApiEntry) -> bool,
    pub protected: extern "C" fn(u32) -> bool,
    pub smithy_entry: unsafe extern "C" fn(*mut ApiEntry) -> bool,
    pub armor_piece: unsafe extern "C" fn(u32, u16, *mut ApiEntry) -> bool,
    /// Always null. KatSmithy 1.5.0 to 2.0.1-rc2 read a function here above version 8, and skip a null one.
    pub reserved: usize,
    pub weapon_parent_full: unsafe extern "C" fn(u32, u16, u8, *mut Weapon) -> bool,
}
#[cfg(target_pointer_width = "32")]
const _: () = assert!(core::mem::size_of::<Api>() == 64);

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApiEntry {
    pub key: u32,
    pub items: [u16; 4],
    pub counts: [u8; 4],
    pub name: [u8; 48],
}
const _: () = assert!(core::mem::size_of::<ApiEntry>() == 64 && core::mem::align_of::<ApiEntry>() == 4);

/// The row the player stands on the Smithy's weapon list, as `wishfinder_smithy_node` hands it out.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SmithyNode {
    /// `uUIBlackSmith` +4, the whole state word.
    pub state: u32,
    /// +0x5c, the equipment type: the weapon table plus 7.
    pub category: u16,
    /// The selected row's number.
    pub number: u16,
    /// Always zero: the Smithy's weapon list carries no selected level, see `API.md`.
    pub reserved: [u8; 2],
    /// Counts every fill since the plugin loaded; a stable node keeps it equal between reads.
    pub frame: u16,
    /// Always zero: keeps the record the 16 bytes `API.md` states, with room for a later field.
    pub reserved_tail: [u8; 4],
}
const _: () = assert!(core::mem::size_of::<SmithyNode>() == 16 && core::mem::align_of::<SmithyNode>() == 4);

/// One weapon at one level, as `wishfinder_weapon_parent_full` hands it out.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Weapon {
    /// The equipment type: the weapon table plus 7.
    pub category: u16,
    pub number: u16,
    /// Counted from 1.
    pub level: u8,
    /// Always zero.
    pub reserved: [u8; 3],
}
const _: () = assert!(core::mem::size_of::<Weapon>() == 8);

/// The sounds `wishfinder_smithy_sound` plays, which the Smithy itself plays for these results.
pub const SOUND_ACCEPT: u8 = 0;
pub const SOUND_CANCEL: u8 = 1;
pub const SOUND_DENY: u8 = 2;

/// An entry as the list keeps it. Materials past `item_max`, the loaded item table's last ID, or
/// with no count, become empty slots. The record has no material type; `Costs::fill` looks it up.
pub fn to_entry(owner: u32, api: &ApiEntry, item_max: u16) -> Entry {
    let mut materials = [Material::default(); 4];
    for (slot, (&item, &count)) in materials.iter_mut().zip(api.items.iter().zip(&api.counts)) {
        if item != 0 && item <= item_max && count != 0 {
            *slot = Material { item, count };
        }
    }
    Entry {
        key: api.key,
        owner,
        materials,
        mtype: Material::default(),
        name: name_from(&api.name),
        glaive: 0,
    }
}

/// A request for the player's own list, carried to `forge_onUpdate`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Add(Entry),
    /// Adds the entry when it is not listed and marks it as a chain target.
    Target(Entry),
    /// The player's removal: refused for a step a chain target needs.
    Remove(u32),
    /// The player's removal of a whole chain: the entry's own when it is a chain target, else the target that needs it.
    RemoveChain(u32),
}

/// One sync, carried from the caller to `forge_onUpdate`.
pub struct Batch {
    pub owner: u32,
    pub entries: Vec<Entry>,
}
pub const fn valid_owner(owner: u32) -> bool {
    owner != OWN
}
/// The equipment type of a weapon table: the table plus 7. The game has 7 to 21 with 12 unused, and a mod can add
/// 25 to 31 (`weapon_build::ADDED_TABLES`), the last a box record's five bits hold.
pub const fn weapon_category(category: u32) -> bool {
    category >= 7 && category <= 21 && category != 12 || category >= 25 && category <= 31
}
/// The panel label for an owner tag: its printable ASCII bytes, up to the first zero.
pub fn owner_label(owner: u32, out: &mut [u8; 4]) -> &str {
    let mut len = 0;
    for byte in owner.to_le_bytes() {
        if !(0x20..0x7f).contains(&byte) {
            break;
        }
        out[len] = byte;
        len += 1;
    }
    core::str::from_utf8(&out[..len]).unwrap_or("")
}
