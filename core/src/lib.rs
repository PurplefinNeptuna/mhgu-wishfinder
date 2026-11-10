//! Pure WishFinder logic: list, needs, quest table, settings text and hand-off.
#![cfg_attr(not(test), no_std)]
extern crate alloc;
pub mod api;
pub mod mailbox;
pub mod quests;
pub mod store;
pub mod text;
pub mod weapon_path;

/// Hook-window check: exact bytes, or another plugin's Forge hook over the first
/// eight (`ldr pc,[pc,#-4]` plus its literal). Everything after them must match.
pub fn window_matches(actual: &[u8; 32], expected: &[u8; 32]) -> bool {
    actual == expected
        || (actual[..4] == 0xe51f_f004u32.to_le_bytes() && actual[8..] == expected[8..])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn window_accepts_only_a_foreign_hook() {
        let original = [7u8; 32];
        assert!(window_matches(&original, &original));
        let mut hooked = original;
        hooked[..4].copy_from_slice(&0xe51f_f004u32.to_le_bytes());
        hooked[4..8].copy_from_slice(&0x0320_1000u32.to_le_bytes());
        assert!(window_matches(&hooked, &original));
        let mut stray = original;
        stray[0] ^= 1;
        assert!(!window_matches(&stray, &original));
        let mut later = hooked;
        later[8] ^= 1;
        assert!(!window_matches(&later, &original));
    }
}
