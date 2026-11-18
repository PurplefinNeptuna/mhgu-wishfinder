//! Upgrades from the smithy's Wishlist page. An upgrade entry names what a box record becomes (type, number and the
//! 0-based record level). Its source is a record of the same number one level down or, for a weapon's first level,
//! its parent's record at the level the Smithy derives it from; a copy the main hunter wears comes first, as the
//! tester chose, then the first in the box. The row is the Upgrade Equipment screen's own: `0x6ffd40(window, 0, 0)`
//! builds every target of the record under the box cursor, and the page keeps the one whose number (+2) and level
//! (+9) are the entry's. A source the game's rows do not lead to the entry gets no row, so A refuses it.
use super::*;

/// The upgrade screen's box cursor: column +0x20bc, row +0x20bd, columns +0x20be, rows +0x20bf, u16 page +0x20c0. The
/// upgrade, its row builder and its re-equip all index the box as page * columns * rows + (columns * row + column).
const BOX_CURSOR: u32 = 0x20bc;
const BOX_CURSOR_BYTES: usize = 6;
/// sPlayer, whose +0x7c block (`0x277454`) is the main hunter's status: the worn indices `0x144590` compares.
const PLAYER_CELL: u32 = 0x1885b58;
/// The weapon records' cell `0x162b54` registers an upgraded weapon in, as `0x702e48` does.
const WEAPON_LOG_CELL: u32 = 0x1857668;
/// Each page row's source box index plus 1 (0 none), set when the row is built.
static UPGRADE_SOURCE: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];
/// Why each page row has its upgrade row or not, for the refusal log: the reason (`WHY_*`) in bits 0..7, the
/// targets the game built in 8..15, and the first target's level (from 0) and number in 16..23 and 24..31 masked.
static UPGRADE_WHY: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];
/// The source each row looked for: number << 16 | 0-based level << 8 | 1 when the copy found is worn; and the
/// first target's number, which `UPGRADE_WHY` has no room for.
static UPGRADE_TRIED: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];
static UPGRADE_FIRST: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];
const WHY_NO_SOURCE: u32 = 2;
const WHY_NO_COPY: u32 = 3;
const WHY_NO_TARGET: u32 = 4;
const WHY_BUILT: u32 = 5;
const WHY_BOX: u32 = 6;
/// A refused A on the page for the update to log: key, game row (bit 16) and the row's status, warnings, row.
pub static PAGE_REFUSED: Mailbox<[u32; 4], 4> = Mailbox::new();
/// The message of the upgrade confirm the page shows, for its redraws.
pub(super) static UPGRADE_MESSAGE: AtomicU32 = AtomicU32::new(0);

fn parts(key: u32) -> (u8, u16, u16, u8) {
    ((key >> 30) as u8, (key >> 16 & 0xff) as u16, key as u16, (key >> 24 & 0x3f) as u8)
}
pub(super) fn is_upgrade(key: u32) -> bool {
    let (kind, category, ..) = parts(key);
    kind == KIND_UPGRADE && ((1..=5).contains(&category) || ((7..=21).contains(&category) && category != 12))
}

/// The (number, 0-based record level) an upgrade starts from: one level down, or a weapon's parent for its first
/// level. The weapon table counts levels from 1 (`parent(7, 2, 1)` is number 1 at table level 2, record level 1).
fn source_of(category: u16, number: u16, level: u8) -> Option<(u16, u8)> {
    if level > 0 {
        return Some((number, level - 1));
    }
    let table = WEAPON_TABLE.load(Ordering::Acquire);
    if category < 7 || table.is_null() {
        return None;
    }
    // SAFETY: published by `settings::update` from bytes leaked for the whole process.
    let (parent_table, parent_number, parent_level) = (unsafe { &*table }).parent(category - 7, number, 1)?;
    (parent_table == category - 7 && parent_level >= 1).then(|| (parent_number, parent_level - 1))
}

/// The box index of the source copy: the worn one (`0x144590(box, index)` 1, which compares the main hunter's seven
/// worn indices) or else the first, both of type `category`, `number` and record level `level`.
fn source_index(category: u16, number: u16, level: u8) -> Result<(u16, bool), u32> {
    let equip_box = cell(EQUIP_BOX_CELL).ok_or(WHY_BOX)?;
    let (mut first, mut worn, mut index) = (None, None, 0u32);
    let read = each_box_record(|kind, shown, found, _| {
        if worn.is_none() && kind == category as u32 && found == number as u32 && shown == level + 1 {
            first.get_or_insert(index as u16);
            if call2(0x144590, equip_box, index) == 1 {
                worn = Some(index as u16);
            }
        }
        index += 1;
    });
    match (read, worn, first) {
        (false, ..) => Err(WHY_BOX),
        (true, Some(index), _) => Ok((index, true)),
        (true, None, Some(index)) => Ok((index, false)),
        _ => Err(WHY_NO_COPY),
    }
}

