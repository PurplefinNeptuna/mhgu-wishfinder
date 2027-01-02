//! The weapon step table reader: chains, upgrade rows, forge steps and refusals of damaged tables.
use wishfinder_core::text::{self, List, Settings};
use wishfinder_core::weapon_path::*;
use wishfinder_core::store::{Chains, Entry, Material, OWN, Store, key, name_from};

fn entry(key: u32, materials: &[(u16, u8)], name: &str) -> Entry {
    let mut out = [Material::default(); 4];
    for (slot, &(item, count)) in out.iter_mut().zip(materials) {
        *slot = Material { item, count };
    }
    Entry { key, owner: OWN, materials: out, mtype: Material::default(), name: name_from(name.as_bytes()), glaive: 0 }
}

/// The list round trip through the file, in the second slot.
fn reload(entries: &[Entry], targets: &[u32], own: &[u32]) -> Store {
    let list = List { entries: entries.to_vec(), targets: targets.to_vec(), own: own.to_vec() };
    let (_, lists) = text::parse(&text::format(&Settings::DEFAULT, &[List::default(), list, List::default()]));
    let [_, List { entries, targets, own }, _] = lists;
    Store { entries, targets, own, ..Store::default() }
}
#[test]
fn a_chain_reaches_down_its_line_and_into_the_line_it_derives_from() {
    let bytes = table();
    let t = Table::load(&bytes).unwrap();
    // Table 7 is equipment type 14. Number 6 level 1 derives from number 1 at level 3.
    let target = key(1, 14, 6, 1);
    assert!(t.reaches(target, key(1, 14, 6, 0)), "its own level 1");
    assert!(!t.reaches(target, target), "not the target itself");
    assert!(!t.reaches(target, key(1, 14, 6, 2)), "a level above it");
    assert!(t.reaches(target, key(1, 14, 1, 2)) && t.reaches(target, key(0, 14, 1, 0)), "the parent up to level 3");
    assert!(!t.reaches(target, key(1, 14, 1, 3)), "the parent above the derive");
    assert!(!t.reaches(key(0, 14, 7, 0), key(1, 14, 1, 0)), "a number with no parent");
    assert!(!t.reaches(key(2, 14, 6, 1), key(1, 14, 6, 0)), "a decoration key");
    assert!(!t.reaches(target, key(1, 15, 6, 0)), "another weapon type");
}
/// The tester's case over the real `reaches`: chain A..E is number 1 levels 1..5; chain F..G is number 6, whose
/// level 1 derives from number 1 level 3 (C). Both are queued as the KatSmithy bridge queues a chain: every step
/// added, then the last one marked as a target. Each assertion is the behaviour the player should get.
#[test]
fn two_chains_sharing_their_first_steps() {
    use wishfinder_core::store::{Store, Toggle};
    let bytes = table();
    let t = Table::load(&bytes).unwrap();
    let line = |level: u8| key(if level == 0 { 0 } else { 1 }, 14, 1, level);
    let (a, b, c, d, e) = (line(0), line(1), line(2), line(3), line(4));
    let (f, g) = (key(1, 14, 6, 0), key(1, 14, 6, 1));
    let item = |k: u32| entry(k, &[((k as u16) + 100 * ((k >> 24) as u16 & 0x3f), 1)], "w");
    let queue = |store: &mut Store, steps: &[u32]| {
        for &k in steps {
            store.add(item(k));
        }
        store.target(*steps.last().unwrap());
    };
    let listed = |store: &Store| store.own().map(|e| e.key).collect::<Vec<_>>();
    let fresh = || {
        let mut store = Store::default();
        queue(&mut store, &[a, b, c, d, e]);
        queue(&mut store, &[a, b, c, f, g]);
        store
    };

    // Queued: seven entries, A, B and C once, two targets, each shared material counted once.
    let store = fresh();
    assert_eq!(listed(&store), [a, b, c, d, e, f, g]);
    assert_eq!(store.targets, [e, g]);
    assert!(store.needs().iter().all(|n| n.count == 1), "a shared step's materials count once");
    for (k, needed) in [(a, true), (b, true), (c, true), (d, true), (f, true), (e, false), (g, false)] {
        assert_eq!(store.needed_by(&t, k).is_some(), needed, "needed_by {k:08x}");
    }
    assert!(t.reaches(g, c) && !t.reaches(g, d) && !t.reaches(e, f), "the branch leaves C, not D");

    // Every step is refused while a target needs it; the smithy's R3 on one keeps it.
    let mut store = fresh();
    for k in [a, b, c, d, f] {
        assert!(!store.withdraw(&t, k), "step {k:08x} refused");
        assert_eq!(store.toggle(&t, item(k)), Toggle::Kept);
    }
    assert_eq!(listed(&store), [a, b, c, d, e, f, g]);

    // E off first: D goes with it, A B C stay for G; then G takes the rest.
    let mut store = fresh();
    assert!(store.withdraw(&t, e));
    assert_eq!((listed(&store), store.targets.clone()), (vec![a, b, c, f, g], vec![g]));
    assert!(store.withdraw(&t, g));
    assert!(listed(&store).is_empty() && store.targets.is_empty());

    // G off first: F goes, the whole first chain stays.
    let mut store = fresh();
    assert!(store.withdraw(&t, g));
    assert_eq!((listed(&store), store.targets.clone()), (vec![a, b, c, d, e], vec![e]));

    // Crafting along the way: each finished step leaves; the targets keep what is still ahead.
    let mut store = fresh();
    for k in [a, b, c] {
        assert!(store.remove(k));
    }
    assert!(!store.withdraw(&t, d) && !store.withdraw(&t, f));
    assert!(store.withdraw(&t, e));
    assert_eq!(listed(&store), [f, g]);

    // A save and reload in between changes nothing.
    let store = fresh();
    let mut store = reload(&store.entries, &store.targets, &store.own);
    assert!(!store.withdraw(&t, c));
    assert!(store.withdraw(&t, e));
    assert_eq!(listed(&store), [a, b, c, f, g]);

    // A step the player listed on their own before queueing a chain is theirs: the chain leaving keeps it,
    // whether it came from the smithy's R3 or one add from a plugin, and across a save.
    for single in [true, false] {
        let mut store = Store::default();
        if single {
            assert_eq!(store.toggle(&t, item(c)), Toggle::Added);
        } else {
            store.add(item(c));
            store.settle(&t);
        }
        queue(&mut store, &[a, b, c, d, e]);
        store.settle(&t);
        assert_eq!(store.own, [c]);
        let mut store = reload(&store.entries, &store.targets, &store.own);
        assert!(!store.withdraw(&t, c), "still a step of E while E is listed");
        assert!(store.withdraw(&t, e));
        assert_eq!(listed(&store), [c], "the player's own C stays");
    }

    // A chain whose steps arrive in one update and its target in the next: the steps stay the chain's.
    let mut store = Store::default();
    for k in [a, b, c, d] {
        store.add(item(k));
    }
    store.add(item(e));
    store.target(e);
    store.settle(&t);
    assert!(store.own.is_empty());
    assert!(store.withdraw(&t, e) && listed(&store).is_empty());

    // An older file has no own marks: its steps go with their chain, as before.
    let store = fresh();
    let mut store = reload(&store.entries, &store.targets, &[]);
    assert!(store.withdraw(&t, e) && store.withdraw(&t, g) && listed(&store).is_empty());
}
/// One class, weapon table 7, with the real shape: number 6 level 1 is a process row that
/// derives from number 1 level 3, its level 2 is the upgrade above it, and number 7 level 1 is
/// priced by a create row. The counts and items are the game's own for table 13 numbers 6 and 7
/// at their levels.
fn table() -> Vec<u8> {
    class_bytes(7, &[
        (6, 1, false, &[(413, 3), (1403, 6), (1409, 4), (1412, 2)], (7, 1, 3)),
        (6, 2, false, &[(414, 3), (1409, 4)], (0, 0, 0)),
        (7, 1, true, &[(420, 4)], (0, 0, 0)),
    ])
}
type Row<'a> = (u16, u16, bool, &'a [(u16, u16)], (u8, u16, u8));
/// One class of weapon table `table`: rows of (number, level, forge, items, parent), in file order.
fn class_bytes(table: u16, rows: &[Row]) -> Vec<u8> {
    let body = HEADER + CLASS;
    let mut out = b"WLWP".to_vec();
    out.extend_from_slice(&[VERSION, 1].map(u32::to_le_bytes).concat());
    out.extend_from_slice(
        &[
            &table.to_le_bytes() as &[u8],
            &0u16.to_le_bytes(),
            &(rows.len() as u32).to_le_bytes(),
            &(body as u32).to_le_bytes(),
        ]
        .concat(),
    );
    out.resize(body, 0);
    for &(number, level, crafted, items, parent) in rows {
        out.extend_from_slice(&number.to_le_bytes());
        out.extend_from_slice(&(level | if crafted { CRAFTED } else { 0 }).to_le_bytes());
        out.push(items.len() as u8);
        out.push(parent.0);
        out.extend_from_slice(&parent.1.to_le_bytes());
        out.extend_from_slice(&[parent.2, 0]);
        for (item, count) in items {
            out.extend_from_slice(&item.to_le_bytes());
            out.extend_from_slice(&count.to_le_bytes());
        }
    }
    out
}
/// Hammer table 02 (equipment type 9) as the 1.4.0 rows have it, items cut to one: Petrified Hammer
/// (1) forges level 1; Great Nova (5) derives from it at level 4 and forges level 5 too (Super Nova);
/// Bone Hammer (25) forges level 1; Bone Bludgeon (38) forges level 1 or derives from Bone Hammer 2.
fn hammers() -> Vec<u8> {
    let none = (0, 0, 0);
    class_bytes(2, &[
        (1, 1, true, &[(318, 4)], none),
        (1, 2, false, &[], none),
        (1, 3, false, &[(322, 2)], none),
        (1, 4, false, &[(323, 1)], none),
        (5, 1, false, &[(324, 2)], (2, 1, 4)),
        (5, 2, false, &[(324, 4)], none),
        (5, 3, false, &[(332, 2)], none),
        (5, 4, false, &[(332, 4)], none),
        (5, 5, true, &[(333, 3), (1774, 5)], none),
        (5, 5, false, &[(332, 6)], none),
        (5, 6, false, &[(333, 2)], none),
        (5, 7, false, &[(333, 4)], none),
        (25, 1, true, &[(318, 2)], none),
        (25, 2, false, &[(410, 1)], none),
        (38, 1, true, &[(318, 3), (424, 3)], none),
        (38, 1, false, &[(318, 2), (410, 2), (424, 1)], (2, 25, 2)),
        (38, 2, false, &[(424, 2)], none),
        (38, 3, false, &[(424, 3)], none),
    ])
}
#[test]
fn a_level_priced_both_ways_has_both_rows() {
    let bytes = hammers();
    let t = Table::load(&bytes).unwrap();
    let forge = t.step(2, 5, 5).unwrap();
    let forge_step = (forge.items[1], forge.counts[1], forge.crafted);
    assert_eq!(forge_step, (1774, 5, true), "the forge is the step: Super Nova 5");
    assert_eq!(t.upgrade(2, 5, 5).unwrap().items[0], 332, "the upgrade from Great Nova 4 stays");
    assert!(t.forged(2, 5, 5) && !t.forged(2, 5, 4) && !t.forged(2, 5, 1));
    assert!(t.step(2, 38, 1).unwrap().crafted && !t.upgrade(2, 38, 1).unwrap().crafted);
    assert_eq!(t.parent(2, 38, 1), Some((2, 25, 2)), "a forgeable level 1 still names its derive");
    assert_eq!(t.parent(2, 5, 1), Some((2, 1, 4)));
    assert_eq!((t.upgrade(2, 1, 1), t.parent(2, 1, 1)), (None, None), "Petrified Hammer 1 is forged only");
}
/// The tester's rule: the wishlisted level is a forge or an upgrade as picked; below it, the chain
/// starts at the nearest level the Forge list makes.
#[test]
fn a_chain_takes_the_shortest_route_below_its_target() {
    let bytes = hammers();
    let t = Table::load(&bytes).unwrap();
    // Every hammer step key of the fixture, as the panel would hold them.
    let all: Vec<u32> = [(1, 4), (5, 7), (25, 2), (38, 3)]
        .iter()
        .flat_map(|&(n, top)| (0..top).flat_map(move |l| [key(0, 9, n, l), key(1, 9, n, l)]))
        .collect();
    let chain = |target: u32| {
        let mut steps: Vec<(u16, u8)> =
            all.iter().filter(|&&k| t.reaches(target, k)).map(|&k| (k as u16, ((k >> 24) & 0x3f) as u8 + 1)).collect();
        steps.dedup();
        steps
    };
    assert_eq!(chain(key(0, 9, 38, 0)), [], "Bone Bludgeon 1, forge");
    assert_eq!(chain(key(1, 9, 38, 0)), [(25, 1), (25, 2)], "Bone Bludgeon 1, upgrade");
    assert_eq!(chain(key(1, 9, 38, 2)), [(38, 1), (38, 2)], "Bone Bludgeon 3: forge 1, then 2");
    assert_eq!(chain(key(0, 9, 5, 4)), [], "Super Nova 5, forge");
    let long: Vec<(u16, u8)> = [(1, 1), (1, 2), (1, 3), (1, 4), (5, 1), (5, 2), (5, 3), (5, 4)].into();
    assert_eq!(chain(key(1, 9, 5, 4)), long, "Super Nova 5, upgrade");
    assert_eq!(chain(key(1, 9, 5, 6)), [(5, 5), (5, 6)], "Super Nova 7: forge 5, then 6");
    assert_eq!(chain(key(0, 9, 5, 6)), [(5, 5), (5, 6)], "a kind-0 key at a level with no forge is an upgrade");
}
#[test]
fn a_level_out_of_order_or_a_parent_on_a_forge_refuses_the_table() {
    let none = (0, 0, 0);
    let upgrade_first: [Row; 2] = [(5, 5, false, &[(332, 6)], none), (5, 5, true, &[(333, 3)], none)];
    assert_eq!(Table::load(&class_bytes(2, &upgrade_first)).err(), Some(Error::Damaged), "the forge comes first");
    let twice: [Row; 2] = [(5, 5, false, &[(332, 6)], none), (5, 5, false, &[(333, 3)], none)];
    assert_eq!(Table::load(&class_bytes(2, &twice)).err(), Some(Error::Damaged), "one row of each kind");
    let forge_parent: [Row; 1] = [(38, 1, true, &[(318, 3)], (2, 25, 2))];
    assert_eq!(Table::load(&class_bytes(2, &forge_parent)).err(), Some(Error::Damaged), "a forge derives from nothing");
    let high_parent: [Row; 1] = [(5, 2, false, &[(324, 4)], (2, 1, 4))];
    assert_eq!(Table::load(&class_bytes(2, &high_parent)).err(), Some(Error::Damaged), "only level 1 derives");
}
#[test]
fn a_hand_built_table_reads_its_steps() {
    let bytes = table();
    let t = Table::load(&bytes).unwrap();
    assert_eq!((t.len(), t.is_empty(), t.rows()), (1, false, 3));
    let step = t.step(7, 6, 2).unwrap();
    assert_eq!((step.items[0], step.counts[0], step.items[1], step.counts[1]), (414, 3, 1409, 4));
    assert_eq!((step.items[2], step.counts[2]), (0, 0), "the empty slots stay empty");
    assert!(!t.step(7, 6, 1).unwrap().crafted, "a derive the create file does not price");
    assert!(!t.step(7, 6, 2).unwrap().crafted, "the upgrade above it");
    assert!(t.step(7, 7, 1).unwrap().crafted, "the level a create row prices");
    assert_eq!(t.step(7, 7, 1).unwrap().items[0], 420, "the next number reads");
    assert_eq!(t.parent(7, 6, 1), Some((7, 1, 3)), "the weapon its level-1 step derives from");
    assert_eq!(t.parent(7, 6, 2), None, "an upgrade continues from the level below");
    assert_eq!(t.parent(7, 7, 1), None, "a number the Smithy offers on its own");
    assert_eq!(t.parent(7, 8, 1), None, "an unlisted number has no parent");
}
#[test]
fn a_missing_row_gives_no_step() {
    let bytes = table();
    let t = Table::load(&bytes).unwrap();
    assert_eq!(t.step(7, 6, 3), None, "a level the row chain stops at");
    assert_eq!(t.step(7, 8, 1), None, "an unlisted number");
    assert_eq!(t.step(0, 6, 1), None, "no class of that weapon table");
    assert_eq!(t.step(8, 6, 1), None);
}
#[test]
fn a_wrong_magic_or_version_refuses_the_whole_table() {
    let good = table();
    let mut bad = good.clone();
    bad[4] = 1;
    assert_eq!(Table::load(&bad).err(), Some(Error::Version), "version 1 held cumulative chains");
    let mut bad = good.clone();
    bad[0] = b'X';
    assert_eq!(Table::load(&bad).err(), Some(Error::Magic));
}
#[test]
fn a_truncated_file_refuses_the_table_instead_of_reading_past_it() {
    let good = table();
    for cut in [good.len() - 1, good.len() - 6, HEADER + CLASS, HEADER + CLASS - 1, 8] {
        assert!(Table::parse(&good[..cut]).is_none(), "cut at {cut}");
    }
    // A row offset past the end and an impossible row count are refused too.
    let mut bad = good.clone();
    bad[HEADER + 4..HEADER + 8].copy_from_slice(&999_999u32.to_le_bytes());
    assert_eq!(Table::load(&bad).err(), Some(Error::Damaged), "an impossible row count");
    let mut bad = good.clone();
    bad[HEADER + 8..HEADER + 12].copy_from_slice(&(good.len() as u32 + 8).to_le_bytes());
    assert_eq!(Table::load(&bad).err(), Some(Error::Damaged), "a row offset past the end");
}
#[test]
fn a_damaged_row_refuses_the_table() {
    let good = table();
    let row = HEADER + CLASS;
    let mut bad = good.clone();
    bad[row + 4] = 5;
    assert_eq!(Table::load(&bad).err(), Some(Error::Damaged), "five items do not fit an entry");
    let mut bad = good.clone();
    bad[row + 4] = 0;
    assert_eq!(Table::load(&bad).err(), Some(Error::Damaged), "a wrong item count misaligns the rows after it");
    // Rows out of order would break the lookup.
    let mut bad = good.clone();
    bad[row + 2..row + 4].copy_from_slice(&9u16.to_le_bytes());
    assert!(Table::parse(&bad).is_none());
    // A parent with a level but no weapon, or the reverse, is a half-written row.
    let mut bad = good.clone();
    bad[row + 8] = 0;
    assert_eq!(Table::load(&bad).err(), Some(Error::Damaged), "a parent with no weapon");
    let mut bad = good.clone();
    bad[row + 6] = 0;
    assert_eq!(Table::load(&bad).err(), Some(Error::Damaged), "a parent with no level");
    // The level word's high bit is the create-price flag, not a level: a row whose level is only
    // the flag, or 16 with it, is not a level any table holds.
    let mut bad = good.clone();
    bad[row + 2..row + 4].copy_from_slice(&CRAFTED.to_le_bytes());
    assert_eq!(Table::load(&bad).err(), Some(Error::Damaged), "a flagged level 0");
    let mut bad = good.clone();
    bad[row + 2..row + 4].copy_from_slice(&(CRAFTED | 16).to_le_bytes());
    assert_eq!(Table::load(&bad).err(), Some(Error::Damaged), "a level past the tables");
}
/// The tester's question: Super Nova 5 wishlisted as an upgrade, then Super Nova 7, and the other way
/// round. A weapon level is listed once: a chain step for a level listed the other way is skipped,
/// and a target the player picks takes that level's place.
#[test]
fn a_level_is_listed_once_by_the_route_the_player_picked() {
    use wishfinder_core::store::Store;
    let bytes = hammers();
    let t = Table::load(&bytes).unwrap();
    let item = |k: u32| {
        let id = 1000 + ((k >> 24) as u16 & 0x3f) + 20 * (k as u16) + 500 * (k >> 30) as u16;
        entry(k, &[(id, 1)], "w")
    };
    let petrified: Vec<u32> = (0..4).map(|l| key(if l == 0 { 0 } else { 1 }, 9, 1, l)).collect();
    let nova = |l: u8| key(1, 9, 5, l);
    let (forge5, upgrade5, six, seven) = (key(0, 9, 5, 4), nova(4), nova(5), nova(6));
    // Super Nova 5 as an upgrade: Petrified Hammer 1..4, Great Nova 1..4, then the target.
    let upgrade_line = |store: &mut Store| {
        for k in petrified.iter().copied().chain((0..4).map(nova)) {
            store.add(item(k));
        }
        store.place_target(&t, item(upgrade5));
    };
    // Super Nova 7 by the shortest route: the forge at 5, then 6, then the target.
    let forge_line = |store: &mut Store| {
        store.add(item(forge5));
        store.add(item(six));
        store.place_target(&t, item(seven));
    };
    let listed = |store: &Store| store.own().map(|e| e.key).collect::<Vec<_>>();
    let mut upgrade_first = Store::default();
    upgrade_line(&mut upgrade_first);
    forge_line(&mut upgrade_first);
    assert!(!listed(&upgrade_first).contains(&forge5), "the forge step is skipped: 6 and 7 build on the upgrade");
    assert_eq!(listed(&upgrade_first).len(), 11);
    assert!(upgrade_first.needs().iter().all(|n| n.count == 1), "level 5 counted once");
    assert!(!upgrade_first.withdraw(&t, upgrade5), "Super Nova 7 needs level 5");
    assert!(upgrade_first.withdraw(&t, seven));
    assert_eq!(listed(&upgrade_first).len(), 9, "6 leaves with 7; the upgrade line stays");

    let mut forge_first = Store::default();
    forge_line(&mut forge_first);
    upgrade_line(&mut forge_first);
    assert!(!listed(&forge_first).contains(&forge5), "the picked upgrade replaces the forge step");
    assert_eq!(listed(&forge_first).len(), 11);
    assert!(forge_first.needs().iter().all(|n| n.count == 1));
    assert_eq!(forge_first.targets, [seven, upgrade5]);

    // Picking the forge for a level listed as an upgrade target takes the upgrade's chain with it.
    let mut switched = Store::default();
    upgrade_line(&mut switched);
    assert!(switched.place_target(&t, item(forge5)));
    assert_eq!((listed(&switched), switched.targets.clone()), (vec![forge5], vec![forge5]));
    // And back: the upgrade's steps arrive first, then its target replaces the forge.
    upgrade_line(&mut switched);
    assert_eq!((listed(&switched).len(), switched.targets.clone()), (9, vec![upgrade5]));
}
