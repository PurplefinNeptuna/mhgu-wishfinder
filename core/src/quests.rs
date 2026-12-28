//! Read-only view of the quest table: which items each quest can give, by source. The plugin
//! builds it from the game's files (`quest_build`); `scripts/generate_quests.py` writes the same
//! bytes from a dump as `quests.bin`, the test input it is held to.
//!
//! Little-endian. Header `WLQT`, u32 version 4, u32 quest count, then the offsets of the gathering
//! areas, the fishing areas and the material origins; then count pairs of {u32 quest ID, u32 record
//! offset} sorted by ID. Each record is, for every source in order, u16 length and that many u16 item
//! IDs; then the quest's facts: u8 map, gathering map, mHagiLv, mPickLv, mFishingLv, mStartType, five u16
//! large monsters, u8 intruder slot bits, u8 small monster count and that many u16 small monster IDs;
//! then one u8 per item of the reward list (source 1), in its order: the item's percent per draw
//! (`quest_record::percent`).
//!
//! Gathering areas: u8 secret area per map index (28, 255 none), u32 count, then per (map, mPickLv)
//! {u8 map, u8 level, u16 n, n {u16 item, u16 area bits}}. Fishing areas: the same without the secret
//! areas, per (map, mFishingLv). QuestMaterial origins: u32 count, then per (monster, rank) {u16 monster
//! (mEmType, 0x10NN for a small monster), u8 rank, u16 n, n {u16 item, u16 origin bits}}, the bits in
//! `quest_build` (`BODY` .. `BREAK`). Nothing reads the three sections yet; they are kept for later use.

/// Sources in priority order: a lower index is the surer way to get the item.
pub const SOURCES: usize = 8;
pub const GUARANTEED: usize = 0;
pub const REWARD: usize = 1;
pub const LARGE_MONSTER: usize = 2;
pub const SMALL_MONSTER: usize = 3;
/// A large monster that only arrives as a random intruder.
pub const LARGE_CHANCE: usize = 4;
pub const GATHERING: usize = 5;
pub const FISHING: usize = 6;
/// Gathering only in the map's secret area, on a quest whose start can begin there.
pub const SECRET_GATHERING: usize = 7;
/// Pin shapes, one per kind of source; the colour tells the sources of one shape apart.
pub const SHAPES: usize = 4;
pub const fn shape(source: usize) -> usize {
    match source {
        GUARANTEED | REWARD => 0,
        LARGE_MONSTER | SMALL_MONSTER | LARGE_CHANCE => 1,
        GATHERING | SECRET_GATHERING => 2,
        _ => 3,
    }
}
pub const MAGIC: &[u8; 4] = b"WLQT";
pub const VERSION: u32 = 4;
pub const HEADER: usize = 24;
pub const PAIR: usize = 8;

#[derive(Clone, Copy)]
pub struct Table<'a> {
    bytes: &'a [u8],
    count: usize,
}
fn word(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}
fn half(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}
impl<'a> Table<'a> {
    /// Checks the header and index once, so lookups need no failure path of their
    /// own beyond treating a bad record as "no items".
    pub fn parse(bytes: &'a [u8]) -> Option<Self> {
        if bytes.get(..4)? != MAGIC || word(bytes, 4)? != VERSION {
            return None;
        }
        let count = word(bytes, 8)? as usize;
        if count == 0 || count > 16384 || bytes.len() < HEADER + count * PAIR {
            return None;
        }
        // The three sections follow the records, in order, inside the table.
        let (gathering, fishing, origins) =
            (word(bytes, 12)? as usize, word(bytes, 16)? as usize, word(bytes, 20)? as usize);
        if !(HEADER + count * PAIR <= gathering && gathering <= fishing && fishing <= origins && origins <= bytes.len())
        {
            return None;
        }
        let mut previous = None;
        for i in 0..count {
            let at = HEADER + i * PAIR;
            let id = word(bytes, at)?;
            if previous.is_some_and(|p| p >= id) {
                return None;
            }
            previous = Some(id);
            if word(bytes, at + 4)? as usize >= bytes.len() {
                return None;
            }
        }
        Some(Self { bytes, count })
    }
    pub fn len(&self) -> usize {
        self.count
    }
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
    pub fn contains(&self, quest: u32) -> bool {
        self.record(quest).is_some()
    }
    fn record(&self, quest: u32) -> Option<usize> {
        let (mut low, mut high) = (0, self.count);
        while low < high {
            let middle = (low + high) / 2;
            let id = word(self.bytes, HEADER + middle * PAIR)?;
            if id == quest {
                return Some(word(self.bytes, HEADER + middle * PAIR + 4)? as usize);
            }
            if id < quest {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        None
    }
    /// Per shape, the first enabled source in the order above holding an item `wanted`
    /// accepts. A record cut short keeps what was found before the cut.
    pub fn best_by_shape(&self, quest: u32, enabled: u32, wanted: impl Fn(u16) -> bool) -> [Option<usize>; SHAPES] {
        let mut best = [None; SHAPES];
        let Some(mut at) = self.record(quest) else {
            return best;
        };
        for source in 0..SOURCES {
            let Some(length) = half(self.bytes, at) else {
                break;
            };
            at += 2;
            if enabled & (1 << source) != 0 && best[shape(source)].is_none() {
                for i in 0..length as usize {
                    match half(self.bytes, at + i * 2) {
                        Some(item) if wanted(item) => {
                            best[shape(source)] = Some(source);
                            break;
                        }
                        Some(_) => {}
                        None => return best,
                    }
                }
            }
            at += length as usize * 2;
        }
        best
    }
}

/// One line of a quest's material list: the item, one enabled source this quest has for it, and for a
/// reward its percent per draw (0 when the record holds none).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuestMaterial {
    pub item: u16,
    pub source: u8,
    pub percent: u8,
}
impl Table<'_> {
    /// One line per enabled source of every item `wanted` accepts that the quest gives. An item's lines
    /// stay together in source order, and items come in the order of their surest source, then item ID.
    /// A guaranteed reward is on the reward list too; it gets only its guaranteed line. Fills `out` and
    /// returns how many lines it holds; lines past its end are left out. A record cut short keeps what
    /// was found before the cut.
    pub fn materials(
        &self,
        quest: u32,
        enabled: u32,
        wanted: impl Fn(u16) -> bool,
        out: &mut [QuestMaterial],
    ) -> usize {
        let Some(start) = self.record(quest) else { return 0 };
        let percents = self.percents_at(start);
        let (mut at, mut count) = (start, 0);
        for source in 0..SOURCES {
            let Some(length) = half(self.bytes, at) else { break };
            at += 2;
            for i in 0..length as usize {
                let Some(item) = half(self.bytes, at + i * 2) else { return count };
                if enabled & (1 << source) == 0 || !wanted(item) || count == out.len() {
                    continue;
                }
                let mine = out[..count].iter().rposition(|m| m.item == item);
                if source == REWARD && mine.is_some_and(|at| out[at].source as usize == GUARANTEED) {
                    continue;
                }
                let percent = match (source, percents) {
                    (REWARD, Some(p)) => self.bytes.get(p + i).copied().unwrap_or(0),
                    _ => 0,
                };
                // After the item's last line, or at the end for a new item.
                let at = mine.map_or(count, |at| at + 1);
                out.copy_within(at..count, at + 1);
                out[at] = QuestMaterial { item, source: source as u8, percent };
                count += 1;
            }
            at += length as usize * 2;
        }
        count
    }
    /// Where a record's reward percents start: past its lists and facts.
    fn percents_at(&self, mut at: usize) -> Option<usize> {
        for _ in 0..SOURCES {
            at += 2 + half(self.bytes, at)? as usize * 2;
        }
        // map, gathering map, mHagiLv, mPickLv, mFishingLv, mStartType, five monsters, intruder bits.
        at += 6 + 10 + 1;
        let small = *self.bytes.get(at)? as usize;
        Some(at + 1 + small * 2)
    }
}

