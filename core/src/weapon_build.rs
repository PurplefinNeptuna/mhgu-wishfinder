//! Build the weapon step table (`weapon_path::Table` bytes) from the Smithy's own records, with the
//! rules `scripts/generate_weapon_path.py` applies to the dumped files: the same rows, parents and
//! bytes. The plugin feeds it the tables the game has loaded, so rows a mod appends to them (MHGU
//! Definitive Edition 2.0.0 does, at every town load) are steps like any other.
use crate::quest_build::{ArcRecord, ArcTable, Romfs, arc_table, arc_unpack};
use crate::weapon_path::{ARMOR_CLASS, MAGIC, MAX_ITEMS, VERSION};
use alloc::{collections::BTreeMap, format, string::String, vec::Vec};

/// The weapon tables in their file order, 05 absent: `weaponCreateW<table>`, `weaponProcessW<table>`
/// and `weapon<table>BaseData` each come in this order.
pub const TABLES: [u8; 14] = [0, 1, 2, 3, 4, 6, 7, 8, 9, 10, 11, 12, 13, 14];
pub const ARMOR_TYPES: usize = 5;
/// Table entries a build from the game's files reads: create, process and BaseData per weapon table,
/// and one create table per armor type.
pub const ENTRIES: usize = TABLES.len() * 3 + ARMOR_TYPES;

/// One `cWeaponCreateData`: a Create screen row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Create {
    pub level: u16,
    pub number: u16,
    pub items: [(u16, u8); MAX_ITEMS],
}
/// One `cWeaponProcessData`: an upgrade or derive step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Process {
    pub number: u16,
    pub level: u16,
    pub items: [(u16, u8); MAX_ITEMS],
}
/// One `cArmorCreateData`: up to four series numbers sharing one recipe.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ArmorCreate {
    pub numbers: [u16; 4],
    pub items: [(u16, u8); MAX_ITEMS],
}
/// One weapon class's three tables; `derive` holds each `cWeaponNNBaseData` record's five
/// `(mDeriveLv, mDeriveID)` pairs in record order, the record's index being the weapon's number.
#[derive(Default)]
pub struct Weapons {
    pub create: Vec<Create>,
    pub process: Vec<Process>,
    pub derive: Vec<[(u8, u8); 5]>,
}

/// The build stops on what the generator refuses, so a table it would not write never ships.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// A BaseData record derives into a number with no level-1 row.
    Orphan,
    /// One armor number listed twice in one type.
    Twice,
    /// A class with no row at all.
    Empty,
    /// A parent outside one byte, or an item count past a u16.
    Range,
    /// A table entry is not in `arc/facility/blacksmith.arc` or `loc/arc/resident.arc`.
    Missing,
    /// A table entry is not a whole number of its records.
    Damaged,
    /// A zlib stream did not unpack.
    Inflate,
}
impl Error {
    pub const fn message(self) -> &'static str {
        match self {
            Error::Orphan => "a weapon derives into one with no level 1 step",
            Error::Twice => "an armor piece is listed twice",
            Error::Empty => "a smithy table has no rows",
            Error::Range => "a smithy row is out of range",
            Error::Missing => "the game's smithy tables are not in its files",
            Error::Damaged => "a smithy table in the game's files is damaged",
            Error::Inflate => "a smithy table in the game's files did not unpack",
        }
    }
}

/// A row's kind, the last part of its key: the Forge list's create row, or the Upgrade Equipment
/// screen's process row. A level both price has one row of each, the forge first.
const FORGE: u8 = 0;
const UPGRADE: u8 = 1;
/// Rows keyed (number, level from 1, kind): (items summed per item, parent bytes).
type Rows = BTreeMap<(u16, u16, u8), (BTreeMap<u16, u16>, [u8; 3])>;

fn step(items: &[(u16, u8); MAX_ITEMS]) -> Result<BTreeMap<u16, u16>, Error> {
    let mut out = BTreeMap::new();
    for &(item, count) in items {
        if item != 0 && count != 0 {
            let sum: &mut u16 = out.entry(item).or_default();
            *sum = sum.checked_add(count as u16).ok_or(Error::Range)?;
        }
    }
    Ok(out)
}

