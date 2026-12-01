//! Tests for `wishfinder_core`.
use wishfinder_core::*;
#[test]
fn window_accepts_only_a_foreign_hook() {
    let original = [7u8; 32];
    assert!(window_matches(0, &original, &original));
    let mut hooked = original;
    hooked[..4].copy_from_slice(&0xe51f_f004u32.to_le_bytes());
    hooked[4..8].copy_from_slice(&0x0320_1000u32.to_le_bytes());
    assert!(window_matches(0, &hooked, &original));
    let mut stray = original;
    stray[0] ^= 1;
    assert!(!window_matches(0, &stray, &original));
    let mut later = hooked;
    later[8] ^= 1;
    assert!(!window_matches(0, &later, &original));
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
fn definitive_edition_words_only_in_their_windows() {
    let original = [7u8; 32];
    for (site, at, word) in DE_WORDS {
        let mut patched = original;
        patched[at..at + 4].copy_from_slice(&word.to_le_bytes());
        assert!(window_matches(site, &patched, &original));
        assert!(!window_matches(site + 4, &patched, &original));
        let mut later = patched;
        later[(at + 4) % 32] ^= 1;
        assert!(!window_matches(site, &later, &original));
        let mut shifted = original;
        shifted[(at + 4) % 32..(at + 4) % 32 + 4].copy_from_slice(&word.to_le_bytes());
        assert!(!window_matches(site, &shifted, &original));
    }
}
