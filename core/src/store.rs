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
    (kind as u32 & 3) << 30 | (level as u32 & 0x3f) << 24 | (category as u32 & 0xff) << 16 | number as u32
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
        let len = self.name.iter().position(|&b| b == 0).unwrap_or(NAME_BYTES);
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
                chains.reaches(key, k)
                    && !self.targets.contains(&k)
                    && !self.own.contains(&k)
                    && self.needed_by(chains, k).is_none()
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
                Err(i) if needs.len() < MAX_NEEDS => {
                    needs.insert(i, Need { item: material.item, count: material.count as u16 })
                }
                Err(_) => {}
            }
        }
        needs
    }
}
