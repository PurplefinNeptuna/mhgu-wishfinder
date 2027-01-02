//! Tests for `wishfinder_core::quest_build`.
mod quest_files;
use quest_files::*;
use std::{
    collections::BTreeMap,
    format,
    string::String,
    vec,
    vec::Vec,
};
use wishfinder_core::quests::LARGE_CHANCE;
use wishfinder_core::quest_build::*;
use wishfinder_core::quest_spawns;
use wishfinder_core::quests::{GATHERING, SECRET_GATHERING, SMALL_MONSTER, SOURCES, Table};
use wishfinder_core::ways::*;

/// The built bytes back as quest -> eight item lists, by the format `finish` writes.
fn decode(bytes: &[u8]) -> BTreeMap<u32, Vec<Vec<u16>>> {
    let n = u32_at(bytes, 8).unwrap() as usize;
    (0..n)
        .map(|i| {
            let (q, mut at) = (u32_at(bytes, 24 + i * 8).unwrap(), u32_at(bytes, 28 + i * 8).unwrap() as usize);
            let lists = (0..SOURCES)
                .map(|source| {
                    let len = u16_at(bytes, at).unwrap() as usize;
                    let v = (0..len).map(|k| u16_at(bytes, at + 2 + k * 2).unwrap()).collect();
                    at += 2 + len * 2;
                    if source == LARGE_CHANCE {
                        at += 2 + u16_at(bytes, at).unwrap() as usize * 3;
                    }
                    v
                })
                .collect();
            (q, lists)
        })
        .collect()
}

#[test]
fn builds_every_source_in_steps() {
    let mut fs = romfs();
    let names = ["q0000102.arc", "gq.arc", "q0000101.arc", "q0000101.arc"].map(String::from);
    let mut b = Builder::new(names);
    assert_eq!(b.total(), 2, "only q*.arc, once each");
    assert_eq!(b.step(&mut fs, 1), Ok(false));
    assert_eq!(b.step(&mut fs, 1), Ok(true));
    assert_eq!(b.skipped, 0);
    let bytes = b.finish(&mut fs).unwrap();
    assert_eq!(Table::parse(&bytes).map(|t| t.len()), Some(2));
    let t = decode(&bytes);
    assert_eq!(
        t[&101],
        [vec![1300], vec![1300], vec![1302, 1400, 1401], vec![], vec![], vec![1303], vec![364], vec![]]
    );
    // em007_00 at rank 0: 1302 a body carve, 1400 the capture, 1401 a break of part 1.
    let lists = vec![(BODY, vec![(1302, 100)]), (CAPTURE, vec![(1400, 100)]), (BREAK + 1, vec![(1401, 100)])];
    let lists: Lists = lists.into_iter().map(|(how, list)| (how as u128, list)).collect();
    assert_eq!(section(&bytes, 20), [(vec![7, 0, 0, 0], lists)]);
    assert_eq!(t[&102][2], Vec::<u16>::new(), "no monster, no carves");
}

#[test]
fn a_bui_section_starts_after_every_earlier_pair_and_only_its_first_code_is_reached() {
    let mut r = vec![0u8; BUI_RECORD];
    // An empty pair before the break still moves its start by one; the second 20 is never looked up.
    r[2..10].copy_from_slice(&[10, 1, 0, 0, 20, 1, 20, 1]);
    for (k, rate, item) in [(0, 50u8, 1u16), (1, 255, 0), (2, 0, 9), (3, 40, 2), (4, 255, 0), (5, 30, 3), (6, 255, 0)] {
        r[38 + k * 4] = rate;
        r[38 + k * 4 + 2..38 + k * 4 + 4].copy_from_slice(&item.to_le_bytes());
    }
    assert_eq!(bui_lists(&r), [(10, vec![(1, 100)]), (20, vec![(2, 100)])]);
}

