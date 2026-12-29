//! The wishlist and the material totals it adds up to.
use alloc::vec::Vec;

/// Owner of the player's own entries; any other value is a plugin's tag.
pub const OWN: u32 = 0;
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
    /// The material type its recipe asks for: `material_types::TYPE | number` and the points, empty for none.
    pub mtype: Material,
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
    /// Listed, and a chain target still needs it, so it stays.
    Kept,
}

/// One weapon line's levels a chain passes through, `low` to `high`, counted from 1 as the tables do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub category: u16,
    pub number: u16,
    pub low: u16,
    pub high: u16,
}
impl Span {
    /// Whether `key` is a craft or an upgrade to one of these levels.
    fn has(&self, key: u32) -> bool {
        let level = (key >> 24 & 0x3f) as u16 + 1;
        key >> 30 <= 1
            && (key >> 16 & 0xff) as u16 == self.category
            && key as u16 == self.number
            && (self.low..=self.high).contains(&level)
    }
}

/// The steps on the way to a chain target. WishFinder answers from its weapon step table.
pub trait Chains {
    /// The steps on the way to `target`, the target itself excluded. Each call walks the table, so code that asks
    /// about many keys keeps the answer.
    fn steps(&self, target: u32) -> Vec<Span>;
    fn reaches(&self, target: u32, key: u32) -> bool {
        self.steps(target).iter().any(|span| span.has(key))
    }
}
/// No weapon table: no entry is part of a chain.
impl Chains for () {
    fn steps(&self, _: u32) -> Vec<Span> {
        Vec::new()
    }
}
impl<C: Chains> Chains for Option<&C> {
    fn steps(&self, target: u32) -> Vec<Span> {
        self.map_or(Vec::new(), |chains| chains.steps(target))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Need {
    pub item: u16,
    pub count: u32,
}
/// Each item's and each material type's total over `entries`, sorted by ID, so the types come last.
fn totals<'a>(entries: impl Iterator<Item = &'a Entry>) -> Vec<Need> {
    let mut needs: Vec<Need> = Vec::new();
    for material in entries.flat_map(|e| e.materials.iter().chain([&e.mtype])) {
        if material.item == 0 || material.count == 0 {
            continue;
        }
        match needs.binary_search_by_key(&material.item, |n| n.item) {
            Ok(i) => needs[i].count += material.count as u32,
            Err(i) => needs.insert(i, Need { item: material.item, count: material.count as u32 }),
        }
    }
    needs
}

/// The first of `targets` that needs `key` made before it.
fn needing(targets: &[(u32, Vec<Span>)], key: u32) -> Option<u32> {
    targets.iter().find(|(target, steps)| *target != key && steps.iter().any(|s| s.has(key))).map(|&(target, _)| target)
}

/// One of the player's entries among the rest of the list.
#[derive(Debug, PartialEq, Eq)]
pub struct Place {
    /// The first chain target that still needs it.
    pub needed_by: Option<u32>,
    /// A listed step of its chain has to be made first.
    pub waits: bool,
    /// A step a target needs, or a target with a listed step.
    pub chained: bool,
    /// Its materials together with those of every listed step that has to be made first.
    pub totals: Vec<Need>,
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
    /// the other route (the route listed first stays).
    pub fn add(&mut self, mut entry: Entry) -> bool {
        entry.owner = OWN;
        if self.contains(entry.key) || self.twin(entry.key).is_some() {
            return false;
        }
        self.fresh.push(entry.key);
        self.entries.push(entry);
        true
    }
    /// After a quiet moment, every fresh entry no chain target reaches is the player's own: a plugin's single add
    /// (an armor piece, one level). A chain's steps arrive with their target and stay the chain's.
    pub fn settle(&mut self, chains: &impl Chains) {
        let targets = self.target_steps(chains);
        for key in core::mem::take(&mut self.fresh) {
            let chained = self.targets.contains(&key) || needing(&targets, key).is_some();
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
        let (chain, targets) = (chains.steps(key), self.target_steps(chains));
        let steps: Vec<u32> = self
            .own()
            .map(|e| e.key)
            .filter(|&k| {
                chain.iter().any(|span| span.has(k))
                    && !self.targets.contains(&k)
                    && !self.own.contains(&k)
                    && needing(&targets, k).is_none()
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
    /// Replaces everything `owner` listed with `list`, in order, dropping repeated keys. True when the list changed.
    pub fn sync(&mut self, owner: u32, list: &[Entry]) -> bool {
        if owner == OWN {
            return false;
        }
        let mut new: Vec<Entry> = Vec::new();
        for entry in list {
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
    /// Total per item and material type across every entry, sorted by ID.
    pub fn needs(&self) -> Vec<Need> {
        totals(self.entries.iter())
    }
    /// Each target with its steps.
    fn target_steps(&self, chains: &impl Chains) -> Vec<(u32, Vec<Span>)> {
        self.targets.iter().map(|&target| (target, chains.steps(target))).collect()
    }
    /// Every own entry's place, in list order. It walks each entry's chain once.
    pub fn places(&self, chains: &impl Chains) -> Vec<Place> {
        let targets = self.target_steps(chains);
        self.own()
            .map(|entry| {
                let steps = chains.steps(entry.key);
                let first = |e: &&Entry| e.key != entry.key && steps.iter().any(|span| span.has(e.key));
                let waits = self.own().any(|e| first(&e));
                let needed_by = needing(&targets, entry.key);
                Place {
                    needed_by,
                    waits,
                    chained: needed_by.is_some() || waits && self.targets.contains(&entry.key),
                    totals: totals(core::iter::once(entry).chain(self.own().filter(first))),
                }
            })
            .collect()
    }
}
