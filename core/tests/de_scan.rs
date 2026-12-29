//! Tests for `de_scan`: Definitive Edition's quest table read from a module image built here in its layout.
use std::collections::BTreeMap;
use wishfinder_core::{de_scan::scan, intruders::Pool, quest_build::Romfs};

const BASE: u32 = 0x1000_0000;
const ENTRIES: usize = 0x400;
const STAGES: usize = 0xa00;
const TOURS: usize = 0xb00;
const QUEST_MAPS: usize = 0xc00;

/// Files that exist; their bytes do not matter.
struct Files(Vec<String>);
impl Romfs for Files {
    fn read(&mut self, path: &str, _: u32, _: &mut [u8]) -> bool {
        self.0.iter().any(|p| p == path)
    }
    fn inflate(&mut self, _: &[u8], _: &mut [u8]) -> bool {
        false
    }
}

struct Image {
    bytes: Vec<u8>,
    strings: BTreeMap<&'static str, u32>,
    /// How much earlier the fields after `quests` sit: 48 in 6.1.0's entries, which drop `quest_slots[12]`.
    shift: usize,
}
impl Image {
    fn new(names: &[&'static str], step: usize) -> Self {
        let shift = if step < 200 { 48 } else { 0 };
        let mut img = Image { bytes: vec![0; 0x1000], strings: BTreeMap::new(), shift };
        let mut at = 0x10;
        for name in names {
            img.bytes[at..at + name.len()].copy_from_slice(name.as_bytes());
            img.strings.insert(name, BASE + at as u32);
            at += name.len() + 4;
        }
        img
    }
    fn u8(&mut self, at: usize, v: u8) {
        self.bytes[at] = v;
    }
    fn u16(&mut self, at: usize, v: u16) {
        self.bytes[at..at + 2].copy_from_slice(&v.to_le_bytes());
    }
    fn u32(&mut self, at: usize, v: u32) {
        self.bytes[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    /// One `port_monster`: name, em_id, standin_id, quests, owner, stage, standin_alt and mask, guest_in, stage_mask.
    #[allow(clippy::too_many_arguments)]
    fn entry(&mut self, at: usize, name: &'static str, em: u16, standin: u16, quests: &[u32], owner: i32, stage: u8) {
        self.u32(at, self.strings[name]);
        self.u16(at + 4, em);
        self.u16(at + 10, standin);
        for (k, q) in quests.iter().enumerate() {
            self.u32(at + 20 + 4 * k, *q);
        }
        self.u32(at + 120 - self.shift, owner as u32);
        self.u8(at + 124 - self.shift, stage);
    }
}

fn enemy(em: u16) -> String {
    format!("arc/enemy/em{:03}_{:02}.arc", em & 0xff, em >> 8)
}

/// Four monsters at `step` bytes apart: alpha (a map, its tail a companion), beta (an alternative stand-in in its
/// second quest), gamma (a guest in beta's first quest, not installed). One map, two tours, one quest map.
fn image(step: usize) -> (Vec<u8>, Vec<(Vec<u8>, u16)>, Vec<u32>, Files) {
    let mut img = Image::new(&["alpha", "alpha_tail", "beta", "gamma", "mapx"], step);
    let shift = img.shift;
    let at = |i: usize| ENTRIES + i * step;
    img.entry(at(0), "alpha", 0x159, 0x18, &[5001, 5002], -1, 1);
    img.entry(at(1), "alpha_tail", 0x15b, 0xf, &[], 0, 0);
    img.entry(at(2), "beta", 0x139, 0x39, &[6001, 6002], -1, 0);
    img.u16(at(2) + 146 - shift, 0x439);
    img.u16(at(2) + 148 - shift, 0b10);
    img.entry(at(3), "gamma", 0x14c, 0x4c, &[7001], -1, 0);
    img.u32(at(3) + 152 - shift, 6001);
    if step >= 202 - shift {
        // stage_mask: only alpha's first quest runs on its map; the quest map puts its second there too.
        img.u16(at(0) + 200 - shift, 0b01);
    }
    img.u32(STAGES, img.strings["mapx"]);
    img.u8(STAGES + 4, 24);
    img.u8(STAGES + 5, 30);
    img.u32(TOURS, 8001);
    img.u8(TOURS + 4, 1);
    img.u8(TOURS + 6, 1);
    img.u32(TOURS + 8, 8002);
    img.u32(QUEST_MAPS, 5002);
    img.u8(QUEST_MAPS + 4, 1);
    let packages = [("alpha", 0x159), ("alpha_tail", 0x15b), ("beta", 0x139), ("gamma", 0x14c)];
    let packages = packages.iter().map(|(n, em)| (n.as_bytes().to_vec(), *em)).collect();
    let quests = vec![5001, 5002, 6001, 6002, 7001, 8001, 8002];
    let mut files: Vec<String> = [0x159, 0x15b, 0x139].into_iter().map(enemy).collect();
    files.push("arc/stage/m30d/m30d.arc".into());
    (img.bytes, packages, quests, Files(files))
}

#[test]
fn a_4_0_0_layout_gives_each_quest_its_monsters_and_map() {
    each_quest_gets_its_monsters_and_map(208);
}

#[test]
fn a_6_1_0_layout_without_quest_slots_reads_the_same_table() {
    each_quest_gets_its_monsters_and_map(160);
}

#[test]
fn entries_too_short_for_either_layout_give_no_table() {
    let (bytes, packages, quests, mut fs) = image(152);
    assert_eq!(scan(&bytes, BASE, &packages, &quests, &mut fs), None);
}

fn each_quest_gets_its_monsters_and_map(step: usize) {
    let (bytes, packages, quests, mut fs) = image(step);
    let s = scan(&bytes, BASE, &packages, &quests, &mut fs).expect("table found");
    assert_eq!((s.monsters, s.maps, s.tours, s.quest_maps), (4, 1, 2, 1));
    let alpha = vec![(0x18, 0x159), (0xf, 0x15b)];
    assert_eq!(s.quests[&5001], (alpha.clone(), Some((24, 30))));
    assert_eq!(s.quests[&5002], (alpha, Some((24, 30))), "the quest map wins over stage_mask");
    assert_eq!(s.quests[&6001], (vec![(0x39, 0x139)], None), "gamma is not installed, so it is no guest");
    assert_eq!(s.quests[&6002], (vec![(0x439, 0x139)], None));
    assert_eq!(s.quests[&8001], (vec![], Some((24, 30))));
    assert!(!s.quests.contains_key(&7001) && !s.quests.contains_key(&8002));
}

#[test]
fn a_3_x_layout_puts_every_quest_of_a_monster_with_a_map_on_it() {
    let (mut bytes, packages, quests, mut fs) = image(200);
    // No quest maps before 4.0.0: this record is not read.
    bytes[QUEST_MAPS + 4] = 0;
    let s = scan(&bytes, BASE, &packages, &quests, &mut fs).expect("table found");
    assert_eq!(s.quest_maps, 0);
    assert_eq!(s.quests[&5002].1, Some((24, 30)), "no stage_mask: all of alpha's quests");
}

#[test]
fn hits_off_one_stride_or_alone_give_no_table() {
    let (mut bytes, packages, quests, mut fs) = image(208);
    // Move beta's name pointer and ID 4 bytes on: its hit is no longer a multiple of the others' gap.
    let beta = ENTRIES + 2 * 208;
    let moved: Vec<u8> = bytes[beta..beta + 8].to_vec();
    bytes[beta..beta + 8].fill(0);
    bytes[beta + 4..beta + 12].copy_from_slice(&moved);
    assert_eq!(scan(&bytes, BASE, &packages, &quests, &mut fs), None);
    let (bytes, packages, quests, mut fs) = image(208);
    assert_eq!(scan(&bytes, BASE, &packages[..1], &quests, &mut fs), None, "one hit gives no stride");
}

/// Writes a NUL-terminated name at `at` and a map-like record at `record`: its pointer, GU stage and folder.
fn map_record(bytes: &mut [u8], record: usize, at: usize, name: &str, stage: u8, folder: u8) {
    bytes[at..at + name.len()].copy_from_slice(name.as_bytes());
    bytes[record..record + 4].copy_from_slice(&(BASE + at as u32).to_le_bytes());
    bytes[record + 4] = stage;
    bytes[record + 5] = folder;
}

#[test]
fn a_stray_map_record_whole_strides_away_is_not_part_of_the_table() {
    const STEP: usize = 204;
    let (mut bytes, packages, quests, mut fs) = image(208);
    // A second map record makes the real table hold two hits.
    map_record(&mut bytes, STAGES + STEP, 0x110, "mapy", 13, 31);
    fs.0.push("arc/stage/m31d/m31d.arc".into());
    // A text pointer whose next word reads as stage 11, folder 30, two records before the table.
    map_record(&mut bytes, STAGES - 2 * STEP, 0x100, "ready", 11, 30);
    let s = scan(&bytes, BASE, &packages, &quests, &mut fs).expect("table found");
    assert_eq!(s.maps, 2, "the stray's own array holds one hit");
    assert_eq!(s.quests[&5001].1, Some((24, 30)), "stage 1 is still the first real map");
    // Two strays one record apart, an empty record before the table: two arrays of two hits each.
    map_record(&mut bytes, STAGES - 3 * STEP, 0x118, "set", 11, 30);
    assert_eq!(scan(&bytes, BASE, &packages, &quests, &mut fs), None, "two arrays tie: no table");
}

#[test]
fn stray_map_records_at_other_distances_do_not_hide_the_table() {
    const STEP: usize = 256;
    let (mut bytes, packages, quests, mut fs) = image(160);
    // The table's second and third maps; only the first and third are installed.
    map_record(&mut bytes, STAGES + STEP, 0x110, "mapy", 13, 31);
    map_record(&mut bytes, STAGES + 2 * STEP, 0x118, "mapz", 18, 34);
    fs.0.push("arc/stage/m34d/m34d.arc".into());
    // 6.1.0-pre.4's case: two text pointers 12 bytes apart that read as records of an installed folder.
    map_record(&mut bytes, STAGES - 0x80, 0x100, "Z", 4, 30);
    map_record(&mut bytes, STAGES - 0x80 + 12, 0x108, "ar", 20, 30);
    // The image's tours and quest maps sit where the second and third records went.
    let s = scan(&bytes, BASE, &packages, &quests, &mut fs).expect("table found");
    assert_eq!(s.maps, 3);
    assert_eq!(s.quests[&5001].1, Some((24, 30)), "stage 1 is the table's first map");
}

#[test]
fn a_guest_added_by_the_mod_and_an_upgrade_from_its_frenzy_rows() {
    let mut img = Image::new(&["alpha", "alpha_tail", "beta", "gamma", "delta", "mapx"], 208);
    let at = |i: usize| ENTRIES + i * 208;
    img.entry(at(0), "alpha", 0x159, 0x18, &[5001], -1, 0);
    img.entry(at(1), "alpha_tail", 0x15b, 0xf, &[], 0, 0);
    img.entry(at(2), "beta", 0x139, 0x39, &[6001], -1, 0);
    img.entry(at(3), "gamma", 0x14c, 0x4c, &[7001], -1, 0);
    img.u32(at(3) + 152, 6001);
    // Delta, an Apex of beta's species, owns no quest: its frenzy row in beta's quest upgrades the slot.
    img.entry(at(4), "delta", 0x339, 0, &[], -1, 0);
    // s_guest_adds: gamma in beta's 6001, boss slot 3, weight 30.
    img.u16(0xd00, 6001);
    img.u16(0xd02, 0x14c);
    img.u8(0xd04, 3);
    img.u8(0xd05, 30);
    // s_quests: delta in boss slot 2 (row slot 3), alpha in its own quest; then the zero quest.
    for (k, (q, id, state, slot)) in [(6001u32, 0x339u16, 20u8, 3u8), (5001, 0x159, 1, 0)].iter().enumerate() {
        img.u32(0xe00 + 8 * k, *q);
        img.u16(0xe04 + 8 * k, *id);
        img.u8(0xe06 + 8 * k, *state);
        img.u8(0xe07 + 8 * k, *slot);
    }
    let packages = [("alpha", 0x159), ("alpha_tail", 0x15b), ("beta", 0x139), ("gamma", 0x14c), ("delta", 0x339)];
    let packages: Vec<_> = packages.iter().map(|(n, em)| (n.as_bytes().to_vec(), *em)).collect();
    let files = [0x159, 0x15b, 0x139, 0x14c, 0x339].into_iter().map(enemy).collect();
    let s = scan(&img.bytes, BASE, &packages, &[5001, 6001, 7001], &mut Files(files)).expect("table found");
    assert_eq!(s.guest_adds[&6001], [(3, 0x4c, 30)]);
    assert_eq!(s.upgrades[&6001], [(0x339, 3)]);
    assert!(!s.upgrades.contains_key(&5001), "a row in the entry's own quest is no upgrade");
    let mut monsters = [0x39, 0, 0x39, 0, 0];
    let mut pool = Pool { roll: 21, weights: [0, 0, 70, 0, 0], limits: [0; 5] };
    s.add_guests(6001, &mut monsters, &mut pool);
    assert_eq!((monsters, pool.weights, pool.roll), ([0x39, 0, 0x39, 0x4c, 0], [0, 0, 70, 30, 0], 30));
    s.upgrade(6001, &mut monsters);
    assert_eq!(monsters, [0x39, 0, 0x339, 0x4c, 0], "only the row's slot");
}
