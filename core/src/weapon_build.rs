//! Build the weapon step table (`weapon_path::Table` bytes) from the Smithy's own records, with the
//! rules `scripts/generate_weapon_path.py` applies to the dumped files: the same rows, parents and
//! bytes. The plugin feeds it the tables the game has loaded, so rows a mod appends to them (MHGU
//! Definitive Edition 2.0.0 does, at every town load) are steps like any other.
use crate::weapon_path::{ARMOR_CLASS, MAGIC, MAX_ITEMS, VERSION};
use alloc::{collections::BTreeMap, vec::Vec};

/// The weapon tables in their file order, 05 absent: `weaponCreateW<table>`, `weaponProcessW<table>`
/// and `weapon<table>BaseData` each come in this order.
pub const TABLES: [u8; 14] = [0, 1, 2, 3, 4, 6, 7, 8, 9, 10, 11, 12, 13, 14];
pub const ARMOR_TYPES: usize = 5;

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
}
impl Error {
    pub const fn message(self) -> &'static str {
        match self {
            Error::Orphan => "a weapon derives into one with no level 1 step",
            Error::Twice => "an armor piece is listed twice",
            Error::Empty => "a smithy table has no rows",
            Error::Range => "a smithy row is out of range",
        }
    }
}

/// (items summed per item, kind: 0 a create row prices it, 1 a process row, parent bytes).
type Row = (BTreeMap<u16, u16>, u8, [u8; 3]);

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

fn weapon_class(table: u8, w: &Weapons) -> Result<BTreeMap<(u16, u16), Row>, Error> {
    let mut out: BTreeMap<(u16, u16), Row> = BTreeMap::new();
    for p in &w.process {
        // A row the game gives no materials is a real step the player still performs.
        out.insert((p.number, p.level), (step(&p.items)?, 1, [0; 3]));
    }
    let mut crafts: BTreeMap<(u16, u16), BTreeMap<u16, u16>> = BTreeMap::new();
    for c in &w.create {
        let s = step(&c.items)?;
        if !s.is_empty() {
            crafts.insert((c.level, c.number), s);
        }
    }
    for (&(level, number), s) in &crafts {
        // A chain reaches a higher level by its upgrade row; the create row is a shortcut.
        if level == 1 || !out.contains_key(&(number, level)) {
            out.insert((number, level), (s.clone(), 0, [0; 3]));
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
        let row = out.get_mut(&(target as u16, 1)).ok_or(Error::Orphan)?;
        if row.1 == 1 {
            row.2 = [table, u8::try_from(number).map_err(|_| Error::Range)?, level];
        }
    }
    Ok(out)
}

fn armor_class(records: &[ArmorCreate]) -> Result<BTreeMap<(u16, u16), Row>, Error> {
    let mut out: BTreeMap<(u16, u16), Row> = BTreeMap::new();
    for r in records {
        let s = step(&r.items)?;
        // A record lists up to four series sharing its recipe, such as a blademaster set and its
        // gunner twin, each crafted under its own number.
        for &number in r.numbers.iter().filter(|&&n| n != 0) {
            if out.contains_key(&(number, 1)) {
                return Err(Error::Twice);
            }
            if !s.is_empty() {
                out.insert((number, 1), (s.clone(), 0, [0; 3]));
            }
        }
    }
    Ok(out)
}

/// The table bytes: the 14 weapon classes in `TABLES` order, then armor types 1..5.
pub fn build(weapons: &[Weapons; 14], armor: &[Vec<ArmorCreate>; ARMOR_TYPES]) -> Result<Vec<u8>, Error> {
    let mut classes: Vec<(u16, BTreeMap<(u16, u16), Row>)> = Vec::new();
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
        for (&(number, level), (items, kind, parent)) in rows {
            body.extend_from_slice(&number.to_le_bytes());
            body.extend_from_slice(&(level | if *kind == 0 { 0x8000 } else { 0 }).to_le_bytes());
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
    fn create_rows_price_level_one_and_parents_come_from_the_lowest_derive() {
        let (mut weapons, armor) = minimal();
        let w = &mut weapons[6]; // table 07
        w.process = Vec::from([
            Process { number: 1, level: 2, items: items(&[(300, 2), (300, 1)]) },
            Process { number: 2, level: 1, items: items(&[(301, 4)]) },
            Process { number: 1, level: 3, items: items(&[(302, 1)]) },
        ]);
        w.create.push(Create { level: 3, number: 1, items: items(&[(400, 9)]) });
        // Number 0 derives into 2 at level 5, number 1 at level 2: the shorter one wins.
        w.derive = Vec::from([[(5, 2), (0, 0), (0, 0), (0, 0), (0, 0)], [(2, 2), (0, 0), (0, 0), (0, 0), (0, 0)]]);
        let bytes = build(&weapons, &armor).unwrap();
        let t = Table::load(&bytes).unwrap();
        let two = t.step(7, 1, 2).unwrap();
        assert_eq!((two.items[0], two.counts[0], two.crafted), (300, 3, false), "one item summed");
        assert!(!t.step(7, 1, 3).unwrap().crafted, "a process row keeps a level above 1");
        assert!(t.step(7, 1, 1).unwrap().crafted);
        assert_eq!(t.parent(7, 2, 1), Some((7, 1, 2)));
        assert!(t.step(0x101, 1, 1).unwrap().crafted);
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
