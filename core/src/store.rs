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
/// An Insect Glaive's kinsect level-up: category 0x14 (type 20), the kinsect's ID, its target level from 0.
pub const KIND_KINSECT: u8 = 3;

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
    /// A kinsect level-up's glaive: its equipment-box slot plus 1, 0 for none (any other entry, or one listed
    /// before the glaive was kept).
    pub glaive: u16,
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
    /// Listed, and a chain target still needs it, so it stays.
    Kept,
}

/// Which listed steps a chain target needs: `reaches(target, key)` is true when `key` is a step on
/// the way to `target`, the target itself excluded. WishFinder answers it from `weaponPath.bin`.
pub trait Chains {
    fn reaches(&self, target: u32, key: u32) -> bool;
}
/// No weapon table: no entry is part of a chain.
impl Chains for () {
    fn reaches(&self, _: u32, _: u32) -> bool {
        false
    }
}
impl<C: Chains> Chains for Option<&C> {
    fn reaches(&self, target: u32, key: u32) -> bool {
        self.is_some_and(|chains| chains.reaches(target, key))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Need {
    pub item: u16,
    pub count: u16,
}

#[derive(Default)]
pub struct Store {
    pub entries: Vec<Entry>,
    /// The player's entries marked as chain targets, each one listed. Saved beside the entries.
    pub targets: Vec<u32>,
    /// Entries the player listed on their own, each one listed: a chain leaving never takes them. Saved beside the
    /// entries; an older file has none, so its entries all go with the chains that reach them, as they did.
    pub own: Vec<u32>,
    /// Entries a plugin added since the requests last went quiet; `settle` decides which are the player's own.
    pub fresh: Vec<u32>,
}
impl Store {
    pub fn own(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|e| e.owner == OWN)
    }
    pub fn contains(&self, key: u32) -> bool {
        self.own().any(|e| e.key == key)
    }
    /// Adds one of the player's own entries, or withdraws it when it is listed.
    pub fn toggle(&mut self, chains: &impl Chains, mut entry: Entry) -> Toggle {
        entry.owner = OWN;
        if self.contains(entry.key) {
            if self.withdraw(chains, entry.key) { Toggle::Removed } else { Toggle::Kept }
        } else if self.own().count() >= MAX_ENTRIES {
            Toggle::Full
        } else {
            self.own.push(entry.key);
            self.entries.push(entry);
            Toggle::Added
        }
    }
    /// The listed entry for the same weapon level by the other route: kind 0 (forged) for kind 1
    /// (upgraded) and the reverse. A weapon level is listed once, by one route.
    pub fn twin(&self, key: u32) -> Option<u32> {
        let twin = key ^ 1 << 30;
        (key >> 30 <= 1 && crate::api::weapon_category(key >> 16 & 0xff) && self.contains(twin)).then_some(twin)
    }
    /// Adds one of the player's own entries unless its key is listed, its weapon level is listed by
    /// the other route (the route listed first stays), or the list is full.
    pub fn add(&mut self, mut entry: Entry) -> bool {
        entry.owner = OWN;
        if self.contains(entry.key) || self.twin(entry.key).is_some() || self.own().count() >= MAX_ENTRIES {
            return false;
        }
        self.fresh.push(entry.key);
        self.entries.push(entry);
        true
    }
    /// After a quiet moment, every fresh entry no chain target reaches is the player's own: a plugin's single add
    /// (an armor piece, one level). A chain's steps arrive with their target and stay the chain's.
    pub fn settle(&mut self, chains: &impl Chains) {
        for key in core::mem::take(&mut self.fresh) {
            let chained = self.targets.iter().any(|&t| t == key || chains.reaches(t, key));
            if self.contains(key) && !chained && !self.own.contains(&key) {
                self.own.push(key);
            }
        }
    }
    /// Removes one of the player's own entries whatever needs it, as a finished craft does; a
    /// plugin's entries change only by sync.
    pub fn remove(&mut self, key: u32) -> bool {
        match self.entries.iter().position(|e| e.owner == OWN && e.key == key) {
            Some(index) => {
                self.entries.remove(index);
                self.targets.retain(|&t| t != key);
                self.own.retain(|&t| t != key);
                true
            }
            None => false,
        }
    }
    /// Lists `entry` as a chain target, the level the player picked: it takes its weapon level's place
    /// from an entry listed by the other route, and when that entry was a target, the steps only its
    /// chain needed leave with it. True when the list changed.
    pub fn place_target(&mut self, chains: &impl Chains, entry: Entry) -> bool {
        let replaced = self.twin(entry.key);
        let was_target = replaced.is_some_and(|twin| self.targets.contains(&twin));
        if let Some(twin) = replaced {
            self.remove(twin);
        }
        let added = self.add(entry);
        let marked = self.target(entry.key);
        if let (Some(twin), true) = (replaced, was_target) {
            self.drop_steps(chains, twin);
        }
        replaced.is_some() | added | marked
    }
    /// Marks a listed entry as a chain target. False when it is not listed or already one.
    pub fn target(&mut self, key: u32) -> bool {
        if !self.contains(key) || self.targets.contains(&key) {
            return false;
        }
        self.targets.push(key);
        true
    }
    /// The chain target that still needs `key`, if any.
    pub fn needed_by(&self, chains: &impl Chains, key: u32) -> Option<u32> {
        self.targets.iter().copied().find(|&target| target != key && chains.reaches(target, key))
    }
    /// The player taking an entry off: refused while a chain target needs it. A target takes with it
    /// every step of its chain that is not a target itself, not listed on its own and that no other target needs.
    pub fn withdraw(&mut self, chains: &impl Chains, key: u32) -> bool {
        if !self.contains(key) || self.needed_by(chains, key).is_some() {
            return false;
        }
        let was_target = self.targets.contains(&key);
        self.remove(key);
        if was_target {
            self.drop_steps(chains, key);
        }
        true
    }
    /// After target `key` left: every step of its chain that is not a target itself, not listed on
    /// its own and that no other target needs.
    fn drop_steps(&mut self, chains: &impl Chains, key: u32) {
        let steps: Vec<u32> = self
            .own()
            .map(|e| e.key)
            .filter(|&k| {
                chains.reaches(key, k) && !self.targets.contains(&k) && !self.own.contains(&k) && self.needed_by(chains, k).is_none()
            })
            .collect();
        for step in steps {
            self.remove(step);
        }
    }
    /// The player taking a whole chain off from one of its entries: the entry's own chain when it is a target, else
    /// the target that needs it, withdrawn with its steps as `withdraw` takes them. False when no chain has it.
    pub fn withdraw_chain(&mut self, chains: &impl Chains, key: u32) -> bool {
        let target = if self.targets.contains(&key) { Some(key) } else { self.needed_by(chains, key) };
        target.is_some_and(|target| self.withdraw(chains, target))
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
        glaive: 0,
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
        assert_eq!(store.toggle(&(), entry(1, &[(10, 1)], "a")), Toggle::Added);
        assert_eq!(store.toggle(&(), entry(1, &[(10, 1)], "a")), Toggle::Removed);
        for i in 0..MAX_ENTRIES as u32 {
            assert_eq!(store.toggle(&(), entry(i, &[], "x")), Toggle::Added);
        }
        assert_eq!(store.toggle(&(), entry(9999, &[], "y")), Toggle::Full);
        assert_eq!(store.toggle(&(), entry(0, &[], "x")), Toggle::Removed);
    }
    /// Keys 1..=3 lead to 3 and 4 is a step of 3 too; 11 leads to 12; 20 leads to 21 through 3.
    struct Lines;
    impl Chains for Lines {
        fn reaches(&self, target: u32, key: u32) -> bool {
            match target {
                3 => matches!(key, 1 | 2 | 4),
                12 => key == 11,
                21 => matches!(key, 1 | 2 | 3 | 20),
                _ => false,
            }
        }
    }
    #[test]
    fn a_chain_target_keeps_its_steps_and_takes_them_when_it_goes() {
        let mut store = Store::default();
        for key in [1, 2, 3, 4, 11, 12] {
            assert!(store.add(entry(key, &[], "x")));
        }
        assert!(store.target(3) && !store.target(3) && !store.target(99), "listed once, unlisted never");
        assert!(store.target(12));
        assert_eq!(store.needed_by(&Lines, 2), Some(3));
        assert_eq!(store.needed_by(&Lines, 3), None, "a target does not need itself");
        assert!(!store.withdraw(&Lines, 2), "a step its target still needs");
        assert_eq!(store.toggle(&Lines, entry(1, &[], "x")), Toggle::Kept);
        assert!(store.contains(1) && store.contains(2));
        // Removing the target takes 1, 2 and 4 with it and leaves the other chain alone.
        assert_eq!(store.toggle(&Lines, entry(3, &[], "x")), Toggle::Removed);
        let keys: Vec<u32> = store.own().map(|e| e.key).collect();
        assert_eq!(keys, [11, 12]);
        assert_eq!(store.targets, [12]);
        // A finished step leaves whatever needed it; a finished target drops its mark.
        assert!(store.remove(11) && store.remove(12) && store.targets.is_empty());
    }
    #[test]
    fn a_chain_goes_whole_from_any_of_its_entries() {
        let mut store = Store::default();
        for key in [1, 2, 3, 4, 11, 12] {
            assert!(store.add(entry(key, &[], "x")));
        }
        assert!(store.target(3) && store.target(12));
        // From a step: its target and every step go; the other chain stays.
        assert!(store.withdraw_chain(&Lines, 2));
        assert_eq!(store.own().map(|e| e.key).collect::<Vec<u32>>(), [11, 12]);
        // From the target itself, and nothing for an entry in no chain.
        assert!(store.withdraw_chain(&Lines, 12) && store.own().next().is_none());
        assert!(store.add(entry(5, &[], "x")) && !store.withdraw_chain(&Lines, 5) && store.contains(5));
    }
    #[test]
    fn a_target_inside_another_chain_stays_with_its_own_steps() {
        let mut store = Store::default();
        for key in [1, 2, 3, 20, 21] {
            store.add(entry(key, &[], "x"));
        }
        store.target(3);
        store.target(21);
        assert!(!store.withdraw(&Lines, 3), "3 is a step of 21");
        assert!(store.withdraw(&Lines, 21));
        let keys: Vec<u32> = store.own().map(|e| e.key).collect();
        assert_eq!(keys, [1, 2, 3], "20 goes; 3 is a target and keeps 1 and 2");
        assert!(!store.withdraw(&Lines, 1) && store.withdraw(&Lines, 3) && store.own().count() == 0);
        assert!(!store.withdraw(&(), 3), "an unlisted key");
    }
    fn owned(owner: u32, key: u32, item: u16) -> Entry {
        Entry { owner, ..entry(key, &[(item, 1)], "p") }
    }
    #[test]
    fn sync_replaces_one_owners_entries_and_leaves_the_rest() {
        let mut store = Store::default();
        store.toggle(&(), entry(5, &[(10, 1)], "mine"));
        assert!(store.sync(7, &[owned(0, 5, 20), owned(0, 6, 21), owned(0, 6, 22)]));
        assert_eq!(store.entries.len(), 3, "the repeated key 6 is dropped");
        assert!(store.entries[1..].iter().all(|e| e.owner == 7));
        assert!(!store.sync(7, &[owned(0, 5, 20), owned(0, 6, 21)]), "same list, no change");
        assert!(store.sync(8, &[owned(0, 5, 30)]));
        assert!(store.sync(7, &[owned(0, 9, 23)]));
        let keys: Vec<_> = store.entries.iter().map(|e| (e.owner, e.key)).collect();
        assert_eq!(keys, [(OWN, 5), (8, 5), (7, 9)]);
        // A plugin's key never toggles or removes the player's entry, nor the reverse.
        assert_eq!(store.toggle(&(), entry(9, &[], "x")), Toggle::Added);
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
            store.toggle(&(), entry(i, &[], "x"));
        }
        let many: Vec<Entry> = (0..MAX_EXTERNAL as u32 + 9).map(|i| owned(0, i, 1)).collect();
        assert!(store.sync(1, &many[..40]));
        assert!(store.sync(2, &many));
        assert_eq!(store.entries.iter().filter(|e| e.owner == 2).count(), MAX_EXTERNAL - 40);
        assert_eq!(store.toggle(&(), entry(999, &[], "y")), Toggle::Full);
        assert_eq!(store.needs(), [Need { item: 1, count: MAX_EXTERNAL as u16 }]);
    }
    #[test]
    fn needs_add_up_across_entries_and_skip_blanks() {
        let mut store = Store::default();
        store.toggle(&(), entry(1, &[(1300, 5), (537, 5), (0, 3)], "tower"));
        store.toggle(&(), entry(2, &[(537, 250), (1303, 0)], "other"));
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
        assert_eq!(Entry { key: 0, owner: OWN, materials: Default::default(), name: name_from(b"a\nb"), glaive: 0 }.name_str(), "a");
        let long = [b'x'; 90];
        assert_eq!(Entry { key: 0, owner: OWN, materials: Default::default(), name: name_from(&long), glaive: 0 }.name_str().len(), NAME_BYTES - 1);
        let mut cut = [b'x'; 60];
        cut[46] = 0xe3;
        cut[47] = 0x81;
        assert_eq!(Entry { key: 0, owner: OWN, materials: Default::default(), name: name_from(&cut), glaive: 0 }.name_str().len(), 46);
    }
}
