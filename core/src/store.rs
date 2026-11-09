//! The wishlist and the material totals it adds up to.
use alloc::vec::Vec;

/// The player's own entries, captured in the smithy and saved.
pub const MAX_ENTRIES: usize = 64;
/// Entries other plugins sync through the API, all owners together. Never saved.
pub const MAX_EXTERNAL: usize = 64;
/// Owner of the player's own entries; any other value is a plugin's tag.
pub const OWN: u32 = 0;
pub const MAX_NEEDS: usize = 256;
pub const NAME_BYTES: usize = 48;

pub const KIND_CRAFT: u8 = 0;
pub const KIND_UPGRADE: u8 = 1;
pub const KIND_DECORATION: u8 = 2;

/// kind:2, level:6, category:8, equipment or item number:16. One word, so hooks
/// can compare it against the published list without touching the list itself.
/// `level` is the smithy row's byte at +9, which counts from 0: the shown level minus one.
pub const fn key(kind: u8, category: u16, number: u16, level: u8) -> u32 {
    (kind as u32 & 3) << 30
        | (level as u32 & 0x3f) << 24
        | (category as u32 & 0xff) << 16
        | number as u32
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Material {
    pub item: u16,
    pub count: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub key: u32,
    pub owner: u32,
    pub materials: [Material; 4],
    pub name: [u8; NAME_BYTES],
}
impl Entry {
    pub fn name_str(&self) -> &str {
        let len = self
            .name
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(NAME_BYTES);
        match core::str::from_utf8(&self.name[..len]) {
            Ok(text) => text,
            // A cut multi-byte character: keep the valid prefix.
            Err(error) => core::str::from_utf8(&self.name[..error.valid_up_to()]).unwrap_or(""),
        }
    }
}

/// Copy a native string, cutting it at the buffer and at line breaks the file uses.
pub fn name_from(text: &[u8]) -> [u8; NAME_BYTES] {
    let mut name = [0; NAME_BYTES];
    for (out, &byte) in name[..NAME_BYTES - 1].iter_mut().zip(text) {
        if byte == 0 || byte == b'\n' || byte == b'\r' {
            break;
        }
        *out = byte;
    }
    name
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toggle {
    Added,
    Removed,
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Need {
    pub item: u16,
    pub count: u16,
}

#[derive(Default)]
pub struct Store {
    pub entries: Vec<Entry>,
}
impl Store {
    pub fn own(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|e| e.owner == OWN)
    }
    pub fn contains(&self, key: u32) -> bool {
        self.own().any(|e| e.key == key)
    }
    /// Adds or removes one of the player's own entries.
    pub fn toggle(&mut self, mut entry: Entry) -> Toggle {
        entry.owner = OWN;
        if self.remove(entry.key) {
            Toggle::Removed
        } else if self.own().count() >= MAX_ENTRIES {
            Toggle::Full
        } else {
            self.entries.push(entry);
            Toggle::Added
        }
    }
    /// Adds one of the player's own entries unless its key is listed or the list is full.
    pub fn add(&mut self, mut entry: Entry) -> bool {
        entry.owner = OWN;
        if self.contains(entry.key) || self.own().count() >= MAX_ENTRIES {
            return false;
        }
        self.entries.push(entry);
        true
    }
    /// Removes one of the player's own entries; a plugin's entries change only by sync.
    pub fn remove(&mut self, key: u32) -> bool {
        match self.entries.iter().position(|e| e.owner == OWN && e.key == key) {
            Some(index) => {
                self.entries.remove(index);
                true
            }
            None => false,
        }
    }
    /// Replaces everything `owner` listed with `list`, in order, dropping repeated keys and
    /// whatever would pass the shared limit. True when the list changed.
    pub fn sync(&mut self, owner: u32, list: &[Entry]) -> bool {
        if owner == OWN {
            return false;
        }
        let others = self.entries.iter().filter(|e| e.owner != OWN && e.owner != owner).count();
        let mut new: Vec<Entry> = Vec::new();
        for entry in list {
            if others + new.len() >= MAX_EXTERNAL {
                break;
            }
            if !new.iter().any(|e| e.key == entry.key) {
                new.push(Entry { owner, ..*entry });
            }
        }
        let old: Vec<Entry> = self.entries.iter().filter(|e| e.owner == owner).copied().collect();
        if old == new {
            return false;
        }
        self.entries.retain(|e| e.owner != owner);
        self.entries.extend(new);
        true
    }
    /// Total per item across every entry, sorted by item, capped at the table size.
    pub fn needs(&self) -> Vec<Need> {
        let mut needs: Vec<Need> = Vec::new();
        for material in self.entries.iter().flat_map(|e| &e.materials) {
            if material.item == 0 || material.count == 0 {
                continue;
            }
            match needs.binary_search_by_key(&material.item, |n| n.item) {
                Ok(i) => needs[i].count = needs[i].count.saturating_add(material.count as u16),
                Err(i) if needs.len() < MAX_NEEDS => needs.insert(
                    i,
                    Need {
                        item: material.item,
                        count: material.count as u16,
                    },
                ),
                Err(_) => {}
            }
        }
        needs
    }
}

#[cfg(test)]
pub(crate) fn entry(key: u32, materials: &[(u16, u8)], name: &str) -> Entry {
    let mut out = [Material::default(); 4];
    for (slot, &(item, count)) in out.iter_mut().zip(materials) {
        *slot = Material { item, count };
    }
    Entry {
        key,
        owner: OWN,
        materials: out,
        name: name_from(name.as_bytes()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn key_fields_stay_separate() {
        assert_eq!(key(1, 7, 59, 2), 0x4207_003b);
        assert_ne!(key(0, 7, 59, 0), key(1, 7, 59, 0));
        assert_ne!(key(0, 7, 59, 0), key(0, 8, 59, 0));
        assert_ne!(key(0, 7, 59, 0), key(0, 7, 59, 1));
    }
    #[test]
    fn toggle_adds_removes_and_stops_at_the_limit() {
        let mut store = Store::default();
        assert_eq!(store.toggle(entry(1, &[(10, 1)], "a")), Toggle::Added);
        assert_eq!(store.toggle(entry(1, &[(10, 1)], "a")), Toggle::Removed);
        for i in 0..MAX_ENTRIES as u32 {
            assert_eq!(store.toggle(entry(i, &[], "x")), Toggle::Added);
        }
        assert_eq!(store.toggle(entry(9999, &[], "y")), Toggle::Full);
        assert_eq!(store.toggle(entry(0, &[], "x")), Toggle::Removed);
    }
    fn owned(owner: u32, key: u32, item: u16) -> Entry {
        Entry { owner, ..entry(key, &[(item, 1)], "p") }
    }
    #[test]
    fn sync_replaces_one_owners_entries_and_leaves_the_rest() {
        let mut store = Store::default();
        store.toggle(entry(5, &[(10, 1)], "mine"));
        assert!(store.sync(7, &[owned(0, 5, 20), owned(0, 6, 21), owned(0, 6, 22)]));
        assert_eq!(store.entries.len(), 3, "the repeated key 6 is dropped");
        assert!(store.entries[1..].iter().all(|e| e.owner == 7));
        assert!(!store.sync(7, &[owned(0, 5, 20), owned(0, 6, 21)]), "same list, no change");
        assert!(store.sync(8, &[owned(0, 5, 30)]));
        assert!(store.sync(7, &[owned(0, 9, 23)]));
        let keys: Vec<_> = store.entries.iter().map(|e| (e.owner, e.key)).collect();
        assert_eq!(keys, [(OWN, 5), (8, 5), (7, 9)]);
        // A plugin's key never toggles or removes the player's entry, nor the reverse.
        assert_eq!(store.toggle(entry(9, &[], "x")), Toggle::Added);
        assert!(store.remove(9) && !store.remove(9));
        assert_eq!(store.entries.iter().filter(|e| e.owner == 7).count(), 1);
        assert!(!store.sync(OWN, &[owned(0, 1, 1)]), "owner 0 is the player's");
        assert!(store.sync(7, &[]) && store.entries.len() == 2);
    }
    #[test]
    fn add_never_removes_and_stops_at_the_limit() {
        let mut store = Store::default();
        assert!(store.add(owned(7, 1, 10)) && store.entries[0].owner == OWN);
        assert!(!store.add(entry(1, &[(11, 1)], "again")), "a listed key is left as it is");
        assert_eq!(store.entries.len(), 1);
        for i in 2..MAX_ENTRIES as u32 + 1 {
            assert!(store.add(entry(i, &[], "x")));
        }
        assert!(!store.add(entry(999, &[], "y")));
        assert!(store.remove(1) && store.add(entry(999, &[], "y")));
    }
    #[test]
    fn plugins_share_one_limit_apart_from_the_players() {
        let mut store = Store::default();
        for i in 0..MAX_ENTRIES as u32 {
            store.toggle(entry(i, &[], "x"));
        }
        let many: Vec<Entry> = (0..MAX_EXTERNAL as u32 + 9).map(|i| owned(0, i, 1)).collect();
        assert!(store.sync(1, &many[..40]));
        assert!(store.sync(2, &many));
        assert_eq!(store.entries.iter().filter(|e| e.owner == 2).count(), MAX_EXTERNAL - 40);
        assert_eq!(store.toggle(entry(999, &[], "y")), Toggle::Full);
        assert_eq!(store.needs(), [Need { item: 1, count: MAX_EXTERNAL as u16 }]);
    }
    #[test]
    fn needs_add_up_across_entries_and_skip_blanks() {
        let mut store = Store::default();
        store.toggle(entry(1, &[(1300, 5), (537, 5), (0, 3)], "tower"));
        store.toggle(entry(2, &[(537, 250), (1303, 0)], "other"));
        assert_eq!(
            store.needs(),
            [
                Need { item: 537, count: 255 },
                Need { item: 1300, count: 5 }
            ]
        );
    }
    #[test]
    fn names_cut_at_the_buffer_line_breaks_and_broken_characters() {
        assert_eq!(entry(1, &[], "Giant's Tower").name_str(), "Giant's Tower");
        assert_eq!(Entry { key: 0, owner: OWN, materials: Default::default(), name: name_from(b"a\nb") }.name_str(), "a");
        let long = [b'x'; 90];
        assert_eq!(Entry { key: 0, owner: OWN, materials: Default::default(), name: name_from(&long) }.name_str().len(), NAME_BYTES - 1);
        let mut cut = [b'x'; 60];
        cut[46] = 0xe3;
        cut[47] = 0x81;
        assert_eq!(Entry { key: 0, owner: OWN, materials: Default::default(), name: name_from(&cut) }.name_str().len(), 46);
    }
}