#[test]
fn an_intruders_captures_and_breaks_count_as_chance() {
    let mut fs = romfs();
    let mut q = quest(104, 0);
    let mib_at = 12 + 3 * ENTRY;
    // Slot 3 holds em007; mStrayRand 50 and its slot chance 50 make it an intruder.
    q[mib_at + 100 + 13 * 2..mib_at + 102 + 13 * 2].copy_from_slice(&7u16.to_le_bytes());
    q[mib_at + 204] = 50;
    q[mib_at + 204 + 6] = 50;
    fs.0.insert(format!("{QUEST_DIR}/q0000104.arc"), q);
    let mut b = Builder::new([String::from("q0000104.arc")]);
    assert_eq!(b.step(&mut fs, 1), Ok(true));
    let t = decode(&b.finish(&mut fs).unwrap());
    assert_eq!((t[&104][2].clone(), t[&104][4].clone()), (vec![], vec![1302, 1400, 1401]));
}

/// A section's tables back as (key bytes, lists): the offset word at `head`; gathering skips its 28 secret-area bytes,
/// and monsters have a 4-byte key.
type Lists = Vec<(u128, Drops)>;
fn section(bytes: &[u8], head: usize) -> Vec<(Vec<u8>, Lists)> {
    let mut at = u32_at(bytes, head).unwrap() as usize + if head == 12 { 28 } else { 0 };
    let mut take = |n: usize| {
        at += n;
        &bytes[at - n..at]
    };
    fn number<'a>(take: &mut impl FnMut(usize) -> &'a [u8]) -> u128 {
        let byte = take(1)[0];
        (byte & 0x7f) as u128 | if byte > 0x7f { number(take) << 7 } else { 0 }
    }
    let half = |b: &[u8]| u16::from_le_bytes([b[0], b[1]]);
    let n = u32::from_le_bytes(take(4).try_into().unwrap());
    (0..n)
        .map(|_| {
            let key = take(if head == 20 { 4 } else { 2 }).to_vec();
            let count = number(&mut take);
            let lists = (0..count).map(|_| {
                let (tag, n) = (number(&mut take), number(&mut take) as usize);
                (tag, take(n * 3).chunks_exact(3).map(|r| (half(r), r[2])).collect())
            });
            (key, lists.collect())
        })
        .collect()
}

