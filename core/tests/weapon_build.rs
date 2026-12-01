//! Tests for `wishfinder_core::weapon_build`.
use wishfinder_core::weapon_build::*;
use wishfinder_core::weapon_path::Table;
use wishfinder_core::weapon_path::{ARMOR_CLASS, MAGIC, MAX_ITEMS, VERSION};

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
