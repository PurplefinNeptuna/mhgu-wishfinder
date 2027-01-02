//! Build the weapon step table (`weapon_path::Table` bytes) from the Smithy's own records, with the
//! rules `scripts/generate_weapon_path.py` applies to the dumped files: the same rows, parents and
//! bytes. The plugin feeds it the tables the game has loaded, so rows a mod appends to them (MHGU
//! Definitive Edition 2.0.0 does, at every town load) are steps like any other.
use crate::quest_build::{ArcRecord, ArcTable, Romfs, arc_table, arc_unpack};
use crate::material_types::Costs;
use crate::store::{KIND_CRAFT, KIND_UPGRADE};
use crate::weapon_path::{ARMOR_CLASS, MAGIC, MAX_ITEMS, VERSION};
use alloc::{collections::BTreeMap, format, string::String, vec::Vec};

/// The weapon tables in their file order, 05 absent: `weaponCreateW<table>`, `weaponProcessW<table>`
/// and `weapon<table>BaseData` each come in this order.
pub const TABLES: [u8; 14] = [0, 1, 2, 3, 4, 6, 7, 8, 9, 10, 11, 12, 13, 14];
/// The tables of weapon types a mod adds, equipment types 25 to 31: umhguex's hooks on the game's lookups answer these.
pub const ADDED_TABLES: core::ops::RangeInclusive<u8> = 18..=24;
pub const ARMOR_TYPES: usize = 5;
/// Table entries a build from the game's files reads: create, process and BaseData per weapon table,
/// one create table per armor type and the armor upgrade table.
pub const ENTRIES: usize = TABLES.len() * 3 + ARMOR_TYPES + 1;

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
/// Derives a build left out, so the plugin can log them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Skipped {
    /// The parent's number does not fit the table's byte, and the Forge list still makes the weapon.
    pub wide_parents: usize,
    /// The derive led back to its own weapon.
    pub loops: usize,
    /// Added weapon types whose tables the rules above refuse.
    pub types: usize,
}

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

fn weapon_class(table: u8, w: &Weapons, skipped: &mut Skipped) -> Result<Rows, Error> {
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
                Err(_) if forged => skipped.wide_parents += 1,
                Err(_) => return Err(Error::Range),
            }
        } else if !forged {
            // A derive with no process row has no upgrade to price, and the forge is then its only
            // step; with neither, it names a weapon the Smithy does not make.
            return Err(Error::Orphan);
        }
    }
    // A derive that leads back to its own weapon would send a chain round for ever, so it is left out.
    let derived: Vec<u16> = out.keys().filter(|k| k.1 == 1 && k.2 == UPGRADE).map(|k| k.0).collect();
    for &start in &derived {
        let parent_of = |n: u16| {
            let parent = out.get(&(n, 1, UPGRADE)).map(|row| row.1);
            parent.filter(|p| *p != [0; 3]).map(|p| u16::from(p[1]))
        };
        let mut at = start;
        let mut looped = false;
        for _ in 0..derived.len() {
            let Some(parent) = parent_of(at) else { break };
            looped = parent == start;
            if looped {
                break;
            }
            at = parent;
        }
        if let Some(row) = out.get_mut(&(start, 1, UPGRADE)).filter(|_| looped) {
            row.1 = [0; 3];
            skipped.loops += 1;
        }
    }
    // Level 1's process row of a number the Forge list prices and nothing derives into is a step no
    // screen offers.
    let forged: Vec<u16> = out.keys().filter(|&&(_, level, kind)| level == 1 && kind == FORGE).map(|k| k.0).collect();
    out.retain(|&(number, level, kind), row| {
        !(kind == UPGRADE && level == 1 && row.1 == [0; 3] && forged.contains(&number))
    });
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

