//! Read-only view of `quests.bin`: which items each quest can give, by source.
//!
//! Little-endian. Header `WLQT`, u32 version, u32 quest count; then count pairs of
//! {u32 quest ID, u32 record offset} sorted by ID; each record is, for every source
//! in order, u16 length and that many u16 item IDs.

pub const SOURCES: usize = 6;
pub const GUARANTEED: usize = 0;
pub const REWARD: usize = 1;
pub const LARGE_MONSTER: usize = 2;
pub const SMALL_MONSTER: usize = 3;
pub const GATHERING: usize = 4;
pub const FISHING: usize = 5;
pub const MAGIC: &[u8; 4] = b"WLQT";
pub const VERSION: u32 = 1;
const HEADER: usize = 12;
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
    /// The first enabled source, in the order above, holding an item `wanted` accepts.
    pub fn best_source(
        &self,
        quest: u32,
        enabled: u32,
        wanted: impl Fn(u16) -> bool,
    ) -> Option<usize> {
        let mut at = self.record(quest)?;
        for source in 0..SOURCES {
            let length = half(self.bytes, at)? as usize;
            at += 2;
            if enabled & (1 << source) != 0 {
                for i in 0..length {
                    if wanted(half(self.bytes, at + i * 2)?) {
                        return Some(source);
                    }
                }
            }
            at += length * 2;
        }
        None
    }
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
    const ALL: u32 = 0x3f;
    fn table() -> alloc::vec::Vec<u8> {
        sample(&[
            (101, [&[272], &[272, 300], &[400], &[500], &[600], &[375]]),
            (409, [&[], &[1172], &[1172, 1175], &[], &[], &[]]),
            (900, [&[], &[], &[], &[], &[], &[]]),
        ])
    }
    fn want(items: &'static [u16]) -> impl Fn(u16) -> bool {
        move |item| items.contains(&item)
    }
    #[test]
    fn picks_the_best_source_in_order() {
        let bytes = table();
        let t = Table::parse(&bytes).unwrap();
        assert_eq!(t.best_source(101, ALL, want(&[272])), Some(GUARANTEED));
        assert_eq!(t.best_source(101, ALL, want(&[300])), Some(REWARD));
        assert_eq!(t.best_source(101, ALL, want(&[400])), Some(LARGE_MONSTER));
        assert_eq!(t.best_source(101, ALL, want(&[500])), Some(SMALL_MONSTER));
        assert_eq!(t.best_source(101, ALL, want(&[600])), Some(GATHERING));
        assert_eq!(t.best_source(101, ALL, want(&[375])), Some(FISHING));
        assert_eq!(t.best_source(101, ALL, want(&[999])), None);
        assert_eq!(t.best_source(409, ALL, want(&[1172])), Some(REWARD));
        assert_eq!(t.best_source(900, ALL, want(&[1])), None);
    }
    #[test]
    fn a_disabled_source_falls_through_to_the_next() {
        let bytes = table();
        let t = Table::parse(&bytes).unwrap();
        let no_guaranteed = ALL & !(1 << GUARANTEED);
        assert_eq!(t.best_source(101, no_guaranteed, want(&[272])), Some(REWARD));
        let rewards_off = no_guaranteed & !(1 << REWARD);
        assert_eq!(t.best_source(101, rewards_off, want(&[272])), None);
        assert_eq!(t.best_source(409, 1 << LARGE_MONSTER, want(&[1172])), Some(LARGE_MONSTER));
        assert_eq!(t.best_source(101, 0, want(&[272])), None);
    }
    #[test]
    fn unknown_quests_and_every_id_are_found_by_search() {
        let bytes = table();
        let t = Table::parse(&bytes).unwrap();
        assert_eq!(t.len(), 3);
        for quest in [0, 100, 102, 408, 901, u32::MAX] {
            assert_eq!(t.best_source(quest, ALL, |_| true), None);
        }
        for quest in [101, 409] {
            assert!(t.best_source(quest, ALL, |_| true).is_some());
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
        bad[4] = 99;
        assert!(Table::parse(&bad).is_none());
        let mut bad = good.clone();
        bad[8] = 0xff;
        bad[9] = 0xff;
        assert!(Table::parse(&bad).is_none());
        // Out of order IDs break the search.
        let mut bad = good.clone();
        bad[12..16].copy_from_slice(&5000u32.to_le_bytes());
        assert!(Table::parse(&bad).is_none());
        // An offset past the end.
        let mut bad = good.clone();
        bad[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(Table::parse(&bad).is_none());
    }
    #[test]
    fn a_truncated_record_gives_no_items_instead_of_a_panic() {
        let good = table();
        let t = Table::parse(&good[..good.len() - 3]).unwrap();
        assert_eq!(t.best_source(900, ALL, |_| true), None);
    }
    #[test]
    fn bit_index_covers_real_ids_and_refuses_the_rest() {
        assert_eq!(bit_index(0), None);
        assert_eq!(bit_index(33), Some((1, 2)));
        assert!(bit_index(0xbae).is_some());
        assert_eq!(bit_index(4096), None);
    }
}