/// A row that stands for several quests (a rank or star row) shows every source any of them has, so
/// a chance reward is not hidden behind another quest's guaranteed one: one bit per source.
pub fn source_mask(best: &[Option<usize>; SHAPES]) -> u32 {
    best.iter().flatten().fold(0, |mask, &source| mask | 1 << source)
}
/// The source to show at `step` from a `source_mask`: each one takes its turn, in source order.
pub fn cycle_sources(mask: u32, step: u32) -> Option<usize> {
    let count = (mask & ((1 << SOURCES) - 1)).count_ones();
    (count > 0).then(|| (0..SOURCES).filter(|s| mask & 1 << s != 0).nth(step as usize % count as usize)).flatten()
}

/// Downloaded event quests in the save file `system`: slots of `EVENT_SLOT_BYTES` from the shared
/// section (header word `EVENT_SECTION_WORD`) plus `EVENT_SLOTS_AT`, each `{u32 quest, u32 size, ARC}`.
/// Offset and count are from the saves read so far (165 of 200 slots used), not from code; a slot is
/// taken only with the ARC magic and an event quest ID, so another layout gives no quests.
pub const EVENT_SECTION_WORD: usize = 0x30;
pub const EVENT_SLOTS_AT: u32 = 0x4618;
pub const EVENT_SLOT_BYTES: u32 = 0x1c00;
pub const EVENT_SLOTS: usize = 200;
pub fn event_slot(head: &[u8; 12]) -> Option<u32> {
    let quest = u32::from_le_bytes(head[..4].try_into().unwrap());
    (&head[8..] == b"ARC\0" && quest / 1_000_000 % 10 == 1).then_some(quest)
}
/// Whether an event quest is on a star code's Event row, by `0x3bc234`'s rule: ten-thousands digit
/// not 2, and `(id / 100) % 100` 0 for hub low (code 1), 1 for high (3), 10 for G (4).
pub fn event_on(quest: u32, code: u8) -> bool {
    let group = match code {
        1 => 0,
        3 => 1,
        4 => 10,
        _ => return false,
    };
    quest / 1_000_000 % 10 == 1 && quest / 10_000 % 10 != 2 && quest / 100 % 100 == group
}

/// The source to show at `step`: the shapes that have one take turns, in shape order.
pub fn cycle(best: &[Option<usize>; SHAPES], step: u32) -> Option<usize> {
    let count = best.iter().flatten().count();
    if count == 0 {
        return None;
    }
    best.iter().flatten().nth(step as usize % count).copied()
}

/// Item IDs fit 12 bits; item 0 is never wanted. One word per 32 items, stored
/// by the row hook and read by its own quest lookups.
pub const BIT_WORDS: usize = 128;
pub fn bit_index(item: u16) -> Option<(usize, u32)> {
    let word = item as usize / 32;
    (item != 0 && word < BIT_WORDS).then_some((word, 1 << (item % 32)))
}
