//! Pure WishFinder logic: list, needs, quest table, settings text and hand-off.
#![cfg_attr(not(test), no_std)]
extern crate alloc;
pub mod api;
pub mod counter_rows;
pub mod de_events;
pub mod equip_box;
pub mod imitation;
pub mod intruders;
pub mod lang;
pub mod letters;
pub mod material_types;
pub mod nro;
pub mod pack;
pub mod part_names;
pub mod published;
pub mod purple_lib;
pub mod quest_build;
pub mod quest_page;
pub mod quest_record;
pub mod quest_spawns;
pub mod quest_words;
pub mod quests;
pub mod queue;
pub mod smithy_list;
pub mod store;
pub mod text;
pub mod texture;
pub mod umhguex;
pub mod ways;
pub mod weapon_build;
pub mod weapon_path;
pub mod wrap;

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
