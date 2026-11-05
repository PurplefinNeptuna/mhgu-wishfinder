//! Everything the hooks do. They copy numbers, make native calls the game itself
//! makes on this path, and hand results to `forge_onUpdate` through atomics; no
//! lock, file access or retained game pointer enters this module.
use crate::{
    gui,
    memory::{self, BASE},
};
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use wishlist_core::{
    mailbox::Mailbox,
    quests::{BIT_WORDS, SOURCES, Table, bit_index},
    store::{
        Entry, KIND_CRAFT, KIND_DECORATION, KIND_UPGRADE, MAX_ENTRIES, MAX_NEEDS, Material, key,
        name_from,
    },
};

const SMITHY_VTABLE: u32 = 0x177d988;
const PAD_CELL: u32 = 0x188c670; // sFestaPad; menu pressed bits at +0x6bfc.
const PAD_PRESSED: u32 = 0x6bfc;
const R3: u32 = 0x4;
const POUCH_CELL: u32 = 0x18584b8;
const BOX_CELL: u32 = 0x1858438;
const EQUIP_CELL: u32 = 0x1856b18;
const ITEM_CELL: u32 = 0x18583a8;
const ITEM_TEXT_CELL: u32 = 0x18583ac;
const ITEM_MAX: u32 = 0xbae;
const ROWS: u32 = 0x28d4; // Eight rows of 0x30 bytes on the smithy object.
const ROW_BYTES: u32 = 0x30;
const SOUND_ACCEPT: u32 = 1;
const SOUND_CANCEL: u32 = 2;
const SOUND_DENY: u32 = 3;
const REFRESH_CALLS: u32 = 30;
pub const OWNED_UNKNOWN: u32 = u32::MAX;

pub static CAPTURED: Mailbox<Entry, 4> = Mailbox::new();
pub static FINISHED: Mailbox<u32, 8> = Mailbox::new();
// Published by forge_onUpdate, read here: the list's keys and summed needs.
pub static KEYS: [AtomicU32; MAX_ENTRIES] = [const { AtomicU32::new(0) }; MAX_ENTRIES];
pub static KEY_COUNT: AtomicU32 = AtomicU32::new(0);
pub static NEEDS: [AtomicU32; MAX_NEEDS] = [const { AtomicU32::new(0) }; MAX_NEEDS];
pub static NEED_COUNT: AtomicU32 = AtomicU32::new(0);
pub static GENERATION: AtomicU32 = AtomicU32::new(0);
pub static ENABLED: AtomicU32 = AtomicU32::new(0);
pub static COLORS: [AtomicU32; SOURCES] = [const { AtomicU32::new(0) }; SOURCES];
pub static TABLE: AtomicPtr<Table<'static>> = AtomicPtr::new(core::ptr::null_mut());
pub static PIN_X: AtomicU32 = AtomicU32::new(0x4080_0000); // 4.0, row-local.
pub static PIN_Y: AtomicU32 = AtomicU32::new(0);
// Written here, read by the settings panel: pouch plus box at the last refresh.
pub static OWNED: [AtomicU32; MAX_NEEDS] = [const { AtomicU32::new(OWNED_UNKNOWN) }; MAX_NEEDS];
static SHORT: [AtomicU32; BIT_WORDS] = [const { AtomicU32::new(0) }; BIT_WORDS];
static SEEN_GENERATION: AtomicU32 = AtomicU32::new(u32::MAX);
static CALLS: AtomicU32 = AtomicU32::new(0);
static ERRORS: AtomicU32 = AtomicU32::new(0);

