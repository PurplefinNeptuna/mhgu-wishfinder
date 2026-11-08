//! Read-only view of `weaponPath.bin`: the smithy's own craft and upgrade steps.
//!
//! Little-endian. Header `WLWP`, u32 version, u32 class count; then that many class headers of
//! `{u16 table, u16 zero, u32 rows, u32 row offset, 4 zero}`, the rows starting after them. Each
//! class holds its rows in ascending `(number, level)` order, packed one after another:
//! `{u16 number, u16 level, u8 items, items x {u16 item, u16 count}}`. One row is one step of one
//! chain: what the game charges to craft a number (level 1) or to upgrade it to that level, never a
//! running sum, and never the Scraps the row's piece slots hold.
//!
//! `parse` walks every row once, so a row cut short, a row offset past the end, a row out of order
//! and a count that does not fit a material count all fail the whole table rather than turning into
//! a wrong cost. A row with more than `MAX_ITEMS` items also fails it: an entry cannot hold it.

/// The row kinds: an entry for level 1 is a craft, above it an upgrade.
pub const MAX_ITEMS: usize = 4;
/// Both Smithy table kinds have four item slots, and a Wishlist entry holds four materials.
pub const MAGIC: &[u8; 4] = b"WLWP";
pub const VERSION: u32 = 2;
const HEADER: usize = 12;
const CLASS: usize = 16;
const MAX_CLASSES: u32 = 64;
const MAX_ROWS: u32 = 65_536;
const ROW_HEAD: usize = 5;
const ITEM: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// Not a Wishlist weapon table at all.
    Magic,
    /// A file of another version: version 1 held cumulative chains, which no entry can hold.
    Version,
    /// Right header, but an offset, order or value the reader cannot trust.
    Damaged,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Step {
    pub items: [u16; MAX_ITEMS],
    pub counts: [u8; MAX_ITEMS],
}

