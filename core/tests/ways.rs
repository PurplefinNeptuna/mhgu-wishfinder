//! Tests for `wishfinder_core::ways`: the ways a quest page reads, over a table `quest_record::write` made.
use std::collections::BTreeMap;
use wishfinder_core::{
    intruders::Pool,
    quest_record::{Facts, Lists, Rewards, write},
    quests::*,
    ways::*,
};
const ALL: u32 = 0xff;
const DREAD: u16 = 0x401;
const KELBI: u16 = 0x1001;

fn places(out: &mut Vec<u8>, map: u8, tables: &[(u16, Vec<(Areas, Drops)>)]) {
    out.extend_from_slice(&(tables.len() as u32).to_le_bytes());
    for (level, lists) in tables {
        out.push(map);
        write_number(out, *level as u128);
        write_number(out, lists.len() as u128);
        lists.iter().for_each(|(tag, list)| write_list(out, *tag, list));
    }
}
/// Quest 7 on map 5: Dreadqueen Rathian at level 1, frenzied, a Rathian intruder and Kelbi in areas 2 and 3. Item 40
/// is gathered in areas 1 and 4 and in the secret area 11, item 41 only there, item 42 nowhere known.
fn table(start: u8) -> Vec<u8> {
    let mut body = Vec::new();
    let frames = vec![vec![(10, 30), (11, 5), (12, 20)], vec![(11, 12)]];
    let rewards = Rewards { guaranteed: [10].into(), frames, ..Default::default() };
    let facts = Facts {
        map: 5,
        gather_map: 5,
        hagi: 4,
        pick: 9,
        fish: 4,
        start,
        monsters: [DREAD, 0, 1, 0, 0],
        intruders: Pool { roll: 35, weights: [0, 0, 100, 0, 0], limits: [0; 5] },
        limited: BTreeMap::new(),
        levels: [1, 0, 2, 0, 0],
        frenzy: [true, false, false, false, false],
        secret_areas: 1 << 11,
        small: BTreeMap::from([(KELBI, 0b1100)]),
        rewards,
    };
    write(&mut body, &Lists::default(), &facts);
    let at = (HEADER + PAIR) as u32;
    let mut sections = vec![255; 28];
    let spots = [
        (1 << 1 | 1 << 11, vec![(40, 35), (43, 10)]),
        (1 << 1 | 1 << 4, vec![(40, 20), (43, 25)]),
        (1 << 11, vec![(41, 50), (40, 90)]),
        (0, vec![(42, 7)]),
    ];
    places(&mut sections, 5, &[(9, spots.to_vec())]);
    let fishing = at + (body.len() + sections.len()) as u32;
    // Without bait, then with Goldenfish and Burst Bait.
    let fish = [
        (4, vec![(1 << 3, vec![(50, 15)]), (1 << 3, vec![(50, 30)])]),
        (fish_key(4, 1), vec![(1 << 3, vec![(50, 90), (51, 10)])]),
        (fish_key(4, 2), vec![(1 << 3, vec![(51, 33)]), (1 << 6, vec![(51, 50)])]),
    ];
    places(&mut sections, 5, &fish);
    let monsters = at + (body.len() + sections.len()) as u32;
    let tables: [(u16, u8, u8, Vec<(u16, Drops)>); 6] = [
        (1, 4, 0, vec![(BODY, vec![(20, 9)]), (BREAK + 2, vec![(20, 75)])]),
        (DREAD, 4, 0, vec![(BODY, vec![(20, 1)])]),
        (DREAD, 4, 1, vec![(BODY, vec![(20, 2), (21, 3)]), (DROP, vec![(22, 60)])]),
        (DREAD, 4, CRYSTAL_LEVEL, vec![(FRENZY, vec![(23, 60)])]),
        (KELBI, 2, 0, vec![(BODY, vec![(30, 99)])]),
        (KELBI, 4, 0, vec![(BODY, vec![(30, 40)])]),
    ];
    sections.extend_from_slice(&(tables.len() as u32).to_le_bytes());
    for (monster, rank, level, lists) in tables {
        sections.extend_from_slice(&monster.to_le_bytes());
        sections.extend_from_slice(&[rank, level, lists.len() as u8]);
        lists.iter().for_each(|(how, list)| write_list(&mut sections, *how as u128, list));
    }
    let mut out = Vec::from(&MAGIC[..]);
    for word in [VERSION, 1, at + body.len() as u32, fishing, monsters, 7, at] {
        out.extend_from_slice(&word.to_le_bytes());
    }
    out.extend(body);
    out.extend(sections);
    out
}
/// The ways of `needs` as (need, source, how, percent, monster, areas).
fn ways(start: u8, enabled: u32, needs: &[u16]) -> Vec<(u16, usize, u16, u8, u16, Areas)> {
    let bytes = table(start);
    let found = Table::parse(&bytes).unwrap().ways(7, enabled, 1, needs, |need, item| need == item);
    found.iter().map(|w| (w.need, w.source as usize, w.how, w.percent, w.monster, w.areas)).collect()
}

