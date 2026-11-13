//! Read-only view of `weaponPath.bin`: the smithy's own craft and upgrade steps, weapons and armor.
//!
//! Little-endian. Header `WLWP`, u32 version, u32 class count; then that many class headers of
//! `{u16 table, u16 zero, u32 rows, u32 row offset, 4 zero}`, the rows starting after them. Each
//! class holds its rows in ascending `(number, level)` order, packed one after another:
//! `{u16 number, u16 level | 0x8000, u8 items, u8 parent_table, u8 parent_number, u8 parent_level,
//! items x {u16 item, u16 count}}`. The `0x8000` bit says a `weaponCreateW*` row prices that step;
//! the level itself counts from 1 and stays at or below 15, so the bit is free. One row is one step
//! of one chain: what the Smithy's weapon list charges to reach that level, never a running sum, and
//! never the Scraps a craft row's piece slots hold. A step the game charges nothing for holds no
//! items at all. The three parent bytes name the weapon a level-1 step derives from, from the game's
//! own `weaponNNBaseData` derive pairs, and are all zero for a level above 1 or for a number the list
//! offers with no parent. Armor follows as classes `ARMOR_CLASS + type` (types 1..5, head to legs),
//! one level-1 create row per piece.
//!
//! `parse` walks every row once, so a row cut short, a row offset past the end, a row out of order,
//! a half-written parent and a count that does not fit a material count all fail the whole table
//! rather than turning into a wrong cost. A row with more than `MAX_ITEMS` items also fails it: an entry cannot hold it.

/// Every step row holds at most this many materials.
pub const MAX_ITEMS: usize = 4;
/// Both Smithy table kinds have four item slots, and a WishFinder entry holds four materials.
pub const MAGIC: &[u8; 4] = b"WLWP";
pub const VERSION: u32 = 5;
/// The class of armor type `t` (1..5) is `ARMOR_CLASS + t`, clear of the weapon tables 0..14.
pub const ARMOR_CLASS: u16 = 0x100;
/// The row head's level word carries this bit when a `weaponCreateW*` row prices that step.
const CRAFTED: u16 = 0x8000;
/// Levels count from 1 and the tables reach 15, so the level word's high bit is free for `CRAFTED`.
const MAX_ROW_LEVEL: u16 = 15;
const HEADER: usize = 12;
const CLASS: usize = 16;
const MAX_CLASSES: u32 = 64;
const MAX_ROWS: u32 = 65_536;
const ROW_HEAD: usize = 8;
const ITEM: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// Not a WishFinder weapon table at all.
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
    /// True when a create row prices this step, which is the game's own test for a craft row.
    pub crafted: bool,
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
                let row_level = half(bytes, at + 2).ok_or(Error::Damaged)?;
                let level = row_level & !CRAFTED;
                let items = *bytes.get(at + 4).ok_or(Error::Damaged)?;
                let (Some(parent_table), Some(parent_number), Some(parent_level)) =
                    (bytes.get(at + 5).copied(), bytes.get(at + 6).copied(), bytes.get(at + 7).copied())
                else {
                    return Err(Error::Damaged);
                };
                // A parent is either absent, all zero, or a weapon table (0 is a real one), a
                // number and a level. Half of it would send a chain to a weapon that is not there.
                let absent = parent_table == 0 && parent_number == 0 && parent_level == 0;
                if items as usize > MAX_ITEMS
                    || level == 0
                    || level > MAX_ROW_LEVEL
                    || (!absent && (parent_number == 0 || parent_level == 0))
                {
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
        let (items, counts, _, crafted) = self.row(table, number, level)?;
        Some(Step { items, counts, crafted })
    }
    /// The weapon a level-1 step of `number` derives from: weapon table, number and level of the
    /// weapon the Smithy upgrades from. `None` for a level above 1, for a number the Smithy offers
    /// on its own, and for a class or number the table does not carry.
    pub fn parent(&self, table: u16, number: u16, level: u16) -> Option<(u16, u16, u8)> {
        self.row(table, number, level)?.2
    }
    /// One row's materials, its parent, and whether a create row prices it, found by the one walk
    /// both readers need.
    fn row(
        &self,
        table: u16,
        number: u16,
        level: u16,
    ) -> Option<([u16; MAX_ITEMS], [u8; MAX_ITEMS], Option<(u16, u16, u8)>, bool)> {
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
            let row_level = half(self.bytes, at + 2)?;
            let found_level = row_level & !CRAFTED;
            let items = self.bytes[at + 4] as usize;
            let row = at + ROW_HEAD + items * ITEM;
            if found > number || (found == number && found_level >= level) {
                if found == number && found_level == level {
                    let mut items_out = [0u16; MAX_ITEMS];
                    let mut counts_out = [0u8; MAX_ITEMS];
                    for slot in 0..items {
                        items_out[slot] = half(self.bytes, at + ROW_HEAD + slot * ITEM)?;
                        counts_out[slot] = half(self.bytes, at + ROW_HEAD + slot * ITEM + 2)? as u8;
                    }
                    let parent = match (
                        *self.bytes.get(at + 5)?,
                        *self.bytes.get(at + 6)?,
                        *self.bytes.get(at + 7)?,
                    ) {
                        (0, 0, 0) => None,
                        (t, n, l) => Some((u16::from(t), u16::from(n), l)),
                    };
                    return Some((items_out, counts_out, parent, row_level & CRAFTED != 0));
                }
                return None;
            }
            at = row;
        }
        None
    }
}

