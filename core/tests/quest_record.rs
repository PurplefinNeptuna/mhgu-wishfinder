//! Tests for `wishfinder_core::quest_record`.
extern crate alloc;
use std::{
    collections::BTreeMap,
    vec::Vec,
};
use wishfinder_core::quest_record::*;

/// A reward file with one frame of `rows` (item, weight) under `flag`.
fn rem(flag: u8, rows: &[(u16, u8)]) -> Vec<u8> {
    let mut d = alloc::vec![0u8; 24];
    d[8] = flag;
    d[9] = rows.len() as u8;
    for &(item, weight) in rows {
        d.extend_from_slice(&item.to_le_bytes());
        d.extend_from_slice(&[1, weight]);
    }
    d.extend_from_slice(&[0, 0, 0, 255]);
    d
}

#[test]
fn each_reward_frame_keeps_its_own_percents() {
    let (main, sub) = (rem(2, &[(10, 18), (11, 72), (0, 10), (10, 0)]), rem(2, &[(10, 50), (12, 1), (13, 199)]));
    let rems: BTreeMap<&[u8], &[u8]> = [(&b"a"[..], &main[..]), (&b"b"[..], &sub[..])].into();
    let names: BTreeMap<&str, &[u8]> =
        [("rem1", &b"a"[..]), ("rem2", &b"-"[..]), ("add1", &b"-"[..]), ("add2", &b"-"[..]), ("sub", &b"b"[..])].into();
    let r = rewards(&rems, &names).unwrap();
    assert_eq!(r.possible, [10, 11, 12, 13].into());
    // Item 0 counts toward the total and has no row of its own; a rounded-down 0.4 still shows 1.
    assert_eq!(r.frames, [vec![(10, 18), (11, 72)], vec![(10, 20), (12, 1), (13, 80)]]);
}
#[test]
fn an_intruders_chance_is_its_share_of_the_first_roll() {
    assert_eq!(intruder_chances(50, &[0, 0, 20, 30, 50], 100), [0, 0, 10, 15, 25]);
    assert_eq!(intruder_chances(100, &[0, 0, 100, 0, 0], 100), [0; 5], "sure and alone is no intruder");
    assert_eq!(intruder_chances(100, &[0, 0, 20, 30, 50], 100), [0, 0, 20, 30, 50]);
    assert_eq!(intruder_chances(0, &[0, 0, 100, 0, 0], 100), [0; 5]);
    // Quest 11370 beside Definitive Edition: 21% over 40 and 30, and an added 30.
    assert_eq!(intruder_chances(21, &[0, 0, 40, 30, 30], 70), [0, 0, 12, 9, 9]);
}
