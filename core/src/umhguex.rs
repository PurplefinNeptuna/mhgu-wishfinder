//! What the expansion mod umhguex adds, read from its loaded plugin through the names it exports. Nothing is copied
//! from the mod, so its later quests and monsters are read the same way.
use crate::{
    nro::{Memory, nro_symbol},
    quest_build::{BUI_RECORD, u16_at},
};
use alloc::{vec, vec::Vec};

/// The monster files it adds (the game's own format), under `nativeNX/`.
pub const ENEMY_DIR: &str = "plugins/extend/enemies";

/// One monster's capture and break record at a quest level, as umhguex keeps it: the game's loaded `cBuiData`, {vtable,
/// u16 monster at 4, u8 codes[18], u8 counts[18], 106 {u8 rate, u8 count, u16 item} from 0x2a}.
const ROW_BYTES: usize = 0x1d4;
/// A monster has one row per quest level.
const LEVELS: usize = 5;
const SECTIONS: usize = 18;
const DRAWS: usize = 106;

pub struct Break {
    pub monster: u16,
    pub level: u8,
    /// The same record as the game's file holds it (`quest_build::TYPE_BUI`).
    pub record: Vec<u8>,
}

pub struct Added {
    /// The build ID in the plugin's header, which changes with each of its versions.
    pub build: [u8; 32],
    pub quests: Vec<u32>,
    pub breaks: Vec<Break>,
}

/// Everything umhguex adds, or None when the module at `base` is another plugin or its tables cannot be read.
pub fn read(m: &mut impl Memory, base: u32) -> Option<Added> {
    // An array of pointers to quest definitions, each starting with its quest ID.
    let defs = nro_symbol(m, base, b"g_quest_defs")?;
    let count = nro_symbol(m, base, b"g_quest_count")?;
    let rows = nro_symbol(m, base, b"g_rewards_event_rows")?;
    let monsters = nro_symbol(m, base, b"g_roster_monster_count")?;
    let mut build = [0; 32];
    if !m.read(base.checked_add(0x40)?, &mut build) {
        return None;
    }
    let mut quests = Vec::new();
    for i in 0..m.word(count)? {
        let quest = m.word(i.checked_mul(4)?.checked_add(defs)?)?;
        quests.push(m.word(quest)?);
    }
    let mut breaks = Vec::new();
    for i in 0..m.word(monsters)?.checked_mul(LEVELS as u32)? {
        let mut row = [0; ROW_BYTES];
        if !m.read(i.checked_mul(ROW_BYTES as u32)?.checked_add(rows)?, &mut row) {
            return None;
        }
        // A level umhguex gives no rewards at keeps an empty row.
        let monster = u16_at(&row, 4)?;
        if monster != 0 {
            breaks.push(Break { monster, level: (i as usize % LEVELS) as u8, record: file_record(monster, &row) });
        }
    }
    Some(Added { build, quests, breaks })
}

fn file_record(monster: u16, row: &[u8; ROW_BYTES]) -> Vec<u8> {
    let mut out = vec![0; BUI_RECORD];
    out[..2].copy_from_slice(&monster.to_le_bytes());
    for i in 0..SECTIONS {
        out[2 + i * 2] = row[6 + i];
        out[3 + i * 2] = row[0x18 + i];
    }
    out[38..].copy_from_slice(&row[0x2a..0x2a + DRAWS * 4]);
    out
}
