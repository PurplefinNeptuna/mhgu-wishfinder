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
pub mod quest_record;
pub mod quests;
pub mod store;
pub mod text;
pub mod texture;
pub mod weapon_build;
pub mod weapon_path;
pub mod wrap;

/// The smithy picker's last item id, `movw r5, #id` at main+0x6fcebc (0x6fcea8 + 0x14), which WishFinder calls: the
/// game's 2989 (`#0xbad`) or MHGU Definitive Edition 3.x's 3061 (`#0xbf5`), read from 3.0.0's, 3.1.0's and 3.1.1's IPS.
/// Definitive Edition 2.0.0 writes `#0xbed`, so WishFinder does not start beside it.
pub const PICKER_LAST_ITEM: u32 = 0x6fcebc;
pub fn picker_word_ok(word: u32) -> bool {
    word == 0xe300_5bad || word == 0xe300_5bf5
}

/// Quests one star board holds, from the board getter's stride word at main+0x3bc9c8,
/// `movge r0, #stride` (bytes per board, a u32 per quest): 396 in the game (99 quests), 1020 with
/// Definitive Edition 3.1.0 (255). None when the word is not a `mov r0, #imm`.
pub fn board_capacity(word: u32) -> Option<u32> {
    if word & 0x0fff_f000 != 0x03a0_0000 {
        return None;
    }
    Some((word & 0xff).rotate_right((word >> 8 & 0xf) * 2) / 4)
}

/// A hook site's 8 bytes as they may legitimately be found: the game's own, or for a `chains` site, another plugin's
/// Forge hook (`ldr pc,[pc,#-4]` plus its literal), which Forge moves into WishFinder's trampoline as it stands.
pub fn site_matches(actual: &[u8; 8], expected: &[u8], chains: bool) -> bool {
    actual[..] == *expected || chains && actual[..4] == 0xe51f_f004u32.to_le_bytes()
}
