//! Read-only view of the quest table: which items each quest can give, by source. The plugin
//! builds it from the game's files (`quest_build`); `scripts/generate_quests.py` writes the same
//! bytes from a dump as `quests.bin`, the test input it is held to.
//!
//! Little-endian. Header `WLQT`, u32 version 3, u32 quest count, then the offsets of the gathering
//! areas, the fishing areas and the material origins; then count pairs of {u32 quest ID, u32 record
//! offset} sorted by ID. Each record is, for every source in order, u16 length and that many u16 item
//! IDs; then the quest's facts: u8 map, gathering map, mHagiLv, mPickLv, mFishingLv, mStartType, five u16
//! large monsters, u8 intruder slot bits, u8 small monster count and that many u16 small monster IDs.
//!
//! Gathering areas: u8 secret area per map index (28, 255 none), u32 count, then per (map, mPickLv)
//! {u8 map, u8 level, u16 n, n {u16 item, u16 area bits}}. Fishing areas: the same without the secret
//! areas, per (map, mFishingLv). Material origins: u32 count, then per (monster, rank) {u16 monster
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
pub const VERSION: u32 = 3;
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

/// A row that stands for several quests (a rank or star row): per shape, the surest source any of
/// them has. Within a shape a lower source index is the surer one, as `best_by_shape` orders them.
pub fn merge(into: &mut [Option<usize>; SHAPES], best: &[Option<usize>; SHAPES]) {
    for (to, from) in into.iter_mut().zip(best) {
        if let Some(source) = *from {
            *to = Some(to.map_or(source, |old| old.min(source)));
        }
    }
}
/// Four shapes in one word: a nibble each, source + 1, zero for none.
pub fn pack(best: &[Option<usize>; SHAPES]) -> u32 {
    best.iter().enumerate().fold(0, |word, (i, source)| word | source.map_or(0, |s| (s as u32 + 1) << (i * 4)))
}
pub fn unpack(word: u32) -> [Option<usize>; SHAPES] {
    core::array::from_fn(|i| match (word >> (i * 4)) & 15 {
        0 => None,
        n => Some(n as usize - 1),
    })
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
    fn a_row_of_quests_keeps_each_shapes_surest_source() {
        let mut row = [None; SHAPES];
        merge(&mut row, &[Some(REWARD), Some(LARGE_CHANCE), None, None]);
        merge(&mut row, &[Some(GUARANTEED), Some(SMALL_MONSTER), Some(SECRET_GATHERING), None]);
        merge(&mut row, &[None, Some(LARGE_CHANCE), Some(GATHERING), None]);
        assert_eq!(row, [Some(GUARANTEED), Some(SMALL_MONSTER), Some(GATHERING), None]);
        assert_eq!(unpack(pack(&row)), row);
        assert_eq!(pack(&[None; SHAPES]), 0);
        let all = [Some(REWARD), Some(LARGE_CHANCE), Some(SECRET_GATHERING), Some(FISHING)];
        assert_eq!(unpack(pack(&all)), all);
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
