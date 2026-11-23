//! The C API other plugins call, version 8: types and conversion. The contract for callers, with
//! keys and examples, is `API.md`. Version 1's entry and calls are unchanged; version 2 added the
//! smithy node read, the weapon-step table read, the equipment-level read and the sound; version 3
//! rebuilt the weapon steps as the Smithy's own weapon-list steps, one per level, and added the
//! weapon each such level-1 step derives from; version 4 keys each step as the Smithy makes it, a
//! craft where a create row prices the level and an upgrade for every process step; version 5 adds
//! chain targets, whose steps the player cannot remove while the target is listed; version 6 adds
//! the armor node and the armor piece under the forge-list cursor; version 7 adds any armor piece's
//! craft from the shipped table; version 8 hands the calls to each plugin's `wishfinder_on_register`
//! as an `Api` table. The version rises only when an entry is appended (KatSmithy calls a slot past
//! the table for a version above 8). From r142, still version 8, a weapon step answers the forge at
//! every level the Forge list makes. The smithy node reports no level, because the game carries none on
//! that screen.
use crate::store::{Entry, MAX_EXTERNAL, Material, OWN, name_from};

pub const VERSION: u32 = 8;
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
}
#[cfg(target_pointer_width = "32")]
const _: () = assert!(core::mem::size_of::<Api>() == 56);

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

/// The sounds `wishfinder_smithy_sound` plays, which the Smithy itself plays for these results.
pub const SOUND_ACCEPT: u8 = 0;
pub const SOUND_CANCEL: u8 = 1;
pub const SOUND_DENY: u8 = 2;

/// An entry as the list keeps it. Materials past `item_max`, the loaded item table's last ID, or
/// with no count, become empty slots.
pub fn to_entry(owner: u32, api: &ApiEntry, item_max: u16) -> Entry {
    let mut materials = [Material::default(); 4];
    for (slot, (&item, &count)) in materials.iter_mut().zip(api.items.iter().zip(&api.counts)) {
        if item != 0 && item <= item_max && count != 0 {
            *slot = Material { item, count };
        }
    }
    Entry { key: api.key, owner, materials, name: name_from(&api.name), glaive: 0 }
}

/// Requests one update can carry: the player's whole list, so one caller can add or remove a full
/// weapon line in a single update.
pub const REQUEST_SLOTS: usize = crate::store::MAX_ENTRIES;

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
#[derive(Clone, Copy)]
pub struct Batch {
    pub owner: u32,
    pub count: usize,
    pub entries: [Entry; MAX_EXTERNAL],
}
pub const fn valid_owner(owner: u32) -> bool {
    owner != OWN
}
/// The equipment type of a weapon table: the table plus 7, with 12 unused. Everything the version 2
/// calls take is keyed by one of these.
pub const fn weapon_category(category: u32) -> bool {
    category >= 7 && category <= 21 && category != 12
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn entries_keep_real_items_and_cut_the_name() {
        let mut name = [0u8; 48];
        name[..9].copy_from_slice(b"Defender\n");
        let api = ApiEntry { key: 9, items: [318, 0, 0xbaf, 321], counts: [5, 3, 1, 0], name };
        let entry = to_entry(7, &api, 0xbae);
        assert_eq!((entry.key, entry.owner, entry.name_str()), (9, 7, "Defender"));
        assert_eq!(entry.materials[0], Material { item: 318, count: 5 });
        assert!(entry.materials[1..].iter().all(|m| *m == Material::default()));
        let full = ApiEntry { name: [b'x'; 48], ..api };
        assert_eq!(to_entry(7, &full, 0xbae).name_str().len(), 47, "an unterminated name stops at the buffer");
        let appended = to_entry(7, &api, 0xc2e);
        assert_eq!(appended.materials[2], Material { item: 0xbaf, count: 1 }, "a mod's appended item is kept");
    }
    #[test]
    fn owner_tags_read_as_text() {
        let mut out = [0; 4];
        assert_eq!(owner_label(u32::from_le_bytes(*b"MWT\0"), &mut out), "MWT");
        assert_eq!(owner_label(u32::from_le_bytes([b'A', 1, b'B', b'C']), &mut out), "A");
        assert!(!valid_owner(0) && valid_owner(1));
    }
}
