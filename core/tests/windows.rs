//! Tests for `wishfinder_core`: what start-up compares.
use wishfinder_core::*;
#[test]
fn a_site_accepts_a_foreign_hook_only_when_it_chains() {
    let original = [7u8; 8];
    assert!(site_matches(&original, &original, true) && site_matches(&original, &original, false));
    let mut hooked = original;
    hooked[..4].copy_from_slice(&0xe51f_f004u32.to_le_bytes());
    hooked[4..].copy_from_slice(&0x0320_1000u32.to_le_bytes());
    assert!(site_matches(&hooked, &original, true));
    assert!(!site_matches(&hooked, &original, false), "a detour that skips the original stays exact");
    let mut stray = original;
    stray[0] ^= 1;
    assert!(!site_matches(&stray, &original, true));
    stray = original;
    stray[7] ^= 1;
    assert!(!site_matches(&stray, &original, true));
}
#[test]
fn board_capacity_from_the_stride_word() {
    // The game's word and Definitive Edition 3.1.0's, read from main and its IPS.
    assert_eq!(board_capacity(0xa3a0_0f63), Some(99));
    assert_eq!(board_capacity(0xa3a0_0fff), Some(255));
    assert_eq!(board_capacity(0xa3a0_1f63), None);
    assert_eq!(board_capacity(0xe51f_f004), None);
}
#[test]
fn the_picker_takes_the_games_last_item_or_definitive_edition_3s() {
    assert!(picker_word_ok(0xe300_5bad));
    assert!(picker_word_ok(0xe300_5bf5));
    // Definitive Edition 2.0.0's `movw r5, #0xbed`.
    assert!(!picker_word_ok(0xe300_5bed));
    assert!(!picker_word_ok(0xe51f_f004));
}