/// Run `f` with the box cursor naming `index` (one column, one row, page `index`) and the window's analysis of that
/// copy in place, then put the cursor back. The analysis is what the Upgrade Equipment screen runs on a selection
/// (`0x6ff3a0`: `0x70a5fc(window, record)`, state 7 only): it clears and rebuilds the flags at +0x2e20 (bit 0: a next
/// level to build, which the row builder needs at `0x700024`; bit 0x10 for the confirm) and the table after them,
/// and sets +0x5e and +0x60 to the copy's number and level. Without it the builder reads the last copy that screen
/// showed, and built no rows for a source it had not.
fn at_box(this: u32, index: u16, f: impl FnOnce()) -> bool {
    let mut saved = [0u8; BOX_CURSOR_BYTES];
    let ok = memory::copy(this + BOX_CURSOR, &mut saved) && write_half(this + BOX_CURSOR, 0) && write_half(this + BOX_CURSOR + 2, 0x0101)
        && write_half(this + BOX_CURSOR + 4, index);
    let record = cell(EQUIP_BOX_CELL).map(|equip_box| call4(0x143894, equip_box, 0, index as u32, 0)).unwrap_or(0);
    let ok = ok && record != 0;
    if ok {
        call2(0x70a5fc, this, record);
        f();
    }
    // SAFETY: the six bytes were read from here above; the smithy object outlives this update.
    if memory::writable(this + BOX_CURSOR, BOX_CURSOR_BYTES) {
        unsafe { core::ptr::copy_nonoverlapping(saved.as_ptr(), (this + BOX_CURSOR) as *mut u8, BOX_CURSOR_BYTES) };
    }
    ok
}

/// An upgrade entry's row as the Upgrade Equipment screen builds it from its source copy, for row `row` of the page.
/// The builder reads the type (+0x5c), the source's number (+0x5e) and the record under the box cursor, zeroes the
/// eight rows and writes one per target (+0x64 counts them); `page_select` sets +0x5c and +0x5e after. Its third
/// argument 1 (entering the game's list) also resets the list cursor +0x1f64 to its own targets and page 0, and the
/// cursors +0x1f88, +0x1fac and +0x1fd0 (`0x7013bc`); 0, as the list's own refill at `0x706464` passes, leaves them.
pub(super) fn game_upgrade_row(this: u32, key: u32, row: u32) -> Option<[u8; 0x30]> {
    let slot = row as usize;
    UPGRADE_SOURCE.get(slot)?.store(0, Ordering::Relaxed);
    UPGRADE_WHY[slot].store(0, Ordering::Relaxed);
    if !is_upgrade(key) {
        return None;
    }
    let (_, category, number, level) = parts(key);
    let Some((source_number, source_level)) = source_of(category, number, level) else {
        UPGRADE_WHY[slot].store(WHY_NO_SOURCE, Ordering::Relaxed);
        return None;
    };
    let tried = (source_number as u32) << 16 | (source_level as u32) << 8;
    UPGRADE_TRIED[slot].store(tried, Ordering::Relaxed);
    let (index, worn) = match source_index(category, source_number, source_level) {
        Ok(found) => found,
        Err(why) => {
            UPGRADE_WHY[slot].store(why, Ordering::Relaxed);
            return None;
        }
    };
    UPGRADE_TRIED[slot].store(tried | worn as u32, Ordering::Relaxed);
    (write_half(this + 0x5c, category) && write_half(this + 0x5e, source_number)).then_some(())?;
    let (mut found, mut count) = (None, 0);
    let built = at_box(this, index, || {
        call4(0x6ffd40, this, 0, 0, 0);
        count = memory::half(this + 0x64).unwrap_or(0).min(ROWS_ON_PAGE as u16) as u32;
        found = (0..count).find(|&r| {
            let at = this + ROWS + r * ROW_BYTES;
            memory::half(at + 2) == Some(number) && byte(at + 9) == Some(level)
        });
        UPGRADE_FIRST[slot].store(memory::half(this + ROWS + 2).unwrap_or(0) as u32, Ordering::Relaxed);
    });
    let first_level = byte(this + ROWS + 9).unwrap_or(0) as u32;
    let mut block = [0u8; 0x30];
    let found = found.filter(|_| built).and_then(|r| memory::copy(this + ROWS + r * ROW_BYTES, &mut block).then_some(r));
    UPGRADE_WHY[slot].store(if found.is_some() { WHY_BUILT } else { WHY_NO_TARGET } | count << 8 | first_level << 16, Ordering::Relaxed);
    found?;
    UPGRADE_SOURCE[slot].store(index as u32 + 1, Ordering::Relaxed);
    Some(block)
}

/// Whether the page's row `row` is an upgrade the game built.
pub(super) fn upgrade_row(row: u32) -> bool {
    UPGRADE_SOURCE.get(row as usize).is_some_and(|source| source.load(Ordering::Relaxed) != 0)
}

