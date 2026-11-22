use super::*;
use crate::store::{Chains, key};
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
    use crate::store::{Store, Toggle, entry};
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
    let text = crate::text::format(&crate::text::Settings::DEFAULT, &store.entries, &store.targets, &store.own);
    let (_, entries, targets, own) = crate::text::parse(&text);
    let mut store = Store { entries, targets, own, ..Store::default() };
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
        let text = crate::text::format(&crate::text::Settings::DEFAULT, &store.entries, &store.targets, &store.own);
        let (_, entries, targets, own) = crate::text::parse(&text);
        let mut store = Store { entries, targets, own, ..Store::default() };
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
    let text = crate::text::format(&crate::text::Settings::DEFAULT, &store.entries, &store.targets, &[]);
    let (_, entries, targets, own) = crate::text::parse(&text);
    let mut store = Store { entries, targets, own, ..Store::default() };
    assert!(store.withdraw(&t, e) && store.withdraw(&t, g) && listed(&store).is_empty());
}
/// One class, weapon table 7, with the real shape: number 6 level 1 is a process row that
/// derives from number 1 level 3, its level 2 is the upgrade above it, and number 7 level 1 is
/// priced by a create row. The counts and items are the game's own for table 13 numbers 6 and 7
/// at their levels.
fn table() -> Vec<u8> {
    let rows: Vec<(u16, u16, bool, &[(u16, u16)], (u8, u8, u8))> = vec![
        (6, 1, false, &[(413, 3), (1403, 6), (1409, 4), (1412, 2)], (7, 1, 3)),
        (6, 2, false, &[(414, 3), (1409, 4)], (0, 0, 0)),
        (7, 1, true, &[(420, 4)], (0, 0, 0)),
    ];
    let body = HEADER + CLASS;
    let mut out = b"WLWP".to_vec();
    out.extend_from_slice(&[VERSION, 1].map(u32::to_le_bytes).concat());
    out.extend_from_slice(
        &[
            &7u16.to_le_bytes() as &[u8],
            &0u16.to_le_bytes(),
            &(rows.len() as u32).to_le_bytes(),
            &(body as u32).to_le_bytes(),
        ]
        .concat(),
    );
    out.resize(body, 0);
    for (number, level, crafted, items, parent) in rows {
        out.extend_from_slice(&number.to_le_bytes());
        out.extend_from_slice(&(level | if crafted { CRAFTED } else { 0 }).to_le_bytes());
        out.push(items.len() as u8);
        out.extend_from_slice(&[parent.0, parent.1, parent.2]);
        for (item, count) in items {
            out.extend_from_slice(&item.to_le_bytes());
            out.extend_from_slice(&count.to_le_bytes());
        }
    }
    out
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
    bad[row + 7] = 0;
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
