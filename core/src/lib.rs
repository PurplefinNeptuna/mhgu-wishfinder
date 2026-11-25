//! Pure WishFinder logic: list, needs, quest table, settings text and hand-off.
#![cfg_attr(not(test), no_std)]
extern crate alloc;
pub mod api;
pub mod definitive_edition;
pub mod imitation;
pub mod lang;
pub mod mailbox;
pub mod nro;
pub mod purple_lib;
pub mod quest_build;
pub mod quest_page;
mod quest_record;
pub mod quests;
pub mod store;
pub mod text;
pub mod texture;
pub mod weapon_build;
pub mod weapon_path;
pub mod wrap;

/// The words MHGU Definitive Edition 3.0.0's and 3.1.0's IPS write inside WishFinder's windows, as
/// (window, byte offset in it, word). Each is safe for what WishFinder does there:
/// - Atlas lookup 0xb80fd0: `add pc, pc, #0x1c40000` to subsdk1 +0xabfd8, stub +0x3614 (3.1.0:
///   +0x3a64), handler +0xd47c (3.1.0: +0xdbbc, the same code), which answers ids 0x4d4800xx from its
///   own table; for every other id the stub runs the game's code, so WishFinder's ids 9 and 21 get
///   the game's answer.
/// - Item obtained bit 0x19443c (called, not hooked): 3.0.0's `add pc, pc, #0x2600000` to subsdk1
///   +0x7f444, stub +0x4344, handler +0x8ad0; 3.1.0's `add pc, pc, #0x2640000` to +0xbf444, stub
///   +0x47dc, handler +0x9148, the same code. It returns the bit at [this+0x9c] for item ids below
///   3008, as the game's code does, and its own bit for its items above that.
/// - Smithy picker 0x6fcea8 (called, not hooked): `movw r5, #0xbf5` at +0x14 for the game's
///   `#0xbad`, the last item id raised from 2989 to its 3061 (both versions).
/// Other Definitive Edition versions write other words, so WishFinder does not start beside them.
pub const DE_WORDS: [(u32, usize, u32); 4] = [
    (0x00b8_0fd0, 0, 0xe28f_f771),
    (0x0019_443c, 0, 0xe28f_f798),
    (0x0019_443c, 0, 0xe28f_f799),
    (0x006f_cea8, 0x14, 0xe300_5bf5),
];

/// Quests one star board holds, from the board getter's stride word at main+0x3bc9c8,
/// `movge r0, #stride` (bytes per board, a u32 per quest): 396 in the game (99 quests), 1020 with
/// Definitive Edition 3.1.0 (255). None when the word is not a `mov r0, #imm`.
pub fn board_capacity(word: u32) -> Option<u32> {
    if word & 0x0fff_f000 != 0x03a0_0000 {
        return None;
    }
    Some((word & 0xff).rotate_right((word >> 8 & 0xf) * 2) / 4)
}

/// Window check at main+`offset`: exact bytes, or another plugin's Forge hook over the first
/// eight (`ldr pc,[pc,#-4]` plus its literal), or one of Definitive Edition's `DE_WORDS` in
/// its own window. Every other byte must match.
pub fn window_matches(offset: u32, actual: &[u8; 32], expected: &[u8; 32]) -> bool {
    actual == expected
        || (actual[..4] == 0xe51f_f004u32.to_le_bytes() && actual[8..] == expected[8..])
        || DE_WORDS.iter().any(|&(site, at, word)| {
            let mut patched = *expected;
            patched[at..at + 4].copy_from_slice(&word.to_le_bytes());
            offset == site && *actual == patched
        })
}

#[cfg(test)]
mod tests {
    use super::*;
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
}
