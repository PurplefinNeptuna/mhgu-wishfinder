use wishfinder_core::equip_box::{DE_RECORDS, GAME_RECORDS, records};

// The words at main+0x3d9270 and main+0x3d9278 in 1.4.0, and those Definitive Edition 4.0.2's
// `equip_box_patches` (module/build.py) writes there, run over the same main.
const GAME: (u32, u32) = (0xe30f_0bf4, 0xe340_0003);
const DE: (u32, u32) = (0xe303_0828, 0xe340_0007);
// Definitive Edition 6.1.0-pre.2's words there, read from its IPS: 200 My Sets grow the box.
const DE_6_1: (u32, u32) = (0xe308_0e7c, 0xe340_0007);

#[test]
fn the_game_box_reads_2000() {
    assert_eq!(records(GAME.0, GAME.1), GAME_RECORDS);
}

#[test]
fn definitive_editions_box_reads_4000() {
    assert_eq!(records(DE.0, DE.1), DE_RECORDS);
    assert_eq!(records(DE_6_1.0, DE_6_1.1), DE_RECORDS);
}

#[test]
fn other_words_read_2000() {
    // Swapped, unreadable (0) and another instruction with the same low bits.
    assert_eq!(records(DE.1, DE.0), GAME_RECORDS);
    assert_eq!(records(0, 0), GAME_RECORDS);
    assert_eq!(records(DE.0 ^ 0x0010_0000, DE.1), GAME_RECORDS);
}
