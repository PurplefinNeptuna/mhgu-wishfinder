//! MHGU Definitive Edition's list of what each of its quests holds, `mhgu_de/quest_spawns.bin` (from 6.1.0). A quest
//! file of the mod names game monsters and maps as stand-ins; this list gives the real ones. The format is in the
//! mod's `COMPATIBILITY.md`, "Quest data for other mods": rows only grow at their end, unknown sections are skipped,
//! and a table's version changes only when a field changes its meaning.
use alloc::{collections::BTreeMap, string::String, vec, vec::Vec};

use crate::{
    intruders::Pool,
    quest_build::{Romfs, u16_at, u32_at},
    ways::{Drops, drops},
};

const FILE: &str = "mhgu_de/quest_spawns.bin";
/// Larger than any list the format can need; 6.1.0's is 14,518 bytes. Anything longer is not read.
const FILE_MAX: usize = 1 << 20;
const TABLE_VERSION: u32 = 1;

/// One large monster of a quest.
#[derive(Clone, Debug, PartialEq)]
pub struct Boss {
    pub slot: usize,
    pub monster: u16,
    /// What the quest file names in that slot, 0 for a slot the mod fills.
    pub stand_in: u16,
    /// Its weight in the intruder pool, 0 for one that is always there.
    pub weight: u8,
    /// Its frenzy crystal roll; empty without one.
    pub crystals: Drops,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Quest {
    pub stage: u8,
    /// The mod's area folder that loads in place of the stage, 0 for the game's own.
    pub folder: u8,
    /// The intruder roll.
    pub chance: u8,
    pub bosses: Vec<Boss>,
}

#[derive(Debug, Default, PartialEq)]
pub struct Spawns {
    pub release: String,
    pub quests: BTreeMap<u32, Quest>,
}

/// The file's bytes, None without the file or with a header that does not fit it.
pub fn load(fs: &mut impl Romfs) -> Option<Vec<u8>> {
    let mut head = [0; 32];
    if !fs.read(FILE, 0, &mut head) || &head[..4] != b"MH4P" {
        return None;
    }
    let mut table = vec![0; u16_at(&head, 6)? as usize * 12];
    if !fs.read(FILE, 32, &mut table) {
        return None;
    }
    let ends = table.chunks_exact(12).map(|s| u32_at(s, 4)?.checked_add(u32_at(s, 8)?));
    let end = ends.collect::<Option<Vec<_>>>()?.into_iter().max()? as usize;
    let mut bytes = vec![0; Some(end).filter(|&end| end <= FILE_MAX)?];
    fs.read(FILE, 0, &mut bytes).then_some(bytes)
}

fn section<'a>(bytes: &'a [u8], tag: &[u8; 4]) -> Option<&'a [u8]> {
    let count = u16_at(bytes, 6)? as usize;
    let entry = bytes.get(32..32 + count * 12)?.chunks_exact(12).find(|s| s[..4] == *tag)?;
    let (at, size) = (u32_at(entry, 4)? as usize, u32_at(entry, 8)? as usize);
    bytes.get(at..at.checked_add(size)?)
}

/// The rows of a table whose rows hold at least `width` bytes.
fn rows<'a>(bytes: &'a [u8], tag: &[u8; 4], width: usize) -> Option<core::slice::ChunksExact<'a, u8>> {
    let table = section(bytes, tag)?;
    let (version, count, size) = (u32_at(table, 0)?, u32_at(table, 4)? as usize, u32_at(table, 8)? as usize);
    if version != TABLE_VERSION || size < width {
        return None;
    }
    Some(table.get(12..12 + count.checked_mul(size)?)?.chunks_exact(size))
}

/// The list in `bytes`; None when any table is missing, damaged or of an unknown version.
pub fn parse(bytes: &[u8]) -> Option<Spawns> {
    let release = section(bytes, b"RELE")?.split(|&b| b == 0).next()?;
    let mut out = Spawns { release: String::from_utf8_lossy(release).into_owned(), ..Default::default() };
    for r in rows(bytes, b"QUST", 7)? {
        let quest = Quest { stage: r[4], folder: r[5], chance: r[6], bosses: Vec::new() };
        out.quests.insert(u32_at(r, 0)?, quest);
    }
    let lists: Vec<Drops> = rows(bytes, b"DROP", 20)?
        .map(|r| drops(r[..20].chunks_exact(4).map(|e| (u16::from_le_bytes([e[2], e[3]]), e[0]))))
        .collect();
    for r in rows(bytes, b"SPWN", 13)? {
        let crystals = match u16_at(r, 8)? as usize {
            0 => Drops::new(),
            n => lists.get(n - 1)?.clone(),
        };
        let slot = Some(r[10] as usize).filter(|&slot| slot < 5)?;
        let boss = Boss { slot, monster: u16_at(r, 4)?, stand_in: u16_at(r, 6)?, weight: r[12], crystals };
        out.quests.get_mut(&u32_at(r, 0)?)?.bosses.push(boss);
    }
    Some(out)
}

impl Quest {
    /// Puts the quest's real monsters and intruder roll in place of what its file names. False, with nothing changed,
    /// when the file has another stage or other monsters: then it is not the mod's.
    pub fn apply(&self, stage: u8, monsters: &mut [u16; 5], pool: &mut Pool) -> bool {
        let mut named = [0; 5];
        for boss in &self.bosses {
            named[boss.slot] = boss.stand_in;
        }
        if stage != self.stage || *monsters != named {
            return false;
        }
        (*monsters, pool.roll, pool.weights) = ([0; 5], self.chance, [0; 5]);
        for boss in &self.bosses {
            monsters[boss.slot] = boss.monster;
            pool.weights[boss.slot] = boss.weight;
            // The file has no limit for a slot the mod fills.
            if boss.stand_in == 0 {
                pool.limits[boss.slot] = 0;
            }
        }
        true
    }
    pub fn crystals(&self, slot: usize) -> &[(u16, u8)] {
        self.bosses.iter().find(|b| b.slot == slot).map_or(&[], |b| &b.crystals)
    }
}
