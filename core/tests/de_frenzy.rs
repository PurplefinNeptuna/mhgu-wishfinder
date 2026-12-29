//! Tests for `de_frenzy`: Definitive Edition's frenzy rows and crystal groups read from an image in its layout.
use wishfinder_core::de_frenzy::{Frenzy, UNENDED};

const ROWS: usize = 0x100;
const SPECIES: usize = 0x400;
const APEX: usize = 0x900;
/// 4.0.0's record sizes and where each record's groups start.
const SPECIES_SIZE: usize = 160;
const SPECIES_GROUPS: usize = 100;
const APEX_SIZE: usize = 70;
const APEX_GROUPS: usize = 10;

fn put(b: &mut [u8], at: usize, bytes: &[u8]) {
    b[at..at + bytes.len()].copy_from_slice(bytes);
}

/// Three ranks of {chance, count, item} entries, each ended by chance 255.
fn groups(b: &mut [u8], at: usize, ranks: [&[(u8, u16)]; 3]) {
    for (r, entries) in ranks.iter().enumerate() {
        let mut k = at + 20 * r;
        for &(chance, item) in *entries {
            put(b, k, &[chance, 1]);
            put(b, k + 2, &item.to_le_bytes());
            k += 4;
        }
        b[k] = 255;
    }
}

/// Rows for Khezu 0x3 (frenzy), Rathalos 0x2 (area files only), Apex Rajang 0x317 in slot 3 and Apex Tigrex.
/// Species records for 0x3, 0x2 and 0x17; Apex records for 0x17 and 0x20.
fn image() -> (Vec<u8>, Vec<u32>) {
    let mut b = vec![0; 0x1000];
    let rows: [(u32, u16, u8, u8); 5] =
        [(431, 0x3, 2, 0), (432, 0x2, 255, 0), (433, 0x317, 20, 3), (434, 0x3, 1, 2), (435, 0x320, 9, 0)];
    for (i, (q, id, state, slot)) in rows.iter().enumerate() {
        let at = ROWS + 8 * i;
        put(&mut b, at, &q.to_le_bytes());
        put(&mut b, at + 4, &id.to_le_bytes());
        put(&mut b, at + 6, &[*state, *slot]);
    }
    for (i, id) in [0x3u16, 0x2, 0x17].iter().enumerate() {
        let at = SPECIES + i * SPECIES_SIZE;
        put(&mut b, at, &id.to_le_bytes());
        groups(&mut b, at + SPECIES_GROUPS, [&[(75, 2134), (25, 2135)], &[(100, 2135)], &[(50, 2136), (50, 3070)]]);
    }
    for (i, id) in [0x17u16, 0x20].iter().enumerate() {
        let at = APEX + i * APEX_SIZE;
        put(&mut b, at, &id.to_le_bytes());
        groups(&mut b, at + APEX_GROUPS, [&[], &[], &[(60, 3079), (40, 3080)]]);
    }
    (b, vec![431, 432, 433, 434, 435])
}

#[test]
fn a_frenzied_monster_rolls_its_species_group_at_the_quest_rank() {
    let (b, quests) = image();
    let f = Frenzy::scan(&b, &quests);
    assert_eq!((f.monsters(), f.species.len(), f.apex.len()), (4, 3, 2));
    assert_eq!(f.crystals(431, 0, 0x3, 1), [(2134, 75), (2135, 25)], "low rank");
    assert_eq!(f.crystals(431, 1, 0x3, 2), [(2135, 100)], "slot 0 is every slot; high rank");
    assert_eq!(f.crystals(431, 0, 0x3, 4), [(2136, 50), (3070, 50)], "G rank");
    assert!(f.crystals(432, 0, 0x2, 4).is_empty(), "area files only: no state");
    assert!(f.crystals(434, 0, 0x3, 4).is_empty(), "its row is for boss slot 1");
    assert_eq!(f.crystals(434, 1, 0x3, 4), [(2136, 50), (3070, 50)]);
}

#[test]
fn an_apex_rolls_its_own_group() {
    let (b, quests) = image();
    let f = Frenzy::scan(&b, &quests);
    assert_eq!(f.crystals(433, 2, 0x317, 4), [(3079, 60), (3080, 40)]);
    assert!(f.crystals(433, 3, 0x317, 4).is_empty(), "another slot");
    assert!(f.crystals(435, 0, 0x320, 4).is_empty(), "no species record for Tigrex: no state, no roll");
}

#[test]
fn a_module_without_the_tables_has_no_rows() {
    let (mut b, quests) = image();
    // No zero quest after the last row: the run is not the table, and the scan says so for the log.
    put(&mut b, ROWS + 40, &[1; 8]);
    let skipped = Frenzy { skipped: Vec::from([UNENDED]), ..Frenzy::default() };
    assert_eq!(Frenzy::scan(&b, &quests), skipped);
    assert_eq!(Frenzy::scan(&vec![0; 0x1000], &quests), Frenzy::default());
}
