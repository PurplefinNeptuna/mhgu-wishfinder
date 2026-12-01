//! MHGU Definitive Edition 3.1.0's quests (3.1.1 keeps the same `allocations.toml`), which name a stand-in boss
//! the mod swaps for its own monster when the quest spawns, and for some monsters run on an area of its own in
//! place of a game stage. Taken from that mod's `allocations.toml` (github.com/Scrimas/MHGU-Definitive-Edition, tag
//! v3.1.0, commit bd3785d): per monster `em_id`, `standin_id`, `standin_alt = [stand-in, quests...]`, `quests` and
//! `stage_alias = [stage, folder]`; a `<name>_tail` monster's stand-in swaps in the same quests, and a `guest_in`
//! monster's in those quests too. A `[[map]]`'s quests (Heaven's Mount's Harvest Tours) swap nothing and run on its
//! area: stage `gu_stage`, folder `folder` of its `package.toml`. `scripts/generate_quests.py` reads this file.
//!
//! An entry applies only when every stand-in it names is one of the quest's boss records, so a quest with
//! another layout (an unmodded game, another version of that mod) keeps the rules every quest has. An area
//! applies only on its stage: the mod rewrites that stage's file paths to `m<folder>` while the quest runs.

/// (quest, [(stand-in boss, the monster it becomes)], Some((stage, area folder)))
#[rustfmt::skip]
pub const QUESTS: &[(u32, &[(u16, u16)], Option<(u8, u8)>)] = &[
    (841, &[], Some((24, 30))), // heavens_mount
    (1023, &[(0x39, 0x139)], Some((24, 30))), // stygian_zinogre
    (1024, &[(0x39, 0x139)], Some((24, 30))), // stygian_zinogre
    (1025, &[(0x5, 0x105)], None), // black_gravios
    (1056, &[(0x5, 0x105)], None), // black_gravios
    (1057, &[(0x7, 0x107)], None), // monoblos
    (1058, &[(0x7, 0x107)], None), // monoblos
    (1059, &[(0x7, 0x107)], None), // monoblos
    (1062, &[(0x46, 0x146)], None), // shrouded_nerscylla
    (1068, &[(0x4c, 0x14c)], None), // desert_seltas
    (10547, &[], Some((24, 30))), // heavens_mount
    (10775, &[(0x39, 0x139)], Some((24, 30))), // stygian_zinogre
    (10776, &[(0x39, 0x139)], Some((24, 30))), // stygian_zinogre
    (10777, &[(0x39, 0x139)], Some((24, 30))), // stygian_zinogre
    (10778, &[(0x439, 0x139)], Some((24, 30))), // stygian_zinogre
    (10779, &[(0x39, 0x139)], Some((24, 30))), // stygian_zinogre
    (10780, &[(0x4, 0x105)], None), // black_gravios
    (10781, &[(0x5, 0x105)], None), // black_gravios
    (10782, &[(0x5, 0x105)], None), // black_gravios
    (10783, &[(0x5, 0x105)], None), // black_gravios
    (10784, &[(0x7, 0x107)], None), // monoblos
    (10785, &[(0x7, 0x107)], None), // monoblos
    (10790, &[(0x18, 0x5a), (0xf, 0x5b)], Some((18, 29))), // dalamadur
    (10791, &[(0x18, 0x5a), (0xf, 0x5b)], Some((18, 29))), // dalamadur
    (10792, &[(0x18, 0x5a), (0xf, 0x5b)], Some((18, 29))), // dalamadur
    (11138, &[(0x4c, 0x14c)], None), // desert_seltas
    (11139, &[(0x4c, 0x14c)], None), // desert_seltas
    (11140, &[(0x45, 0x14c)], None), // desert_seltas
    (11368, &[(0x44, 0x144)], None), // tidal_najarala
    (11370, &[(0x46, 0x146)], None), // shrouded_nerscylla
    (11371, &[(0x46, 0x146)], None), // shrouded_nerscylla
    (11372, &[], Some((24, 30))), // heavens_mount
    (11373, &[(0x45, 0x145), (0x4c, 0x14c)], None), // desert_seltas_queen+desert_seltas
    (11374, &[(0x45, 0x145), (0x4c, 0x14c)], None), // desert_seltas_queen+desert_seltas
    (11426, &[(0x39, 0x139)], Some((24, 30))), // stygian_zinogre
    (11427, &[(0x39, 0x139)], Some((24, 30))), // stygian_zinogre
    (11428, &[(0x39, 0x139)], Some((24, 30))), // stygian_zinogre
    (11429, &[(0x39, 0x139)], Some((24, 30))), // stygian_zinogre
    (11430, &[(0x5, 0x105)], None), // black_gravios
    (11451, &[(0x5, 0x105)], None), // black_gravios
    (11452, &[(0x7, 0x107)], None), // monoblos
    (11453, &[(0x44, 0x144)], None), // tidal_najarala
    (11491, &[(0x18, 0x59)], Some((26, 28))), // gogmazios
    (11492, &[(0x18, 0x59)], Some((26, 28))), // gogmazios
    (11493, &[(0x43, 0x143)], None), // tigerstripe_zamtrios
    (11494, &[(0x18, 0x5a), (0xf, 0x5b)], Some((18, 29))), // dalamadur
    (11495, &[(0x18, 0x15a), (0xf, 0x15b)], Some((18, 29))), // shah_dalamadur
    (11496, &[(0x18, 0x15a), (0xf, 0x15b)], Some((18, 29))), // shah_dalamadur
    (11497, &[(0x10d, 0x60d)], None), // g_crimson_fatalis
    (11498, &[(0x10d, 0x60d)], None), // g_crimson_fatalis
    (11499, &[(0x10d, 0x60d)], None), // g_crimson_fatalis
];

/// The swaps and area for `quest`, if the table has it.
pub fn quest(quest: u32) -> Option<(&'static [(u16, u16)], Option<(u8, u8)>)> {
    QUESTS.iter().find(|e| e.0 == quest).map(|e| (e.1, e.2))
}
