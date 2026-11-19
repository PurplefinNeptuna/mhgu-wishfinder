//! One quest's record in the quest table: the reward lists read from the quest's reward files, the
//! quest's facts, and the bytes `quest_build::Builder::finish` writes for it (layout in `quests`).
//! `scripts/generate_quests.py` (`rewards`, `quest_record`) follows the same rules.
use crate::{quest_build::u16_at, quests::SOURCES};
use alloc::{
    collections::{BTreeMap, BTreeSet},
    vec::Vec,
};

/// Per source, the items a quest can give; sources 0 and 1 come from `Facts::rewards` instead.
pub(crate) type Lists = [BTreeSet<u16>; SOURCES];

/// The quest's reward items: guaranteed (source 0) and every item a reward can roll (source 1).
#[derive(Clone, Default)]
pub(crate) struct Rewards {
    pub guaranteed: BTreeSet<u16>,
    pub possible: BTreeSet<u16>,
}

/// The quest's facts, written after its lists.
#[derive(Clone, Default)]
pub(crate) struct Facts {
    pub map: u8,
    pub gather_map: u8,
    pub hagi: u8,
    pub pick: u8,
    pub fish: u8,
    pub start: u8,
    pub monsters: [u16; 5],
    pub intruder: [bool; 5],
    /// Small monster IDs (0x10NN) in first-seen order.
    pub small: Vec<u16>,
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
pub(crate) fn rewards(rems: &BTreeMap<&[u8], &[u8]>, names: &BTreeMap<&str, &[u8]>) -> Option<Rewards> {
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
                out.guaranteed.extend(kinds);
            }
        }
    }
    Some(out)
}

/// The record: every source's u16 count and sorted u16 items, then the facts.
pub(crate) fn write(body: &mut Vec<u8>, lists: &Lists, f: &Facts) {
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
    }
    body.extend_from_slice(&[f.map, f.gather_map, f.hagi, f.pick, f.fish, f.start]);
    for monster in f.monsters {
        body.extend_from_slice(&monster.to_le_bytes());
    }
    let intruders = f.intruder.iter().enumerate().filter(|(_, x)| **x).fold(0u8, |m, (i, _)| m | 1 << i);
    body.extend_from_slice(&[intruders, f.small.len() as u8]);
    for small in &f.small {
        body.extend_from_slice(&small.to_le_bytes());
    }
}