#[test]
fn a_guaranteed_reward_has_one_way_and_another_its_best_frame() {
    assert_eq!(ways(0, ALL, &[10, 11]), [(10, GUARANTEED, 0, 100, 0, 0), (11, REWARD, 0, 12, 0, 0)]);
}
#[test]
fn a_deviant_reads_its_own_level_and_its_crystals() {
    // The intruder is no Deviant, so its level byte is not read.
    let twenty = [(20, LARGE_MONSTER, BODY, 2, DREAD, 0), (20, LARGE_CHANCE, BODY, 9, 1, 0)];
    let found = ways(0, ALL, &[20, 22, 23]);
    assert_eq!(found[..2], twenty);
    assert_eq!(found[2], (20, LARGE_CHANCE, BREAK + 2, 75, 1, 0));
    assert_eq!(found[3..], [(22, LARGE_MONSTER, DROP, 60, DREAD, 0), (23, LARGE_MONSTER, FRENZY, 60, DREAD, 0)]);
}
#[test]
fn an_intruder_has_its_chance() {
    let bytes = table(0);
    let found = Table::parse(&bytes).unwrap().ways(7, ALL, 1, &[20], |a, b| a == b);
    let chances: Vec<_> = found.iter().map(|w| (w.monster, w.chance)).collect();
    assert_eq!(chances, [(DREAD, 0), (1, 35), (1, 35)]);
}
#[test]
fn a_small_monster_has_its_areas_and_its_rank() {
    assert_eq!(ways(0, ALL, &[30]), [(30, SMALL_MONSTER, BODY, 40, KELBI, 0b1100)]);
}
#[test]
fn gathering_shows_each_areas_best_and_the_secret_area_only_on_a_random_start() {
    // Area 1 has 40 at 35% and 20%; the secret area's 90% is left out.
    let open = [(40, GATHERING, 0, 35, 0, 1 << 1), (40, GATHERING, 0, 20, 0, 1 << 4)];
    assert_eq!(ways(0, ALL, &[40, 41]), open);
    let random = ways(1, ALL, &[40, 41]);
    assert_eq!((&random[..2], random[2]), (&open[..], (41, SECRET_GATHERING, 0, 50, 0, 1 << 11)));
    assert_eq!(ways(0, ALL, &[42]), [(42, GATHERING, 0, 7, 0, 0)], "placed nowhere known");
}
#[test]
fn fishing_gives_the_chance_without_bait_and_a_bait_only_where_the_fish_needs_one() {
    assert_eq!(ways(0, ALL, &[50]), [(50, FISHING, 0, 30, 0, 1 << 3)], "not Goldenfish Bait's 90%");
    let baits = [
        (51, FISHING, 1, 10, 0, 1 << 3),
        (51, FISHING, 2, 50, 0, 1 << 6),
        (51, FISHING, 2, 33, 0, 1 << 3),
    ];
    assert_eq!(ways(0, ALL, &[51]), baits);
    assert_eq!([1, 2, 3].map(bait_item), [264, 263, 262]);
}
#[test]
fn a_type_adds_up_its_materials_within_one_list() {
    let bytes = table(0);
    let t = Table::parse(&bytes).unwrap();
    // Need 100 takes items 11 and 12, 43 and 40, 20 and 21.
    let found = t.ways(7, ALL, 1, &[100], |_, item| [11, 12, 20, 21, 40, 43].contains(&item));
    let short: Vec<_> = found.iter().map(|w| (w.source as usize, w.how, w.percent, w.areas)).collect();
    let monsters = [(LARGE_MONSTER, BODY, 5, 0), (LARGE_CHANCE, BODY, 9, 0), (LARGE_CHANCE, BREAK + 2, 75, 0)];
    assert_eq!(short[0], (REWARD, 0, 25, 0), "one frame's 5 and 20, not the best of each");
    assert_eq!((short[1], short[2], short[3]), (monsters[0], monsters[1], monsters[2]));
    assert_eq!(short[4], (GATHERING, 0, 45, 1 << 1 | 1 << 4), "both spots add up to 45");
}
#[test]
fn needs_come_by_surest_source_and_a_disabled_source_is_left_out() {
    let order: Vec<_> = ways(0, ALL, &[50, 40, 22, 11, 10]).iter().map(|w| w.0).collect();
    assert_eq!(order, [10, 11, 22, 40, 40, 50]);
    assert_eq!(ways(0, ALL & !(1 << GUARANTEED), &[10]), [(10, REWARD, 0, 30, 0, 0)]);
    let bytes = table(0);
    assert_eq!(Table::parse(&bytes).unwrap().ways(8, ALL, 1, &[10], |a, b| a == b), []);
}
#[test]
fn a_named_twice_item_adds_up_and_nothing_counts() {
    assert_eq!(drops([(5, 40), (5, 35), (0, 25)]), [(5, 75)]);
    assert_eq!(drops([(6, 25), (7, 40)]), [(6, 38), (7, 62)], "the game rolls over the list's own total");
    assert_eq!(drops([(0, 100), (9, 0)]), []);
}
