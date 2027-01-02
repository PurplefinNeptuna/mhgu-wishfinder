//! Tests for `wishfinder_core::umhguex`: the tables a loaded umhguex exports. `tests/umhguex.py` runs the same reader
//! on the real plugin's memory.
use wishfinder_core::{
    nro::{Memory, nro_symbol},
    quest_build::bui_lists,
    umhguex::read,
};

const BASE: u32 = 0x10000;
struct Plugin(Vec<u8>);
impl Memory for Plugin {
    fn read(&mut self, address: u32, out: &mut [u8]) -> bool {
        let Some(at) = address.checked_sub(BASE).map(|at| at as usize) else { return false };
        let Some(bytes) = self.0.get(at..at + out.len()) else { return false };
        out.copy_from_slice(bytes);
        true
    }
}
impl Plugin {
    fn words(&mut self, at: usize, words: &[u32]) {
        for (i, word) in words.iter().enumerate() {
            self.0[at + i * 4..][..4].copy_from_slice(&word.to_le_bytes());
        }
    }
}

/// A plugin with `filler` more symbols than the four tables, all in one bucket, one monster and one quest.
fn plugin(filler: usize) -> Plugin {
    let names = ["g_quest_defs", "g_quest_count", "g_rewards_event_rows", "g_roster_monster_count"];
    let count = 1 + filler + names.len();
    let (hash, symbols) = (0x2000, 0x2000 + 12 + count * 4);
    let strings = symbols + count * 16;
    let mut p = Plugin(vec![0; strings + 0x100]);
    p.words(4, &[0x100]);
    p.0[0x10..0x14].copy_from_slice(b"NRO0");
    p.0[0x40..0x60].fill(7);
    p.0[0x100..0x104].copy_from_slice(b"MOD0");
    p.words(0x104, &[0x100]);
    p.words(0x200, &[4, hash as u32, 5, strings as u32, 6, symbols as u32, 10, 0x100, 11, 16, 0, 0]);
    p.words(hash, &[1, count as u32, 1]);
    for i in 1..count - 1 {
        p.words(hash + 12 + i * 4, &[i as u32 + 1]);
    }
    let mut name_at = 1;
    for (i, (name, value)) in names.iter().zip([0x1000, 0x1004, 0x1100, 0x1008]).enumerate() {
        p.words(symbols + (1 + filler + i) * 16, &[name_at, value]);
        p.0[strings + name_at as usize..][..name.len()].copy_from_slice(name.as_bytes());
        name_at += name.len() as u32 + 1;
    }
    p.words(0x1000, &[BASE + 0x1010, 1, 1, 0, 1600001]);
    // Level 4's row: a capture of item 3211, then a break of part 1 with item 3209.
    let row = 0x1100 + 4 * 0x1d4;
    p.0[row + 4..row + 8].copy_from_slice(&[0xa8, 0, 10, 20]);
    p.0[row + 0x18..row + 0x1a].copy_from_slice(&[1, 1]);
    let draws = [[100, 1, 0x8b, 0x0c], [255, 0, 0, 0], [100, 1, 0x89, 0x0c], [255, 0, 0, 0]];
    p.0[row + 0x2a..row + 0x3a].copy_from_slice(&draws.concat());
    p
}

#[test]
fn reads_quests_and_rewards_however_many_symbols_the_plugin_has() {
    for filler in [0, 5434] {
        let added = read(&mut plugin(filler), BASE).unwrap();
        assert_eq!((added.build, added.quests), ([7; 32], vec![1600001]));
        assert_eq!(added.breaks.len(), 1, "an empty level gives no record");
        let row = &added.breaks[0];
        assert_eq!((row.monster, row.level), (0xa8, 4));
        assert_eq!(bui_lists(&row.record), [(10, vec![(3211, 100)]), (20, vec![(3209, 100)])]);
    }
}

#[test]
fn another_plugin_or_a_damaged_table_gives_nothing() {
    let mut p = plugin(0);
    assert_eq!(nro_symbol(&mut p, BASE, b"g_quest"), None);
    // A count past the plugin's memory.
    p.words(0x1004, &[u32::MAX]);
    assert!(read(&mut p, BASE).is_none());
    // A chain that leads back to itself ends.
    let mut p = plugin(0);
    p.words(0x2000 + 12 + 4, &[1]);
    assert_eq!(nro_symbol(&mut p, BASE, b"g_quest_count"), None);
    assert!(read(&mut Plugin(vec![0; 0x100]), BASE).is_none());
}
