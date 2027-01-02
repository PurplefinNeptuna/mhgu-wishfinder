//! Tests for the quest table's fishing: baits, Definitive Edition's own lists, and the areas of a map it adds.
mod quest_files;
use quest_files::*;
use wishfinder_core::{
    quest_build::*,
    quest_spawns::{Quest, Spawns},
    quests::{FISHING, Table},
    ways::bait_item,
};

/// Quest 101 on stage 1, which Definitive Edition loads as `m39`. Its one fishing spot is in area 3.
const FOLDER: u8 = 39;
/// The places of fish 362, 364, 369 and 374 in `FISH_ITEMS`.
const RATES: [(u16, usize); 4] = [(362, 0), (364, 2), (369, 8), (374, 13)];

fn fish_rows(rows: &[(u8, u8, &[(u16, u8)])]) -> Vec<u8> {
    let mut d = vec![0u8; 8];
    d[4] = rows.len() as u8;
    for (area, bait, fish) in rows {
        let mut row = [0u8; 24];
        row[..3].copy_from_slice(&[1, *area, *bait]);
        for (item, rate) in *fish {
            row[4 + RATES.iter().find(|r| r.0 == *item).unwrap().1] = *rate;
        }
        d.extend_from_slice(&row);
    }
    d
}
/// One row of a package's `FI3U` chunk.
fn de_row(area: u8, bait: u8, levels: u8, fish: &[(u16, u8)]) -> Vec<u8> {
    let mut row = vec![FOLDER, area, bait, levels];
    fish.iter().for_each(|(item, percent)| row.extend([*percent, 1, *item as u8, (*item >> 8) as u8]));
    row.push(255);
    row.resize(36, 0);
    row
}
/// A map's package: `MH4P` with no monster and one `FI3U` chunk.
fn package(rows: &[Vec<u8>]) -> Vec<u8> {
    let mut d = vec![0u8; 0x20];
    d[..8].copy_from_slice(b"MH4P\x01\0\x01\0");
    d.extend_from_slice(b"FI3U");
    d.extend([0x2c, 4 + rows.len() as u32 * 36, rows.len() as u32].map(u32::to_le_bytes).concat());
    d.extend(rows.concat());
    d
}
fn files() -> Files {
    let mut fs = romfs();
    let rows: [(u8, u8, &[(u16, u8)]); 5] = [
        (3, 0, &[(364, 10), (362, 30)]),
        (3, 1, &[(364, 100)]),
        (3, 2, &[(369, 100)]),
        (3, 4, &[(374, 100)]),
        (5, 0, &[(362, 90), (364, 10)]),
    ];
    fs.0.insert(QUEST_LIST.into(), arc(&[("fish", TYPE_FISH, fish_rows(&rows))]));
    let map = [("m01d\\m01d_low", TYPE_IPL, ipl()), ("stage\\m01d\\m01a03d-info", TYPE_SIS, sis(11))];
    fs.0.insert(format!("{MAP_DIR}/m{FOLDER}.arc"), arc(&map));
    fs
}
/// Quest 101's icon fish, the ways to catch each fish as (item, bait, percent, areas), and the files skipped.
type Caught = (Vec<u16>, Vec<(u16, u16, u8, u128)>, u32);
fn caught(fs: &mut Files, folder: u8) -> Caught {
    let bosses = vec![wishfinder_core::quest_spawns::Boss {
        slot: 0,
        monster: 7,
        stand_in: 7,
        weight: 0,
        crystals: Vec::new(),
    }];
    let quests = [(101, Quest { stage: 1, folder, chance: 0, bosses })].into();
    let mut b = Builder::new([String::from("q0000101.arc")])
        .with_spawns(Spawns { release: String::new(), quests })
        .with_de_packages(fs.0.keys().filter_map(|k| k.strip_prefix("mhgu_de/").map(String::from)).collect::<Vec<_>>());
    assert_eq!(b.step(fs, 1), Ok(true));
    assert_eq!(b.mismatched, 0);
    let bytes = b.finish(fs).unwrap();
    let table = Table::parse(&bytes).unwrap();
    let all = [362, 363, 364, 369, 374];
    let icons = all.into_iter().filter(|&i| table.best_by_shape(101, 1 << FISHING, 1, |item| item == i)[3].is_some());
    let ways = table.ways(101, 1 << FISHING, 1, &all, |a, b| a == b);
    (icons.collect(), ways.iter().map(|w| (w.need, w.how, w.percent, w.areas)).collect(), b.skipped)
}

#[test]
fn a_fish_shows_its_chance_without_bait_and_only_a_fish_that_needs_bait_names_one() {
    let (icons, ways, _) = caught(&mut files(), 0);
    let spots = [(362, 0, 90, 1 << 5), (362, 0, 75, 1 << 3), (364, 0, 25, 1 << 3), (364, 0, 10, 1 << 5)];
    assert_eq!(ways[..4], spots);
    assert_eq!(ways[4..], [(369, 2, 100, 1 << 3)]);
    assert_eq!(bait_item(2), 263, "Burst Bait");
    assert_eq!(icons, [362, 364, 369], "the Prowler skill's list is not a hunter's");
}
#[test]
fn a_map_the_mod_adds_keeps_its_stages_fish_where_it_has_a_spot() {
    let (icons, ways, skipped) = caught(&mut files(), FOLDER);
    assert_eq!(ways, [(362, 0, 75, 1 << 3), (364, 0, 25, 1 << 3), (369, 2, 100, 1 << 3)]);
    assert_eq!((icons, skipped), (vec![362, 364, 369], 0));
}
#[test]
fn a_maps_own_fish_replace_its_stages() {
    let mut fs = files();
    // The quest's level is 0: bit 0. Item 0 is a catch of nothing.
    let rows = [
        de_row(0, 0, 0b01011, &[(0, 20), (363, 80)]),
        de_row(4, 0, 0b00100, &[(364, 100)]),
        de_row(4, 2, 0b11111, &[(369, 50), (363, 50)]),
        de_row(4, 4, 0b11111, &[(374, 8)]),
    ];
    fs.0.insert(format!("{DE_DIR}/map.bin"), package(&rows));
    let (icons, ways, skipped) = caught(&mut fs, FOLDER);
    assert_eq!(ways, [(363, 0, 80, 1), (369, 2, 50, 1 << 4)]);
    assert_eq!((icons, skipped), (vec![363, 369], 0));
    assert_eq!(caught(&mut fs, 0).1.len(), 5, "the game's own map keeps the game's fish");
    // Another layout: nothing of it is used, and the file counts as skipped.
    let mut other = package(&rows);
    other[0x2c] = 3;
    fs.0.insert(format!("{DE_DIR}/map.bin"), other);
    let (icons, _, skipped) = caught(&mut fs, FOLDER);
    assert_eq!((icons, skipped), (vec![362, 364, 369], 1));
}
