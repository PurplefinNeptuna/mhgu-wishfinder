//! Tests for `wishfinder_core::weapon_build`.
use wishfinder_core::weapon_build::*;
use wishfinder_core::weapon_path::Table;
use wishfinder_core::store::{Chains, key};
use wishfinder_core::weapon_path::MAX_ITEMS;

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
    let (bytes, _) = build(&weapons, &armor).unwrap();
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
    let (bytes, skipped) = build(&weapons, &armor).unwrap();
    let counted = Skipped { wide_parents: 1, ..Skipped::default() };
    assert_eq!(skipped, counted, "the left-out derive is counted for the log");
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

/// One-level weapons, each derived from the one before (Definitive Edition's lines): number 1 is forged and 2..=10
/// derive in turn. A chain reaches back through all nine derives, however long the line.
#[test]
fn a_chain_follows_every_derive_back_to_the_forged_weapon() {
    let (mut weapons, armor) = minimal();
    let w = &mut weapons[6];
    w.process = (1..=10).map(|n| Process { number: n, level: 1, items: items(&[(300 + n, 1)]) }).collect();
    let none = [(0, 0); 5];
    let into = |n: u8| [(1, n + 1), (0, 0), (0, 0), (0, 0), (0, 0)];
    w.derive = (0..10).map(|n| if n == 0 { none } else { into(n) }).collect();
    let (bytes, skipped) = build(&weapons, &armor).unwrap();
    assert_eq!(skipped, Skipped::default());
    let t = Table::load(&bytes).unwrap();
    let target = key(1, 14, 10, 0);
    assert!((2..10).all(|n| t.reaches(target, key(1, 14, n, 0))), "every weapon on the way");
    assert!(t.reaches(target, key(0, 14, 1, 0)), "and the forged weapon it starts from");
}

/// Numbers 2 and 3 derive into each other. The derive that closes the loop is left out and counted.
#[test]
fn a_derive_loop_is_broken_and_counted() {
    let (mut weapons, armor) = minimal();
    let w = &mut weapons[6];
    w.process.push(Process { number: 2, level: 1, items: items(&[(302, 1)]) });
    w.process.push(Process { number: 3, level: 1, items: items(&[(303, 1)]) });
    let none = [(0, 0); 5];
    let into = |n: u8| [(1, n), (0, 0), (0, 0), (0, 0), (0, 0)];
    w.derive = Vec::from([none, none, into(3), into(2)]);
    let (bytes, skipped) = build(&weapons, &armor).unwrap();
    assert_eq!(skipped, Skipped { loops: 1, ..Skipped::default() });
    let t = Table::load(&bytes).unwrap();
    assert_eq!((t.parent(7, 2, 1), t.parent(7, 3, 1)), (None, Some((7, 2, 1))));
}

/// umhguex's two weapon types follow the game's 14 as types 25 and 26, and a type it does not fill is left out. A
/// refused one costs only itself.
#[test]
fn an_added_weapon_type_has_its_own_chains() {
    let (weapons, armor) = minimal();
    let mut weapons = Vec::from(weapons);
    let none = [(0, 0); 5];
    weapons.push(Weapons {
        create: Vec::from([Create { level: 1, number: 1, items: items(&[(100, 1)]) }]),
        process: (1..=2).map(|n| Process { number: n, level: 1, items: items(&[(300 + n, 1)]) }).collect(),
        derive: Vec::from([none, [(1, 2), (0, 0), (0, 0), (0, 0), (0, 0)]]),
    });
    weapons.push(Weapons { derive: Vec::from([[(1, 9), (0, 0), (0, 0), (0, 0), (0, 0)]]), ..Weapons::default() });
    weapons.push(Weapons::default());
    let (bytes, skipped) = build(&weapons, &armor).unwrap();
    assert_eq!(skipped, Skipped { types: 1, ..Skipped::default() });
    let t = Table::load(&bytes).unwrap();
    assert_eq!((t.len(), t.parent(18, 2, 1)), (20, Some((18, 1, 1))));
    assert!(t.reaches(key(1, 25, 2, 0), key(0, 25, 1, 0)), "a wishlist chain on the new type");
}
