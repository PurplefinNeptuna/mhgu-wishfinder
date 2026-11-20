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

/// The words MHGU Definitive Edition 3.0.0's IPS writes inside WishFinder's windows, as
/// (window, byte offset in it, word). Each is safe for what WishFinder does there:
/// - Atlas lookup 0xb80fd0: `add pc, pc, #0x1c40000` to subsdk1 +0xabfd8, stub +0x3614,
///   handler +0xd47c, which answers ids 0x4d4800xx from its own table; for every other id the
///   stub runs the game's code, so WishFinder's ids 9 and 21 get the game's answer.
/// - Item obtained bit 0x19443c (called, not hooked): `add pc, pc, #0x2600000` to subsdk1
///   +0x7f444, stub +0x4344, handler +0x8ad0, which returns the bit at [this+0x9c] for item ids
///   below 3008, as the game's code does, and its own bit for its items above that.
/// - Smithy picker 0x6fcea8 (called, not hooked): `movw r5, #0xbf5` at +0x14 for the game's
///   `#0xbad`, the last item id raised from 2989 to its 3061.
/// Other Definitive Edition versions write other words, so WishFinder does not start beside them.
pub const DE_WORDS: [(u32, usize, u32); 3] = [
    (0x00b8_0fd0, 0, 0xe28f_f771),
    (0x0019_443c, 0, 0xe28f_f798),
    (0x006f_cea8, 0x14, 0xe300_5bf5),
];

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