/// The weapons a chain walks back through: its own line and up to this many lines it derives from.
pub const MAX_PARENTS: usize = 6;

impl crate::store::Chains for Table<'_> {
    /// A step on the way to `target`: the same weapon below the target's level, or a weapon its line
    /// derives from at or below the level that derive starts at. Both must be weapon step keys
    /// (`store::key`, row level counting from 0); the kinds are not compared, so a list saved while
    /// every weapon step was keyed as a craft still matches.
    fn reaches(&self, target: u32, key: u32) -> bool {
        let fields = |k: u32| (k >> 30, ((k >> 24) & 0x3f) as u16 + 1, ((k >> 16) & 0xff) as u16, k as u16);
        let (target_kind, mut top, mut category, mut number) = fields(target);
        let (key_kind, level, key_category, key_number) = fields(key);
        if target_kind > 1 || key_kind > 1 || !crate::api::weapon_category(category as u32) {
            return false;
        }
        let mut own_line = true;
        for _ in 0..=MAX_PARENTS {
            if key_category == category && key_number == number && (level < top || (!own_line && level == top)) {
                return true;
            }
            let Some((table, parent, parent_level)) = self.parent(category - 7, number, 1) else {
                return false;
            };
            (category, number, top, own_line) = (table + 7, parent, parent_level as u16, false);
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Chains, key};
    #[test]
    fn a_chain_reaches_down_its_line_and_into_the_line_it_derives_from() {
        let bytes = table();
        let t = Table::load(&bytes).unwrap();
        // Table 7 is equipment type 14. Number 6 level 1 derives from number 1 at level 3.
        let target = key(1, 14, 6, 1);
        assert!(t.reaches(target, key(1, 14, 6, 0)), "its own level 1");
        assert!(!t.reaches(target, target), "not the target itself");
        assert!(!t.reaches(target, key(1, 14, 6, 2)), "a level above it");
        assert!(t.reaches(target, key(1, 14, 1, 2)) && t.reaches(target, key(0, 14, 1, 0)), "the parent up to level 3");
        assert!(!t.reaches(target, key(1, 14, 1, 3)), "the parent above the derive");
        assert!(!t.reaches(key(0, 14, 7, 0), key(1, 14, 1, 0)), "a number with no parent");
        assert!(!t.reaches(key(2, 14, 6, 1), key(1, 14, 6, 0)), "a decoration key");
        assert!(!t.reaches(target, key(1, 15, 6, 0)), "another weapon type");
    }
    /// The tester's case over the real `reaches`: chain A..E is number 1 levels 1..5; chain F..G is number 6, whose
    /// level 1 derives from number 1 level 3 (C). Both are queued as the KatSmithy bridge queues a chain: every step
    /// added, then the last one marked as a target. Each assertion is the behaviour the player should get.
    #[test]
    fn two_chains_sharing_their_first_steps() {
        use crate::store::{Store, Toggle, entry};
        let bytes = table();
        let t = Table::load(&bytes).unwrap();
        let line = |level: u8| key(if level == 0 { 0 } else { 1 }, 14, 1, level);
        let (a, b, c, d, e) = (line(0), line(1), line(2), line(3), line(4));
        let (f, g) = (key(1, 14, 6, 0), key(1, 14, 6, 1));
        let item = |k: u32| entry(k, &[((k as u16) + 100 * ((k >> 24) as u16 & 0x3f), 1)], "w");
        let queue = |store: &mut Store, steps: &[u32]| {
            for &k in steps {
                store.add(item(k));
            }
            store.target(*steps.last().unwrap());
        };
        let listed = |store: &Store| store.own().map(|e| e.key).collect::<Vec<_>>();
        let fresh = || {
            let mut store = Store::default();
            queue(&mut store, &[a, b, c, d, e]);
            queue(&mut store, &[a, b, c, f, g]);
            store
        };

        // Queued: seven entries, A, B and C once, two targets, each shared material counted once.
        let store = fresh();
        assert_eq!(listed(&store), [a, b, c, d, e, f, g]);
        assert_eq!(store.targets, [e, g]);
        assert!(store.needs().iter().all(|n| n.count == 1), "a shared step's materials count once");
        for (k, needed) in [(a, true), (b, true), (c, true), (d, true), (f, true), (e, false), (g, false)] {
            assert_eq!(store.needed_by(&t, k).is_some(), needed, "needed_by {k:08x}");
        }
        assert!(t.reaches(g, c) && !t.reaches(g, d) && !t.reaches(e, f), "the branch leaves C, not D");

        // Every step is refused while a target needs it; the smithy's R3 on one keeps it.
        let mut store = fresh();
        for k in [a, b, c, d, f] {
            assert!(!store.withdraw(&t, k), "step {k:08x} refused");
            assert_eq!(store.toggle(&t, item(k)), Toggle::Kept);
        }
        assert_eq!(listed(&store), [a, b, c, d, e, f, g]);

        // E off first: D goes with it, A B C stay for G; then G takes the rest.
        let mut store = fresh();
        assert!(store.withdraw(&t, e));
        assert_eq!((listed(&store), store.targets.clone()), (vec![a, b, c, f, g], vec![g]));
        assert!(store.withdraw(&t, g));
        assert!(listed(&store).is_empty() && store.targets.is_empty());

        // G off first: F goes, the whole first chain stays.
        let mut store = fresh();
        assert!(store.withdraw(&t, g));
        assert_eq!((listed(&store), store.targets.clone()), (vec![a, b, c, d, e], vec![e]));

        // Crafting along the way: each finished step leaves; the targets keep what is still ahead.
        let mut store = fresh();
        for k in [a, b, c] {
            assert!(store.remove(k));
        }
        assert!(!store.withdraw(&t, d) && !store.withdraw(&t, f));
        assert!(store.withdraw(&t, e));
        assert_eq!(listed(&store), [f, g]);

        // A save and reload in between changes nothing.
        let store = fresh();
        let text = crate::text::format(&crate::text::Settings::DEFAULT, &store.entries, &store.targets, &store.own);
        let (_, entries, targets, own) = crate::text::parse(&text);
        let mut store = Store { entries, targets, own, ..Store::default() };
        assert!(!store.withdraw(&t, c));
        assert!(store.withdraw(&t, e));
        assert_eq!(listed(&store), [a, b, c, f, g]);

        // A step the player listed on their own before queueing a chain is theirs: the chain leaving keeps it,
        // whether it came from the smithy's R3 or one add from a plugin, and across a save.
        for single in [true, false] {
            let mut store = Store::default();
            if single {
                assert_eq!(store.toggle(&t, item(c)), Toggle::Added);
            } else {
                store.add(item(c));
                store.settle(&t);
            }
            queue(&mut store, &[a, b, c, d, e]);
            store.settle(&t);
            assert_eq!(store.own, [c]);
            let text = crate::text::format(&crate::text::Settings::DEFAULT, &store.entries, &store.targets, &store.own);
            let (_, entries, targets, own) = crate::text::parse(&text);
            let mut store = Store { entries, targets, own, ..Store::default() };
            assert!(!store.withdraw(&t, c), "still a step of E while E is listed");
            assert!(store.withdraw(&t, e));
            assert_eq!(listed(&store), [c], "the player's own C stays");
        }

        // A chain whose steps arrive in one update and its target in the next: the steps stay the chain's.
        let mut store = Store::default();
        for k in [a, b, c, d] {
            store.add(item(k));
        }
        store.add(item(e));
        store.target(e);
        store.settle(&t);
        assert!(store.own.is_empty());
        assert!(store.withdraw(&t, e) && listed(&store).is_empty());

        // An older file has no own marks: its steps go with their chain, as before.
        let store = fresh();
        let text = crate::text::format(&crate::text::Settings::DEFAULT, &store.entries, &store.targets, &[]);
        let (_, entries, targets, own) = crate::text::parse(&text);
        let mut store = Store { entries, targets, own, ..Store::default() };
        assert!(store.withdraw(&t, e) && store.withdraw(&t, g) && listed(&store).is_empty());
    }
    /// One class, weapon table 7, with the real shape: number 6 level 1 is a process row that
    /// derives from number 1 level 3, its level 2 is the upgrade above it, and number 7 level 1 is
    /// priced by a create row. The counts and items are the game's own for table 13 numbers 6 and 7
    /// at their levels.
    fn table() -> Vec<u8> {
        let rows: Vec<(u16, u16, bool, &[(u16, u16)], (u8, u8, u8))> = vec![
            (6, 1, false, &[(413, 3), (1403, 6), (1409, 4), (1412, 2)], (7, 1, 3)),
            (6, 2, false, &[(414, 3), (1409, 4)], (0, 0, 0)),
            (7, 1, true, &[(420, 4)], (0, 0, 0)),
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
        for (number, level, crafted, items, parent) in rows {
            out.extend_from_slice(&number.to_le_bytes());
            out.extend_from_slice(&(level | if crafted { CRAFTED } else { 0 }).to_le_bytes());
            out.push(items.len() as u8);
            out.extend_from_slice(&[parent.0, parent.1, parent.2]);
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
        assert!(!t.step(7, 6, 1).unwrap().crafted, "a derive the create file does not price");
        assert!(!t.step(7, 6, 2).unwrap().crafted, "the upgrade above it");
        assert!(t.step(7, 7, 1).unwrap().crafted, "the level a create row prices");
        assert_eq!(t.step(7, 7, 1).unwrap().items[0], 420, "the next number reads");
        assert_eq!(t.parent(7, 6, 1), Some((7, 1, 3)), "the weapon its level-1 step derives from");
        assert_eq!(t.parent(7, 6, 2), None, "an upgrade continues from the level below");
        assert_eq!(t.parent(7, 7, 1), None, "a number the Smithy offers on its own");
        assert_eq!(t.parent(7, 8, 1), None, "an unlisted number has no parent");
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
        assert_eq!(Table::load(&bad).err(), Some(Error::Damaged), "a wrong item count misaligns the rows after it");
        // Rows out of order would break the lookup.
        let mut bad = good.clone();
        bad[row + 2..row + 4].copy_from_slice(&9u16.to_le_bytes());
        assert!(Table::parse(&bad).is_none());
        // A parent with a level but no weapon, or the reverse, is a half-written row.
        let mut bad = good.clone();
        bad[row + 7] = 0;
        assert_eq!(Table::load(&bad).err(), Some(Error::Damaged), "a parent with no weapon");
        let mut bad = good.clone();
        bad[row + 6] = 0;
        assert_eq!(Table::load(&bad).err(), Some(Error::Damaged), "a parent with no level");
        // The level word's high bit is the create-price flag, not a level: a row whose level is only
        // the flag, or 16 with it, is not a level any table holds.
        let mut bad = good.clone();
        bad[row + 2..row + 4].copy_from_slice(&CRAFTED.to_le_bytes());
        assert_eq!(Table::load(&bad).err(), Some(Error::Damaged), "a flagged level 0");
        let mut bad = good.clone();
        bad[row + 2..row + 4].copy_from_slice(&(CRAFTED | 16).to_le_bytes());
        assert_eq!(Table::load(&bad).err(), Some(Error::Damaged), "a level past the tables");
    }
}