pub fn take_errors() -> u32 {
    ERRORS.swap(0, Ordering::Relaxed)
}
fn error(code: u32) {
    ERRORS.fetch_or(code, Ordering::Relaxed);
}
fn base() -> u32 {
    BASE.load(Ordering::Relaxed)
}
fn cell(offset: u32) -> Option<u32> {
    memory::word(base().checked_add(offset)?).filter(|&value| value != 0)
}
fn byte(address: u32) -> Option<u8> {
    let mut out = [0];
    memory::copy(address, &mut out).then_some(out[0])
}
fn sound(code: u32) {
    let f: unsafe extern "C" fn(u32, u32) =
        unsafe { core::mem::transmute((base() + 0x54f260) as usize) };
    unsafe { f(0, code) };
}
fn listed(entry: u32) -> bool {
    let count = (KEY_COUNT.load(Ordering::Acquire) as usize).min(MAX_ENTRIES);
    KEYS[..count]
        .iter()
        .any(|k| k.load(Ordering::Relaxed) == entry)
}
/// Copy a bounded native string one byte at a time, so a string ending at the
/// edge of its mapping cannot fault.
fn name_at(pointer: u32) -> [u8; wishlist_core::store::NAME_BYTES] {
    let mut bytes = [0; wishlist_core::store::NAME_BYTES];
    for (i, out) in bytes.iter_mut().enumerate() {
        match byte(pointer.wrapping_add(i as u32)) {
            Some(0) | None => break,
            Some(value) => *out = value,
        }
    }
    name_from(&bytes)
}
/// The game's text lookup for an item: `sItem::getItemData`, then message index
/// data+8 times two in the resident item-name table. Safe off the GUI thread: the
/// table is resident and both functions only read it.
pub fn item_name(item: u16) -> Option<[u8; wishlist_core::store::NAME_BYTES]> {
    if item == 0 || item as u32 > ITEM_MAX {
        return None;
    }
    let items = cell(ITEM_CELL)?;
    let text = cell(ITEM_TEXT_CELL)?;
    let data: unsafe extern "C" fn(u32, u32) -> u32 =
        unsafe { core::mem::transmute((base() + 0x194228) as usize) };
    let record = unsafe { data(items, item as u32) };
    let index = memory::word(record.checked_add(8)?)?;
    let message: unsafe extern "C" fn(u32, u32) -> u32 =
        unsafe { core::mem::transmute((base() + 0xb84114) as usize) };
    let pointer = unsafe { message(text, index.wrapping_mul(2)) };
    (pointer != 0).then(|| name_at(pointer))
}
/// Equipment name as the list row shows it: table object, then its virtual +0xbc.
fn equipment_name(
    category: u16,
    number: u16,
    level: u8,
) -> Option<[u8; wishlist_core::store::NAME_BYTES]> {
    let equip = cell(EQUIP_CELL)?;
    let find: unsafe extern "C" fn(u32, u32, u32) -> u32 =
        unsafe { core::mem::transmute((base() + 0x13c208) as usize) };
    let object = unsafe { find(equip, category as u32, number as u32) };
    if object == 0 {
        return None;
    }
    let vft = memory::word(object)?;
    let f = memory::word(vft.checked_add(0xbc)?)?;
    if !memory::executable(f, 4) {
        return None;
    }
    let name: unsafe extern "C" fn(u32, u32) -> u32 = unsafe { core::mem::transmute(f as usize) };
    let pointer = unsafe { name(object, level as u32) };
    (pointer != 0).then(|| name_at(pointer))
}

struct Selected {
    key: u32,
    kind: u8,
    category: u16,
    number: u16,
    level: u8,
    row: u32,
}
/// The row fields the native craft code reads: +2 number, +9 level.
fn selected(this: u32, kind: u8, index: u8) -> Option<Selected> {
    if index >= 8 {
        return None;
    }
    let row = this.checked_add(ROWS + index as u32 * ROW_BYTES)?;
    let category = memory::half(this + 0x5c)?;
    let number = memory::half(row + 2)?;
    let level = byte(row + 9)?;
    (number != 0).then_some(Selected {
        key: key(kind, category, number, level),
        kind,
        category,
        number,
        level,
        row,
    })
}
/// Called before the smithy's update, which copies the same pad word into +0x6c.
pub fn smithy(this: u32) {
    let Some(pad) = cell(PAD_CELL) else {
        return;
    };
    if memory::word(pad + PAD_PRESSED).unwrap_or(0) & R3 == 0
        || memory::word(this) != Some(base() + SMITHY_VTABLE)
    {
        return;
    }
    let Some(state) = memory::word(this + 4) else {
        return;
    };
    // Only the list screens, while the cursor is on the rows.
    let kind = match (state & 0xff, (state >> 8) & 0xff, (state >> 16) & 0xff) {
        (3, 0, _) => KIND_CRAFT,
        (5, 0, _) => KIND_DECORATION,
        (7, 0x19, 0) => KIND_UPGRADE,
        _ => return,
    };
    let Some(index) = byte(this + 0x1f71) else {
        return;
    };
    let Some(row) = selected(this, kind, index) else {
        sound(SOUND_DENY);
        return;
    };
    // Inline at row+0x14, the same four pairs the native consume code reads.
    let mut materials = [Material::default(); 4];
    let mut any = false;
    for (i, slot) in materials.iter_mut().enumerate() {
        let at = row.row + 0x14 + i as u32 * 4;
        let (Some(item), Some(count)) = (memory::half(at), byte(at + 2)) else {
            return;
        };
        if item != 0 && item as u32 <= ITEM_MAX && count != 0 {
            *slot = Material { item, count };
            any = true;
        }
    }
    let was_listed = listed(row.key);
    if !any || (!was_listed && KEY_COUNT.load(Ordering::Acquire) as usize >= MAX_ENTRIES) {
        sound(SOUND_DENY);
        return;
    }
    let name = if row.kind == KIND_DECORATION {
        item_name(row.number)
    } else {
        equipment_name(row.category, row.number, row.level)
    };
    let entry = Entry {
        key: row.key,
        materials,
        name: name.unwrap_or_else(|| name_from(b"?")),
    };
    sound(if !CAPTURED.push(entry) {
        SOUND_DENY
    } else if was_listed {
        SOUND_CANCEL
    } else {
        SOUND_ACCEPT
    });
}
/// Called just before the game takes the materials for the confirmed row at +0x44.
pub fn finished(this: u32, decoration: bool) {
    let Some(state) = byte(this + 4) else {
        return;
    };
    let kind = match (decoration, state) {
        (true, 5) => KIND_DECORATION,
        (false, 3) => KIND_CRAFT,
        (false, 7) => KIND_UPGRADE,
        _ => return,
    };
    let Some(index) = byte(this + 0x44) else {
        return;
    };
    if let Some(row) = selected(this, kind, index)
        && listed(row.key)
    {
        FINISHED.push(row.key);
    }
}

