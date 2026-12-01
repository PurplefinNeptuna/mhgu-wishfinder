//! Tests for `wishfinder_core::quests`.
extern crate alloc;
mod support;
use support::*;
use wishfinder_core::quests::*;
const ALL: u32 = 0xff;
fn table() -> alloc::vec::Vec<u8> {
    sample(&[
        (101, [&[272], &[272, 300], &[400], &[500], &[450], &[600], &[375], &[332]]),
        (409, [&[], &[1172], &[1172, 1175], &[], &[1172], &[], &[], &[]]),
        (900, [&[], &[], &[], &[], &[], &[], &[], &[]]),
    ])
}
fn want(items: &'static [u16]) -> impl Fn(u16) -> bool {
    move |item| items.contains(&item)
}
fn best(t: &Table, quest: u32, enabled: u32, items: &'static [u16]) -> [Option<usize>; SHAPES] {
    t.best_by_shape(quest, enabled, want(items))
}
#[test]
fn each_shape_gets_its_surest_source() {
    let bytes = table();
    let t = Table::parse(&bytes).unwrap();
    assert_eq!(best(&t, 101, ALL, &[272]), [Some(GUARANTEED), None, None, None]);
    assert_eq!(best(&t, 101, ALL, &[300]), [Some(REWARD), None, None, None]);
    assert_eq!(best(&t, 101, ALL, &[400, 500, 450]), [None, Some(LARGE_MONSTER), None, None]);
    assert_eq!(best(&t, 101, ALL, &[500, 450]), [None, Some(SMALL_MONSTER), None, None]);
    assert_eq!(best(&t, 101, ALL, &[450]), [None, Some(LARGE_CHANCE), None, None]);
    assert_eq!(best(&t, 101, ALL, &[600]), [None, None, Some(GATHERING), None]);
    assert_eq!(best(&t, 101, ALL, &[375]), [None, None, None, Some(FISHING)]);
    assert_eq!(best(&t, 101, ALL, &[332]), [None, None, Some(SECRET_GATHERING), None]);
    assert_eq!(best(&t, 101, ALL, &[600, 332]), [None, None, Some(GATHERING), None], "the open area first");
    assert_eq!(best(&t, 101, ALL & !(1 << SECRET_GATHERING), &[332]), [None; SHAPES]);
    assert_eq!(
        best(&t, 101, ALL, &[300, 450, 600, 375]),
        [Some(REWARD), Some(LARGE_CHANCE), Some(GATHERING), Some(FISHING)]
    );
    assert_eq!(best(&t, 101, ALL, &[999]), [None; SHAPES]);
    assert_eq!(best(&t, 409, ALL, &[1172]), [Some(REWARD), Some(LARGE_MONSTER), None, None]);
    assert_eq!(best(&t, 900, ALL, &[1]), [None; SHAPES]);
}
#[test]
fn a_quest_lists_every_source_of_each_wanted_material_together() {
    let bytes = table();
    let t = Table::parse(&bytes).unwrap();
    let mut out = [QuestMaterial::default(); 8];
    let lines = |out: &[QuestMaterial]| -> alloc::vec::Vec<(u16, usize)> {
        out.iter().map(|m| (m.item, m.source as usize)).collect()
    };
    let n = t.materials(101, ALL, want(&[272, 300, 450, 600, 999]), &mut out);
    assert_eq!(lines(&out[..n]), [(272, GUARANTEED), (300, REWARD), (450, LARGE_CHANCE), (600, GATHERING)]);
    assert_eq!(out[1].percent, 0, "a record without percents gives 0");
    // 1172: a reward, a large monster and an intruder; 1175 only the large monster, after 1172's lines.
    let n = t.materials(409, ALL, want(&[1172, 1175]), &mut out);
    assert_eq!(lines(&out[..n]), [(1172, REWARD), (1172, LARGE_MONSTER), (1172, LARGE_CHANCE), (1175, LARGE_MONSTER)]);
    let n = t.materials(101, ALL & !(1 << GUARANTEED), want(&[272]), &mut out);
    assert_eq!(lines(&out[..n]), [(272, REWARD)], "a disabled source falls through");
    assert_eq!(t.materials(101, ALL, want(&[272, 300, 450]), &mut out[..2]), 2, "a full list stops");
    assert_eq!(t.materials(555, ALL, |_| true, &mut out), 0);
}
#[test]
fn a_reward_percent_is_read_from_after_the_facts() {
    // Quest 7: rewards {5, 9}, small monster 0x1001; percents 30 and 4 for items 5 and 9.
    let mut body = alloc::vec::Vec::new();
    for list in [&[][..], &[5, 9][..], &[], &[], &[], &[], &[], &[]] {
        body.extend_from_slice(&(list.len() as u16).to_le_bytes());
        list.iter().for_each(|x: &u16| body.extend_from_slice(&x.to_le_bytes()));
    }
    body.extend_from_slice(&[0; 16]);
    body.extend_from_slice(&[0, 1, 0x01, 0x10, 30, 4]);
    let mut bytes = alloc::vec::Vec::from(&MAGIC[..]);
    let end = (HEADER + PAIR + body.len()) as u32;
    for word in [VERSION, 1, end, end, end, 7, (HEADER + PAIR) as u32] {
        bytes.extend_from_slice(&word.to_le_bytes());
    }
    bytes.extend(body);
    let t = Table::parse(&bytes).unwrap();
    let mut out = [QuestMaterial::default(); 4];
    assert_eq!(t.materials(7, ALL, |_| true, &mut out), 2);
    assert_eq!((out[0].percent, out[1].percent), (30, 4));
}
#[test]
fn event_slots_and_their_rank_rows() {
    let mut head = [0u8; 12];
    head[..4].copy_from_slice(&1_011_004u32.to_le_bytes());
    head[4..8].copy_from_slice(&0x1049u32.to_le_bytes());
    head[8..].copy_from_slice(b"ARC\0");
    assert_eq!(event_slot(&head), Some(1_011_004));
    let mut empty = head;
    empty[8] = 0;
    assert_eq!(event_slot(&empty), None);
    head[..4].copy_from_slice(&301u32.to_le_bytes());
    assert_eq!(event_slot(&head), None, "not an event quest");
    assert!(event_on(1_010_001, 1) && !event_on(1_010_001, 3));
    assert!(event_on(1_010_101, 3) && event_on(1_011_004, 4));
    assert!(!event_on(1_020_001, 1), "ten-thousands digit 2 is not listed");
    assert!(!event_on(1_011_004, 0) && !event_on(301, 1));
}
#[test]
fn a_row_of_quests_cycles_every_source_it_has() {
    let mut mask = source_mask(&[Some(GUARANTEED), Some(SMALL_MONSTER), None, None]);
    mask |= source_mask(&[Some(REWARD), None, Some(SECRET_GATHERING), None]);
    assert_eq!(mask, 1 << GUARANTEED | 1 << REWARD | 1 << SMALL_MONSTER | 1 << SECRET_GATHERING);
    let shown: [_; 5] = core::array::from_fn(|step| cycle_sources(mask, step as u32));
    assert_eq!(shown, [Some(GUARANTEED), Some(REWARD), Some(SMALL_MONSTER), Some(SECRET_GATHERING), Some(GUARANTEED)]);
    assert_eq!(cycle_sources(0, 3), None);
    assert_eq!(source_mask(&[None; SHAPES]), 0);
}
#[test]
fn a_disabled_source_falls_through_to_the_next() {
    let bytes = table();
    let t = Table::parse(&bytes).unwrap();
    let no_guaranteed = ALL & !(1 << GUARANTEED);
    assert_eq!(best(&t, 101, no_guaranteed, &[272])[0], Some(REWARD));
    let rewards_off = no_guaranteed & !(1 << REWARD);
    assert_eq!(best(&t, 101, rewards_off, &[272]), [None; SHAPES]);
    assert_eq!(best(&t, 409, ALL & !(1 << LARGE_MONSTER), &[1172])[1], Some(LARGE_CHANCE));
    assert_eq!(best(&t, 101, 0, &[272]), [None; SHAPES]);
}
#[test]
fn the_pin_takes_turns_over_the_shapes_present() {
    let all = [Some(REWARD), Some(LARGE_CHANCE), None, Some(FISHING)];
    let shown: alloc::vec::Vec<_> = (0..4).map(|step| cycle(&all, step)).collect();
    assert_eq!(shown, [Some(REWARD), Some(LARGE_CHANCE), Some(FISHING), Some(REWARD)]);
    assert_eq!(cycle(&[None, None, Some(GATHERING), None], 7), Some(GATHERING));
    assert_eq!(cycle(&[None; SHAPES], 3), None);
    assert_eq!(cycle(&all, u32::MAX), Some(REWARD));
}
#[test]
fn every_source_has_one_shape() {
    let shapes: alloc::vec::Vec<_> = (0..SOURCES).map(shape).collect();
    assert_eq!(shapes, [0, 0, 1, 1, 1, 2, 3, 2]);
}
#[test]
fn unknown_quests_and_every_id_are_found_by_search() {
    let bytes = table();
    let t = Table::parse(&bytes).unwrap();
    assert_eq!(t.len(), 3);
    for quest in [0, 100, 102, 408, 901, u32::MAX] {
        assert_eq!(t.best_by_shape(quest, ALL, |_| true), [None; SHAPES]);
    }
    for quest in [101, 409] {
        assert!(t.best_by_shape(quest, ALL, |_| true).iter().any(Option::is_some));
    }
}
#[test]
fn rejects_damaged_tables() {
    let good = table();
    assert!(Table::parse(&good).is_some());
    assert!(Table::parse(b"").is_none());
    let mut bad = good.clone();
    bad[0] = b'X';
    assert!(Table::parse(&bad).is_none());
    let mut bad = good.clone();
    bad[4] = 2;
    assert!(Table::parse(&bad).is_none(), "a version 2 table has seven sources and no sections");
    // A section offset before the records or past the end.
    let mut bad = good.clone();
    bad[12..16].copy_from_slice(&4u32.to_le_bytes());
    assert!(Table::parse(&bad).is_none());
    let mut bad = good.clone();
    bad[20..24].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(Table::parse(&bad).is_none());
    let mut bad = good.clone();
    bad[8] = 0xff;
    bad[9] = 0xff;
    assert!(Table::parse(&bad).is_none());
    // Out of order IDs break the search.
    let mut bad = good.clone();
    bad[24..28].copy_from_slice(&5000u32.to_le_bytes());
    assert!(Table::parse(&bad).is_none());
    // An offset past the end.
    let mut bad = good.clone();
    bad[28..32].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(Table::parse(&bad).is_none());
}
#[test]
fn a_truncated_record_gives_no_items_instead_of_a_panic() {
    let good = table();
    // Cut short, the sections point past the end and the table is refused.
    assert!(Table::parse(&good[..good.len() - 3]).is_none());
    // With the section offsets moved to the new end, the last record is cut and gives nothing.
    let mut cut = good[..good.len() - 3].to_vec();
    let end = (cut.len() as u32).to_le_bytes();
    for at in [12, 16, 20] {
        cut[at..at + 4].copy_from_slice(&end);
    }
    let t = Table::parse(&cut).unwrap();
    assert_eq!(t.best_by_shape(900, ALL, |_| true), [None; SHAPES]);
}
#[test]
fn bit_index_covers_real_ids_and_refuses_the_rest() {
    assert_eq!(bit_index(0), None);
    assert_eq!(bit_index(33), Some((1, 2)));
    assert!(bit_index(0xbae).is_some());
    assert_eq!(bit_index(4096), None);
}
