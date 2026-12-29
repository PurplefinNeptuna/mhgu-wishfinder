//! MHGU Definitive Edition's frenzy tables (from 4.0.0), read from its loaded module without knowing its version.
//!
//! `module/frenzy.c` gives a monster a 4U frenzy or Apex state only from its row in `s_quests`: {u32 quest,
//! u16 monster ID, u8 state, u8 slot}, ended by a zero quest. States 1 to 5 are frenzy, 9 to 24 Apex, and 255
//! loads the monster's area files with no state. Slot 0 is every monster of that ID in the quest, else boss slot + 1.
//!
//! A monster with a state that is killed or captured adds one roll of its crystal group at the quest's rank
//! (`frenzy_tally_c`, `frenzy_crystal_group_c`). The groups come from `frenzy_species` (Frenzy Shards and
//! Crystals) and, for an Apex ID (variant 3), `frenzy_apex` (Zenith Wyvern Gems). Each record ends with three
//! ranks of five {u8 chance, u8 count, u16 item} entries, each rank ended by chance 255. The record's ID sits
//! a fixed distance before them, found here by matching the IDs against the rows.
use alloc::{collections::BTreeMap, vec::Vec};

use crate::{
    de_scan::longest_run,
    ways::{Drops, drops},
};

/// `FRENZY_ARC_ONLY`: the row loads area files only.
const ARC_ONLY: u8 = 255;
/// Bytes of one rank's group and of a record's three groups.
const GROUP: usize = 20;
const GROUPS: usize = 3 * GROUP;
/// The log's words, after "WishFinder ", when the quest rows have no end and when the crystal tables are not found.
pub const UNENDED: &str = "could not read Definitive Edition's frenzy quests: their table has no end marker";
pub const NO_CRYSTALS: &str =
    concat!("could not read Definitive Edition's frenzy crystals: ", "their tables were not found exactly once");

/// One `s_quests` row of a quest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub monster: u16,
    pub state: u8,
    pub slot: u8,
}

/// What each rank's group can give, with its percents: low, high and G rank.
pub type Crystals = [Drops; 3];

/// The rows by quest and the crystal groups by monster ID. Empty when the module has none (before 4.0.0).
#[derive(Debug, Default, PartialEq)]
pub struct Frenzy {
    pub rows: BTreeMap<u32, Vec<Row>>,
    pub species: BTreeMap<u16, Crystals>,
    pub apex: BTreeMap<u16, Crystals>,
    /// What the scan found but could not use, each logged after "WishFinder ".
    pub skipped: Vec<&'static str>,
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}
fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// A monster ID as Definitive Edition's registry builds one: em in the low byte, then a 4-bit variant and bit 12
/// for a small monster, with nothing above.
pub(crate) fn plausible(id: u16) -> bool {
    id & 0xff != 0 && id >> 13 == 0
}

fn is_apex(id: u16) -> bool {
    id >> 8 & 15 == 3
}

/// One rank's group at `at`, or None when the bytes are no group. Its chances add up to 100, and
/// the bytes after its end entry are zero.
fn group(b: &[u8], at: usize) -> Option<Drops> {
    let bytes = b.get(at..at + GROUP)?;
    let (mut items, mut sum) = (Vec::new(), 0u32);
    for k in 0..5 {
        let (chance, count) = (bytes[4 * k], bytes[4 * k + 1]);
        let item = u16::from_le_bytes([bytes[4 * k + 2], bytes[4 * k + 3]]);
        if chance == 255 {
            let rest_zero = bytes[4 * k + 1..].iter().all(|&x| x == 0);
            return (rest_zero && (items.is_empty() || sum == 100)).then(|| drops(items));
        }
        if !(1..=100).contains(&chance) || count == 0 || item == 0 {
            return None;
        }
        items.push((item, chance));
        sum += chance as u32;
    }
    None
}

/// A record's three groups at `at`, when at least one gives an item.
fn groups(b: &[u8], at: usize) -> Option<Crystals> {
    let all = [group(b, at)?, group(b, at + GROUP)?, group(b, at + 2 * GROUP)?];
    all.iter().any(|g| !g.is_empty()).then_some(all)
}

/// The runs of group hits at one constant gap, two records or more.
fn runs(hits: &[usize]) -> Vec<(usize, usize, usize)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < hits.len() {
        let step = hits[i + 1] - hits[i];
        let mut n = 2;
        while i + n < hits.len() && hits[i + n] - hits[i + n - 1] == step {
            n += 1;
        }
        if step >= GROUPS {
            out.push((hits[i], step, n));
        }
        i += n - 1;
    }
    out
}

/// The IDs a fixed `back` bytes before each record's groups that best match `score`. None unless one distance
/// gives distinct possible IDs with the most matches, more than half of the records.
fn ids(b: &[u8], first: usize, step: usize, n: usize, score: impl Fn(u16) -> bool) -> Option<Vec<u16>> {
    let (mut best, mut tied) = ((0, Vec::new()), false);
    for back in (2..=step - GROUPS).step_by(2) {
        let Some(ids) = (0..n).map(|i| u16_at(b, (first + i * step).checked_sub(back)?)).collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        let mut sorted = ids.clone();
        sorted.sort_unstable();
        sorted.dedup();
        if sorted.len() != n || !ids.iter().all(|&id| plausible(id)) {
            continue;
        }
        let hits = ids.iter().filter(|&&id| score(id)).count();
        if hits > best.0 {
            (best, tied) = ((hits, ids), false);
        } else if hits == best.0 {
            tied = true;
        }
    }
    (!tied && best.0 * 2 > n).then_some(best.1)
}