fn weapon_class(table: u8, w: &Weapons) -> Result<Rows, Error> {
    let mut out = Rows::new();
    for p in &w.process {
        // A row the game gives no materials is a real step the player still performs.
        out.insert((p.number, p.level, UPGRADE), (step(&p.items)?, [0; 3]));
    }
    for c in &w.create {
        // A create row forges its own level directly, level 1 or a later one; the process row of that
        // level stays beside it as the upgrade from the level below.
        let s = step(&c.items)?;
        if !s.is_empty() {
            out.insert((c.number, c.level, FORGE), (s, [0; 3]));
        }
    }
    // The shortest derive the game lists for each number: lowest level, then lowest number.
    let mut best: BTreeMap<u8, (u8, usize)> = BTreeMap::new();
    for (i, pairs) in w.derive.iter().enumerate() {
        for &(level, target) in pairs {
            if level == 0 || target == 0 {
                continue;
            }
            if best.get(&target).is_none_or(|&b| (level, i) < b) {
                best.insert(target, (level, i));
            }
        }
    }
    for (&target, &(level, number)) in &best {
        let forged = out.contains_key(&(target as u16, 1, FORGE));
        if let Some(row) = out.get_mut(&(target as u16, 1, UPGRADE)) {
            match u8::try_from(number) {
                Ok(number) => row.1 = [table, number, level],
                // A parent past one byte cannot be written. Where the Forge list makes level 1 the
                // forge still stands, so the derive is left out (the retain below drops its row)
                // rather than failing a table that loaded tables such as Definitive Edition's feed.
                Err(_) if forged => {}
                Err(_) => return Err(Error::Range),
            }
        } else if !forged {
            // A derive with no process row has no upgrade to price, and the forge is then its only
            // step; with neither, it names a weapon the Smithy does not make.
            return Err(Error::Orphan);
        }
    }
    // Level 1's process row of a number the Forge list prices and nothing derives into is a step no
    // screen offers.
    let forged: Vec<u16> = out.keys().filter(|&&(_, level, kind)| level == 1 && kind == FORGE).map(|k| k.0).collect();
    out.retain(|&(number, level, kind), row| !(kind == UPGRADE && level == 1 && row.1 == [0; 3] && forged.contains(&number)));
    Ok(out)
}

fn armor_class(records: &[ArmorCreate]) -> Result<Rows, Error> {
    let mut out = Rows::new();
    for r in records {
        let s = step(&r.items)?;
        // A record lists up to four series sharing its recipe, such as a blademaster set and its
        // gunner twin, each crafted under its own number.
        for &number in r.numbers.iter().filter(|&&n| n != 0) {
            if out.contains_key(&(number, 1, FORGE)) {
                return Err(Error::Twice);
            }
            if !s.is_empty() {
                out.insert((number, 1, FORGE), (s.clone(), [0; 3]));
            }
        }
    }
    Ok(out)
}

/// The table bytes: the 14 weapon classes in `TABLES` order, then armor types 1..5.
pub fn build(weapons: &[Weapons; 14], armor: &[Vec<ArmorCreate>; ARMOR_TYPES]) -> Result<Vec<u8>, Error> {
    let mut classes: Vec<(u16, Rows)> = Vec::new();
    for (&table, w) in TABLES.iter().zip(weapons) {
        classes.push((table as u16, weapon_class(table, w)?));
    }
    for (t, records) in armor.iter().enumerate() {
        classes.push((ARMOR_CLASS + 1 + t as u16, armor_class(records)?));
    }
    if classes.iter().any(|(_, rows)| rows.is_empty()) {
        return Err(Error::Empty);
    }
    let mut head = Vec::new();
    head.extend_from_slice(MAGIC);
    head.extend_from_slice(&VERSION.to_le_bytes());
    head.extend_from_slice(&(classes.len() as u32).to_le_bytes());
    let mut body = Vec::new();
    let mut index = Vec::new();
    for (table, rows) in &classes {
        let start = 12 + 16 * classes.len() + body.len();
        for (&(number, level, kind), (items, parent)) in rows {
            body.extend_from_slice(&number.to_le_bytes());
            body.extend_from_slice(&(level | if kind == FORGE { 0x8000 } else { 0 }).to_le_bytes());
            body.push(items.len() as u8);
            body.extend_from_slice(parent);
            for (item, count) in items {
                body.extend_from_slice(&item.to_le_bytes());
                body.extend_from_slice(&count.to_le_bytes());
            }
        }
        index.push((*table, rows.len() as u32, start as u32));
    }
    for (table, count, start) in index {
        head.extend_from_slice(&table.to_le_bytes());
        head.extend_from_slice(&[0, 0]);
        head.extend_from_slice(&count.to_le_bytes());
        head.extend_from_slice(&start.to_le_bytes());
        head.extend_from_slice(&[0; 4]);
    }
    head.extend_from_slice(&body);
    Ok(head)
}

