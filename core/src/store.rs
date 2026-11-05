//! The wishlist and the material totals it adds up to.
use alloc::vec::Vec;

pub const MAX_ENTRIES: usize = 64;
pub const MAX_NEEDS: usize = 256;
pub const NAME_BYTES: usize = 48;

pub const KIND_CRAFT: u8 = 0;
pub const KIND_UPGRADE: u8 = 1;
pub const KIND_DECORATION: u8 = 2;

/// kind:2, level:6, category:8, equipment or item number:16. One word, so hooks
/// can compare it against the published list without touching the list itself.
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
    pub fn contains(&self, key: u32) -> bool {
        self.entries.iter().any(|e| e.key == key)
    }
    pub fn toggle(&mut self, entry: Entry) -> Toggle {
        if self.remove(entry.key) {
            Toggle::Removed
        } else if self.entries.len() >= MAX_ENTRIES {
            Toggle::Full
        } else {
            self.entries.push(entry);
            Toggle::Added
        }
    }
    pub fn remove(&mut self, key: u32) -> bool {
        match self.entries.iter().position(|e| e.key == key) {
            Some(index) => {
                self.entries.remove(index);
                true
            }
            None => false,
        }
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
        assert_eq!(Entry { key: 0, materials: Default::default(), name: name_from(b"a\nb") }.name_str(), "a");
        let long = [b'x'; 90];
        assert_eq!(Entry { key: 0, materials: Default::default(), name: name_from(&long) }.name_str().len(), NAME_BYTES - 1);
        let mut cut = [b'x'; 60];
        cut[46] = 0xe3;
        cut[47] = 0x81;
        assert_eq!(Entry { key: 0, materials: Default::default(), name: name_from(&cut) }.name_str().len(), 46);
    }
}