pub struct Table<'a> {
    bytes: &'a [u8],
    classes: usize,
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}
fn half(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

impl<'a> Table<'a> {
    /// Checks the header, every class offset and every row, so a lookup needs no failure path.
    pub fn load(bytes: &'a [u8]) -> Result<Self, Error> {
        if bytes.get(..4) != Some(MAGIC) {
            return Err(Error::Magic);
        }
        let version = word(bytes, 4).ok_or(Error::Damaged)?;
        if version != VERSION {
            return Err(Error::Version);
        }
        let classes = word(bytes, 8).ok_or(Error::Damaged)?;
        if classes == 0 || classes > MAX_CLASSES || bytes.len() < HEADER + classes as usize * CLASS {
            return Err(Error::Damaged);
        }
        let body = HEADER + classes as usize * CLASS;
        let mut previous_table = None;
        for i in 0..classes as usize {
            let at = HEADER + i * CLASS;
            let table = half(bytes, at).ok_or(Error::Damaged)?;
            if half(bytes, at + 2) != Some(0) || previous_table.is_some_and(|p| p >= table) {
                return Err(Error::Damaged);
            }
            previous_table = Some(table);
            let rows = word(bytes, at + 4).ok_or(Error::Damaged)?;
            let offset = word(bytes, at + 8).ok_or(Error::Damaged)? as usize;
            if rows == 0 || rows > MAX_ROWS || offset < body || offset >= bytes.len() {
                return Err(Error::Damaged);
            }
            let mut at = offset;
            let mut previous = None;
            for _ in 0..rows {
                let number = half(bytes, at).ok_or(Error::Damaged)?;
                let level = half(bytes, at + 2).ok_or(Error::Damaged)?;
                let items = *bytes.get(at + 4).ok_or(Error::Damaged)?;
                if items == 0 || items as usize > MAX_ITEMS {
                    return Err(Error::Damaged);
                }
                let row = at + ROW_HEAD + items as usize * ITEM;
                if row > bytes.len() || previous.is_some_and(|p| p >= (number, level)) {
                    return Err(Error::Damaged);
                }
                previous = Some((number, level));
                for slot in 0..items as usize {
                    let item = half(bytes, at + ROW_HEAD + slot * ITEM).ok_or(Error::Damaged)?;
                    let count = u32::from(half(bytes, at + ROW_HEAD + slot * ITEM + 2).ok_or(Error::Damaged)?);
                    if item == 0 || count == 0 || count > u32::from(u8::MAX) {
                        return Err(Error::Damaged);
                    }
                }
                at = row;
            }
        }
        Ok(Self { bytes, classes: classes as usize })
    }
    pub fn parse(bytes: &'a [u8]) -> Option<Self> {
        Self::load(bytes).ok()
    }
    pub fn len(&self) -> usize {
        self.classes
    }
    pub fn is_empty(&self) -> bool {
        self.classes == 0
    }
    /// The step rows of every class, counted from the headers the loader already checked.
    pub fn rows(&self) -> u32 {
        (0..self.classes)
            .map(|i| word(self.bytes, HEADER + i * CLASS + 4).unwrap_or(0))
            .sum()
    }
    /// The step that reaches `level` of `number` in the class of weapon table `table`, which is
    /// the equipment type minus 7. `None` means the Smithy tables carry no row for it.
    pub fn step(&self, table: u16, number: u16, level: u16) -> Option<Step> {
        let mut offset = None;
        let mut rows = 0;
        for i in 0..self.classes {
            let at = HEADER + i * CLASS;
            if half(self.bytes, at)? == table {
                offset = Some(word(self.bytes, at + 8)? as usize);
                rows = word(self.bytes, at + 4)?;
                break;
            }
        }
        let mut at = offset?;
        for _ in 0..rows {
            let found = half(self.bytes, at)?;
            let found_level = half(self.bytes, at + 2)?;
            let items = self.bytes[at + 4] as usize;
            let row = at + ROW_HEAD + items * ITEM;
            if found > number || (found == number && found_level >= level) {
                if found == number && found_level == level {
                    let mut step = Step::default();
                    for slot in 0..items {
                        step.items[slot] = half(self.bytes, at + ROW_HEAD + slot * ITEM)?;
                        step.counts[slot] = half(self.bytes, at + ROW_HEAD + slot * ITEM + 2)? as u8;
                    }
                    return Some(step);
                }
                return None;
            }
            at = row;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// One class, weapon table 7, with the real shape: number 6 levels 1 and 2, and number 7 level
    /// 1. The counts and items are the game's own for table 13 numbers 6 and 7 at their levels.
    fn table() -> Vec<u8> {
        let rows: Vec<(u16, u16, &[(u16, u16)])> = vec![
            (6, 1, &[(413, 3), (1403, 6), (1409, 4), (1412, 2)]),
            (6, 2, &[(414, 3), (1409, 4)]),
            (7, 1, &[(420, 4)]),
        ];
        let body = HEADER + CLASS;
        let mut out = b"WLWP".to_vec();
        out.extend_from_slice(&[VERSION, 1].map(u32::to_le_bytes).concat());
        out.extend_from_slice(
            &[
                &7u16.to_le_bytes() as &[u8],
                &0u16.to_le_bytes(),
                &(rows.len() as u32).to_le_bytes(),
                &(body as u32).to_le_bytes(),
            ]
            .concat(),
        );
        out.resize(body, 0);
        for (number, level, items) in rows {
            out.extend_from_slice(&number.to_le_bytes());
            out.extend_from_slice(&level.to_le_bytes());
            out.push(items.len() as u8);
            for (item, count) in items {
                out.extend_from_slice(&item.to_le_bytes());
                out.extend_from_slice(&count.to_le_bytes());
            }
        }
        out
    }
    #[test]
    fn a_hand_built_table_reads_its_steps() {
        let bytes = table();
        let t = Table::load(&bytes).unwrap();
        assert_eq!((t.len(), t.is_empty(), t.rows()), (1, false, 3));
        let step = t.step(7, 6, 2).unwrap();
        assert_eq!((step.items[0], step.counts[0], step.items[1], step.counts[1]), (414, 3, 1409, 4));
        assert_eq!((step.items[2], step.counts[2]), (0, 0), "the empty slots stay empty");
        assert_eq!(t.step(7, 6, 1).unwrap().items[0], 413, "the craft row");
        assert_eq!(t.step(7, 7, 1).unwrap().items[0], 420, "the next number reads");
    }
    #[test]
    fn a_missing_row_gives_no_step() {
        let bytes = table();
        let t = Table::load(&bytes).unwrap();
        assert_eq!(t.step(7, 6, 3), None, "a level the row chain stops at");
        assert_eq!(t.step(7, 8, 1), None, "an unlisted number");
        assert_eq!(t.step(0, 6, 1), None, "no class of that weapon table");
        assert_eq!(t.step(8, 6, 1), None);
    }
    #[test]
    fn a_wrong_magic_or_version_refuses_the_whole_table() {
        let good = table();
        let mut bad = good.clone();
        bad[4] = 1;
        assert_eq!(Table::load(&bad).err(), Some(Error::Version), "version 1 held cumulative chains");
        let mut bad = good.clone();
        bad[0] = b'X';
        assert_eq!(Table::load(&bad).err(), Some(Error::Magic));
    }
    #[test]
    fn a_truncated_file_refuses_the_table_instead_of_reading_past_it() {
        let good = table();
        for cut in [good.len() - 1, good.len() - 6, HEADER + CLASS, HEADER + CLASS - 1, 8] {
            assert!(Table::parse(&good[..cut]).is_none(), "cut at {cut}");
        }
        // A row offset past the end and an impossible row count are refused too.
        let mut bad = good.clone();
        bad[HEADER + 4..HEADER + 8].copy_from_slice(&999_999u32.to_le_bytes());
        assert_eq!(Table::load(&bad).err(), Some(Error::Damaged), "an impossible row count");
        let mut bad = good.clone();
        bad[HEADER + 8..HEADER + 12].copy_from_slice(&(good.len() as u32 + 8).to_le_bytes());
        assert_eq!(Table::load(&bad).err(), Some(Error::Damaged), "a row offset past the end");
    }
    #[test]
    fn a_damaged_row_refuses_the_table() {
        let good = table();
        let row = HEADER + CLASS;
        let mut bad = good.clone();
        bad[row + 4] = 5;
        assert_eq!(Table::load(&bad).err(), Some(Error::Damaged), "five items do not fit an entry");
        let mut bad = good.clone();
        bad[row + 4] = 0;
        assert_eq!(Table::load(&bad).err(), Some(Error::Damaged), "a row with no materials is a free craft");
        // Rows out of order would break the lookup.
        let mut bad = good.clone();
        bad[row + 2..row + 4].copy_from_slice(&9u16.to_le_bytes());
        assert!(Table::parse(&bad).is_none());
    }
}