/// Where the game loads the Smithy tables from: create, process and armor tables with a town area,
/// the BaseData resident. The loose `nativeNX/table/` copies equal these entries (47 of 47) but are
/// not what the game reads.
pub const SMITHY_ARC: &str = "arc/facility/blacksmith.arc";
pub const RESIDENT_ARC: &str = "loc/arc/resident.arc";

#[derive(Clone, Copy)]
enum Slot {
    Create(usize),
    Process(usize),
    Armor(usize),
    Base(usize),
}

/// One `{f32 version, u32 count}` head and `count` records of `size` bytes (or the size the entry
/// divides into, for BaseData), as `scripts/generate_weapon_path.py` reads them.
fn file_records(d: &[u8], size: Option<usize>) -> Result<Vec<&[u8]>, Error> {
    let count = d.get(4..8).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize).ok_or(Error::Damaged)?;
    // A table of fixed-size records may be empty; BaseData divides its length by its count.
    let size = match size {
        Some(size) => size,
        None if count > 0 => (d.len().saturating_sub(8)) / count,
        None => return Err(Error::Damaged),
    };
    if size < 10 || d.len() != 8 + size * count {
        return Err(Error::Damaged);
    }
    Ok(d[8..].chunks_exact(size).collect())
}
fn u16_at(r: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([r[at], r[at + 1]])
}
/// Four `{u16 item, u8 count}` slots every `stride` bytes from `at`.
fn file_items(r: &[u8], at: usize, stride: usize) -> [(u16, u8); MAX_ITEMS] {
    core::array::from_fn(|k| (u16_at(r, at + k * stride), r[at + k * stride + 2]))
}

/// The step table from the game's own files, a few table entries per step: the same records the
/// game loads, so a mod that ships its own `blacksmith.arc` or `resident.arc` is read too. Rows a mod
/// appends in memory instead are the town-load build's (`build` over the loaded tables).
pub struct FromFiles {
    wanted: Vec<(usize, String, Slot)>,
    tables: [Option<Vec<ArcRecord>>; 2],
    next: usize,
    weapons: [Weapons; 14],
    armor: [Vec<ArmorCreate>; ARMOR_TYPES],
}

impl Default for FromFiles {
    fn default() -> Self {
        let mut wanted = Vec::new();
        for (i, t) in TABLES.iter().enumerate() {
            wanted.push((0, format!("table\\weaponCreateW{t:02}"), Slot::Create(i)));
            wanted.push((0, format!("table\\weaponProcessW{t:02}"), Slot::Process(i)));
            wanted.push((1, format!("table\\weapon{t:02}BaseData"), Slot::Base(i)));
        }
        for p in 0..ARMOR_TYPES {
            wanted.push((0, format!("table\\armorCreateA{p:02}"), Slot::Armor(p)));
        }
        Self { wanted, tables: [None, None], next: 0, weapons: Default::default(), armor: Default::default() }
    }
}

impl FromFiles {
    /// Table entries in all: 14 create, 14 process and 14 BaseData tables, and 5 armor tables.
    pub fn total(&self) -> usize {
        self.wanted.len()
    }
    pub fn done(&self) -> usize {
        self.next
    }

