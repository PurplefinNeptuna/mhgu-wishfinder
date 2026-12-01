//! Tests for `wishfinder_core::quest_record`.
extern crate alloc;
use std::{
    collections::{BTreeMap, BTreeSet},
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
fn a_reward_percent_is_per_draw_and_the_best_of_its_frames() {
    let (main, sub) = (rem(2, &[(10, 18), (11, 72), (0, 10), (10, 0)]), rem(2, &[(10, 50), (12, 1), (13, 199)]));
    let rems: BTreeMap<&[u8], &[u8]> = [(&b"a"[..], &main[..]), (&b"b"[..], &sub[..])].into();
    let names: BTreeMap<&str, &[u8]> =
        [("rem1", &b"a"[..]), ("rem2", &b"-"[..]), ("add1", &b"-"[..]), ("add2", &b"-"[..]), ("sub", &b"b"[..])].into();
    let r = rewards(&rems, &names).unwrap();
    assert_eq!(r.possible, [10, 11, 12, 13].into());
    // 18 of 100 in rem1, 50 of 250 in sub: the higher stays. A weight-0 row is not live.
    assert_eq!((r.percent[&10], r.percent[&11]), (20, 72));
    assert_eq!((r.percent[&12], r.percent[&13]), (1, 80), "a rounded-down 0.4 still shows 1");
    assert!(!r.percent.contains_key(&0), "item 0 has no line of its own");
    let mut body = Vec::new();
    write(&mut body, &Lists::default(), &Facts { rewards: r, ..Default::default() });
    assert_eq!(body[body.len() - 4..], [20, 72, 1, 80], "one percent per source 1 item, in list order");
}
