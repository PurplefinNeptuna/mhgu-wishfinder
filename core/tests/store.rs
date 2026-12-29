//! Tests for `wishfinder_core::store`.
mod support;
use support::*;
use wishfinder_core::store::*;
#[test]
fn key_fields_stay_separate() {
    assert_eq!(key(1, 7, 59, 2), 0x4207_003b);
    assert_ne!(key(0, 7, 59, 0), key(1, 7, 59, 0));
    assert_ne!(key(0, 7, 59, 0), key(0, 8, 59, 0));
    assert_ne!(key(0, 7, 59, 0), key(0, 7, 59, 1));
}
#[test]
fn toggle_adds_and_removes_without_a_limit() {
    let mut store = Store::default();
    assert_eq!(store.toggle(&(), entry(1, &[(10, 1)], "a")), Toggle::Added);
    assert_eq!(store.toggle(&(), entry(1, &[(10, 1)], "a")), Toggle::Removed);
    for i in 0..300 {
        assert_eq!(store.toggle(&(), entry(i, &[], "x")), Toggle::Added);
    }
    assert_eq!(store.own().count(), 300);
    assert_eq!(store.toggle(&(), entry(0, &[], "x")), Toggle::Removed);
}
/// Keys 1..=3 lead to 3 and 4 is a step of 3 too; 11 leads to 12; 20 leads to 21 through 3.
struct Lines;
impl Chains for Lines {
    fn steps(&self, target: u32) -> Vec<Span> {
        let numbers: &[u16] = match target {
            3 => &[1, 2, 4],
            12 => &[11],
            21 => &[1, 2, 3, 20],
            _ => &[],
        };
        numbers.iter().map(|&number| Span { category: 0, number, low: 1, high: 1 }).collect()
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
fn add_never_removes_and_has_no_limit() {
    let mut store = Store::default();
    assert!(store.add(owned(7, 1, 10)) && store.entries[0].owner == OWN);
    assert!(!store.add(entry(1, &[(11, 1)], "again")), "a listed key is left as it is");
    assert_eq!(store.entries.len(), 1);
    for i in 2..=300 {
        assert!(store.add(entry(i, &[], "x")));
    }
    assert_eq!(store.own().count(), 300);
}
#[test]
fn plugins_sync_lists_of_any_length() {
    let mut store = Store::default();
    let many = |count: u32| (0..count).map(|i| owned(0, i, 1)).collect::<Vec<Entry>>();
    assert!(store.sync(1, &many(64)) && store.sync(2, &many(64)));
    let held = |store: &Store, owner: u32| store.entries.iter().filter(|e| e.owner == owner).count();
    assert_eq!((held(&store, 1), held(&store, 2)), (64, 64), "two mods with 64 each");
    for count in [65, 300] {
        assert!(store.sync(1, &many(count)));
        assert_eq!((held(&store, 1), held(&store, 2)), (count as usize, 64));
    }
    assert_eq!(store.needs(), [Need { item: 1, count: 364 }]);
}
#[test]
fn needs_hold_every_material_and_count() {
    let mut store = Store::default();
    (0..300).for_each(|i| assert!(store.add(entry(i, &[(i as u16 + 1, 255), (2000, 255)], "x"))));
    let needs = store.needs();
    assert_eq!(needs.len(), 301);
    assert_eq!(needs[300], Need { item: 2000, count: 300 * 255 }, "past 16 bits");
}
#[test]
fn places_name_the_target_the_wait_and_the_totals() {
    let mut store = Store::default();
    for (key, count) in [(1, 1), (2, 2), (3, 4), (11, 8)] {
        assert!(store.add(entry(key, &[(500, count)], "x")));
    }
    assert!(store.target(3));
    let places = store.places(&Lines);
    let place = |needed_by, waits, chained, count| Place {
        needed_by,
        waits,
        chained,
        totals: vec![Need { item: 500, count }],
    };
    assert_eq!(places[0], place(Some(3), false, true, 1));
    assert_eq!(places[1], place(Some(3), false, true, 2));
    assert_eq!(places[2], place(None, true, true, 7), "3 and its listed steps 1 and 2");
    assert_eq!(places[3], place(None, false, false, 8));
}
#[test]
fn needs_add_up_across_entries_and_skip_blanks() {
    let mut store = Store::default();
    store.toggle(&(), entry(1, &[(1300, 5), (537, 5), (0, 3)], "tower"));
    store.toggle(&(), entry(2, &[(537, 250), (1303, 0)], "other"));
    assert_eq!(store.needs(), [Need { item: 537, count: 255 }, Need { item: 1300, count: 5 }]);
}
#[test]
fn names_cut_at_the_buffer_line_breaks_and_broken_characters() {
    assert_eq!(entry(1, &[], "Giant's Tower").name_str(), "Giant's Tower");
    assert_eq!(
        Entry { key: 0, owner: OWN, materials: Default::default(), name: name_from(b"a\nb"), glaive: 0 }.name_str(),
        "a"
    );
    let long = [b'x'; 90];
    assert_eq!(
        Entry { key: 0, owner: OWN, materials: Default::default(), name: name_from(&long), glaive: 0 }.name_str().len(),
        NAME_BYTES - 1
    );
    let mut cut = [b'x'; 60];
    cut[46] = 0xe3;
    cut[47] = 0x81;
    assert_eq!(
        Entry { key: 0, owner: OWN, materials: Default::default(), name: name_from(&cut), glaive: 0 }.name_str().len(),
        46
    );
}
