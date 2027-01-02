//! How a quest gives its materials: every reward frame, monster list, gathering spot and fishing row as one list of
//! items with their percents, and the reader the quest pages use (`Table::ways`). A percent is for one try: one
//! draw, one carve, one break, one drop, one gather or one catch.
use crate::{
    intruders::Pool,
    quests::*,
};
use alloc::{collections::BTreeMap, vec::Vec};

/// One bit per area of a map, from 0, the camp. The game's files name an area with two digits, so every one fits.
pub type Areas = u128;
const AREAS: usize = Areas::BITS as usize;

/// One list's items with their percents, sorted by item.
pub type Drops = Vec<(u16, u8)>;

/// How a monster gives an item: its list's tag. The Nth drop and shed list of a monster are `DROP + n` and `SHED + n`,
/// a break of part n (1 to 5) `BREAK + n`.
pub const BODY: u16 = 1;
pub const TAIL: u16 = 2;
pub const SEVERED: u16 = 3;
pub const CAPTURE: u16 = 4;
pub const FRENZY: u16 = 5;
pub const DROP: u16 = 0x10;
pub const SHED: u16 = 0x20;
pub const BREAK: u16 = 0x30;
/// The baits a hunter fishes with: 0 is none, then Goldenfish, Burst and Sushifish Bait.
pub const BAITS: u8 = 4;
/// The item of bait 1 to 3, as `0x48d930` numbers them: 3 - (item - 0x106).
pub const fn bait_item(bait: u16) -> u16 {
    265 - bait
}
/// What the fishing lists of a map are filed under: mFishingLv in the low byte, the bait above.
pub const fn fish_key(level: u8, bait: u8) -> u16 {
    level as u16 | (bait as u16) << 8
}
/// The level a monster's crystals are filed under, past the three Deviant levels.
pub const CRYSTAL_LEVEL: u8 = 3;
/// A Deviant: variant 4, the high byte of its ID.
pub const fn deviant(monster: u16) -> bool {
    monster >> 8 == 4
}

/// The list of `rows` (item, weight): weights over the list's total as `0x31b37c` rolls them, rounded, at least 1.
/// Item 0, which gives nothing, counts toward the total. An item named twice gets both weights.
pub fn drops(rows: impl IntoIterator<Item = (u16, u8)>) -> Drops {
    let (mut items, mut total) = (BTreeMap::<u16, u32>::new(), 0);
    for (item, weight) in rows.into_iter().filter(|r| r.1 != 0) {
        *items.entry(item).or_default() += weight as u32;
        total += weight as u32;
    }
    items.remove(&0);
    items.into_iter().map(|(item, w)| (item, ((w * 100 + total / 2) / total).clamp(1, 100) as u8)).collect()
}

/// A number of any size: seven bits a byte, the low ones first, the high bit set while more follow.
pub fn write_number(out: &mut Vec<u8>, mut value: u128) {
    while value > 0x7f {
        out.push(value as u8 | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}
/// The tag and the count as `write_number`, then {u16 item, u8 percent} each.
pub fn write_list(out: &mut Vec<u8>, tag: u128, list: &[(u16, u8)]) {
    write_number(out, tag);
    write_number(out, list.len() as u128);
    for (item, percent) in list {
        out.extend_from_slice(&item.to_le_bytes());
        out.push(*percent);
    }
}

/// One way a quest gives a needed material. `how` is the list's tag for a monster, the bait for a fish only that bait
/// catches, else 0. `monster` is 0 for rewards, gathering and fishing; `areas` has one bit per
/// area from 0, the camp, and is 0 when the game places it nowhere known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Way {
    pub need: u16,
    pub source: u8,
    pub how: u16,
    pub percent: u8,
    pub monster: u16,
    pub areas: Areas,
    /// The percent the monster comes as an intruder, 0 for one that is always there.
    pub chance: u8,
}

/// A cursor over the table's bytes; past the end every read is None.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let out = self.bytes.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(out)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    /// What `write_number` wrote.
    fn number(&mut self) -> Option<u128> {
        let mut value = 0;
        for shift in (0..u128::BITS).step_by(7) {
            let byte = self.u8()?;
            value |= ((byte & 0x7f) as u128) << shift;
            if byte & 0x80 == 0 {
                return Some(value);
            }
        }
        None
    }
    fn count(&mut self) -> Option<usize> {
        self.number()?.try_into().ok()
    }
    /// One list: its tag and rows.
    fn list(&mut self) -> Option<(u128, impl Iterator<Item = (u16, u8)> + Clone + 'a)> {
        let (tag, n) = (self.number()?, self.count()?);
        let rows = self.take(n.checked_mul(3)?)?;
        Some((tag, rows.chunks_exact(3).map(|r| (u16::from_le_bytes([r[0], r[1]]), r[2]))))
    }
}

