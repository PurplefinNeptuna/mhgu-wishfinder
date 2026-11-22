//! Read-only view of `weaponPath.bin`: the smithy's own craft and upgrade steps, weapons and armor.
//!
//! Little-endian. Header `WLWP`, u32 version, u32 class count; then that many class headers of
//! `{u16 table, u16 zero, u32 rows, u32 row offset, 4 zero}`, the rows starting after them. Each
//! class holds its rows in ascending `(number, level)` order, packed one after another:
//! `{u16 number, u16 level | 0x8000, u8 items, u8 parent_table, u8 parent_number, u8 parent_level,
//! items x {u16 item, u16 count}}`. The `0x8000` bit marks a forge row, a `weaponCreateW*` row that
//! makes that level directly; without it the row is the `weaponProcessW*` upgrade that reaches the
//! level from the one below, or at level 1 the derive from another weapon. The level itself counts
//! from 1 and stays at or below 15, so the bit is free. A level the game prices both ways has both
//! rows, the forge first: level 1 of a weapon that can be forged or derived, and the 127 forge rows
//! above level 1 of the 1.4.0 tables (Great Nova's forge makes Super Nova at level 5). One row is one
//! step: what the Smithy charges for it, never a running sum, and never the Scraps a row's piece
//! slots hold. A step the game charges nothing for holds no items at all. The three parent bytes
//! name the weapon a level-1 upgrade row derives from, from the game's own `weaponNNBaseData` derive
//! pairs, and are all zero on every other row. Armor follows as classes `ARMOR_CLASS + type` (types
//! 1..5, head to legs), one level-1 forge row per piece.
//!
//! `parse` walks every row once, so a row cut short, a row offset past the end, a row out of order,
//! a half-written parent and a count that does not fit a material count all fail the whole table
//! rather than turning into a wrong cost. A row with more than `MAX_ITEMS` items also fails it: an entry cannot hold it.

/// Every step row holds at most this many materials.
pub const MAX_ITEMS: usize = 4;
/// Both Smithy table kinds have four item slots, and a WishFinder entry holds four materials.
pub const MAGIC: &[u8; 4] = b"WLWP";
pub const VERSION: u32 = 6;
/// The class of armor type `t` (1..5) is `ARMOR_CLASS + t`, clear of the weapon tables 0..14.
pub const ARMOR_CLASS: u16 = 0x100;
/// The row head's level word carries this bit on a forge row, a `weaponCreateW*` row.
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
    /// A file of another version: version 1 held cumulative chains, which no entry can hold, and
    /// version 5 kept one row per level.
    Version,
    /// Right header, but an offset, order or value the reader cannot trust.
    Damaged,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Step {
    pub items: [u16; MAX_ITEMS],
    pub counts: [u8; MAX_ITEMS],
    /// True for a forge row (the Forge list makes it, key kind 0), false for an upgrade row (the
    /// Upgrade Equipment screen makes it, key kind 1).
    pub crafted: bool,
}