/// The upgrade confirm's message, as the target list's A picks it (`0x706758`..`0x706844`, then the table at
/// `0x16500cc`), with +0x44 the row and the source under the box cursor: index 92 (message 185) for a target of the
/// source's own number with the screen's +0x2e20 bit 0x10 and row flag bit 0, else 85 (98) for row flags +0x28e0 & 3,
/// or 86 (205, the cursor on No) when `0x708cdc` answers 1 (it reads that record and the row's flags), else 87 (99).
/// Each is a Yes/No with the price. None when the source cannot be read.
pub(super) fn upgrade_confirm(this: u32, row: u32) -> Option<(u32, u8)> {
    let index = UPGRADE_SOURCE.get(row as usize)?.load(Ordering::Relaxed).checked_sub(1)? as u16;
    let record = call4(0x143894, cell(EQUIP_BOX_CELL)?, 0, index as u32, 0);
    let source_number = (record != 0).then(|| memory::half(record + 6)).flatten()?;
    let at = this + ROWS + row * ROW_BYTES;
    let flags = byte(at + 0xc)?;
    let own = memory::half(at + 2) == Some(source_number);
    let mut answer = None;
    at_box(this, index, || {
        answer = Some(if own && byte(this + 0x2e20).is_some_and(|b| b & 0x10 != 0) && flags & 1 != 0 {
            (185, 0)
        } else if flags & 3 != 0 {
            if call1(0x708cdc, this) == 1 { (205, 1) } else { (98, 0) }
        } else {
            (99, 0)
        });
    });
    answer
}

/// Yes on an upgrade: as `0x702d9c` runs it, with the source under the box cursor: +0x5e the target's number, the
/// upgrade `0x70301c` (WishFinder's hook on it reports the step; its pay step `0x6fbcfc` takes the money, the
/// materials and any picks), a weapon registered with `0x162b54`, and, as `0x70361c` does for a copy the main hunter
/// wears (`0x144590`), the copy equipped again (`0x26e964(status, record, index, 1)`) so the worn piece is the upgraded
/// one; then the craft sound `0x54f260(1, 117)`, or 118 for row flag bit 0. The "Equip now?" step is not offered.
pub(super) fn upgrade(this: u32, row: u32) -> bool {
    let Some(index) = UPGRADE_SOURCE.get(row as usize).map(|s| s.load(Ordering::Relaxed)).filter(|&s| s != 0) else {
        return false;
    };
    let index = (index - 1) as u16;
    let at = this + ROWS + row * ROW_BYTES;
    let (Some(target), Some(flags), Some(category), Some(equip_box)) =
        (memory::half(at + 2), byte(at + 0xc), memory::half(this + 0x5c), cell(EQUIP_BOX_CELL))
    else {
        return false;
    };
    at_box(this, index, || {
        if !write_half(this + 0x5e, target) {
            return;
        }
        let worn = call2(0x144590, equip_box, index as u32) == 1;
        call1(0x70301c, this);
        if (7..=21).contains(&category) {
            if let Some(log) = cell(WEAPON_LOG_CELL) {
                call2(0x162b54, log, category as u32);
            }
        }
        if let (true, Some(player)) = (worn, cell(PLAYER_CELL)) {
            let status = call1(0x277454, player);
            let record = call4(0x143894, equip_box, 0, index as u32, 0);
            if status != 0 && record != 0 {
                call4(0x26e964, status, record, index as u32, 1);
            }
        }
        let play: unsafe extern "C" fn(u32, u32) = unsafe { core::mem::transmute((base() + 0x54f260) as usize) };
        unsafe { play(1, if flags & 1 != 0 { 118 } else { 117 }) };
    })
}

/// One line per refused A on the page, from the update (the hook only queues it): the key, whether the game built
/// the row, its status and warnings, and for an upgrade where its source lookup ended.
pub fn log_page_refusals() {
    while let Some([key, status, warnings, row]) = PAGE_REFUSED.pop() {
        let slot = (row as usize).min(7);
        let detail = Detail {
            why: UPGRADE_WHY[slot].load(Ordering::Relaxed),
            tried: UPGRADE_TRIED[slot].load(Ordering::Relaxed),
            first: UPGRADE_FIRST[slot].load(Ordering::Relaxed),
        };
        let game = if status & 0x10000 != 0 { "yes" } else { "no" };
        log::info!(
            "WishFinder page: A refused on {key:08X}: game row {game}, status 0x{:04x}, warnings 0x{warnings:x}{detail}",
            status & 0xffff
        );
    }
}
/// The upgrade part of a refusal line.
struct Detail {
    why: u32,
    tried: u32,
    first: u32,
}
impl core::fmt::Display for Detail {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let (number, level) = (self.tried >> 16, self.tried >> 8 & 0xff);
        let worn = if self.tried & 1 != 0 { "worn" } else { "in the box" };
        match self.why & 0xff {
            WHY_NO_SOURCE => write!(f, "; upgrade: no earlier level in the weapon table"),
            WHY_NO_COPY => write!(f, "; upgrade: no copy of number {number} level {level} (from 0) in the box"),
            WHY_BOX => write!(f, "; upgrade: the equipment box could not be read"),
            WHY_NO_TARGET => write!(
                f,
                "; upgrade: the game built {} rows from number {number} level {level} ({worn}), none the entry; first number {} level {}",
                self.why >> 8 & 0xff,
                self.first,
                self.why >> 16 & 0xff
            ),
            WHY_BUILT => write!(f, "; upgrade row from number {number} level {level} ({worn})"),
            _ => Ok(()),
        }
    }
}
