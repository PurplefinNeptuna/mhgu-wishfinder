//! MHGU Definitive Edition's own event quests (6.1.0): the mod lists them on the counter's Event rows from its file
//! `mhgu_de/events.bin`, so the save holds no copy. An `MH4P` file: magic, u16 version, u16 chunk count, name, then
//! {char[4] tag, u32 offset, u32 size} chunks from 0x20. Chunk `EVTQ` is a u32 count, then 16-byte records that start
//! with the u32 quest ID.
use alloc::vec::Vec;

use crate::quest_build::Romfs;

const FILE: &str = "mhgu_de/events.bin";

/// The event quest IDs in the file, in its order; empty without the file.
pub fn de_events(fs: &mut impl Romfs) -> Vec<u32> {
    read(fs).unwrap_or_default()
}

fn read(fs: &mut impl Romfs) -> Option<Vec<u32>> {
    let mut word = |at: u32| {
        let mut out = [0u8; 4];
        fs.read(FILE, at, &mut out).then_some(out)
    };
    if &word(0)? != b"MH4P" {
        return None;
    }
    let chunks = u32::from_le_bytes(word(4)?) >> 16;
    for chunk in (0..chunks).map(|i| 0x20 + 12 * i) {
        if &word(chunk)? != b"EVTQ" {
            continue;
        }
        let (at, size) = (u32::from_le_bytes(word(chunk + 4)?), u32::from_le_bytes(word(chunk + 8)?));
        let count = u32::from_le_bytes(word(at)?);
        if count > size.saturating_sub(4) / 16 {
            return None;
        }
        // An event quest's ID has 1 in the millions, as `quests::event_slot` checks.
        return (0..count)
            .map(|i| Some(u32::from_le_bytes(word(at.checked_add(4 + 16 * i)?)?)))
            .collect::<Option<Vec<_>>>()
            .map(|quests| quests.into_iter().filter(|q| q / 1_000_000 % 10 == 1).collect());
    }
    None
}