/// One row of a level, with the parent bytes it carries.
type Found = Option<(Step, Option<(u16, u16, u8)>)>;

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
                let forge = row_level & CRAFTED != 0;
                if items as usize > MAX_ITEMS
                    || level == 0
                    || level > MAX_ROW_LEVEL
                    || (!absent && (parent_number == 0 || parent_level == 0 || forge || level != 1))
                {
                    return Err(Error::Damaged);
                }
                let row = at + ROW_HEAD + items as usize * ITEM;
                // Within a level the forge row comes first, so the order key counts it as 0.
                let order = (number, level, u8::from(!forge));
                if row > bytes.len() || previous.is_some_and(|p| p >= order) {
                    return Err(Error::Damaged);
                }
                previous = Some(order);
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
    /// the equipment type minus 7: the forge where the level has one (the shortest way to it),
    /// otherwise the upgrade. `None` means the Smithy tables carry no row for it.
    pub fn step(&self, table: u16, number: u16, level: u16) -> Option<Step> {
        let (forge, upgrade) = self.level(table, number, level);
        forge.or(upgrade).map(|(step, _)| step)
    }
    /// Only the upgrade row of that level: the Upgrade Equipment screen's step.
    pub fn upgrade(&self, table: u16, number: u16, level: u16) -> Option<Step> {
        self.level(table, number, level).1.map(|(step, _)| step)
    }
    /// True when the Forge list makes that level directly.
    pub fn forged(&self, table: u16, number: u16, level: u16) -> bool {
        self.line(table, number).0 & (1 << level) != 0
    }
    /// The weapon a level-1 upgrade of `number` derives from: weapon table, number and level of the
    /// weapon the Smithy upgrades from. `None` for a level above 1, for a level-1 step with no
    /// derive, and for a class or number the table does not carry. A level 1 that can also be forged
    /// still answers.
    pub fn parent(&self, table: u16, number: u16, level: u16) -> Option<(u16, u16, u8)> {
        self.level(table, number, level).1?.1
    }
    /// One weapon line in one walk: bit `l` set for each level `l` the Forge list makes, and the
    /// parent of its level-1 upgrade.
    fn line(&self, table: u16, number: u16) -> (u16, Option<(u16, u16, u8)>) {
        let (mut forged, mut parent) = (0u16, None);
        let Some((mut at, rows)) = self.class(table) else { return (0, None) };
        for _ in 0..rows {
            let (Some(found), Some(row_level), Some(&items)) =
                (half(self.bytes, at), half(self.bytes, at + 2), self.bytes.get(at + 4))
            else {
                break;
            };
            if found > number {
                break;
            }
            if found == number {
                if row_level & CRAFTED != 0 {
                    forged |= 1 << (row_level & !CRAFTED);
                } else if row_level == 1 {
                    parent = self.parent_at(at);
                }
            }
            at += ROW_HEAD + items as usize * ITEM;
        }
        (forged, parent)
    }
    /// The first row and the row count of weapon table `table`'s class.
    fn class(&self, table: u16) -> Option<(usize, u32)> {
        (0..self.classes).map(|i| HEADER + i * CLASS).find(|&at| half(self.bytes, at) == Some(table)).and_then(|at| {
            Some((word(self.bytes, at + 8)? as usize, word(self.bytes, at + 4)?))
        })
    }
    fn parent_at(&self, at: usize) -> Option<(u16, u16, u8)> {
        match self.bytes.get(at + 5..at + 8) {
            Some(&[t, n, l]) if (t, n, l) != (0, 0, 0) => Some((u16::from(t), u16::from(n), l)),
            _ => None,
        }
    }
    /// The forge row and the upgrade row of one level, each with its parent, found by one walk.
    fn level(&self, table: u16, number: u16, level: u16) -> (Found, Found) {
        let (mut forge, mut upgrade) = (None, None);
        let Some((mut at, rows)) = self.class(table) else { return (None, None) };
        for _ in 0..rows {
            // `load` checked every row, so these reads stay in bounds.
            let (Some(found), Some(row_level), Some(&items)) =
                (half(self.bytes, at), half(self.bytes, at + 2), self.bytes.get(at + 4))
            else {
                break;
            };
            let found_level = row_level & !CRAFTED;
            if found > number || (found == number && found_level > level) {
                break;
            }
            if found == number && found_level == level {
                let mut step = Step { crafted: row_level & CRAFTED != 0, ..Step::default() };
                for slot in 0..items as usize {
                    let item_at = at + ROW_HEAD + slot * ITEM;
                    step.items[slot] = half(self.bytes, item_at).unwrap_or(0);
                    step.counts[slot] = half(self.bytes, item_at + 2).unwrap_or(0) as u8;
                }
                let parent = self.parent_at(at);
                if step.crafted {
                    forge = Some((step, parent));
                } else {
                    upgrade = Some((step, parent));
                }
            }
            at += ROW_HEAD + items as usize * ITEM;
        }
        (forge, upgrade)
    }
}

/// The weapons a chain walks back through: its own line and up to this many lines it derives from.
pub const MAX_PARENTS: usize = 6;

impl crate::store::Chains for Table<'_> {
    /// A step on the way to `target`, by the shortest route below it. A forge target (key kind 0 at a
    /// level the Forge list makes) is made directly and has no steps. Any other weapon target is an
    /// upgrade: its own line from the level below it down to the nearest level the Forge list makes,
    /// where the chain starts; with no such level, down to level 1 and on into the line its level 1
    /// derives from, from the derive's level down by the same rule. Both must be weapon step keys
    /// (`store::key`, row level counting from 0). Only the target's kind is read: a step's kind is
    /// not compared, so a list saved while every weapon step was keyed as a craft still matches.
    fn reaches(&self, target: u32, key: u32) -> bool {
        let fields = |k: u32| (k >> 30, ((k >> 24) & 0x3f) as u16 + 1, ((k >> 16) & 0xff) as u16, k as u16);
        let (target_kind, top, mut category, mut number) = fields(target);
        let (key_kind, level, key_category, key_number) = fields(key);
        if target_kind > 1 || key_kind > 1 || !crate::api::weapon_category(category as u32) {
            return false;
        }
        let (mut forged, mut parent) = self.line(category - 7, number);
        if target_kind == 0 && forged & (1 << top) != 0 {
            return false;
        }
        // The highest level of the current line the chain needs.
        let mut highest = top - 1;
        for _ in 0..=MAX_PARENTS {
            let start = (1..=highest).rev().find(|&l| forged & (1 << l) != 0);
            if key_category == category && key_number == number && level <= highest && level >= start.unwrap_or(1) {
                return true;
            }
            let (None, Some((table, parent_number, parent_level))) = (start, parent) else {
                return false;
            };
            (category, number, highest) = (table + 7, parent_number, parent_level as u16);
            (forged, parent) = self.line(table, number);
        }
        false
    }
}

#[cfg(test)]
#[path = "weapon_path_tests.rs"]
mod tests;
