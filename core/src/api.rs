//! The C API other plugins call, version 1. A caller finds each function by name with
//! `nn::ro::LookupSymbol`, so plugin load order does not matter.
//!
//! ```c
//! typedef struct { uint32_t key; uint16_t items[4]; uint8_t counts[4]; char name[48]; } WishlistEntry; // 64 bytes
//! uint32_t wishlist_api_version(void);                       // 1
//! bool wishlist_sync(uint32_t owner, const WishlistEntry *entries, uint32_t count);
//! bool wishlist_search(uint32_t owner, uint32_t key);
//! bool wishlist_add(const WishlistEntry *entry);
//! bool wishlist_remove(uint32_t key);
//! ```
//!
//! `owner` is the caller's own nonzero tag, four ASCII bytes read little-endian, shown in
//! the panel. `wishlist_sync` replaces everything that owner listed; keys only need to be
//! unique within one owner. Entries are not saved. A false return means "not taken, call
//! again": the hand-off was busy, or the arguments were refused. `wishlist_search` with
//! owner 0 asks about the player's own entries.
//!
//! `wishlist_add` and `wishlist_remove` act for the player, like R3 in the smithy: the
//! entry joins the player's own list, is saved, has a Remove button and leaves when it is
//! crafted. Adding a key already listed, or past the player's 64, changes nothing;
//! removing a key not listed changes nothing. True means the request was queued for the
//! next `forge_onUpdate`, not that it changed the list; `wishlist_search(0, key)` tells.
//! A key should be the smithy's own (`store::key`), so crafting removes it.
use crate::store::{Entry, MAX_EXTERNAL, Material, OWN, name_from};

pub const VERSION: u32 = 1;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApiEntry {
    pub key: u32,
    pub items: [u16; 4],
    pub counts: [u8; 4],
    pub name: [u8; 48],
}
const _: () = assert!(core::mem::size_of::<ApiEntry>() == 64 && core::mem::align_of::<ApiEntry>() == 4);

/// Highest item ID the game's item table holds.
pub const ITEM_MAX: u16 = 0xbae;

/// An entry as the list keeps it. Materials outside the item table, or with no count,
/// become empty slots.
pub fn to_entry(owner: u32, api: &ApiEntry) -> Entry {
    let mut materials = [Material::default(); 4];
    for (slot, (&item, &count)) in materials.iter_mut().zip(api.items.iter().zip(&api.counts)) {
        if item != 0 && item <= ITEM_MAX && count != 0 {
            *slot = Material { item, count };
        }
    }
    Entry { key: api.key, owner, materials, name: name_from(&api.name) }
}

/// A request for the player's own list, carried to `forge_onUpdate`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Add(Entry),
    Remove(u32),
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
        let entry = to_entry(7, &api);
        assert_eq!((entry.key, entry.owner, entry.name_str()), (9, 7, "Defender"));
        assert_eq!(entry.materials[0], Material { item: 318, count: 5 });
        assert!(entry.materials[1..].iter().all(|m| *m == Material::default()));
        let full = ApiEntry { name: [b'x'; 48], ..api };
        assert_eq!(to_entry(7, &full).name_str().len(), 47, "an unterminated name stops at the buffer");
    }
    #[test]
    fn owner_tags_read_as_text() {
        let mut out = [0; 4];
        assert_eq!(owner_label(u32::from_le_bytes(*b"MWT\0"), &mut out), "MWT");
        assert_eq!(owner_label(u32::from_le_bytes([b'A', 1, b'B', b'C']), &mut out), "A");
        assert!(!valid_owner(0) && valid_owner(1));
    }
}