    /// Read up to `budget` table entries. Ok(true) once every one is read.
    pub fn step(&mut self, fs: &mut impl Romfs, budget: usize) -> Result<bool, Error> {
        for _ in 0..budget {
            let Some((archive, name, slot)) = self.wanted.get(self.next).cloned() else { break };
            let path = [SMITHY_ARC, RESIDENT_ARC][archive];
            if self.tables[archive].is_none() {
                match arc_table(fs, path) {
                    ArcTable::Records(records) => self.tables[archive] = Some(records),
                    ArcTable::Absent => return Err(Error::Missing),
                    ArcTable::Malformed => return Err(Error::Damaged),
                }
            }
            let records = self.tables[archive].as_ref().unwrap();
            let record = records.iter().find(|r| r.name == name.as_bytes()).ok_or(Error::Missing)?;
            let data = arc_unpack(fs, path, record).map_err(|_| Error::Inflate)?.ok_or(Error::Damaged)?;
            match slot {
                // File layouts: create 38 bytes {mLv, mNo, ..., four {u16 item, u8 count, u8 key} at +6};
                // process 32 {mNo, mLv, four three-byte {u16 item, u8 count} at +4}; armor 42
                // {four mNo at +0, ..., four {u16, u8, u8} at +10}; BaseData its derive pairs last.
                Slot::Create(i) => {
                    self.weapons[i].create = file_records(&data, Some(38))?
                        .iter()
                        .map(|r| Create { level: u16_at(r, 0), number: u16_at(r, 2), items: file_items(r, 6, 4) })
                        .collect()
                }
                Slot::Process(i) => {
                    self.weapons[i].process = file_records(&data, Some(32))?
                        .iter()
                        .map(|r| Process { number: u16_at(r, 0), level: u16_at(r, 2), items: file_items(r, 4, 3) })
                        .collect()
                }
                Slot::Base(i) => {
                    self.weapons[i].derive = file_records(&data, None)?
                        .iter()
                        .map(|r| {
                            let tail = &r[r.len() - 10..];
                            core::array::from_fn(|k| (tail[k * 2], tail[k * 2 + 1]))
                        })
                        .collect()
                }
                Slot::Armor(p) => {
                    self.armor[p] = file_records(&data, Some(42))?
                        .iter()
                        .map(|r| ArmorCreate { numbers: core::array::from_fn(|k| u16_at(r, k * 2)), items: file_items(r, 10, 4) })
                        .collect()
                }
            }
            self.next += 1;
        }
        Ok(self.next >= self.wanted.len())
    }