impl Table<'_> {
    /// Every way `quest` gives each of `needs`, from the `enabled` sources. `matches(need, item)` says whether an item
    /// serves a need: a material type takes several, whose percents add up within one list. A need's ways stay
    /// together in source order, and needs come in the order of their surest source, then their number. A reward that
    /// is guaranteed gets only that way. An intruder above the hunter rank `rank` gives nothing. A damaged record gives
    /// what was read before the damage.
    pub fn ways(
        &self,
        quest: u32,
        enabled: u32,
        rank: u16,
        needs: &[u16],
        matches: impl Fn(u16, u16) -> bool,
    ) -> Vec<Way> {
        let mut out = Vec::new();
        self.collect(quest, rank, needs, matches, &mut out);
        out.retain(|w: &Way| enabled & 1 << w.source != 0);
        let mut first = BTreeMap::new();
        for w in &out {
            let best = first.entry(w.need).or_insert(w.source);
            *best = w.source.min(*best);
        }
        out.retain(|w| w.source as usize != REWARD || first[&w.need] as usize != GUARANTEED);
        out.sort_by_key(|w| (first[&w.need], w.need, w.source));
        out
    }
    fn collect(
        &self,
        quest: u32,
        player_rank: u16,
        needs: &[u16],
        matches: impl Fn(u16, u16) -> bool,
        out: &mut Vec<Way>,
    ) -> Option<()> {
        let bytes = self.bytes();
        let mut r = Reader { bytes, at: self.record(quest)? };
        for source in 0..SOURCES {
            let n = r.u16()? as usize;
            let items = r.take(n * 2)?;
            if source == LARGE_CHANCE {
                let limited = r.u16()? as usize;
                r.take(limited * 3)?;
            }
            if source != GUARANTEED {
                continue;
            }
            for &need in needs {
                if items.chunks_exact(2).any(|i| matches(need, u16::from_le_bytes([i[0], i[1]]))) {
                    out.push(Way { need, source: 0, how: 0, percent: 100, monster: 0, areas: 0, chance: 0 });
                }
            }
        }
        // A need's percent in one list, None when the list has nothing for it.
        let of = |need: u16, rows: &mut dyn Iterator<Item = (u16, u8)>| {
            let sum: u32 = rows.filter(|r| matches(need, r.0)).map(|r| r.1 as u32).sum();
            (sum != 0).then(|| sum.min(100) as u8)
        };
        let [_, gather_map, rank, pick, fish, start] = *r.take(6)? else { return None };
        let mut monsters = [0u16; 5];
        for m in &mut monsters {
            *m = r.u16()?;
        }
        let (levels, intruders) = (r.take(5)?, Pool::read(r.take(11)?)?);
        let (frenzy, secret_areas) = (r.u8()?, r.number()?);
        let small = r.count()?;
        let small: Vec<(u16, Areas)> = (0..small).map_while(|_| Some((r.u16()?, r.number()?))).collect();
        let mut best = alloc::vec![0; needs.len()];
        for _ in 0..r.count()? {
            let (_, rows) = r.list()?;
            for (&need, best) in needs.iter().zip(&mut best) {
                *best = of(need, &mut rows.clone()).unwrap_or(0).max(*best);
            }
        }
        for (&need, &percent) in needs.iter().zip(&best).filter(|(_, percent)| **percent != 0) {
            out.push(Way { need, source: REWARD as u8, how: 0, percent, monster: 0, areas: 0, chance: 0 });
        }
        // Every table of a monster in this quest, for the slots it fills.
        let mut keys: Vec<(u16, u8, usize, Areas, u8)> = Vec::new();
        for (slot, &monster) in monsters.iter().enumerate().filter(|(_, m)| **m != 0) {
            let (source, chance) = match intruders.intruder(slot) {
                false => (LARGE_MONSTER, 0),
                true => match intruders.chance(slot, player_rank) {
                    Some(chance) => (LARGE_CHANCE, chance),
                    None => continue,
                },
            };
            let level = if deviant(monster) { levels[slot] } else { 0 };
            let crystals = (frenzy & 1 << slot != 0).then_some((monster, CRYSTAL_LEVEL, source, 0, chance));
            for key in [Some((monster, level, source, 0, chance)), crystals].into_iter().flatten() {
                // The same intruder in two slots comes as often as both.
                match keys.iter_mut().find(|k| (k.0, k.1, k.2) == (key.0, key.1, key.2)) {
                    Some(same) => same.4 += key.4,
                    None => keys.push(key),
                }
            }
        }
        keys.extend(small.into_iter().map(|(monster, areas)| (monster, 0, SMALL_MONSTER, areas, 0)));
        let [gathering, fishing, origins] = self.sections();
        let mut r = Reader { bytes, at: origins };
        for _ in 0..r.u32()? {
            let (monster, its_rank, level, lists) = (r.u16()?, r.u8()?, r.u8()?, r.count()?);
            for _ in 0..lists {
                let (how, rows) = r.list()?;
                let how = how as u16;
                for &(_, _, source, areas, chance) in
                    keys.iter().filter(|k| (k.0, k.1) == (monster, level) && its_rank == rank)
                {
                    for &need in needs {
                        if let Some(percent) = of(need, &mut rows.clone()) {
                            out.push(Way { need, source: source as u8, how, percent, monster, areas, chance });
                        }
                    }
                }
            }
        }
        let mut spots = |at: usize, key: (u8, u16), open: Areas, source: usize, closed: Option<usize>, how: u16| {
            let mut r = Reader { bytes, at };
            let mut best = alloc::vec![[0u8; AREAS]; needs.len()];
            let mut nowhere = alloc::vec![0; needs.len()];
            for _ in 0..r.u32()? {
                let (its_key, lists) = ((r.u8()?, r.number()? as u16), r.count()?);
                for _ in 0..lists {
                    let (areas, rows) = r.list()?;
                    if its_key != key {
                        continue;
                    }
                    for (i, &need) in needs.iter().enumerate() {
                        let Some(percent) = of(need, &mut rows.clone()) else { continue };
                        let bits = (0..AREAS).filter(|a| areas & 1 << a != 0);
                        bits.for_each(|a: usize| best[i][a] = best[i][a].max(percent));
                        if areas == 0 {
                            nowhere[i] = percent.max(nowhere[i]);
                        }
                    }
                }
            }
            for (i, &need) in needs.iter().enumerate() {
                // A fish caught without bait needs none named.
                if how != 0 && out.iter().any(|w| (w.need, w.source, w.how) == (need, source as u8, 0)) {
                    continue;
                }
                let mask = (0..AREAS).filter(|&a| best[i][a] != 0).fold(0, |m, a| m | 1 << a);
                let (source, reach) = match closed {
                    _ if mask & open != 0 => (source, mask & open),
                    Some(closed) if mask != 0 => (closed, mask),
                    _ if mask == 0 && nowhere[i] != 0 => {
                        let percent = nowhere[i];
                        out.push(Way { need, source: source as u8, how, percent, monster: 0, areas: 0, chance: 0 });
                        continue;
                    }
                    _ => continue,
                };
                // Areas of one percent share a way, the best first.
                let mut percents: Vec<u8> = (0..AREAS).filter(|a| reach & 1 << a != 0).map(|a| best[i][a]).collect();
                percents.sort_unstable_by(|a, b| b.cmp(a));
                percents.dedup();
                for percent in percents {
                    let here = (0..AREAS).filter(|&a| reach & 1 << a != 0 && best[i][a] == percent);
                    let areas = here.fold(0, |m, a| m | 1 << a);
                    out.push(Way { need, source: source as u8, how, percent, monster: 0, areas, chance: 0 });
                }
            }
            Some(())
        };
        // Only a random start can begin in the secret area (main+0x3ad988).
        let secret = (start == 1).then_some(SECRET_GATHERING);
        // Past the secret area of each map index.
        spots(gathering + 28, (gather_map, pick as u16), !secret_areas, GATHERING, secret, 0)?;
        for bait in 0..BAITS {
            spots(fishing, (gather_map, fish_key(fish, bait)), Areas::MAX, FISHING, None, bait as u16)?;
        }
        Some(())
    }
}