impl Frenzy {
    /// Scan `bytes`, a copy of the module. `quests` are the quest IDs with a quest file, sorted.
    pub fn scan(bytes: &[u8], quests: &[u32]) -> Frenzy {
        let mut out = Frenzy::default();
        let row_ok = |at: usize| {
            let (Some(q), Some(id)) = (u32_at(bytes, at), u16_at(bytes, at + 4)) else { return false };
            let (state, slot) = (bytes[at + 6], bytes[at + 7]);
            quests.binary_search(&q).is_ok()
                && plausible(id)
                && ((1..=24).contains(&state) || state == ARC_ONLY)
                && slot <= 5
        };
        let rows = longest_run(bytes.len(), 8, row_ok, |_| true);
        // The table ends with a zero quest.
        let ended = rows.last().is_some_and(|&at| u32_at(bytes, at + 8) == Some(0));
        if !ended {
            if !rows.is_empty() {
                out.skipped.push(UNENDED);
            }
            return out;
        }
        for &at in &rows {
            let (Some(q), Some(monster)) = (u32_at(bytes, at), u16_at(bytes, at + 4)) else { continue };
            let row = Row { monster, state: bytes[at + 6], slot: bytes[at + 7] };
            out.rows.entry(q).or_default().push(row);
        }
        let monsters: Vec<u16> = out.rows.values().flatten().map(|r| r.monster).collect();
        let apex_em: Vec<u16> = monsters.iter().filter(|&&id| is_apex(id)).map(|id| id & 0xff).collect();
        let starts = (0..bytes.len().saturating_sub(GROUPS)).step_by(2);
        let hits: Vec<usize> = starts.filter(|&at| groups(bytes, at).is_some()).collect();
        let (mut apex, mut species) = (Vec::new(), Vec::new());
        for (first, step, n) in runs(&hits) {
            let table = |ids: Vec<u16>| {
                let rows = ids.into_iter().enumerate();
                rows.filter_map(|(i, id)| Some((id, groups(bytes, first + i * step)?))).collect::<BTreeMap<_, _>>()
            };
            // The Apex table: most IDs' em has an Apex row. The species table: most IDs have a row.
            if let Some(ids) = ids(bytes, first, step, n, |id| apex_em.contains(&(id & 0xff))) {
                apex.push(table(ids));
            } else if let Some(ids) = ids(bytes, first, step, n, |id| monsters.contains(&id)) {
                species.push(table(ids));
            }
        }
        // Two tables of a kind: neither is trusted.
        if let ([a], [s]) = (&mut apex[..], &mut species[..]) {
            out.apex = core::mem::take(a);
            out.species = core::mem::take(s);
        } else if let ([], [s]) = (&apex[..], &mut species[..]) {
            out.species = core::mem::take(s);
        }
        // The rows are used without them; only the crystal rolls are lost.
        if out.species.is_empty() {
            out.skipped.push(NO_CRYSTALS);
        }
        out
    }

    /// The rows that give a frenzy or Apex state.
    pub fn monsters(&self) -> usize {
        self.rows.values().flatten().filter(|r| r.state != ARC_ONLY).count()
    }

    /// The ID whose species rows hold an Apex ID's frenzy (Apex Tidal Najarala 0x344: Tidal Najarala 0x144).
    fn species_id(&self, id: u16) -> u16 {
        let base = is_apex(id).then(|| self.apex.keys().find(|&&k| k & 0xff == id & 0xff)).flatten();
        base.copied().unwrap_or(id)
    }

    /// What `monster` in boss slot `slot` (from 0) of `quest` can add by its crystal roll, at the quest file's
    /// rank (`mHagiLv`: 4 G, 2 or 3 High, else Low, as `frenzy_crystal_group_c` reads the same byte).
    pub fn crystals(&self, quest: u32, slot: usize, monster: u16, hagi: u8) -> &[(u16, u8)] {
        let rows = self.rows.get(&quest).map(Vec::as_slice).unwrap_or(&[]);
        let row = rows.iter().find(|r| r.monster == monster && (r.slot == 0 || r.slot as usize == slot + 1));
        if !row.is_some_and(|r| r.state != ARC_ONLY) || !self.species.contains_key(&self.species_id(monster)) {
            return &[];
        }
        let rank = match hagi {
            4 => 2,
            2 | 3 => 1,
            _ => 0,
        };
        let apex = is_apex(monster).then(|| self.apex.iter().find(|(k, _)| *k & 0xff == monster & 0xff)).flatten();
        let group = apex.map(|(_, g)| g).or_else(|| self.species.get(&monster));
        group.map(|g| g[rank].as_slice()).unwrap_or(&[])
    }
}
