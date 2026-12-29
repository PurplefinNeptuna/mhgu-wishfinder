//! One quest's record in the quest table: the reward lists read from the quest's reward files, the
//! quest's facts, and the bytes `quest_build::Builder::finish` writes for it (layout in `quests`).
//! `scripts/generate_quests.py` (`rewards`, `quest_record`) follows the same rules.
use crate::{
    intruders::Pool,
    quest_build::u16_at,
    quests::{LARGE_CHANCE, SOURCES},
    ways::{Drops, drops, write_list},
};
use alloc::{
    collections::{BTreeMap, BTreeSet},
    vec::Vec,
};

/// Per source, the items a quest can give; sources 0 and 1 come from `Facts::rewards` instead.
pub type Lists = [BTreeSet<u16>; SOURCES];

/// The quest's reward items: guaranteed (source 0), every item a reward can roll (source 1), and each frame's
/// percents. A frame's percent is per draw, not the chance of the whole reward screen: it draws as many times as its
/// slots.
#[derive(Clone, Default)]
pub struct Rewards {
    pub guaranteed: BTreeSet<u16>,
    pub possible: BTreeSet<u16>,
    pub frames: Vec<Drops>,
}

/// The quest's facts, written after its lists.
#[derive(Clone, Default)]
pub struct Facts {
    pub map: u8,
    pub gather_map: u8,
    pub hagi: u8,
    pub pick: u8,
    pub fish: u8,
    pub start: u8,
    pub monsters: [u16; 5],
    pub intruders: Pool,
    /// The intruders' items that only monsters with a hunter rank limit give, with the lowest limit.
    pub limited: BTreeMap<u16, u8>,
    /// Each monster's Deviant level, 0 to 2 (`mEmSubType` modulo 3, `main+0x5c970`).
    pub levels: [u8; 5],
    /// Definitive Edition's frenzied and Apex monsters that roll a crystal.
    pub frenzy: [bool; 5],
    /// The areas gathering and fishing reach: all but the secret one, and an added map's own fishing spots.
    pub gather_areas: u16,
    pub fish_areas: u16,
    /// Small monster ID (0x10NN) to its areas over every spawn set, one bit per area from 0, the camp.
    pub small: BTreeMap<u16, u16>,
    pub rewards: Rewards,
}

/// (flag, rows of (item, weight)). A frame ends at weight 255; a flag-0 frame takes no rows.
fn frames(d: &[u8]) -> Option<Vec<(u8, Vec<(u16, u8)>)>> {
    let mut out = Vec::new();
    let mut position = 0usize;
    for j in 0..8 {
        let (flag, count) = (*d.get(8 + j * 2)?, *d.get(9 + j * 2)? as usize);
        if flag == 0 {
            continue;
        }
        let mut rows = Vec::new();
        for e in 0..count {
            let at = 24 + (position + e) * 4;
            let (item, weight) = (u16_at(d, at)?, *d.get(at + 3)?);
            if weight == 255 {
                break;
            }
            rows.push((item, weight));
        }
        out.push((flag, rows));
        position += count + 1;
    }
    Some(out)
}

/// The rewards of the files the quest's link names for `rem1`, `rem2`, `add1`, `add2` and `sub`
/// (`rems` by file name). None when a named file is cut short.
pub fn rewards(rems: &BTreeMap<&[u8], &[u8]>, names: &BTreeMap<&str, &[u8]>) -> Option<Rewards> {
    let mut out = Rewards::default();
    for slot in ["rem1", "rem2", "add1", "add2", "sub"] {
        let Some(d) = rems.get(names[slot]).filter(|d| !d.is_empty()) else { continue };
        for (flag, rows) in frames(d)? {
            let live: Vec<(u16, u8)> = rows.into_iter().filter(|r| r.1 > 0).collect();
            out.possible.extend(live.iter().map(|r| r.0).filter(|&i| i != 0));
            // getMainRewards forces the first entry of a flag-1 frame into slot 0, and flag 3
            // always rolls once. Item 0 with weight can roll nothing.
            if matches!(slot, "rem1" | "rem2") && flag == 1 && live.first().is_some_and(|r| r.0 != 0) {
                out.guaranteed.insert(live[0].0);
            }
            let kinds: BTreeSet<u16> = live.iter().map(|r| r.0).collect();
            if matches!(slot, "add1" | "add2") && flag == 3 && kinds.len() == 1 && !kinds.contains(&0) {
                out.guaranteed.extend(kinds.iter().copied());
            }
            out.frames.push(drops(live));
        }
    }
    Some(out)
}

/// The record: every source's u16 count and sorted u16 items, the intruders' also their limited items. Then the facts,
/// then the reward frames as a u8 count and that many lists (`ways::write_list`, tag 0).
pub fn write(body: &mut Vec<u8>, lists: &Lists, f: &Facts) {
    for (source, items) in lists.iter().enumerate() {
        let items = match source {
            0 => &f.rewards.guaranteed,
            1 => &f.rewards.possible,
            _ => items,
        };
        body.extend_from_slice(&(items.len() as u16).to_le_bytes());
        for item in items {
            body.extend_from_slice(&item.to_le_bytes());
        }
        if source == LARGE_CHANCE {
            body.extend_from_slice(&(f.limited.len() as u16).to_le_bytes());
            for (item, limit) in &f.limited {
                body.extend_from_slice(&item.to_le_bytes());
                body.push(*limit);
            }
        }
    }
    body.extend_from_slice(&[f.map, f.gather_map, f.hagi, f.pick, f.fish, f.start]);
    for monster in f.monsters {
        body.extend_from_slice(&monster.to_le_bytes());
    }
    body.extend_from_slice(&f.levels);
    body.push(f.intruders.roll);
    body.extend_from_slice(&f.intruders.weights);
    body.extend_from_slice(&f.intruders.limits);
    body.push(f.frenzy.iter().enumerate().fold(0, |m, (i, &x)| m | (x as u8) << i));
    for areas in [f.gather_areas, f.fish_areas] {
        body.extend_from_slice(&areas.to_le_bytes());
    }
    body.push(f.small.len() as u8);
    for (small, areas) in &f.small {
        body.extend_from_slice(&small.to_le_bytes());
        body.extend_from_slice(&areas.to_le_bytes());
    }
    let frames = f.rewards.frames.iter().filter(|frame| !frame.is_empty());
    body.push(frames.clone().count() as u8);
    frames.for_each(|frame| write_list(body, 0, frame));
}

/// The stage whose gathering and fishing a quest's map uses: quests on stages 101 to 104 are on the four village
/// maps, and only `m01`..`m04` exist in map_com, so they read stages 1 to 4 (the quest-files reference, Stages 101
/// to 104). Inference from the quests' text and a gather in quest 727; the game's own conversion is unread.
pub fn data_stage(map: u8) -> u8 {
    if (101..=104).contains(&map) { map - 100 } else { map }
}