    pub fn finish(&self) -> Result<Vec<u8>, Error> {
        build(&self.weapons, &self.armor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weapon_path::Table;

    fn items(list: &[(u16, u8)]) -> [(u16, u8); MAX_ITEMS] {
        let mut out = [(0, 0); MAX_ITEMS];
        out[..list.len()].copy_from_slice(list);
        out
    }
    fn minimal() -> ([Weapons; 14], [Vec<ArmorCreate>; ARMOR_TYPES]) {
        let weapons = core::array::from_fn(|_| Weapons {
            create: Vec::from([Create { level: 1, number: 1, items: items(&[(100, 1)]) }]),
            process: Vec::from([Process { number: 1, level: 1, items: items(&[]) }]),
            derive: Vec::new(),
        });
        let armor = core::array::from_fn(|_| Vec::from([ArmorCreate { numbers: [1, 0, 0, 0], items: items(&[(200, 2)]) }]));
        (weapons, armor)
    }

    #[test]
    fn forge_and_upgrade_rows_both_stay_and_parents_come_from_the_lowest_derive() {
        let (mut weapons, armor) = minimal();
        let w = &mut weapons[6]; // table 07
        w.process = Vec::from([
            Process { number: 1, level: 1, items: items(&[(299, 1)]) },
            Process { number: 1, level: 2, items: items(&[(300, 2), (300, 1)]) },
            Process { number: 2, level: 1, items: items(&[(301, 4)]) },
            Process { number: 1, level: 3, items: items(&[(302, 1)]) },
            Process { number: 3, level: 1, items: items(&[(303, 2)]) },
        ]);
        w.create.push(Create { level: 3, number: 1, items: items(&[(400, 9)]) });
        w.create.push(Create { level: 1, number: 3, items: items(&[(401, 3)]) });
        // Number 0 derives into 2 at level 5, number 1 at level 2: the shorter one wins. Number 1 also
        // derives into 3, which the Forge list makes at level 1 too.
        w.derive = Vec::from([[(5, 2), (0, 0), (0, 0), (0, 0), (0, 0)], [(2, 2), (4, 3), (0, 0), (0, 0), (0, 0)]]);
        let bytes = build(&weapons, &armor).unwrap();
        let t = Table::load(&bytes).unwrap();
        let two = t.step(7, 1, 2).unwrap();
        assert_eq!((two.items[0], two.counts[0], two.crafted), (300, 3, false), "one item summed");
        let three = t.step(7, 1, 3).unwrap();
        assert_eq!((three.items[0], three.crafted), (400, true), "a forge above level 1 is that level's step");
        assert_eq!(t.upgrade(7, 1, 3).unwrap().items[0], 302, "and its upgrade row stays beside it");
        assert!(t.step(7, 1, 1).unwrap().crafted);
        assert_eq!(t.upgrade(7, 1, 1), None, "a level-1 process row nothing derives into is not a step");
        assert_eq!(t.parent(7, 2, 1), Some((7, 1, 2)));
        assert!(t.step(7, 3, 1).unwrap().crafted, "forged at level 1");
        assert_eq!(t.upgrade(7, 3, 1).unwrap().items[0], 303, "or derived");
        assert_eq!(t.parent(7, 3, 1), Some((7, 1, 4)), "the derive keeps its parent");
        assert!(t.step(0x101, 1, 1).unwrap().crafted);
    }

    /// Definitive Edition appends create records on level-1 keys its own process records hold, and
    /// numbers past the base game's: neither may fail the build from its loaded tables.
    #[test]
    fn appended_rows_like_definitive_editions_build() {
        let (mut weapons, armor) = minimal();
        let w = &mut weapons[6]; // table 07
        w.process.push(Process { number: 134, level: 1, items: items(&[(3022, 2)]) });
        w.create.push(Create { level: 1, number: 134, items: items(&[(3021, 5)]) });
        w.process.push(Process { number: 135, level: 1, items: items(&[(3023, 1)]) });
        w.create.push(Create { level: 1, number: 135, items: items(&[(3024, 1)]) });
        // Record 300 derives into 135 at level 2: a parent number no byte holds.
        w.derive = core::iter::repeat_n([(0, 0); 5], 300).collect();
        w.derive.push([(2, 135), (0, 0), (0, 0), (0, 0), (0, 0)]);
        let bytes = build(&weapons, &armor).unwrap();
        let t = Table::load(&bytes).unwrap();
        assert_eq!((t.step(7, 134, 1).unwrap().items[0], t.upgrade(7, 134, 1)), (3021, None), "no derive: the forge alone");
        assert_eq!((t.step(7, 135, 1).unwrap().items[0], t.upgrade(7, 135, 1), t.parent(7, 135, 1)), (3024, None, None));
        // The same derive into a number the Forge list does not make has no other step: refused, as before.
        weapons[6].create.retain(|c| c.number != 135);
        assert_eq!(build(&weapons, &armor).err(), Some(Error::Range));
    }

    #[test]
    fn refuses_what_the_generator_refuses() {
        let (mut weapons, armor) = minimal();
        weapons[0].derive = Vec::from([[(1, 9), (0, 0), (0, 0), (0, 0), (0, 0)]]);
        assert_eq!(build(&weapons, &armor).err(), Some(Error::Orphan));
        let (weapons, mut armor) = minimal();
        armor[2].push(ArmorCreate { numbers: [1, 0, 0, 0], items: items(&[(5, 1)]) });
        assert_eq!(build(&weapons, &armor).err(), Some(Error::Twice));
        let (mut weapons, armor) = minimal();
        weapons[3] = Weapons::default();
        assert_eq!(build(&weapons, &armor).err(), Some(Error::Empty));
    }
}
