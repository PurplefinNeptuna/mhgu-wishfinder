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

/// MHGU Definitive Edition's IPS replaces the first word of the atlas lookup at main+0xb80fd0
/// with `add pc, pc, #0x1c40000`, a jump into its subsdk1 wrapper. The wrapper answers ids
/// 0x4d4800xx from its own table and runs the displaced `ldr r3,[r0,#0x64]` and the game's code
/// for every other id, so WishFinder's ids 9 and 21 get the game's answer.
pub const DE_ATLAS_LOOKUP: (u32, u32) = (0x00b8_0fd0, 0xe28f_f771);

/// Window check at main+`offset`: exact bytes, or another plugin's Forge hook over the first
/// eight (`ldr pc,[pc,#-4]` plus its literal), or at the atlas lookup Definitive Edition's
/// one-word jump. Everything after the replaced words must match.
pub fn window_matches(offset: u32, actual: &[u8; 32], expected: &[u8; 32]) -> bool {
    actual == expected
        || (actual[..4] == 0xe51f_f004u32.to_le_bytes() && actual[8..] == expected[8..])
        || (offset == DE_ATLAS_LOOKUP.0
            && actual[..4] == DE_ATLAS_LOOKUP.1.to_le_bytes()
            && actual[4..] == expected[4..])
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
    fn definitive_edition_jump_only_at_the_atlas_lookup() {
        let (site, word) = DE_ATLAS_LOOKUP;
        let original = [7u8; 32];
        let mut jumped = original;
        jumped[..4].copy_from_slice(&word.to_le_bytes());
        assert!(window_matches(site, &jumped, &original));
        assert!(!window_matches(site + 4, &jumped, &original));
        let mut later = jumped;
        later[4] ^= 1;
        assert!(!window_matches(site, &later, &original));
    }
}