/// A pop list whose first list holds one point per item set, every draw at rate 30.
fn pop_list(points: &[&[u16]]) -> Vec<u8> {
    let table = points.len() * 8;
    let mut d = vec![0u8; 0x24 + table];
    d[0x10..0x14].copy_from_slice(&(points.len() as u32).to_le_bytes());
    let mut draws = Vec::new();
    for (i, items) in points.iter().enumerate() {
        let at = 0x24 + i * 8;
        d[at..at + 4].copy_from_slice(&((table + draws.len()) as u32).to_le_bytes());
        d[at + 4..at + 8].copy_from_slice(&(items.len() as u32 + 1).to_le_bytes());
        for item in *items {
            draws.extend_from_slice(&[30, 1]);
            draws.extend_from_slice(&item.to_le_bytes());
        }
        draws.extend_from_slice(&[255, 0, 0, 0]);
    }
    d[0x14..0x18].copy_from_slice(&((table + draws.len()) as u32).to_le_bytes());
    d.extend(draws);
    d
}
/// A pop set of 12 areas placing first-list point `p` in area `a` for each (a, p); sections 2 and 3 empty.
fn pop_set(placed: &[(usize, u8)]) -> Vec<u8> {
    pop_set_of(12, placed)
}
fn pop_set_of(areas: usize, placed: &[(usize, u8)]) -> Vec<u8> {
    let heads = areas * 8;
    let mut first = vec![0u8; heads];
    let mut records = Vec::new();
    for a in 0..areas {
        let points: Vec<u8> = placed.iter().filter(|(x, _)| *x == a).map(|(_, p)| *p).collect();
        first[a * 8..a * 8 + 4].copy_from_slice(&((heads + records.len()) as u32).to_le_bytes());
        first[a * 8 + 4..a * 8 + 8].copy_from_slice(&(points.len() as u32).to_le_bytes());
        for p in points {
            let mut r = [0u8; 36];
            r[0] = p;
            records.extend_from_slice(&r);
        }
    }
    first.extend(records);
    let x = first.len() as u32;
    let mut d = vec![0u8; 0x34];
    d[..4].copy_from_slice(b"IPS\0");
    d[8] = areas as u8;
    for (word, value) in [(6, x), (7, x), (9, heads as u32), (10, x + heads as u32)] {
        d[word * 4..word * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    d.extend(first);
    d.extend(vec![0u8; heads * 2]);
    d
}

#[test]
fn secret_area_gathering_needs_a_random_start_and_the_areas_are_kept() {
    let mut fs = romfs();
    // Dunes (map 5): point 0 (1303) in area 1, point 1 (332) only in area 11, its secret area.
    fs.0.insert(
        format!("{MAP_DIR}/m05.arc"),
        arc(&[
            ("m05d\\m05d_low", TYPE_IPL, pop_list(&[&[1303], &[332]])),
            ("stage\\m05d\\m05d", TYPE_SET, pop_set(&[(1, 0), (11, 1)])),
        ]),
    );
    let mib_at = 12 + 3 * ENTRY;
    let on_dunes = |id: u32, start: u8| {
        let mut q = quest(id, 0);
        q[mib_at + 20] = 5;
        q[mib_at + 21] = start;
        q
    };
    fs.0.insert(format!("{QUEST_DIR}/q0000201.arc"), on_dunes(201, 0));
    fs.0.insert(format!("{QUEST_DIR}/q0000202.arc"), on_dunes(202, 1));
    let mut b = Builder::new(["q0000201.arc", "q0000202.arc"].map(String::from));
    assert_eq!(b.step(&mut fs, 8), Ok(true));
    let bytes = b.finish(&mut fs).unwrap();
    let t = decode(&bytes);
    assert_eq!(
        (t[&201][GATHERING].clone(), t[&201][SECRET_GATHERING].clone()),
        (vec![1303], vec![]),
        "a camp start never gets there"
    );
    assert_eq!((t[&202][GATHERING].clone(), t[&202][SECRET_GATHERING].clone()), (vec![1303], vec![332]));
    assert_eq!(section(&bytes, 12), [(vec![5, 1], vec![(1 << 1, vec![(1303, 100)]), (1 << 11, vec![(332, 100)])])]);
    assert_eq!(bytes[u32_at(&bytes, 12).unwrap() as usize + 5], 11, "Dunes' secret area");
    // The fishing table's row: map 1, area 0, level 0, fish 364.
    assert_eq!(section(&bytes, 16), [(vec![1, 0], vec![(1, vec![(364, 100)])])]);
}

/// A map past the game's 28 with more areas than any of its maps, and a point with more items than one byte counts.
#[test]
fn a_map_a_mod_adds_has_no_size_limit() {
    let mut fs = romfs();
    let many: Vec<u16> = (1000..1300).collect();
    let map = [
        ("m99d\\m99d_low", TYPE_IPL, pop_list(&[&[500], &many])),
        ("s\\m99d", TYPE_SET, pop_set_of(100, &[(15, 0), (99, 0), (43, 1)])),
    ];
    fs.0.insert(format!("{MAP_DIR}/m99.arc"), arc(&map));
    let mut q = quest(601, 0);
    q[12 + 3 * ENTRY + 20] = 99;
    fs.0.insert(format!("{QUEST_DIR}/q0000601.arc"), q);
    let mut b = Builder::new([String::from("q0000601.arc")]);
    assert_eq!(b.step(&mut fs, 1), Ok(true));
    let bytes = b.finish(&mut fs).unwrap();
    assert_eq!(decode(&bytes)[&601][GATHERING].len(), 301, "every item of both points");
    let ways = Table::parse(&bytes).unwrap().ways(601, u32::MAX, 1, &[500, 1299], |a, b| a == b);
    let found: Vec<_> = ways.iter().map(|w| (w.need, w.source as usize, w.areas)).collect();
    assert_eq!(found, [(500, GATHERING, 1 << 15 | 1 << 99), (1299, GATHERING, 1 << 43)]);
}

/// An MH4P package for `monster` holding `BUI` chunks of one capture section each: (tag byte, item).
fn de_package_file(monster: u16, chunks: &[(u8, u16)]) -> Vec<u8> {
    let mut d = vec![0u8; 0x20 + chunks.len() * 12];
    d[..4].copy_from_slice(b"MH4P");
    d[4] = 1;
    d[6..8].copy_from_slice(&(chunks.len() as u16).to_le_bytes());
    d[0x1c..0x20].copy_from_slice(&(monster as u32).to_le_bytes());
    for (i, (tag, item)) in chunks.iter().enumerate() {
        let offset = d.len() as u32;
        // One section (code 10, one record), padded to 4 bytes, then the record and its end.
        let mut chunk = vec![1, 0, 0, 0, 2, 0, 0, 0, 10, 1, 0, 0, 100, 1];
        chunk.extend_from_slice(&item.to_le_bytes());
        chunk.extend_from_slice(&[255, 0, 0, 0]);
        let at = 0x20 + i * 12;
        d[at..at + 3].copy_from_slice(b"BUI");
        d[at + 3] = *tag;
        d[at + 4..at + 8].copy_from_slice(&offset.to_le_bytes());
        d[at + 8..at + 12].copy_from_slice(&(chunk.len() as u32).to_le_bytes());
        d.extend(chunk);
    }
    d
}

#[test]
fn a_definitive_edition_package_answers_before_the_game_by_rank_then_for_every_rank() {
    let mut fs = romfs();
    // em007's package: BUI4 gives 1504, BUI (every rank) gives 1500. The game's bui_s0 record gives 1400/1401.
    fs.0.insert(format!("{DE_DIR}/em007.bin"), de_package_file(7, &[(b'4', 1504), (b' ', 1500)]));
    fs.0.insert(format!("{DE_DIR}/notes.txt"), Vec::new());
    let mut g = quest(301, 7);
    g[12 + 3 * ENTRY + 46] = 4;
    fs.0.insert(format!("{QUEST_DIR}/q0000301.arc"), g);
    let build = |fs: &mut Files, packages: &[&str]| {
        let mut b = Builder::new(["q0000101.arc", "q0000301.arc"].map(String::from))
            .with_de_packages(packages.iter().map(|n| String::from(*n)));
        assert_eq!(b.step(fs, 8), Ok(true));
        let bytes = b.finish(fs).unwrap();
        (decode(&bytes), section(&bytes, 20))
    };
    let (t, origins) = build(&mut fs, &["em007.bin", "notes.txt"]);
    assert_eq!(t[&101][2], [1302, 1500], "rank 0 has no BUI0, so BUI answers; the game's record is not read");
    assert_eq!(t[&301][2], [1504], "rank 4 takes BUI4 (no carve table at rank 4)");
    let lists = vec![(BODY, vec![(1302, 100)]), (CAPTURE, vec![(1500, 100)])];
    let lists: Lists = lists.into_iter().map(|(how, list)| (how as u128, list)).collect();
    assert!(origins.contains(&(vec![7, 0, 0, 0], lists)));
    let (t, _) = build(&mut fs, &[]);
    assert_eq!(t[&101][2], [1302, 1400, 1401], "without the package, the game's record");
}

#[test]
fn an_alias_map_finds_its_pop_set_by_the_lists_own_name() {
    let mut fs = romfs();
    // Definitive Edition's m30 keeps the Ruined Pinnacle's names: m24d_low and stage\m24d\m24d.
    fs.0.insert(
        format!("{MAP_DIR}/m30.arc"),
        arc(&[("m24d\\m24d_low", TYPE_IPL, pop_list(&[&[1303]])), ("stage\\m24d\\m24d", TYPE_SET, pop_set(&[(2, 0)]))]),
    );
    let mut q = quest(401, 0);
    q[12 + 3 * ENTRY + 20] = 30;
    fs.0.insert(format!("{QUEST_DIR}/q0000401.arc"), q);
    let mut b = Builder::new([String::from("q0000401.arc")]);
    assert_eq!(b.step(&mut fs, 8), Ok(true));
    let bytes = b.finish(&mut fs).unwrap();
    assert_eq!(section(&bytes, 12), [(vec![30, 1], vec![(1 << 2, vec![(1303, 100)])])]);
}

/// Definitive Edition's list: one Low Rank Fortress quest, 11491, whose Kushala (0x18) is Gogmazios (0x59) in area
/// folder 28. The mod adds Rajang (0x17) to slot 4, frenzied: item 1900 at 60% or 1901 at 40%.
fn quest_list() -> Vec<u8> {
    let table = |size: u32, rows: &[Vec<u8>]| {
        let head = [1, rows.len() as u32, size].map(u32::to_le_bytes).concat();
        [head, rows.concat()].concat()
    };
    let quest = 11491u32.to_le_bytes();
    let spawn = |monster: u16, stand_in: u16, drops: u16, tail: [u8; 6]| {
        let ids = [monster, stand_in, drops].map(u16::to_le_bytes).concat();
        [&quest[..], &ids, &tail].concat()
    };
    let mut drop = vec![60, 1, 0, 0, 40, 1, 0, 0];
    drop[2..4].copy_from_slice(&1900u16.to_le_bytes());
    drop[6..8].copy_from_slice(&1901u16.to_le_bytes());
    drop.resize(20, 0);
    let sections = [
        (*b"RELE", b"6.1.0\0".to_vec()),
        (*b"NEW ", vec![9; 4]),
        // Two bytes past the row this version has, as a later release may add.
        (*b"QUST", table(10, &[[&quest[..], &[26, 28, 30, 0, 9, 9]].concat()])),
        (*b"SPWN", table(16, &[spawn(0x59, 0x18, 0, [0; 6]), spawn(0x17, 0, 1, [4, 1, 100, 0, 0, 0])])),
        (*b"DROP", table(20, &[drop])),
    ];
    let mut d = vec![0; 32 + sections.len() * 12];
    d[..8].copy_from_slice(&[b'M', b'H', b'4', b'P', 2, 0, sections.len() as u8, 0]);
    for (i, (tag, bytes)) in sections.into_iter().enumerate() {
        let entry = [&tag[..], &(d.len() as u32).to_le_bytes(), &(bytes.len() as u32).to_le_bytes()].concat();
        d[32 + i * 12..44 + i * 12].copy_from_slice(&entry);
        d.extend(bytes);
    }
    d
}

#[test]
fn a_damaged_or_newer_quest_list_is_not_read() {
    let good = quest_list();
    assert_eq!(quest_spawns::parse(&good).unwrap().release, "6.1.0");
    assert_eq!(quest_spawns::parse(&good[..good.len() - 1]), None, "cut short");
    assert_eq!(quest_spawns::parse(&[]), None, "empty");
    // The version word of the quest table.
    let at = good.windows(12).position(|w| w[..4] == *b"QUST").unwrap();
    let table = u32_at(&good, at + 4).unwrap() as usize;
    let mut newer = good;
    newer[table] = 2;
    assert_eq!(quest_spawns::parse(&newer), None);
}

#[test]
fn a_definitive_edition_quest_takes_its_monster_and_area_only_with_its_stand_in() {
    let mut fs = romfs();
    // Quest 11491 names Kushala (0x18) on the Fortress (26); the mod spawns Gogmazios (0x59) in its m28.
    let mut q = quest(11491, 0x18);
    let mib_at = 12 + 3 * ENTRY;
    q[mib_at + 20] = 26;
    fs.0.insert(format!("{QUEST_DIR}/q0011491.arc"), q);
    let mut gog = hagi();
    gog[28..30].copy_from_slice(&2977u16.to_le_bytes());
    fs.0.insert(format!("{ENEMY_DIR}/em089_00.arc"), arc(&[("em\\hagi_s0", TYPE_HAGI, gog)]));
    fs.0.insert(format!("{ENEMY_DIR}/em024_00.arc"), arc(&[("em\\hagi_s0", TYPE_HAGI, hagi())]));
    fs.0.insert(format!("{ENEMY_DIR}/em023_00.arc"), arc(&[("em\\hagi_s0", TYPE_HAGI, hagi())]));
    let mut ipl28 = ipl();
    ipl28[0x24 + 10..0x24 + 12].copy_from_slice(&1716u16.to_le_bytes());
    fs.0.insert(format!("{MAP_DIR}/m26.arc"), arc(&[("m26\\m26_low", TYPE_IPL, ipl())]));
    fs.0.insert(
        format!("{MAP_DIR}/m28.arc"),
        arc(&[("m26d\\m26d_low", TYPE_IPL, ipl28), ("stage\\m26d\\m26a00d\\m26a00d-info", TYPE_SIS, sis(1))]),
    );
    let mut fish = fish();
    fish[8] = 26; // the fishing row now fishes in the Fortress, area 0
    fs.0.insert(QUEST_LIST.into(), arc(&[("fish", TYPE_FISH, fish)]));
    let build = |fs: &mut Files| {
        let list = quest_spawns::parse(&quest_list()).unwrap();
        let mut b = Builder::new([String::from("q0011491.arc")]).with_spawns(list);
        assert_eq!(b.step(fs, 1), Ok(true));
        (decode(&b.finish(fs).unwrap())[&11491].clone(), b.mismatched)
    };
    let (swapped, mismatched) = build(&mut fs);
    assert_eq!(mismatched, 0);
    assert_eq!(swapped[LARGE_CHANCE], [1302, 1900, 1901], "the intruder the mod adds, with its frenzy crystals");
    assert_eq!(swapped[2], [2977], "Gogmazios' carves, not Kushala's");
    assert_eq!(swapped[5], [1716], "its own area's gathering");
    assert_eq!(swapped[6], Vec::<u16>::new(), "no fishing spot in that area");
    // The same quest naming another boss is not the mod's layout: the game's rules hold.
    let mut other = quest(11491, 7);
    other[mib_at + 20] = 26;
    fs.0.insert(format!("{QUEST_DIR}/q0011491.arc"), other);
    let (plain, mismatched) = build(&mut fs);
    assert_eq!(mismatched, 1);
    assert_eq!((plain[2].clone(), plain[5].clone(), plain[6].clone()), (vec![1302, 1400, 1401], vec![1303], vec![364]));
}

#[test]
fn a_missing_quest_list_or_a_failed_unpack_stops_the_build() {
    let mut fs = romfs();
    fs.0.remove(QUEST_LIST);
    assert_eq!(Builder::new([String::from("q0000101.arc")]).step(&mut fs, 1), Err(Error::QuestList));
    struct Broken(Files);
    impl Romfs for Broken {
        fn read(&mut self, p: &str, o: u32, out: &mut [u8]) -> bool {
            self.0.read(p, o, out)
        }
        fn inflate(&mut self, _: &[u8], _: &mut [u8]) -> bool {
            false
        }
    }
    assert_eq!(Builder::new([String::from("q0000101.arc")]).step(&mut Broken(romfs()), 1), Err(Error::Inflate));
}

#[test]
fn an_unreadable_quest_is_skipped_and_counted() {
    let mut fs = romfs();
    fs.0.insert(format!("{QUEST_DIR}/q0000103.arc"), b"ARC\0\x10\0".to_vec());
    let mut b = Builder::new(["q0000101.arc", "q0000103.arc"].map(String::from));
    assert_eq!(b.step(&mut fs, 8), Ok(true));
    assert_eq!(b.skipped, 1);
    assert!(decode(&b.finish(&mut fs).unwrap()).contains_key(&101));
}

#[test]
fn the_cache_holds_only_its_own_fingerprint_and_length() {
    let table = Builder::new(core::iter::empty()).finish(&mut romfs()).unwrap();
    let saved = cache_bytes(7, &table);
    assert_eq!(cache_table(&saved, 7), Some(&table[..]));
    assert_eq!(cache_table(&saved, 8), None);
    assert_eq!(cache_table(&saved[..saved.len() - 1], 7), None);
    let mut a = Fingerprint::default();
    a.directory(QUEST_DIR, &mut [("q2.arc".into(), 5), ("q1.arc".into(), 4)]);
    let mut b = Fingerprint::default();
    b.directory(QUEST_DIR, &mut [("q1.arc".into(), 4), ("q2.arc".into(), 5)]);
    assert_eq!(a.value(), b.value(), "listing order does not matter");
    let mut c = Fingerprint::default();
    c.directory(QUEST_DIR, &mut [("q1.arc".into(), 4), ("q2.arc".into(), 6)]);
    assert_ne!(a.value(), c.value(), "a size change does");
}

/// One 14-slot spawn set placing `monster` once in each of `areas`.
fn spawns(monster: u16, areas: &[u8]) -> Vec<u8> {
    let mut d = vec![0u8; 8 + 14 * 4];
    for &area in areas {
        let (slot, at) = (8 + (area as usize - 1) * 4, d.len() as u32);
        d[slot..slot + 4].copy_from_slice(&at.to_le_bytes());
        d.extend_from_slice(b"ESD\0\0\0\0\0\x01\0");
        let mut spawn = [0u8; 36];
        spawn[..2].copy_from_slice(&monster.to_le_bytes());
        spawn[5] = area;
        d.extend_from_slice(&spawn);
    }
    d
}
#[test]
fn a_small_monsters_areas_add_up_over_the_spawn_sets_and_stop_at_the_maps_last() {
    const TYPE_ESL: u32 = 0x32ca_92f8;
    let mut fs = romfs();
    let mut q = quest(501, 0);
    q[12 + 3 * ENTRY + 20] = 5;
    // The quest's own three entries again, then two sets. The map has 12 areas, 0 to 11.
    let records = [("q\\data", TYPE_MIB), ("q\\link", TYPE_LINK), ("quest\\rem\\rem_a", TYPE_REM)];
    let at = |i: usize| {
        let entry = 12 + i * ENTRY;
        let (size, offset) = (u32_at(&q, entry + 68).unwrap() as usize, u32_at(&q, entry + 76).unwrap() as usize);
        q[offset..offset + size].to_vec()
    };
    let mut entries: Vec<_> = records.iter().enumerate().map(|(i, (name, kind))| (*name, *kind, at(i))).collect();
    entries.push(("a", TYPE_ESL, spawns(0x1001, &[2, 3])));
    entries.push(("b", TYPE_ESL, spawns(0x1001, &[3, 7, 12])));
    fs.0.insert(format!("{QUEST_DIR}/q0000501.arc"), arc(&entries));
    fs.0.insert(format!("{ENEMY_DIR}/ems001_00.arc"), arc(&[("em\\hagi_s0", TYPE_HAGI, hagi())]));
    let map = [("m05d\\m05d_low", TYPE_IPL, pop_list(&[&[1303]])), ("s\\m05d", TYPE_SET, pop_set(&[(1, 0)]))];
    fs.0.insert(format!("{MAP_DIR}/m05.arc"), arc(&map));
    let mut b = Builder::new([String::from("q0000501.arc")]);
    assert_eq!(b.step(&mut fs, 1), Ok(true));
    let bytes = b.finish(&mut fs).unwrap();
    let ways = Table::parse(&bytes).unwrap().ways(501, u32::MAX, 1, &[1302], |a, b| a == b);
    let areas = 1 << 2 | 1 << 3 | 1 << 7;
    let source = SMALL_MONSTER as u8;
    let way = Way { need: 1302, source, how: BODY, percent: 100, monster: 0x1001, areas, chance: 0 };
    assert_eq!(ways, [way]);
}

#[test]
fn a_deviant_takes_its_levels_lists() {
    // Slots and codes with one item each: the slot or code number, so a reader's choice shows.
    let reach = |monster, level| -> Vec<u8> { (1..22).filter(|&s| slot_way(monster, level, s).is_some()).collect() };
    assert_eq!(reach(0x401, 1), [2, 5, 8, 11, 16, 17, 18, 19, 20, 21]);
    assert_eq!(reach(0x439, 2), [3, 6, 9, 12, 18], "Thunderlord Zinogre's shed list takes the level");
    assert_eq!(reach(0x44f, 1)[..5], [2, 5, 8, 12, 13], "Nightcloak Malfestio has two drop lists a level");
    assert_eq!(reach(0x43c, 2)[..9], [3, 6, 9, 10, 11, 12, 13, 14, 15], "Redhelm Arzuros keeps all its drop lists");
    assert_eq!(reach(0x3c, 2)[..9], [1, 4, 7, 10, 11, 12, 13, 14, 15], "no Deviant: the level is not read");
    assert_eq!((slot_way(0x44f, 1, 12), slot_way(0x44f, 1, 13)), (Some(DROP), Some(DROP + 1)));
    let codes = |rank, level| [10, 11, 12, 30, 31].map(|code| code_way(0x401, rank, level, code));
    assert_eq!(codes(4, 1), [None, Some(CAPTURE), None, None, Some(BREAK + 2)]);
    assert_eq!(codes(1, 1), [Some(CAPTURE), None, None, Some(BREAK + 2), None], "only ranks 2 and 4 add the level");
}