/// The table bytes: the 14 weapon classes in `TABLES` order and any `ADDED_TABLES` classes after them, then armor types
/// 1..5. Also what was left out.
pub fn build(
    weapons: &[Weapons],
    armor: &[Vec<ArmorCreate>; ARMOR_TYPES],
) -> Result<(Vec<u8>, Skipped), Error> {
    let mut classes: Vec<(u16, Rows)> = Vec::new();
    let mut skipped = Skipped::default();
    for (table, w) in TABLES.into_iter().chain(ADDED_TABLES).zip(weapons) {
        match weapon_class(table, w, &mut skipped) {
            // Most of the added types have no weapon.
            Ok(rows) if rows.is_empty() && ADDED_TABLES.contains(&table) => {}
            // A mod's odd row costs its own type, never the game's.
            Err(_) if ADDED_TABLES.contains(&table) => skipped.types += 1,
            rows => classes.push((table as u16, rows?)),
        }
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
    Ok((head, skipped))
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
    ArmorProcess,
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
    /// The material types the recipes ask for, beside the step table, which holds materials only.
    costs: Costs,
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
        wanted.push((0, String::from("table\\armorProcessA00"), Slot::ArmorProcess));
        Self {
            wanted,
            tables: [None, None],
            next: 0,
            weapons: Default::default(),
            armor: Default::default(),
            costs: Costs::default(),
        }
    }
}

impl FromFiles {
    /// Table entries in all: 14 create, 14 process and 14 BaseData tables, 5 armor create and 1 armor process table.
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
                // {four mNo at +0, ..., four {u16, u8, u8} at +10}; armor process 38 {four mNo at +0, mLv at +8};
                // BaseData its derive pairs last. mCategory (the type) and mRank (its points) follow the items.
                Slot::Create(i) => {
                    let rows = file_records(&data, Some(38))?;
                    let category = TABLES[i] as u16 + 7;
                    for r in &rows {
                        let cost = (u16_at(r, 22), u16_at(r, 24));
                        self.costs.add(KIND_CRAFT, category, u16_at(r, 2), u16_at(r, 0), cost);
                    }
                    self.weapons[i].create = rows
                        .iter()
                        .map(|r| Create { level: u16_at(r, 0), number: u16_at(r, 2), items: file_items(r, 6, 4) })
                        .collect()
                }
                Slot::Process(i) => {
                    let rows = file_records(&data, Some(32))?;
                    let category = TABLES[i] as u16 + 7;
                    for r in &rows {
                        let cost = (u16_at(r, 16), u16_at(r, 18));
                        self.costs.add(KIND_UPGRADE, category, u16_at(r, 0), u16_at(r, 2), cost);
                    }
                    self.weapons[i].process = rows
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
                    let rows = file_records(&data, Some(42))?;
                    for r in &rows {
                        for k in 0..4 {
                            let cost = (u16_at(r, 26), u16_at(r, 28));
                            self.costs.add(KIND_CRAFT, p as u16 + 1, u16_at(r, k * 2), 1, cost);
                        }
                    }
                    self.armor[p] = rows
                        .iter()
                        .map(|r| ArmorCreate {
                            numbers: core::array::from_fn(|k| u16_at(r, k * 2)),
                            items: file_items(r, 10, 4),
                        })
                        .collect()
                }
                Slot::ArmorProcess => {
                    for r in file_records(&data, Some(38))? {
                        for k in 0..4 {
                            let cost = (u16_at(r, 22), u16_at(r, 24));
                            self.costs.add(KIND_UPGRADE, 0, u16_at(r, k * 2), u16_at(r, 8), cost);
                        }
                    }
                }
            }
            self.next += 1;
        }
        Ok(self.next >= self.wanted.len())
    }

    /// The step table, the derives left out and the material types.
    pub fn finish(&mut self) -> Result<(Vec<u8>, Skipped, Costs), Error> {
        let (bytes, skipped) = build(&self.weapons, &self.armor)?;
        self.costs.sort();
        Ok((bytes, skipped, core::mem::take(&mut self.costs)))
    }
}
