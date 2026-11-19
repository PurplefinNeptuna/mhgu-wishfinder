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
const HEADER: usize = 24;
const PAIR: usize = 8;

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
        let (gathering, fishing, origins) = (word(bytes, 12)? as usize, word(bytes, 16)? as usize, word(bytes, 20)? as usize);
        if !(HEADER + count * PAIR <= gathering && gathering <= fishing && fishing <= origins && origins <= bytes.len()) {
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
    pub fn best_by_shape(
        &self,
        quest: u32,
        enabled: u32,
        wanted: impl Fn(u16) -> bool,
    ) -> [Option<usize>; SHAPES] {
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
    pub fn materials(&self, quest: u32, enabled: u32, wanted: impl Fn(u16) -> bool, out: &mut [QuestMaterial]) -> usize {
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

#[cfg(test)]
pub(crate) fn sample(records: &[(u32, [&[u16]; SOURCES])]) -> alloc::vec::Vec<u8> {
    let mut out = alloc::vec::Vec::new();
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&(records.len() as u32).to_le_bytes());
    let mut offset = HEADER + records.len() * PAIR;
    let end = offset + records.iter().map(|(_, lists)| lists.iter().map(|l| 2 + l.len() * 2).sum::<usize>()).sum::<usize>();
    for _ in 0..3 {
        out.extend_from_slice(&(end as u32).to_le_bytes());
    }
    let mut body = alloc::vec::Vec::new();
    for (id, lists) in records {
        out.extend_from_slice(&id.to_le_bytes());
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        for list in lists {
            body.extend_from_slice(&(list.len() as u16).to_le_bytes());
            for item in *list {
                body.extend_from_slice(&item.to_le_bytes());
            }
            offset += 2 + list.len() * 2;
        }
    }
    out.extend(body);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: u32 = 0xff;
    fn table() -> alloc::vec::Vec<u8> {
        sample(&[
            (101, [&[272], &[272, 300], &[400], &[500], &[450], &[600], &[375], &[332]]),
            (409, [&[], &[1172], &[1172, 1175], &[], &[1172], &[], &[], &[]]),
            (900, [&[], &[], &[], &[], &[], &[], &[], &[]]),
        ])
    }
    fn want(items: &'static [u16]) -> impl Fn(u16) -> bool {
        move |item| items.contains(&item)
    }
    fn best(t: &Table, quest: u32, enabled: u32, items: &'static [u16]) -> [Option<usize>; SHAPES] {
        t.best_by_shape(quest, enabled, want(items))
    }
    #[test]
    fn each_shape_gets_its_surest_source() {
        let bytes = table();
        let t = Table::parse(&bytes).unwrap();
        assert_eq!(best(&t, 101, ALL, &[272]), [Some(GUARANTEED), None, None, None]);
        assert_eq!(best(&t, 101, ALL, &[300]), [Some(REWARD), None, None, None]);
        assert_eq!(best(&t, 101, ALL, &[400, 500, 450]), [None, Some(LARGE_MONSTER), None, None]);
        assert_eq!(best(&t, 101, ALL, &[500, 450]), [None, Some(SMALL_MONSTER), None, None]);
        assert_eq!(best(&t, 101, ALL, &[450]), [None, Some(LARGE_CHANCE), None, None]);
        assert_eq!(best(&t, 101, ALL, &[600]), [None, None, Some(GATHERING), None]);
        assert_eq!(best(&t, 101, ALL, &[375]), [None, None, None, Some(FISHING)]);
        assert_eq!(best(&t, 101, ALL, &[332]), [None, None, Some(SECRET_GATHERING), None]);
        assert_eq!(best(&t, 101, ALL, &[600, 332]), [None, None, Some(GATHERING), None], "the open area first");
        assert_eq!(best(&t, 101, ALL & !(1 << SECRET_GATHERING), &[332]), [None; SHAPES]);
        assert_eq!(
            best(&t, 101, ALL, &[300, 450, 600, 375]),
            [Some(REWARD), Some(LARGE_CHANCE), Some(GATHERING), Some(FISHING)]
        );
        assert_eq!(best(&t, 101, ALL, &[999]), [None; SHAPES]);
        assert_eq!(best(&t, 409, ALL, &[1172]), [Some(REWARD), Some(LARGE_MONSTER), None, None]);
        assert_eq!(best(&t, 900, ALL, &[1]), [None; SHAPES]);
    }
    #[test]
    fn a_quest_lists_every_source_of_each_wanted_material_together() {
        let bytes = table();
        let t = Table::parse(&bytes).unwrap();
        let mut out = [QuestMaterial::default(); 8];
        let lines = |out: &[QuestMaterial]| -> alloc::vec::Vec<(u16, usize)> { out.iter().map(|m| (m.item, m.source as usize)).collect() };
        let n = t.materials(101, ALL, want(&[272, 300, 450, 600, 999]), &mut out);
        assert_eq!(lines(&out[..n]), [(272, GUARANTEED), (300, REWARD), (450, LARGE_CHANCE), (600, GATHERING)]);
        assert_eq!(out[1].percent, 0, "a record without percents gives 0");
        // 1172: a reward, a large monster and an intruder; 1175 only the large monster, after 1172's lines.
        let n = t.materials(409, ALL, want(&[1172, 1175]), &mut out);
        assert_eq!(lines(&out[..n]), [(1172, REWARD), (1172, LARGE_MONSTER), (1172, LARGE_CHANCE), (1175, LARGE_MONSTER)]);
        let n = t.materials(101, ALL & !(1 << GUARANTEED), want(&[272]), &mut out);
        assert_eq!(lines(&out[..n]), [(272, REWARD)], "a disabled source falls through");
        assert_eq!(t.materials(101, ALL, want(&[272, 300, 450]), &mut out[..2]), 2, "a full list stops");
        assert_eq!(t.materials(555, ALL, |_| true, &mut out), 0);
    }
    #[test]
    fn a_reward_percent_is_read_from_after_the_facts() {
        // Quest 7: rewards {5, 9}, small monster 0x1001; percents 30 and 4 for items 5 and 9.
        let mut body = alloc::vec::Vec::new();
        for list in [&[][..], &[5, 9][..], &[], &[], &[], &[], &[], &[]] {
            body.extend_from_slice(&(list.len() as u16).to_le_bytes());
            list.iter().for_each(|x: &u16| body.extend_from_slice(&x.to_le_bytes()));
        }
        body.extend_from_slice(&[0; 16]);
        body.extend_from_slice(&[0, 1, 0x01, 0x10, 30, 4]);
        let mut bytes = alloc::vec::Vec::from(&MAGIC[..]);
        let end = (HEADER + PAIR + body.len()) as u32;
        for word in [VERSION, 1, end, end, end, 7, (HEADER + PAIR) as u32] {
            bytes.extend_from_slice(&word.to_le_bytes());
        }
        bytes.extend(body);
        let t = Table::parse(&bytes).unwrap();
        let mut out = [QuestMaterial::default(); 4];
        assert_eq!(t.materials(7, ALL, |_| true, &mut out), 2);
        assert_eq!((out[0].percent, out[1].percent), (30, 4));
    }
    #[test]
    fn event_slots_and_their_rank_rows() {
        let mut head = [0u8; 12];
        head[..4].copy_from_slice(&1_011_004u32.to_le_bytes());
        head[4..8].copy_from_slice(&0x1049u32.to_le_bytes());
        head[8..].copy_from_slice(b"ARC\0");
        assert_eq!(event_slot(&head), Some(1_011_004));
        let mut empty = head;
        empty[8] = 0;
        assert_eq!(event_slot(&empty), None);
        head[..4].copy_from_slice(&301u32.to_le_bytes());
        assert_eq!(event_slot(&head), None, "not an event quest");
        assert!(event_on(1_010_001, 1) && !event_on(1_010_001, 3));
        assert!(event_on(1_010_101, 3) && event_on(1_011_004, 4));
        assert!(!event_on(1_020_001, 1), "ten-thousands digit 2 is not listed");
        assert!(!event_on(1_011_004, 0) && !event_on(301, 1));
    }
    #[test]
    fn a_row_of_quests_cycles_every_source_it_has() {
        let mut mask = source_mask(&[Some(GUARANTEED), Some(SMALL_MONSTER), None, None]);
        mask |= source_mask(&[Some(REWARD), None, Some(SECRET_GATHERING), None]);
        assert_eq!(mask, 1 << GUARANTEED | 1 << REWARD | 1 << SMALL_MONSTER | 1 << SECRET_GATHERING);
        let shown: [_; 5] = core::array::from_fn(|step| cycle_sources(mask, step as u32));
        assert_eq!(shown, [Some(GUARANTEED), Some(REWARD), Some(SMALL_MONSTER), Some(SECRET_GATHERING), Some(GUARANTEED)]);
        assert_eq!(cycle_sources(0, 3), None);
        assert_eq!(source_mask(&[None; SHAPES]), 0);
    }
    #[test]
    fn a_disabled_source_falls_through_to_the_next() {
        let bytes = table();
        let t = Table::parse(&bytes).unwrap();
        let no_guaranteed = ALL & !(1 << GUARANTEED);
        assert_eq!(best(&t, 101, no_guaranteed, &[272])[0], Some(REWARD));
        let rewards_off = no_guaranteed & !(1 << REWARD);
        assert_eq!(best(&t, 101, rewards_off, &[272]), [None; SHAPES]);
        assert_eq!(best(&t, 409, ALL & !(1 << LARGE_MONSTER), &[1172])[1], Some(LARGE_CHANCE));
        assert_eq!(best(&t, 101, 0, &[272]), [None; SHAPES]);
    }
    #[test]
    fn the_pin_takes_turns_over_the_shapes_present() {
        let all = [Some(REWARD), Some(LARGE_CHANCE), None, Some(FISHING)];
        let shown: alloc::vec::Vec<_> = (0..4).map(|step| cycle(&all, step)).collect();
        assert_eq!(shown, [Some(REWARD), Some(LARGE_CHANCE), Some(FISHING), Some(REWARD)]);
        assert_eq!(cycle(&[None, None, Some(GATHERING), None], 7), Some(GATHERING));
        assert_eq!(cycle(&[None; SHAPES], 3), None);
        assert_eq!(cycle(&all, u32::MAX), Some(REWARD));
    }
    #[test]
    fn every_source_has_one_shape() {
        let shapes: alloc::vec::Vec<_> = (0..SOURCES).map(shape).collect();
        assert_eq!(shapes, [0, 0, 1, 1, 1, 2, 3, 2]);
    }
    #[test]
    fn unknown_quests_and_every_id_are_found_by_search() {
        let bytes = table();
        let t = Table::parse(&bytes).unwrap();
        assert_eq!(t.len(), 3);
        for quest in [0, 100, 102, 408, 901, u32::MAX] {
            assert_eq!(t.best_by_shape(quest, ALL, |_| true), [None; SHAPES]);
        }
        for quest in [101, 409] {
            assert!(t.best_by_shape(quest, ALL, |_| true).iter().any(Option::is_some));
        }
    }
    #[test]
    fn rejects_damaged_tables() {
        let good = table();
        assert!(Table::parse(&good).is_some());
        assert!(Table::parse(b"").is_none());
        let mut bad = good.clone();
        bad[0] = b'X';
        assert!(Table::parse(&bad).is_none());
        let mut bad = good.clone();
        bad[4] = 2;
        assert!(Table::parse(&bad).is_none(), "a version 2 table has seven sources and no sections");
        // A section offset before the records or past the end.
        let mut bad = good.clone();
        bad[12..16].copy_from_slice(&4u32.to_le_bytes());
        assert!(Table::parse(&bad).is_none());
        let mut bad = good.clone();
        bad[20..24].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(Table::parse(&bad).is_none());
        let mut bad = good.clone();
        bad[8] = 0xff;
        bad[9] = 0xff;
        assert!(Table::parse(&bad).is_none());
        // Out of order IDs break the search.
        let mut bad = good.clone();
        bad[24..28].copy_from_slice(&5000u32.to_le_bytes());
        assert!(Table::parse(&bad).is_none());
        // An offset past the end.
        let mut bad = good.clone();
        bad[28..32].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(Table::parse(&bad).is_none());
    }
    #[test]
    fn a_truncated_record_gives_no_items_instead_of_a_panic() {
        let good = table();
        // Cut short, the sections point past the end and the table is refused.
        assert!(Table::parse(&good[..good.len() - 3]).is_none());
        // With the section offsets moved to the new end, the last record is cut and gives nothing.
        let mut cut = good[..good.len() - 3].to_vec();
        let end = (cut.len() as u32).to_le_bytes();
        for at in [12, 16, 20] {
            cut[at..at + 4].copy_from_slice(&end);
        }
        let t = Table::parse(&cut).unwrap();
        assert_eq!(t.best_by_shape(900, ALL, |_| true), [None; SHAPES]);
    }
    #[test]
    fn bit_index_covers_real_ids_and_refuses_the_rest() {
        assert_eq!(bit_index(0), None);
        assert_eq!(bit_index(33), Some((1, 2)));
        assert!(bit_index(0xbae).is_some());
        assert_eq!(bit_index(4096), None);
    }
}