/// Re-read pouch and box only when the list changed or every few row updates.
fn refresh_shortfall() {
    let generation = GENERATION.load(Ordering::Acquire);
    let calls = CALLS.fetch_add(1, Ordering::Relaxed);
    if SEEN_GENERATION.load(Ordering::Relaxed) == generation && calls % REFRESH_CALLS != 0 {
        return;
    }
    let (Some(pouch), Some(storage)) = (cell(POUCH_CELL), cell(BOX_CELL)) else {
        error(2);
        return;
    };
    let in_pouch: unsafe extern "C" fn(u32, u32) -> i32 =
        unsafe { core::mem::transmute((base() + 0x19c21c) as usize) };
    let in_box: unsafe extern "C" fn(u32, u32) -> i32 =
        unsafe { core::mem::transmute((base() + 0x199048) as usize) };
    let mut short = [0u32; BIT_WORDS];
    let count = (NEED_COUNT.load(Ordering::Acquire) as usize).min(MAX_NEEDS);
    for (need, owned_out) in NEEDS[..count].iter().zip(&OWNED) {
        let need = need.load(Ordering::Relaxed);
        let item = need >> 16;
        // The native "enough" test, main+0x54ff2c, is this same sum.
        let owned = unsafe { in_pouch(pouch, item) }.saturating_add(unsafe { in_box(storage, item) });
        owned_out.store(owned.max(0) as u32, Ordering::Relaxed);
        if owned < (need & 0xffff) as i32
            && let Some((word, bit)) = bit_index(item as u16)
        {
            short[word] |= bit;
        }
    }
    for (out, value) in SHORT.iter().zip(short) {
        out.store(value, Ordering::Relaxed);
    }
    SEEN_GENERATION.store(generation, Ordering::Relaxed);
}
fn wanted(item: u16) -> bool {
    bit_index(item).is_some_and(|(word, bit)| SHORT[word].load(Ordering::Relaxed) & bit != 0)
}
/// Runs after the normal counter row builder. A quest with nothing to show hides
/// the pin that the reused row may still carry from another quest.
pub fn rows(ui: u32, quests: u32) {
    let table = TABLE.load(Ordering::Acquire);
    if table.is_null() {
        return;
    }
    let Some(rows) = gui::rows(ui) else {
        error(1);
        return;
    };
    // SAFETY: the table is leaked at publication and never changes.
    let table = unsafe { &*table };
    refresh_shortfall();
    let enabled = ENABLED.load(Ordering::Relaxed);
    let (x, y) = (
        f32::from_bits(PIN_X.load(Ordering::Relaxed)),
        f32::from_bits(PIN_Y.load(Ordering::Relaxed)),
    );
    for (i, row) in rows.rows.into_iter().enumerate() {
        let Some(row) = row else {
            error(64);
            continue;
        };
        let source = memory::word(quests.wrapping_add(i as u32 * 4))
            .filter(|&data| data != 0 && memory::readable(data, 0x110))
            .and_then(|data| memory::word(data + 8))
            .and_then(|id| table.best_source(id, enabled, wanted));
        match source {
            Some(source) => {
                let color = COLORS[source].load(Ordering::Relaxed);
                if row.show(rows.texture, color, x, y).is_err() {
                    error(16);
                }
            }
            None => row.hide(),
        }
    }
}
