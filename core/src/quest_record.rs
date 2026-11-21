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

/// The quest's reward items: guaranteed (source 0), every item a reward can roll (source 1), and each
/// rollable item's percent per draw.
#[derive(Clone, Default)]
pub(crate) struct Rewards {
    pub guaranteed: BTreeSet<u16>,
    pub possible: BTreeSet<u16>,
    pub percent: BTreeMap<u16, u8>,
}

/// An item's chance per draw from one frame: its weights over the frame's live weights (item 0, which
/// rolls nothing, counts), rounded, at least 1. Not the chance of the whole reward screen: a frame
/// draws as many times as its slots.
pub(crate) fn percent(weight: u32, total: u32) -> u8 {
    ((weight * 100 + total / 2) / total.max(1)).clamp(1, 100) as u8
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
                out.guaranteed.extend(kinds.iter().copied());
            }
            let total: u32 = live.iter().map(|r| r.1 as u32).sum();
            for &item in kinds.iter().filter(|&&i| i != 0) {
                let weight = live.iter().filter(|r| r.0 == item).map(|r| r.1 as u32).sum();
                let best = out.percent.entry(item).or_default();
                *best = (*best).max(percent(weight, total));
            }
        }
    }
    Some(out)
}

/// The record: every source's u16 count and sorted u16 items, then the facts, then one u8 percent per
/// source 1 item in its list order.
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
    body.extend(f.rewards.possible.iter().map(|item| f.rewards.percent.get(item).copied().unwrap_or(0)));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A reward file with one frame of `rows` (item, weight) under `flag`.
    fn rem(flag: u8, rows: &[(u16, u8)]) -> Vec<u8> {
        let mut d = alloc::vec![0u8; 24];
        d[8] = flag;
        d[9] = rows.len() as u8;
        for &(item, weight) in rows {
            d.extend_from_slice(&item.to_le_bytes());
            d.extend_from_slice(&[1, weight]);
        }
        d.extend_from_slice(&[0, 0, 0, 255]);
        d
    }

    #[test]
    fn a_reward_percent_is_per_draw_and_the_best_of_its_frames() {
        let (main, sub) = (rem(2, &[(10, 18), (11, 72), (0, 10), (10, 0)]), rem(2, &[(10, 50), (12, 1), (13, 199)]));
        let rems: BTreeMap<&[u8], &[u8]> = [(&b"a"[..], &main[..]), (&b"b"[..], &sub[..])].into();
        let names: BTreeMap<&str, &[u8]> =
            [("rem1", &b"a"[..]), ("rem2", &b"-"[..]), ("add1", &b"-"[..]), ("add2", &b"-"[..]), ("sub", &b"b"[..])].into();
        let r = rewards(&rems, &names).unwrap();
        assert_eq!(r.possible, [10, 11, 12, 13].into());
        // 18 of 100 in rem1, 50 of 250 in sub: the higher stays. A weight-0 row is not live.
        assert_eq!((r.percent[&10], r.percent[&11]), (20, 72));
        assert_eq!((r.percent[&12], r.percent[&13]), (1, 80), "a rounded-down 0.4 still shows 1");
        assert!(!r.percent.contains_key(&0), "item 0 has no line of its own");
        let mut body = Vec::new();
        write(&mut body, &Lists::default(), &Facts { rewards: r, ..Default::default() });
        assert_eq!(body[body.len() - 4..], [20, 72, 1, 80], "one percent per source 1 item, in list order");
    }
}

/// The stage whose gathering and fishing a quest's map uses: quests on stages 101 to 104 are on the four village
/// maps, and only `m01`..`m04` exist in map_com, so they read stages 1 to 4 (the quest-files reference, Stages 101
/// to 104). Inference from the quests' text and a gather in quest 727; the game's own conversion is unread.
pub fn data_stage(map: u8) -> u8 {
    if (101..=104).contains(&map) { map - 100 } else { map }
}
