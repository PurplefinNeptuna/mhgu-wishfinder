//! Tests for `wishfinder_core::intruders`, with rolls from the game's and Definitive Edition's quests.
use wishfinder_core::{
    intruders::Pool,
    quest_record::{Facts, Lists, write},
    quests::*,
};

fn chances(pool: Pool, rank: u16) -> [Option<u8>; 3] {
    [2, 3, 4].map(|slot| pool.chance(slot, rank))
}

#[test]
fn a_chance_is_the_share_of_the_first_roll() {
    let pool = Pool { roll: 50, weights: [0, 0, 20, 30, 50], limits: [0; 5] };
    assert_eq!(chances(pool, 0), [Some(10), Some(15), Some(25)]);
    assert!(!pool.intruder(0) && pool.intruder(2));
    let sure = Pool { roll: 100, weights: [0, 0, 100, 0, 0], limits: [0; 5] };
    assert!(!sure.intruder(2), "sure and alone is no intruder");
    assert!(!Pool { roll: 0, ..pool }.intruder(2));
}
#[test]
fn a_limit_above_the_hunter_rank_gives_its_share_to_the_others() {
    // Quest 622: the third comes from hunter rank 5.
    let pool = Pool { roll: 100, weights: [0, 0, 40, 30, 30], limits: [0, 0, 0, 0, 4] };
    assert_eq!(chances(pool, 4), [Some(57), Some(43), None]);
    assert_eq!(chances(pool, 5), [Some(40), Some(30), Some(30)]);
    // Quest 10417: the only one is limited, and still an intruder.
    let only = Pool { roll: 50, weights: [0, 0, 0, 0, 100], limits: [0, 0, 0, 0, 4] };
    assert_eq!((only.chance(4, 4), only.chance(4, 5)), (None, Some(50)));
    assert!(only.intruder(4));
}
#[test]
fn definitive_editions_added_one_keeps_the_others_chance() {
    // Quest 11370: 21% over 40 and 30, and an added 30.
    let mut pool = Pool { roll: 21, weights: [0, 0, 40, 30, 0], limits: [0; 5] };
    pool.add(4, 30);
    assert_eq!((pool.roll, chances(pool, 1)), (30, [Some(12), Some(9), Some(9)]));
}
#[test]
fn a_mark_and_a_page_line_follow_the_hunter_rank() {
    // Monster 1 gives item 20 from hunter rank 5, monster 2 item 21 at any rank.
    let facts = Facts {
        hagi: 4,
        monsters: [0, 0, 1, 2, 0],
        intruders: Pool { roll: 50, weights: [0, 0, 50, 50, 0], limits: [0, 0, 4, 0, 0] },
        limited: [(20, 4)].into(),
        ..Default::default()
    };
    let mut lists = Lists::default();
    lists[LARGE_CHANCE] = [20, 21].into();
    lists[GATHERING] = [30].into();
    let mut body = Vec::new();
    write(&mut body, &lists, &facts);
    let mut out = Vec::from(&MAGIC[..]);
    let at = (HEADER + PAIR) as u32;
    let places = at + body.len() as u32;
    for word in [VERSION, 1, places, places + 32, places + 36, 7, at] {
        out.extend_from_slice(&word.to_le_bytes());
    }
    out.extend(body);
    // No gathering or fishing lists, then one body carve for each monster.
    out.extend([255; 28]);
    out.extend([0; 8]);
    out.extend([2, 0, 0, 0, 1, 0, 4, 0, 1, 1, 0, 1, 20, 0, 9, 2, 0, 4, 0, 1, 1, 0, 1, 21, 0, 9]);
    let table = Table::parse(&out).unwrap();
    let mark = |rank, item| table.best_by_shape(7, u32::MAX, rank, |i| i == item);
    assert_eq!(mark(4, 20), [None; SHAPES]);
    assert_eq!(mark(5, 20)[1], Some(LARGE_CHANCE));
    assert_eq!(mark(1, 21)[1], Some(LARGE_CHANCE));
    assert_eq!(mark(1, 30)[2], Some(GATHERING), "the source after the limited items");
    let lines = |rank| -> Vec<_> {
        let ways = table.ways(7, u32::MAX, rank, &[20, 21], |need, item| need == item);
        ways.iter().map(|w| (w.need, w.chance)).collect()
    };
    assert_eq!(lines(4), [(21, 50)]);
    assert_eq!(lines(5), [(20, 25), (21, 25)]);
}
