//! Everything the hooks do. They copy numbers, make native calls the game itself
//! makes on this path, and hand results to `forge_onUpdate` through atomics; no
//! lock, file access or retained game pointer enters this module.
use crate::{
    gui,
    memory::{self, BASE},
};
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering};
use wishfinder_core::{
    api::weapon_category,
    mailbox::Mailbox,
    quests::{BIT_WORDS, SOURCES, Table, bit_index, cycle, cycle_sources, event_on, shape, source_mask},
    weapon_path,
    store::{
        Entry, KIND_CRAFT, KIND_DECORATION, KIND_KINSECT, KIND_UPGRADE, MAX_ENTRIES, MAX_EXTERNAL, MAX_NEEDS, Material, OWN, key,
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
/// The kinsect name message table (`cInsectData` +0x34 indexes it).
const KINSECT_TEXT_CELL: u32 = 0x1856b64;
/// sItem `+0x1c` holds `rItemData`. The game's record lookup `0x192530` (from `0x194228`) refuses an ID
/// at or past `[table + 0x64]` and reads 56-byte records at `[table + 0x6c]`: 2991 records in 1.4.0,
/// more when a mod appends items (MHGU Definitive Edition 2.0.0: 3055).
const ITEM_TABLE: u32 = 0x1c;
const ITEM_RECORDS: u32 = 0x64;
const VANILLA_ITEM_MAX: u32 = 0xbae;
/// Highest item ID the loaded item table holds, refreshed by `refresh_item_max` from `forge_onUpdate`
/// so hooks read one atomic instead of three mapping queries.
static ITEM_MAX: AtomicU32 = AtomicU32::new(VANILLA_ITEM_MAX);
/// The quest table build's progress for the overlay: quest files read, of `BUILD_TOTAL`. A total of
/// 0 means no build runs. Written by `forge_onUpdate`, read by the render thread.
pub static BUILD_DONE: AtomicU32 = AtomicU32::new(0);
pub static BUILD_TOTAL: AtomicU32 = AtomicU32::new(0);
pub fn item_max() -> u32 {
    ITEM_MAX.load(Ordering::Relaxed)
}
/// Once a second: the table's own count, or 1.4.0's while the table is not loaded yet. Item IDs
/// are 12 bits in the box and the obtained map, so a count past 4096 is not trusted.
pub fn refresh_item_max() {
    let count = cell(ITEM_CELL)
        .and_then(|items| memory::word(items.checked_add(ITEM_TABLE)?))
        .and_then(|table| memory::word(table.checked_add(ITEM_RECORDS)?));
    let max = match count {
        Some(count) if (VANILLA_ITEM_MAX + 1..=4096).contains(&count) => count - 1,
        _ => VANILLA_ITEM_MAX,
    };
    ITEM_MAX.store(max, Ordering::Relaxed);
}
// The main player's gear pack, found the way the game's `sPlayer::getMainPlayer` (main+0x276278)
// does; `param + 0x18` holds three 44-byte gear entries, the weapon in hand among them, which
// `wishfinder_weapon_owned` reads beside the box. Bytes: work/wishfinder-katsmithy-bridge/FINDINGS.md, "The equipment box".
const SESSION_CELL: u32 = 0x1838bb4; // getMainPlayer's session; its first member holds the index.
const PLAYER_ARRAY: u32 = 0x1c; // sPlayer member: the player-pointer array getMainPlayer indexes.
const PLAYER_INDEX: u32 = 0x30; // the session member's player index, read by main+0x3f8398.
const PLAYER_PARAM: u32 = 0x13c4; // uPlayerBase member mpPlParam.
// shortcut: the sPlayer player array's length is unread; 16 bounds the index it is applied to.
const PLAYER_SLOTS: u32 = 16;
const PARAM_GEAR: u32 = 0x18;
const BOX_RECORDS: u32 = 2000;
const BOX_RECORD_BYTES: u32 = 44;
const BOX_RECORDS_PER_READ: u32 = 64;
const BOX_KIND_LEVEL: u32 = 0x1c; // sEquipBox member: the 2000 kind-0 records start here.
const ROWS: u32 = 0x28d4; // Eight rows of 0x30 bytes on the smithy object.
const ROW_BYTES: u32 = 0x30;
const SOUND_ACCEPT: u32 = 1;
const SOUND_CANCEL: u32 = 2;
const SOUND_DENY: u32 = 3;
const SMITHY_FULL_PASS: u32 = 8;
const MENU_SLOT: u32 = 2; // uUIBlackSmith UI object list at +0x34: the row list.
const ROWS_ON_PAGE: u32 = 8;
pub const OWNED_UNKNOWN: u32 = u32::MAX;

pub static CAPTURED: Mailbox<Entry, 4> = Mailbox::new();
pub static SYNC: Mailbox<wishfinder_core::api::Batch, 2> = Mailbox::new();
pub static REQUESTS: Mailbox<wishfinder_core::api::Request, { wishfinder_core::api::REQUEST_SLOTS }> = Mailbox::new();
/// `wishfinder_add` requests not yet applied, so a batch cannot promise more than the list has room for.
pub static ADDS_QUEUED: AtomicU32 = AtomicU32::new(0);
/// Which mod owns the smithy's lists, taken from the NRO it is installed as. The two
/// conflict with each other and are never both installed, so one value carries them.
pub const OWNER_NONE: u32 = 0;
pub const OWNER_MWT: u32 = 1;
pub const OWNER_KATSMITHY: u32 = 2;
pub static SMITHY_OWNER: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(OWNER_NONE);
pub static FINISHED: Mailbox<u32, 8> = Mailbox::new();
// Published by forge_onUpdate, read here: the player's keys, plugins' keys and summed needs.
pub static KEYS: [AtomicU32; MAX_ENTRIES] = [const { AtomicU32::new(0) }; MAX_ENTRIES];
pub static KEY_COUNT: AtomicU32 = AtomicU32::new(0);
/// Beside `KEYS`: the entry is a step a chain target needs, so the player cannot remove it.
/// Each own entry's stored name (`Entry::name`, 48 bytes as 12 little-endian words), published beside
/// `KEYS`. The game's equipment names are unavailable in a quest: their message table, cell
/// `0x1856b1c`, is 0 there, and the name getters (armor `0xd02c4`) read it.
pub static KEY_NAMES: [[AtomicU32; 12]; MAX_ENTRIES] = [const { [const { AtomicU32::new(0) }; 12] }; MAX_ENTRIES];
/// Each own entry's earlier chain steps on the list, as a 64-bit mask of list indices (low, high).
pub static KEY_BEFORE: [[AtomicU32; 2]; MAX_ENTRIES] = [const { [const { AtomicU32::new(0) }; 2] }; MAX_ENTRIES];
/// Each own entry's four materials, `item << 8 | count`, published beside `KEYS`.
pub static KEY_ITEMS: [[AtomicU32; 4]; MAX_ENTRIES] = [const { [const { AtomicU32::new(0) }; 4] }; MAX_ENTRIES];
pub static PROTECTED: [AtomicBool; MAX_ENTRIES] = [const { AtomicBool::new(false) }; MAX_ENTRIES];
pub static EXT_KEYS: [AtomicU32; MAX_EXTERNAL] = [const { AtomicU32::new(0) }; MAX_EXTERNAL];
pub static EXT_OWNERS: [AtomicU32; MAX_EXTERNAL] = [const { AtomicU32::new(0) }; MAX_EXTERNAL];
pub static EXT_COUNT: AtomicU32 = AtomicU32::new(0);
pub static NEEDS: [AtomicU32; MAX_NEEDS] = [const { AtomicU32::new(0) }; MAX_NEEDS];
pub static NEED_COUNT: AtomicU32 = AtomicU32::new(0);
pub static GENERATION: AtomicU32 = AtomicU32::new(0);
/// Seconds counted by forge_onUpdate; a quest pin with several shapes shows the next one each step.
pub static STEP: AtomicU32 = AtomicU32::new(0);
pub static ENABLED: AtomicU32 = AtomicU32::new(0);
pub static COLORS: [AtomicU32; SOURCES] = [const { AtomicU32::new(0) }; SOURCES];
pub static TABLE: AtomicPtr<Table<'static>> = AtomicPtr::new(core::ptr::null_mut());
// Written by the refresh, read by the settings panel: pouch plus box.
pub static OWNED: [AtomicU32; MAX_NEEDS] = [const { AtomicU32::new(OWNED_UNKNOWN) }; MAX_NEEDS];
static SHORT: [AtomicU32; BIT_WORDS] = [const { AtomicU32::new(0) }; BIT_WORDS];
static SMITHY_SIGNATURE: AtomicU32 = AtomicU32::new(0);
static SMITHY_CALLS: AtomicU32 = AtomicU32::new(0);
static ERRORS: AtomicU32 = AtomicU32::new(0);
// The weapon-list node, published for another plugin to read (`API.md`). The fill happens in the
// smithy hook, before the R3 gate: under KatSmithy `our_screen` is false on that very screen.
pub static WEAPON_TABLE: AtomicPtr<weapon_path::Table<'static>> = AtomicPtr::new(core::ptr::null_mut());
pub static NODE_STATE: AtomicU32 = AtomicU32::new(0);
pub static NODE_CATEGORY: AtomicU32 = AtomicU32::new(0);
pub static NODE_NUMBER: AtomicU32 = AtomicU32::new(0);
pub static NODE_FRAME: AtomicU32 = AtomicU32::new(0);
/// An armor row's craft, as the R3 capture and the finish key build it: its key (0 for none) and its
/// four materials as `item << 8 | count`. Filled with the node.
pub static NODE_KEY: AtomicU32 = AtomicU32::new(0);
pub static NODE_ITEMS: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];
// Update clock, started at 1 so a stamp of 0 means "never filled".
pub static NODE_UPDATES: AtomicU32 = AtomicU32::new(1);
pub static NODE_FILL_TICK: AtomicU32 = AtomicU32::new(0);
/// A node is fresh while a fill happened in this many of the last `node_update` ticks. Two covers
/// the caller sampling the node on two consecutive updates.
pub const NODE_FRESH_TICKS: u32 = 2;

/// # Safety
/// `name` is a NUL-terminated singleton class name that Forge only reads.
unsafe fn singleton(name: &core::ffi::CStr) -> Option<u32> {
    // Raw Forge lookup: no borrowed game object ever leaves here.
    let address = unsafe { forge::sys::singleton::forge_singleton_getInstanceByName(name.as_ptr().cast()) } as u32;
    (address != 0).then_some(address)
}

/// Publishes the row the player stands on the forge list with. Called from the smithy hook before
/// the R3 gate, so a plugin that owns the list still gets the node; only the forge-list screen of
/// the game's own smithy object fills it, and an empty row still stores the state.
fn node(this: u32, state: u32) {
    if state & 0xffff != 3 {
        return;
    }
    let category = memory::half(this + 0x5c).unwrap_or(0);
    // The equipment type of a weapon table: 7..21, with 12 unused (the Prowler's category is 22 and
    // never appears on this screen); or an armor type, 1..5 head to legs.
    let armor = (1..=5).contains(&category);
    if !armor && (!(7..=21).contains(&category) || category == 12) {
        return;
    }
    let index = byte(this + 0x1f71).filter(|&index| index < ROWS_ON_PAGE as u8);
    let row = index.and_then(|index| this.checked_add(ROWS + index as u32 * ROW_BYTES));
    // The same reads `selected` makes; a zero number is an empty row, not a weapon. There is no
    // level to read: the window holds only the category and number, and the row's own level byte
    // belongs to whatever a list mod drew there.
    let number = row.and_then(|row| memory::half(row + 2)).unwrap_or(0);
    // KatSmithy moves the game's own cursor onto an armor piece's real row and forges through the
    // game's list handler on it (its `ARMUI synced … idx … page … row` and `ARMUI A: forge` lines), so
    // that row is the piece; a weapon row is a display slot it rewrites. The row must also name the
    // window's own number (+0x5e), or it is not the piece.
    let craft = index
        .filter(|_| armor && number != 0 && memory::half(this + 0x5e) == Some(number))
        .and_then(|index| selected(this, KIND_CRAFT, index));
    for (i, slot) in NODE_ITEMS.iter().enumerate() {
        let at = craft.as_ref().map(|c| c.row + 0x14 + i as u32 * 4);
        let pair = at.and_then(|at| Some((memory::half(at)?, byte(at + 2)?)));
        let (item, count) = pair.filter(|&(item, count)| item != 0 && item as u32 <= item_max() && count != 0).unwrap_or((0, 0));
        slot.store((item as u32) << 8 | count as u32, Ordering::Relaxed);
    }
    NODE_KEY.store(craft.map_or(0, |c| c.key), Ordering::Relaxed);
    NODE_STATE.store(state, Ordering::Relaxed);
    NODE_CATEGORY.store(category as u32, Ordering::Relaxed);
    NODE_NUMBER.store(number as u32, Ordering::Relaxed);
    NODE_FRAME.fetch_add(1, Ordering::Relaxed);
    NODE_FILL_TICK.store(NODE_UPDATES.load(Ordering::Relaxed), Ordering::Release);
}

/// True while the last fill is recent enough to hand out.
pub fn node_fresh() -> bool {
    let tick = NODE_FILL_TICK.load(Ordering::Acquire);
    tick != 0 && NODE_UPDATES.load(Ordering::Relaxed).wrapping_sub(tick) <= NODE_FRESH_TICKS
}

/// The update clock the node's freshness is measured on. Called from `forge_onUpdate`, never from a hook.
pub fn node_update() {
    NODE_UPDATES.fetch_add(1, Ordering::Relaxed);
}

/// The main player's gear pack, read the way the game's `sPlayer::getMainPlayer` (main+0x276278)
/// does: the session cell, the player index at +0x30 of the member it points at (the function's
/// only call, main+0x3f8398, is that one load), then the player pointer at `PLAYER_ARRAY +
/// index*4 + 0x1c` and its gear member.
fn main_player_param() -> Option<u32> {
    // The member holds the address of the gear pack, not the pack: the factory at main+0x275d44
    // computes `base + 0x5bdc + player * 1376` and stores it at `player + PLAYER_PARAM`.
    memory::word(main_player()?.checked_add(PLAYER_PARAM)?)
}
/// The main player object, as `sPlayer::getMainPlayer` (main+0x276278) finds it.
fn main_player() -> Option<u32> {
    let players = unsafe { singleton(c"sPlayer")? };
    let session = cell(SESSION_CELL)?;
    let member = memory::word(session)?;
    let index = memory::word(member.checked_add(PLAYER_INDEX)?)?;
    if index >= PLAYER_SLOTS {
        return None;
    }
    memory::word(players.checked_add(index * 4 + PLAYER_ARRAY)?).filter(|&p| p != 0)
}

/// The highest level of `category`/`number` the player owns: the 2000 equipment-box records and the
/// weapon in hand, never the WishFinder list. `0` means none, and is also the answer when a read
/// fails, which is the safe side of the start rule.
pub fn weapon_owned(category: u32, number: u16) -> u8 {
    let mut best = 0u8;
    if let Some(param) = main_player_param() {
        // Slot 0's copy of the weapon in hand: owned even if the box keeps no record for it, which
        // is unread. It counts only when it is this weapon.
        if let Some((kind, level, found)) = gear_entry(param + PARAM_GEAR)
            && kind == category
            && found == number as u32
        {
            best = level;
        }
    }
    each_box_record(|kind, level, found, _| {
        if kind == category && found == number as u32 && level > best {
            best = level;
        }
    });
    best
}

/// How many equipment-box records hold `category`/`number` at `level` (as shown, from 1). The card's own count
/// (`0x142de4`) ignores the level.
fn owned_at(category: u32, number: u16, level: u8) -> u32 {
    let mut count = 0;
    each_box_record(|kind, found_level, found, _| {
        if kind == category && found == number as u32 && found_level == level {
            count += 1;
        }
    });
    count
}

/// How many Insect Glaives carry kinsect `id` at `level` (from 0): type-20 box records whose +0x10 is the ID and
/// +0x11 the level (`0xdcb8c`, `0xdcbbc`).
fn kinsect_owned(id: u16, level: u8) -> u32 {
    let mut count = 0;
    each_box_record(|kind, _, _, record| {
        if kind == 20 && record.get(0x10).copied() == Some(id as u8) && id < 256 && record.get(0x11).copied() == Some(level) {
            count += 1;
        }
    });
    count
}
/// Every one of the 2000 equipment-box records as (type, shown level, number). Stops at a chunk it cannot read
/// (false), so a count is never a guess beyond what was read.
fn each_box_record(mut visit: impl FnMut(u32, u8, u32, &[u8])) -> bool {
    let Some(equip_box) = (unsafe { singleton(c"sEquipBox") }) else {
        return false;
    };
    let base = equip_box + BOX_KIND_LEVEL;
    let mut records = [0u8; BOX_RECORD_BYTES as usize * BOX_RECORDS_PER_READ as usize];
    let mut chunk = 0;
    while chunk < BOX_RECORDS {
        let count = BOX_RECORDS_PER_READ.min(BOX_RECORDS - chunk);
        let size = (count * BOX_RECORD_BYTES) as usize;
        if !memory::copy(base + chunk * BOX_RECORD_BYTES, &mut records[..size]) {
            return false;
        }
        for record in records[..size].chunks_exact(BOX_RECORD_BYTES as usize) {
            if let Some((kind, level, found)) = record_entry(record) {
                visit(kind, level, found, record);
            }
        }
        chunk += count;
    }
    true
}

/// One 44-byte gear entry at `entry`, read the same way as a box record.
fn gear_entry(entry: u32) -> Option<(u32, u8, u32)> {
    let mut record = [0u8; 8];
    memory::copy(entry, &mut record).then(|| record_entry(&record)).flatten()
}

/// A gear record's type (bits 0..4 of the u16 at +4), level and number (u16 at +6). Bits 5..9 hold
/// the level minus one, written straight from the smithy row's byte at main+0x6f9f00, so the level
/// returned is the one the player sees and the tables' `mLevel` counts.
fn record_entry(record: &[u8]) -> Option<(u32, u8, u32)> {
    let raw = u16::from_le_bytes([*record.get(4)?, *record.get(5)?]);
    let number = u16::from_le_bytes([*record.get(6)?, *record.get(7)?]);
    Some((u32::from(raw & 0x1f), ((raw >> 5) & 0x1f) as u8 + 1, u32::from(number)))
}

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
pub fn sound(code: u32) {
    let f: unsafe extern "C" fn(u32, u32) =
        unsafe { core::mem::transmute((base() + 0x54f260) as usize) };
    unsafe { f(0, code) };
}
pub fn listed(entry: u32) -> bool {
    let count = (KEY_COUNT.load(Ordering::Acquire) as usize).min(MAX_ENTRIES);
    KEYS[..count]
        .iter()
        .any(|k| k.load(Ordering::Relaxed) == entry)
}
pub fn protected(entry: u32) -> bool {
    let count = (KEY_COUNT.load(Ordering::Acquire) as usize).min(MAX_ENTRIES);
    KEYS[..count]
        .iter()
        .zip(&PROTECTED)
        .any(|(k, p)| k.load(Ordering::Relaxed) == entry && p.load(Ordering::Relaxed))
}
/// Copy a bounded native string one byte at a time, so a string ending at the
/// edge of its mapping cannot fault.
fn name_at(pointer: u32) -> [u8; wishfinder_core::store::NAME_BYTES] {
    let mut bytes = [0; wishfinder_core::store::NAME_BYTES];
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
pub fn item_name(item: u16) -> Option<[u8; wishfinder_core::store::NAME_BYTES]> {
    if item == 0 || item as u32 > item_max() {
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
/// A kinsect's name, as the level-up screen gets it (`0x702b50`): its `cInsectData` (`0x13f518` on the equipment
/// cell), whose +0x34 indexes the kinsect message table at cell `0x1856b64`.
pub fn kinsect_name(id: u16) -> Option<[u8; wishfinder_core::store::NAME_BYTES]> {
    let data = call2(0x13f518, cell(EQUIP_CELL)?, id as u32);
    let index = memory::word(data.checked_add(0x34).filter(|_| data != 0)?)?;
    let pointer = call2(0xb84114, cell(KINSECT_TEXT_CELL)?, index);
    (pointer != 0).then(|| name_at(pointer))
}
pub fn equipment_name(
    category: u16,
    number: u16,
    level: u8,
) -> Option<[u8; wishfinder_core::store::NAME_BYTES]> {
    let pointer = equipment_virtual(category, number, 0xbc, level as u32)?;
    (pointer != 0).then(|| name_at(pointer))
}
/// One virtual of the equipment table object for a type and number: +0x1c stored rarity (shown minus
/// one), +0xbc(level) name, +0xc0(level) description. Names and descriptions read the message table at
/// cell `0x1856b1c`, which is 0 in a quest.
fn equipment_virtual(category: u16, number: u16, slot: u32, argument: u32) -> Option<u32> {
    equipment_virtual3(category, number, slot, [argument, 0, 0])
}
/// The same with three arguments after the object (slot 0x158 takes level, flag, extra).
fn equipment_virtual3(category: u16, number: u16, slot: u32, arguments: [u32; 3]) -> Option<u32> {
    let equip = cell(EQUIP_CELL)?;
    let find: unsafe extern "C" fn(u32, u32, u32) -> u32 =
        unsafe { core::mem::transmute((base() + 0x13c208) as usize) };
    let object = unsafe { find(equip, category as u32, number as u32) };
    if object == 0 {
        return None;
    }
    let vft = memory::word(object)?;
    let f = memory::word(vft.checked_add(slot)?)?;
    if !memory::executable(f, 4) {
        return None;
    }
    let call: unsafe extern "C" fn(u32, u32, u32, u32) -> u32 = unsafe { core::mem::transmute(f as usize) };
    let [a, b, c] = arguments;
    Some(unsafe { call(object, a, b, c) })
}
/// What the smithy charges for an entry, as its lists write a row's price (+0x10): a decoration its item's
/// +0x20 (200 without one, `0x6fdd54`); a craft at level 0 (from 0) the table object's +0x20 value v, doubled
/// for armor (types up to 5) and v + v/2 for a weapon, and above level 0 1000 for armor or twice +0x158(level)
/// for a weapon, whose flag and extra are 1 and 0x2134 for type 16 number 47 and type 21 number 26 (`0x6f56c4`);
/// an upgrade +0x158 of the target level for a weapon or the level before it for armor (types up to 6,
/// `0x700180`). 1000 when the table has no object, as both lists.
fn price(key: u32) -> u32 {
    let (kind, category, number, level) = ((key >> 30) as u8, (key >> 16 & 0xff) as u16, key as u16, key >> 24 & 0x3f);
    if kind == KIND_DECORATION {
        let record = cell(ITEM_CELL).map(|items| call2(0x194228, items, number as u32)).unwrap_or(0);
        return if record != 0 { memory::word(record + 0x20).unwrap_or(0) } else { 200 };
    }
    // A kinsect level-up costs nothing (`0x7019fc` writes price 0).
    if kind == KIND_KINSECT {
        return 0;
    }
    let value = |slot, arguments| equipment_virtual3(category, number, slot, arguments);
    if kind == KIND_UPGRADE {
        let level = if category > 6 { level } else { level.saturating_sub(1) };
        return value(0x158, [level, 0, 0]).unwrap_or(1000);
    }
    if level == 0 {
        let Some(v) = equipment_virtual(category, number, 0x20, 0) else { return 1000 };
        return if category <= 5 { v * 2 } else { v + v / 2 };
    }
    if category < 6 {
        return 1000;
    }
    let special = (category, number) == (16, 47) || (category, number) == (21, 26);
    let (flag, extra) = if special { (1, 0x2134) } else { (0, 0) };
    value(0x158, [level, flag, extra]).map_or(1000, |v| v.wrapping_mul(2))
}
const DESCRIPTION_BYTES: usize = 384;
/// Each own entry's equipment description, copied while the game's equipment text is loaded (not in a
/// quest), with the key it belongs to. Written and read on the game's main thread only.
static DESCRIPTION_KEYS: [AtomicU32; MAX_ENTRIES] = [const { AtomicU32::new(0) }; MAX_ENTRIES];
static mut DESCRIPTIONS: [[u8; DESCRIPTION_BYTES]; MAX_ENTRIES] = [[0; DESCRIPTION_BYTES]; MAX_ENTRIES];
static DESCRIPTION_GENERATION: AtomicU32 = AtomicU32::new(u32::MAX);
/// From `forge_onUpdate`: copy the descriptions of the list's weapons and armor once per list change,
/// whenever the equipment text table is loaded. A quest keeps the copies made before it.
pub fn cache_descriptions() {
    let generation = GENERATION.load(Ordering::Acquire);
    if DESCRIPTION_GENERATION.load(Ordering::Relaxed) == generation || cell(0x1856b1c).is_none() {
        return;
    }
    let count = (KEY_COUNT.load(Ordering::Acquire) as usize).min(MAX_ENTRIES);
    for i in 0..count {
        let key = KEYS[i].load(Ordering::Relaxed);
        if (key >> 30) as u8 == KIND_DECORATION || DESCRIPTION_KEYS.iter().any(|k| k.load(Ordering::Relaxed) == key) {
            continue;
        }
        let Some(pointer) = equipment_virtual((key >> 16 & 0xff) as u16, key as u16, 0xc0, key >> 24 & 0x3f) else {
            continue;
        };
        // A free slot: one whose key is no longer listed.
        let listed_now = |k: u32| KEYS[..count].iter().any(|x| x.load(Ordering::Relaxed) == k);
        let Some(slot) = DESCRIPTION_KEYS.iter().position(|k| {
            let k = k.load(Ordering::Relaxed);
            k == 0 || !listed_now(k)
        }) else {
            continue;
        };
        let text = unsafe { &mut *core::ptr::addr_of_mut!(DESCRIPTIONS[slot]) };
        *text = [0; DESCRIPTION_BYTES];
        for (i, out) in text[..DESCRIPTION_BYTES - 1].iter_mut().enumerate() {
            match byte(pointer.wrapping_add(i as u32)) {
                Some(0) | None => break,
                Some(value) => *out = value,
            }
        }
        DESCRIPTION_KEYS[slot].store(key, Ordering::Relaxed);
    }
    DESCRIPTION_GENERATION.store(generation, Ordering::Relaxed);
}
fn description(key: u32) -> Option<u32> {
    let slot = DESCRIPTION_KEYS.iter().position(|k| k.load(Ordering::Relaxed) == key)?;
    let text = unsafe { &*core::ptr::addr_of!(DESCRIPTIONS[slot]) };
    (text[0] != 0).then_some(text.as_ptr() as u32)
}

struct Selected {
    key: u32,
    kind: u8,
    category: u16,
    number: u16,
    level: u8,
    row: u32,
}
/// Whether a decoration row is its item's second recipe. The row builder `0x6fdb84` puts the
/// recipe index at row+4 and looks it up in the table at window+0x1f18 (`0x4c0e60`: count +0x64,
/// 20-byte objects at +0x6c, item from virtual +0x18). `decoCreate.dcd` is sorted by item and its
/// 33 two-recipe decorations sit side by side, so the twin is the object before.
fn second_recipe(this: u32, row: u32, item: u16) -> Option<bool> {
    let id = memory::half(row + 4)? as u32;
    if id == 0 {
        return Some(false);
    }
    let table = memory::word(this + 0x1f18)?;
    if id >= memory::word(table.checked_add(0x64)?)? {
        return None;
    }
    let previous = memory::word(table + 0x6c)?.checked_add((id - 1) * 20)?;
    let f = memory::word(memory::word(previous)?.checked_add(0x18)?)?;
    if !memory::executable(f, 4) {
        return None;
    }
    let item_of: unsafe extern "C" fn(u32, u32) -> u32 = unsafe { core::mem::transmute(f as usize) };
    Some(unsafe { item_of(previous, 0) } as u16 == item)
}
/// The row fields the native craft code reads: +2 number, +9 level (a decoration's is its recipe, above).
fn selected(this: u32, kind: u8, index: u8) -> Option<Selected> {
    if index >= 8 {
        return None;
    }
    let row = this.checked_add(ROWS + index as u32 * ROW_BYTES)?;
    let category = memory::half(this + 0x5c)?;
    let number = memory::half(row + 2)?;
    let level = if kind == KIND_DECORATION { second_recipe(this, row, number)? as u8 } else { byte(row + 9)? };
    (number != 0).then_some(Selected {
        key: key(kind, category, number, level),
        kind,
        category,
        number,
        level,
        row,
    })
}
/// Whether WishFinder owns this list screen. My Weapon Tree replaces weapon crafting,
/// weapon upgrades and armor crafting, so it keeps decorations (state 5) and armor
/// upgrades: state 7 whose +0x5c is an armor type below 7, weapons being 7 + their table
/// index. KatSmithy replaces weapon and armor crafting only, and the tester found it
/// leaving the upgrade screen to the game, so it keeps all of state 7 as well.
fn our_screen(this: u32, state: u8) -> bool {
    match SMITHY_OWNER.load(Ordering::Relaxed) {
        OWNER_MWT => state == 5 || (state == 7 && memory::half(this + 0x5c).is_some_and(|c| c < 7)),
        OWNER_KATSMITHY => state == 5 || state == 7,
        _ => true,
    }
}
/// An Insect Glaive's kinsect screens (level up, jelly feeding): state 7 with +0x5c 0x14 and +0x4a 1. Their rows
/// (`0x70181c`) are the kinsect's: its ID and target level, never a glaive. Under My Weapon Tree `our_screen` keeps
/// them off (its state 7 is armor only), as the tester asked.
fn kinsect_screen(this: u32) -> bool {
    memory::half(this + 0x5c) == Some(0x14) && byte(this + 0x4a) == Some(1)
}
/// The kind of row R3 lists on this screen: a list screen WishFinder owns, with the cursor on the rows.
fn r3_list(this: u32, state: u32) -> Option<u8> {
    let kind = match (state & 0xff, (state >> 8) & 0xff, (state >> 16) & 0xff) {
        (3, 0, _) => KIND_CRAFT,
        (5, 0, _) => KIND_DECORATION,
        (7, 0x19, 0) if kinsect_screen(this) => KIND_KINSECT,
        (7, 0x19, 0) => KIND_UPGRADE,
        _ => return None,
    };
    our_screen(this, (state & 0xff) as u8).then_some(kind)
}
/// Called after the smithy's update, which sets the screen's button guide: the right stick's label shows
/// beside the game's own wherever R3 lists the row, and goes when the screen changes. KatSmithy's crafting
/// screens are its own, so `our_screen` keeps the label off them and on the game's upgrade and decoration lists.
pub fn smithy_guide(this: u32) {
    let shown = memory::word(this) == Some(base() + SMITHY_VTABLE)
        && memory::word(this + 4).is_some_and(|state| r3_list(this, state).is_some());
    let want: &[(u32, &'static str)] = if shown { &[(ICON_R3, words().toggle)] } else { &[] };
    guide_sync(want);
}
/// The smithy's top menu (state 1): its label block at +0x2d14 (byte style 7, u16 +2 = 0, then {u32 flags,
/// char* text} rows at +0x2d18 + row*8, room for 7) and its cursor at +0x1f64, whose row count the top panel
/// draws (`0x592ffc`). The game sets four rows on the open, on B from a submenu and on leaving Upgrade
/// Equipment (`0x54edec(cursor, 4, 1, 0)`), the only writers of state 1, so the fifth goes back on whenever
/// the count reads 4. A on it stores 4 in +0x4c and the game does nothing more.
const MENU_LABELS: u32 = 0x2d14;
const TOP_CURSOR: u32 = 0x1f64;
const MENU_ROW: u32 = 4;
/// Whether WishFinder's help line is up for the fifth row; the game shows its own on every cursor move.
static MENU_HELP: AtomicBool = AtomicBool::new(false);
/// Called after the smithy's update: WishFinder's page while it is open, else the fifth top row, its help
/// line, and A on it, which opens the page.
pub fn smithy_menu(this: u32) {
    if memory::word(this) == Some(base() + SMITHY_VTABLE) && byte(this + 4) == Some(PAGE_STATE) {
        page_step(this);
        return;
    }
    // My Weapon Tree draws its own tree over the smithy's list screen when the page sets an armor or weapon type
    // (the tester's r88 run), and has its own wish list, so with it installed the smithy has no fifth row.
    let top = SMITHY_OWNER.load(Ordering::Relaxed) != OWNER_MWT
        && memory::word(this) == Some(base() + SMITHY_VTABLE)
        && byte(this + 4) == Some(1)
        && byte(this + MENU_LABELS) == Some(7)
        && memory::half(this + MENU_LABELS + 2) == Some(0);
    if !top {
        MENU_HELP.store(false, Ordering::Relaxed);
        return;
    }
    let cursor = this + TOP_CURSOR;
    if memory::half(cursor + 0x14) == Some(MENU_ROW as u16) {
        // Keep the player's row (`keep` 1); the label is a plain char*, as the game's message texts are.
        call4(0x54edec, cursor, MENU_ROW + 1, 1, 1);
        let entry = this + MENU_LABELS + 4 + MENU_ROW * 8;
        let _ = write_word(entry, 1) && write_word(entry + 4, words().label.as_ptr() as u32);
        MENU_HELP.store(false, Ordering::Relaxed);
    }
    if byte(cursor + 0xd) != Some(MENU_ROW as u8) {
        MENU_HELP.store(false, Ordering::Relaxed);
        return;
    }
    // The game's move put its own line up (the help table at 0x16500cc has four rows): replace it once.
    if !MENU_HELP.swap(true, Ordering::Relaxed) {
        help_line(words().smithy_help);
    }
    if memory::word(this + 0x6c).is_some_and(|pressed| pressed & A != 0) && byte(this + 0x4c) == Some(MENU_ROW as u8) {
        page_open(this);
    }
}
/// WishFinder's page on the smithy's own list screen. It runs in a state of its own, which the smithy update's
/// switch ignores (its shared tail only updates the preview model), so the game's list code does not run on it.
/// The screen is switched as entering a list does (`0x6f31d8` sub-state 9: UI objects 0, 1, 4 hidden; 7, 3, 2, 5
/// and the Req. Materials window 10 shown, 11 hidden) and back with the game's `0x6f4dc4`. The list object (slot
/// 2) draws from the cursor at +0x1f64 and the display block at +0x2d50 alone; the rows are WishFinder's.
const PAGE_STATE: u8 = 0x57;
const SHOW: u32 = 0x65cba0;
const HIDE: u32 = 0x65cbc4;
/// Entries in page order (craftable first), as indexes into `KEYS`, and the list generation they came from.
static PAGE_ORDER: [AtomicU32; MAX_ENTRIES] = [const { AtomicU32::new(0) }; MAX_ENTRIES];
static PAGE_COUNT: AtomicU32 = AtomicU32::new(0);
static PAGE_GENERATION: AtomicU32 = AtomicU32::new(0);
/// The eight rows' names, which the display records point at.
static mut PAGE_NAMES: [[u8; ROW_NAME_BYTES]; 8] = [[0; ROW_NAME_BYTES]; 8];
fn page_order() -> u32 {
    let count = (KEY_COUNT.load(Ordering::Acquire) as usize).min(MAX_ENTRIES);
    let mut n = 0;
    for first in [true, false] {
        for i in (0..count).filter(|&i| craftable(i) == first) {
            PAGE_ORDER[n].store(i as u32, Ordering::Relaxed);
            n += 1;
        }
    }
    PAGE_COUNT.store(n as u32, Ordering::Relaxed);
    PAGE_GENERATION.store(GENERATION.load(Ordering::Acquire), Ordering::Relaxed);
    n as u32
}
/// The entry shown in a page row, as an index into `KEYS`.
fn page_entry(this: u32, row: u32) -> Option<usize> {
    let page = memory::half(this + TOP_CURSOR + 0x10)? as u32;
    let at = page * ROWS_ON_PAGE + row;
    (at < PAGE_COUNT.load(Ordering::Relaxed)).then(|| PAGE_ORDER[at as usize].load(Ordering::Relaxed) as usize)
}
/// The smithy's type for an entry's key: its category, 6 (talismans and decorations) for a decoration.
fn page_type(key: u32) -> u16 {
    if key == 0 {
        0
    } else if (key >> 30) as u8 == KIND_DECORATION {
        6
    } else if (key >> 30) as u8 == KIND_KINSECT {
        // A kinsect has no equipment type: with 0 the header fill skips its row and the preview draws nothing (`0x6f9b30`),
        // so no glaive with the kinsect's number shows.
        0
    } else {
        (key >> 16 & 0xff) as u16
    }
}
fn page_open(this: u32) {
    if page_order() == 0 {
        sound(SOUND_DENY);
        return;
    }
    // State byte +4 and its sub-states +5..+7, all 0 as a list's start.
    if !write_word(this + 4, PAGE_STATE as u32) {
        return;
    }
    // The list's detail view off, as `0x6f2c90` leaves it: `0x6fa3d8` fills the Req. Materials window only then.
    let _ = write_byte(this + 0x49, 0);
    // The game's list also shows 7, the Blademaster/Gunner box, which says nothing about the wishlist.
    for slot in [0, 1, 4, 7, 11] {
        call2(HIDE, this, slot);
    }
    for slot in [3, 2, 5, 10] {
        call2(SHOW, this, slot);
    }
    let cursor = this + TOP_CURSOR;
    call4(0x54edec, cursor, ROWS_ON_PAGE, 1, 0);
    call4(0x54ee34, cursor, PAGE_COUNT.load(Ordering::Relaxed), 3, 0);
    // The detail panels' page arrows as entering a list sets them (`0x6f2d60`: mode 1, the L and R icons); the
    // screen before may have left another mode (2 shows the left stick).
    for slot in [5, 6] {
        let panel = call2(0x65cb3c, this, slot);
        if panel != 0 {
            call2(0x57e65c, panel, 1);
        }
    }
    page_fill(this);
    // The top menu's preset (2: Back and Select); the lists' 0x34 adds Toggle Display and Skills, which the page
    // does not do.
    call2(0x65e794, 2, 0x21);
    sound(SOUND_ACCEPT);
}
/// Back to the top menu with the cursor on the fifth row, as B from a submenu leaves it (the labels are still
/// the top menu's: the page never changed them).
fn page_close(this: u32) {
    call1(0x6f4dc4, this);
    let _ = write_word(this + 4, 1);
    let cursor = this + TOP_CURSOR;
    call4(0x54edec, cursor, MENU_ROW + 1, 1, 0);
    let _ = write_byte(cursor + 0xd, MENU_ROW as u8) && write_byte(this + 0x4c, MENU_ROW as u8);
    MENU_HELP.store(false, Ordering::Relaxed);
    call2(0x65e794, 2, 0x21);
    sound(SOUND_CANCEL);
}
fn page_step(this: u32) {
    let pressed = memory::word(this + 0x6c).unwrap_or(0);
    if byte(this + 5).is_some_and(|sub| sub != 0) {
        page_dialog(this, pressed);
        return;
    }
    if pressed & A != 0 {
        page_craft_ask(this);
        return;
    }
    if pressed & B != 0 {
        page_close(this);
        smithy_menu(this);
        return;
    }
    let cursor = this + TOP_CURSOR;
    if PAGE_GENERATION.load(Ordering::Relaxed) != GENERATION.load(Ordering::Acquire) {
        let count = page_order().max(1);
        let (row, page) = (byte(cursor + 0xd).unwrap_or(0), memory::half(cursor + 0x10).unwrap_or(0));
        call4(0x54ee34, cursor, count, 3, 0);
        // Keep the cursor's place where the list still reaches it.
        let at = (page as u32 * ROWS_ON_PAGE + row as u32).min(count - 1);
        let _ = write_half(cursor + 0x10, (at / ROWS_ON_PAGE) as u16) && write_byte(cursor + 0xd, (at % ROWS_ON_PAGE) as u8);
        page_fill(this);
        return;
    }
    let (row, page) = (byte(cursor + 0xd), memory::half(cursor + 0x10));
    // The game's list passes its repeat word (+0x70); the cursor plays its own move sounds.
    let repeat = memory::word(this + 0x70).unwrap_or(0);
    let moved = call2(0x54ee98, cursor, repeat);
    if memory::half(cursor + 0x10) != page {
        page_fill(this);
    } else if byte(cursor + 0xd) != row {
        page_select(this);
    } else if moved & 0xf0 == 0 && call2(0x54ee98, this + PANEL_CURSOR, repeat) != 0 {
        // As the game's list (`0x6f48f0`): with no list move, L and R page the detail panel, and the preview follows.
        preview(this);
    }
}
/// The page's dialogs, in its sub-state (+5): 1 the craft confirm, 2 the scraps warning.
const PAGE_CONFIRM: u8 = 1;
const PAGE_SCRAPS: u8 = 2;
/// The key being crafted from the page, for `finished` (the pay step runs inside `0x6fb224`).
static PAGE_CRAFTING: AtomicU32 = AtomicU32::new(0);
/// A on a row, as the Forge list's A (`0x6f31d8` sub-state 0) or the decoration list's (`0x6f5064`): only a row the
/// game built for a craft without a value-material category (those go to the game's picker in a later build) or a
/// decoration; refused with the deny tone unless its status is 0 and, for equipment, `0x6fcabc`'s equip warnings
/// (+0x78) take the list's plain path to its confirm. The confirm is the list's: message 0x44 with the price (+0x7c), Yes/No on +0x43.
fn page_craft_ask(this: u32) {
    let row = byte(this + TOP_CURSOR + 0xd).unwrap_or(0) as u32;
    let at = this + ROWS + row * 0x30;
    let game = PAGE_GAME_ROWS.load(Ordering::Relaxed) & 1 << row != 0;
    let plain = game && memory::half(at) == Some(0) && memory::half(at + 6) == Some(0);
    let decoration = page_entry(this, row).is_some_and(|i| (KEYS[i].load(Ordering::Relaxed) >> 30) as u8 == KIND_DECORATION);
    let category = memory::half(this + 0x5c).unwrap_or(0) as u32;
    // The decoration list (`0x6f5064`) asks for no equip warnings.
    let warnings = if plain && !decoration { call4(0x6fcabc, this, category, memory::half(at + 2).unwrap_or(0) as u32, 0) } else { 0 };
    // The list's rule (`0x6f31d8`): no bit 2, not 0, and armor warnings (0xc) only stop it from Forge Armor (+0x4c 1).
    let warned = !decoration && (warnings == 0 || warnings & 2 != 0 || (warnings & 0xc != 0 && byte(this + 0x4c) == Some(1)));
    if !plain || warned {
        sound(SOUND_DENY);
        return;
    }
    let price = memory::word(at + 0x10).unwrap_or(0);
    let ok = write_byte(this + 0x44, row as u8) && write_word(this + 0x78, warnings) && write_word(this + 0x7c, price)
        && write_byte(this + 0x43, 0) && write_byte(this + 5, PAGE_CONFIRM);
    if ok {
        dialog(this, 0x44, true);
        sound(SOUND_ACCEPT);
    }
}
/// Show one of the list's Yes/No messages (table 14) in the help window, as `0x6f31d8` does: `0x65e5bc(0x14, 1, 14,
/// message, choice +0x43, priced, price +0x7c)`.
fn dialog(this: u32, message: u32, priced: bool) {
    let show: unsafe extern "C" fn(u32, u32, u32, u32, u32, u32, u32) =
        unsafe { core::mem::transmute((base() + 0x65e5bc) as usize) };
    let choice = byte(this + 0x43).unwrap_or(0) as u32;
    unsafe { show(0x14, 1, 0xe, message, choice, priced as u32, memory::word(this + 0x7c).unwrap_or(0)) };
}
/// The confirm and scraps dialogs, as the list's sub-states 0xe and 0xf: `0x54fd94(&choice, pad, 0x80, 0x20, 0)`
/// answers 1 Yes, 2 back; a moved choice redraws. Yes on the confirm checks the scraps (`0x6fd690`, false: they will
/// not all fit, message 0x7d), then crafts.
fn page_dialog(this: u32, pressed: u32) {
    let sub = byte(this + 5).unwrap_or(0);
    let before = byte(this + 0x43);
    let choose: unsafe extern "C" fn(u32, u32, u32, u32, u32) -> u32 = unsafe { core::mem::transmute((base() + 0x54fd94) as usize) };
    let answer = unsafe { choose(this + 0x43, pressed, 0x80, 0x20, 0) };
    match answer {
        2 => page_dialog_close(this),
        // The decoration list's Yes crafts at once: a decoration row has no scraps.
        1 if sub == PAGE_CONFIRM && !crafting_decoration(this) && call1(0x6fd690, this) == 0 => {
            let _ = write_byte(this + 0x43, 0) && write_byte(this + 5, PAGE_SCRAPS);
            dialog(this, 0x7d, false);
        }
        1 => page_craft(this),
        _ if byte(this + 0x43) != before => dialog(this, if sub == PAGE_SCRAPS { 0x7d } else { 0x44 }, sub == PAGE_CONFIRM),
        _ => {}
    }
}
fn crafting_decoration(this: u32) -> bool {
    let row = byte(this + 0x44).unwrap_or(0) as u32;
    page_entry(this, row).is_some_and(|i| (KEYS[i].load(Ordering::Relaxed) >> 30) as u8 == KIND_DECORATION)
}
fn page_dialog_close(this: u32) {
    let _ = write_byte(this + 5, 0);
    help_line(words().help[0]);
}
/// Yes: the list's craft `0x6fb224` (adds the item from +0x5c and row +0x44, then pays through `0x6fbcfc`, which
/// `finished` reports from `PAGE_CRAFTING`), with no value picks (+0x84 = 0), and the smithy's craft sound
/// (`0x54f260(1, 0x75)`, as `0x6faff0`). The list's "Equip now?" step is not offered. The page refills when the
/// list changes.
fn page_craft(this: u32) {
    let row = byte(this + 0x44).unwrap_or(0) as u32;
    let key = page_entry(this, row).map(|i| KEYS[i].load(Ordering::Relaxed)).unwrap_or(0);
    PAGE_CRAFTING.store(key, Ordering::Relaxed);
    if (key >> 30) as u8 == KIND_DECORATION {
        // The decoration list's Yes: `0x6fdf14` takes the materials and money of row +0x44, adds the decoration and
        // plays its own sound; `finished` reports it from `PAGE_CRAFTING`.
        call1(0x6fdf14, this);
    } else if write_word(this + 0x84, 0) {
        call1(0x6fb224, this);
        let play: unsafe extern "C" fn(u32, u32) = unsafe { core::mem::transmute((base() + 0x54f260) as usize) };
        unsafe { play(1, 0x75) };
    }
    PAGE_CRAFTING.store(0, Ordering::Relaxed);
    page_dialog_close(this);
    page_fill(this);
}
/// The equipment detail panel's page cursor (UI object 5 holds it at its +0x4c, `0x57e938`).
const PANEL_CURSOR: u32 = 0x1f88;
const GEAR_CELL: u32 = 0x1885b58;
/// The panel's page cursor for the selected type, as the list fill `0x6f53e4` sizes it (`0x6f57f4`): the page count
/// `0x57edac` gives for the player's gear entry of that type (`0xdae68` slot, 255 none; `0x277454`, `0xdf814`), 1
/// without one, then `0x54edec(cursor, pages, 5, 0)` (mode 5: L and R) and back to page 0. The game sizes it per
/// list; the page's entries differ in type, so it is sized per selection, before the preview re-sizes it from the
/// shown item (`preview`).
fn panel_cursor(this: u32) {
    let kind = memory::half(this + 0x5c).unwrap_or(0) as u32;
    let mut pages = 1;
    if kind != 0 {
        let slot = call1(0xdae68, kind);
        if let Some(data) = cell(GEAR_CELL).filter(|_| slot != 255 && call2(0x65cb3c, this, 5) != 0) {
            let record = call2(0xdf814, call1(0x277454, data) + 4, slot);
            pages = call4(0x57edac, record, 0, 0x8048, 0) & 0xff;
        }
    }
    let cursor = this + PANEL_CURSOR;
    call4(0x54edec, cursor, pages, 5, 0);
    call2(0x54ecc0, cursor, 0);
}
/// The preview (`0x6f9b18(window, 0)`). It re-sizes the panel's page cursor from the shown item (`0x552988`, keeping
/// the page) with mode 5, or 7 (the right stick, 0x80000/0x20000) while the smithy's +0x3a is set; the page's arrows
/// show L and R, so mode 5 goes back after it.
fn preview(this: u32) {
    call2(0x6f9b18, this, 0);
    let _ = write_word(this + PANEL_CURSOR + 0x18, 5);
}
/// The eight rows of the cursor's page: the row block the game's fill would write for what the page uses
/// (status +0, number +2, level +9, four {u16 item, u8 count} at +0x14), 0x10 on an empty row as the fill
/// leaves it; then the selection.
fn page_fill(this: u32) {
    if !memory::writable(this + ROWS, (ROWS_ON_PAGE * 0x30) as usize) {
        return;
    }
    // Each game fill zeroes all eight rows, so the blocks are gathered first and written together.
    let mut blocks = [[0u8; 0x30]; ROWS_ON_PAGE as usize];
    let mut game = 0u32;
    for row in 0..ROWS_ON_PAGE {
        let block = &mut blocks[row as usize];
        let built = page_entry(this, row).map(|i| KEYS[i].load(Ordering::Relaxed)).and_then(|key| game_craft_row(this, key).or_else(|| game_decoration_row(this, key)));
        if let Some(found) = built {
            *block = found;
            game |= 1 << row;
            continue;
        }
        match page_entry(this, row) {
            Some(i) => {
                let key = KEYS[i].load(Ordering::Relaxed);
                let status: u16 = if craftable(i) { 0 } else { 8 };
                block[0..2].copy_from_slice(&status.to_le_bytes());
                block[2..4].copy_from_slice(&(key as u16).to_le_bytes());
                block[9] = (key >> 24 & 0x3f) as u8;
                block[0x10..0x14].copy_from_slice(&price(key).to_le_bytes());
                for (slot, material) in KEY_ITEMS[i].iter().enumerate() {
                    let material = material.load(Ordering::Relaxed);
                    block[0x14 + slot * 4..0x16 + slot * 4].copy_from_slice(&((material >> 8) as u16).to_le_bytes());
                    block[0x16 + slot * 4] = material as u8;
                }
            }
            None => block[0..2].copy_from_slice(&0x10u16.to_le_bytes()),
        }
    }
    // SAFETY: checked writable above; the smithy object outlives this update.
    unsafe { core::ptr::copy_nonoverlapping(blocks.as_ptr() as *const u8, (this + ROWS) as *mut u8, blocks.len() * 0x30) };
    PAGE_GAME_ROWS.store(game, Ordering::Relaxed);
    page_select(this);
}
/// Rows of the page the game built (bit per row), the only ones A crafts from.
static PAGE_GAME_ROWS: AtomicU32 = AtomicU32::new(0);
/// A weapon or armor craft's row as the Forge list builds it, for every field the craft and pay steps read (status,
/// price, value-material category and value, materials, scraps). The create record is found as the list builder
/// `0x6f9438` walks them: `0x6f9658(window, type, i)`, four pieces a record for armor, one for a weapon, the number
/// being the record's virtual +0x18(piece) and a weapon's level its +4 less 1. It goes in as the list's only entry
/// (+0xcc {u16 record, u8 piece, u8 status, u16 level}, count +0x62 = 1), scored as `0x6f9a04` scores it
/// (`0x6f9798(window, record, index, piece, 0, level)`) and filled by `0x6f53e4(window, 0, 0)` into row 0, which
/// zeroes the others and leaves the cursors alone. +0x5c is the type meanwhile; `page_select` sets it after.
fn game_craft_row(this: u32, key: u32) -> Option<[u8; 0x30]> {
    let (kind, category, number, level) = ((key >> 30) as u8, (key >> 16 & 0xff) as u16, key as u16, (key >> 24 & 0x3f) as u16);
    if kind != KIND_CRAFT || !(1..=21).contains(&category) || category == 6 || category == 12 {
        return None;
    }
    let weapon = category >= 7;
    let pieces = if weapon { 1 } else { 4 };
    write_half(this + 0x5c, category).then_some(())?;
    let mut found = None;
    for index in 0..0x400u32 {
        let record = call4(0x6f9658, this, category as u32, index, 0);
        if record == 0 {
            break;
        }
        let vft = memory::word(record)?;
        let number_of = memory::word(vft + 0x18).filter(|&f| memory::executable(f, 4))?;
        let get: unsafe extern "C" fn(u32, u32) -> u32 = unsafe { core::mem::transmute(number_of as usize) };
        let record_level = if weapon { memory::half(record + 4)?.wrapping_sub(1) } else { 0 };
        if let Some(piece) = (0..pieces).find(|&piece| unsafe { get(record, piece) } as u16 == number && record_level == level) {
            found = Some((record, index, piece, record_level));
            break;
        }
    }
    let (record, index, piece, record_level) = found?;
    let entry = this + 0xcc;
    let ok = write_half(entry, index as u16) && write_byte(entry + 2, piece as u8) && write_byte(entry + 3, 0xff)
        && write_half(entry + 4, record_level) && write_half(this + 0x62, 1);
    if !ok {
        return None;
    }
    let score: unsafe extern "C" fn(u32, u32, u32, u32, u32, u32) -> u32 = unsafe { core::mem::transmute((base() + 0x6f9798) as usize) };
    let status = unsafe { score(this, record, index, piece, 0, record_level as u32) };
    write_byte(entry + 3, status as u8).then_some(())?;
    call4(0x6f53e4, this, 0, 0, 0);
    let mut row = [0u8; 0x30];
    memory::copy(this + ROWS, &mut row).then_some(row)
}
/// A decoration's row as the decoration list builds it. The recipe is found as the list builder `0x6f2db0` walks the
/// table at +0x1f18 (`0x4c0e60(table, id)`, filled when the smithy loads its tables, `0x6f0870`): the item is the
/// recipe's virtual +0x18(0), and the key's level 1 picks the item's second recipe (`second_recipe`). A recipe the
/// list would not show, one with a material never obtained (virtual +0x24(k) count, +0x20(k) item, `0x19443c(item
/// data, item)` 1), gets no game row. The recipe goes in as the only entry (+0xcc {u16 id, u8 0, u8 255}, count +0x62
/// 1), is scored by `0x6fad14` (from +0x68, done count +0x6a, gate +0x3c: 2 box full, 4 money, 8 materials) and
/// filled by `0x6fdb84(window, 0, 0)` into row 0 (number +2, recipe +4, price +0x10, materials +0x14).
fn game_decoration_row(this: u32, key: u32) -> Option<[u8; 0x30]> {
    if (key >> 30) as u8 != KIND_DECORATION {
        return None;
    }
    let (item, second) = (key as u16, key >> 24 & 0x3f == 1);
    let table = memory::word(this + 0x1f18).filter(|&t| t != 0)?;
    let items = cell(ITEM_CELL)?;
    let virtual_of = |record: u32, slot: u32| -> Option<unsafe extern "C" fn(u32, u32) -> u32> {
        let f = memory::word(memory::word(record)?.checked_add(slot)?).filter(|&f| memory::executable(f, 4))?;
        Some(unsafe { core::mem::transmute::<usize, unsafe extern "C" fn(u32, u32) -> u32>(f as usize) })
    };
    let mut seen = 0;
    let mut found = None;
    for id in 0..0x400u32 {
        let record = call2(0x4c0e60, table, id);
        if record == 0 {
            break;
        }
        if unsafe { virtual_of(record, 0x18)?(record, 0) } as u16 == item {
            seen += 1;
            if seen == 1 + second as u32 {
                found = Some((record, id));
                break;
            }
        }
    }
    let (record, id) = found?;
    let materials = unsafe { virtual_of(record, 0x1c)?(record, 0) };
    for k in 0..materials.min(4) {
        let count = unsafe { virtual_of(record, 0x24)?(record, k) };
        let material = unsafe { virtual_of(record, 0x20)?(record, k) };
        if count != 0 && material != 0 && call2(0x19443c, items, material) != 1 {
            return None;
        }
    }
    let entry = this + 0xcc;
    let ok = write_half(entry, id as u16) && write_byte(entry + 2, 0) && write_byte(entry + 3, 0xff)
        && write_half(this + 0x62, 1) && write_half(this + 0x68, 0) && write_half(this + 0x6a, 0) && write_byte(this + 0x3c, 1);
    if !ok {
        return None;
    }
    call1(0x6fad14, this);
    call4(0x6fdb84, this, 0, 0, 0);
    let mut row = [0u8; 0x30];
    memory::copy(this + ROWS, &mut row).then_some(row)
}
/// The selected entry drives what follows the cursor: its type and number (+0x5c, +0x5e) for the header
/// (`0x6f8648` for equipment, the decoration list's `0x6f8a08` for a decoration; each also writes all eight
/// display records, so WishFinder's go over them), the Req. Materials window (`0x6fa3d8`, from the selected
/// row's materials) and the preview (`0x6f9b18(window, 0)`).
fn page_select(this: u32) {
    let row = byte(this + TOP_CURSOR + 0xd).unwrap_or(0) as u32;
    let key = page_entry(this, row).map(|i| KEYS[i].load(Ordering::Relaxed)).unwrap_or(0);
    let _ = write_half(this + 0x5c, page_type(key)) && write_half(this + 0x5e, key as u16);
    // A decoration shows the decoration list's panel (UI object 20, `cUIOSkillDeco`, bound to +0x30b8: the
    // selected row +0x30bd and the per-row records `0x6f8a08` writes) in place of the equipment panel (5), as
    // the decoration list's entry `0x6f4ef4` does.
    let decoration = key != 0 && (key >> 30) as u8 == KIND_DECORATION;
    let kinsect = key != 0 && (key >> 30) as u8 == KIND_KINSECT;
    // Header block flags +0xc (+0x2d5c): while bit 3 is set the list update skips the selected entry's card
    // (`0x58c754`, from `0x58c04c`). The game's lists set it in their other states and clear it on each selection
    // (`0x6f4318`), so the page does too.
    if let Some(flags) = byte(this + LIST_BLOCK + 0xc) {
        let _ = write_byte(this + LIST_BLOCK + 0xc, flags & !8);
    }
    if decoration {
        call1(0x6f8a08, this);
        call2(HIDE, this, 5);
        call2(SHOW, this, 20);
    } else if kinsect {
        // No equipment panel for a kinsect: the header still writes the card's flags, its rows are skipped (type 0).
        call1(0x6f8648, this);
        call2(HIDE, this, 20);
        call2(HIDE, this, 5);
    } else {
        call1(0x6f8648, this);
        call2(HIDE, this, 20);
        call2(SHOW, this, 5);
    }
    // Header kind +2 picks the card under the rows (`0x58c754`: panes 15, 28, 16, 29, 31 for kinds 0..4). The
    // headers write 1 for a helm or weapon and 2 for other armor and decorations, whose card (pane 16) also holds
    // the armor filter line (`0x58cb8c`); the page shows every entry on the helm's card. Only the list update
    // reads the byte.
    let _ = write_byte(this + LIST_BLOCK + 2, 1);
    // The card's owned count (header +6), which `0x6f8648` counts over every level: only the entry's level.
    if key != 0 && !decoration {
        let level = (key >> 24 & 0x3f) as u8;
        let count = if kinsect { kinsect_owned(key as u16, level) } else { owned_at(key >> 16 & 0xff, key as u16, level + 1) };
        let count = count.min(999);
        let _ = write_half(this + LIST_BLOCK + 6, count as u16);
    }
    page_records(this);
    call1(0x6fa3d8, this);
    panel_cursor(this);
    preview(this);
    help_line(words().help[0]);
}
/// Each row's display record (0x18 bytes at +0x2d60 + row*0x18, as `0x6f8648` writes them): +0 rarity colour,
/// +4 icon id, +6 flags (1 craftable, 2 grey), +8 price (`price`), +0x10 and +0x14 the name.
fn page_records(this: u32) {
    let names = unsafe { &mut *core::ptr::addr_of_mut!(PAGE_NAMES) };
    for row in 0..ROWS_ON_PAGE {
        let at = this + 0x2d60 + row * 0x18;
        let Some(i) = page_entry(this, row) else {
            continue;
        };
        let key = KEYS[i].load(Ordering::Relaxed);
        let (kind, category, number) = ((key >> 30) as u8, (key >> 16 & 0xff) as u16, key as u16);
        let name = list_row(0, i).map(|(_, _, _, name)| name).unwrap_or([0; wishfinder_core::store::NAME_BYTES]);
        label(&mut names[row as usize], &name, key, true);
        // A decoration is an item, as the decoration list draws it (`0x6f8a08`): the item's own icon (+0x18) and
        // colour (+0x19); equipment takes its type's icon from the table at 0x165000c and its rarity's colour.
        let (colour, icon) = if kind == KIND_KINSECT {
            (call4(0x560d3c, 0, 0, 1, 0), kinsect_icon_id(number) as u8)
        } else if kind == KIND_DECORATION {
            let record = cell(ITEM_CELL).map(|items| call2(0x194228, items, number as u32)).unwrap_or(0);
            (byte(record + 0x19).map(|c| call4(0x560d3c, 0, c as u32, 1, 0)).unwrap_or(0), byte(record + 0x18).unwrap_or(0))
        } else {
            let colour = equipment_virtual(category, number, 0x1c, 0).map(|rarity| call4(0x560ef0, 0, rarity & 0xff, 1, 0));
            (colour.unwrap_or(0), byte(base() + 0x165000c + page_type(key) as u32).unwrap_or(0))
        };
        let name = names[row as usize].as_ptr() as u32;
        let _ = write_word(at, colour)
            && write_half(at + 4, icon as u16)
            && write_byte(at + 6, if memory::half(this + ROWS + row * 0x30) == Some(0) { 1 } else { 2 })
            && write_word(at + 8, memory::word(this + ROWS + row * 0x30 + 0x10).unwrap_or(0))
            && write_word(at + 0x10, name)
            && write_word(at + 0x14, name);
    }
}
/// The shop list's header block sits at the smithy object's +0x2d50; the list object keeps a pointer to it at +0x50.
const LIST_BLOCK: u32 = 0x2d50;
/// Called after the shop list's update (`0x58b908`, every shop's `cUIOFacilityShopMenu`), which sets the header
/// (pane 5, text 1) from a message table by the block's +0xd each frame. On WishFinder's page it reads the wishlist's
/// name.
pub fn shop_list(list: u32) {
    let Some(window) = memory::word(list + 0x50).and_then(|block| block.checked_sub(LIST_BLOCK)) else {
        return;
    };
    // Other shops' lists share the update, so only the smithy's is touched.
    if memory::word(window) == Some(base() + SMITHY_VTABLE) && byte(window + 4) == Some(PAGE_STATE) {
        call4(0x56ea08, list, 5, 1, words().guide[0].as_ptr() as u32);
    }
}
/// Called before the smithy's update, which copies the same pad word into +0x6c.
pub fn smithy(this: u32) {
    // The node goes out first: under KatSmithy `our_screen` is false on the weapon list, and that
    // is exactly the screen the bridge needs. It costs three reads on every other screen.
    let ours = memory::word(this) == Some(base() + SMITHY_VTABLE);
    let state = memory::word(this + 4);
    if ours {
        if let Some(state) = state {
            node(this, state);
        }
    }
    let Some(pad) = cell(PAD_CELL) else {
        return;
    };
    if memory::word(pad + PAD_PRESSED).unwrap_or(0) & R3 == 0 || !ours {
        return;
    }
    let Some(state) = state else {
        return;
    };
    let Some(kind) = r3_list(this, state) else {
        return;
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
        if item != 0 && item as u32 <= item_max() && count != 0 {
            *slot = Material { item, count };
            any = true;
        }
    }
    let was_listed = listed(row.key);
    // A step a chain target needs stays until the target goes or the step is made.
    if !any || (!was_listed && KEY_COUNT.load(Ordering::Acquire) as usize >= MAX_ENTRIES) || protected(row.key) {
        sound(SOUND_DENY);
        return;
    }
    let name = if row.kind == KIND_DECORATION {
        item_name(row.number)
    } else if row.kind == KIND_KINSECT {
        kinsect_name(row.number)
    } else {
        equipment_name(row.category, row.number, row.level)
    };
    let entry = Entry {
        key: row.key,
        owner: OWN,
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
/// Called after the smithy's update. A row of the visible list on the list gets a
/// pin, and any other row loses one. Row checks are syscalls, so this does the full
/// pass when the page or list changes and every few frames, which also covers a newly
/// opened menu showing the same page.
pub fn smithy_pins(this: u32) {
    if memory::word(this) != Some(base() + SMITHY_VTABLE) || KEY_COUNT.load(Ordering::Acquire) == 0
        && SMITHY_SIGNATURE.load(Ordering::Relaxed) == 0
    {
        return;
    }
    let Some(state) = byte(this + 4) else {
        return;
    };
    let kind = match state {
        3 => Some(KIND_CRAFT),
        5 => Some(KIND_DECORATION),
        // A kinsect's rows only on its level-up list (sub-states 0x19, 0): its other screens (jelly feeding) keep
        // rows the list wrote, which are not what they show.
        7 if kinsect_screen(this) => memory::word(this + 4).filter(|s| s >> 8 & 0xffff == 0x19).map(|_| KIND_KINSECT),
        7 => Some(KIND_UPGRADE),
        _ => None,
    }
    .filter(|_| our_screen(this, state));
    let mut keys = [0u32; ROWS_ON_PAGE as usize];
    // A signature of what the list shows; zero bytes stand for "not a list screen".
    let mut signature = GENERATION.load(Ordering::Acquire).wrapping_mul(31).wrapping_add(state as u32);
    if let Some(kind) = kind {
        for (index, slot) in keys.iter_mut().enumerate() {
            if let Some(row) = selected(this, kind, index as u8) {
                *slot = row.key;
                signature = signature.rotate_left(5) ^ row.key;
            }
        }
    }
    let calls = SMITHY_CALLS.fetch_add(1, Ordering::Relaxed);
    if SMITHY_SIGNATURE.swap(signature.max(1), Ordering::Relaxed) == signature.max(1)
        && calls % SMITHY_FULL_PASS != 0
    {
        return;
    }
    let Some(menu) = memory::word(this + 0x34)
        .and_then(|objects| memory::word(objects.checked_add(MENU_SLOT * 4)?))
        .filter(|&menu| menu != 0)
    else {
        return;
    };
    let Some(rows) = gui::smithy_rows(menu) else {
        error(1);
        return;
    };
    let color = COLORS[wishfinder_core::quests::GUARANTEED].load(Ordering::Relaxed);
    for (row, key) in rows.rows.into_iter().zip(keys) {
        let Some(row) = row else {
            error(64);
            continue;
        };
        if key != 0 && listed(key) {
            if row.show(rows.texture, color, gui::SMITHY_PIN).is_err() {
                error(16);
            }
        } else {
            row.hide();
        }
    }
}
/// Called just before the game takes the materials for the confirmed row at +0x44.
pub fn finished(this: u32, decoration: bool) {
    let Some(state) = byte(this + 4) else {
        return;
    };
    // A craft from WishFinder's page reports the key it was started for.
    if state == PAGE_STATE {
        let key = PAGE_CRAFTING.load(Ordering::Relaxed);
        if key != 0 && listed(key) {
            FINISHED.push(key);
        }
        return;
    }
    let kind = match (decoration, state) {
        (true, 5) => KIND_DECORATION,
        // Inside the weapon upgrade (`0x70301c` calls this pay step at `0x7035d0`) the screen
        // describes the upgrade only on Upgrade Equipment; KatSmithy upgrades with the Forge list up,
        // so its row would name a craft. `upgraded` reports those from the box record.
        (false, 3) if !UPGRADING.load(Ordering::Relaxed) => KIND_CRAFT,
        // The kinsect level-up pays here too (`0x70301c` with +0x4a 1); its row is the kinsect's.
        (false, 7) if kinsect_screen(this) => KIND_KINSECT,
        (false, 7) => KIND_UPGRADE,
        _ => return,
    };
    let Some(index) = byte(this + 0x44) else {
        return;
    };
    let Some(row) = selected(this, kind, index) else {
        return;
    };
    if listed(row.key) {
        FINISHED.push(row.key);
    }
    // An upgrade also clears the kind 0 twin at the same row level: a shortcut craft of that level
    // reports it, and lists saved by an older WishFinder keyed every weapon step kind 0.
    let craft = key(KIND_CRAFT, row.category, row.number, row.level);
    if kind == KIND_UPGRADE && weapon_category(row.category as u32) && listed(craft) {
        FINISHED.push(craft);
    }
}

/// Set while the weapon upgrade `0x70301c` runs, for `finished`.
pub static UPGRADING: AtomicBool = AtomicBool::new(false);
/// The equipment box `sEquipBox` (its GOT word `0x1839394` names this cell).
const EQUIP_BOX_CELL: u32 = 0x1856fe8;
/// The box record the weapon upgrade `0x70301c` works on, as it picks it: index
/// `+0x20c0 (u16) * +0x20be * +0x20bf + (+0x20be * +0x20bd + +0x20bc) & 0xff`, low 16 bits, through
/// the getter `0x143894(box, 0, index)`. Returns the record and its u16 +4 (type bits 0..4, level
/// from 0 in bits 5..9) and +6 (number).
pub fn upgrade_record(this: u32) -> Option<(u32, u16, u16)> {
    let at = |offset: u32| byte(this + offset).map(u32::from);
    let (bc, bd, be, bf) = (at(0x20bc)?, at(0x20bd)?, at(0x20be)?, at(0x20bf)?);
    let c0 = memory::half(this + 0x20c0)? as u32;
    let index = (c0 * be * bf + ((be * bd + bc) & 0xff)) & 0xffff;
    let record = call4(0x143894, cell(EQUIP_BOX_CELL)?, 0, index, 0);
    if record == 0 {
        return None;
    }
    Some((record, memory::half(record + 4)?, memory::half(record + 6)?))
}
/// After the weapon upgrade: when the record it picked changed, the upgrade made that type,
/// number and level, so its kind 1 key (and a weapon's kind 0 twin at that level, as `finished`
/// clears) is done, whichever screen called it.
pub fn upgraded(before: Option<(u32, u16, u16)>) {
    let Some((record, was, was_number)) = before else {
        return;
    };
    let (Some(now), Some(number)) = (memory::half(record + 4), memory::half(record + 6)) else {
        return;
    };
    // Type bits 0..4 and level bits 5..9 only: the game's record copy keeps bit 15 apart from them.
    let category = now & 0x1f;
    if (now & 0x3ff, number) == (was & 0x3ff, was_number) || !(1..=23).contains(&category) {
        return;
    }
    let level = (now >> 5 & 0x1f) as u8;
    let upgrade = key(KIND_UPGRADE, category, number, level);
    let craft = key(KIND_CRAFT, category, number, level);
    if listed(upgrade) {
        FINISHED.push(upgrade);
    }
    if weapon_category(category as u32) && listed(craft) {
        FINISHED.push(craft);
    }
}

/// Pouch plus box per needed item, the same sum as the native "enough" test at
/// main+0x54ff2c. Both native counters only read their arrays. Called from
/// forge_onUpdate, so it does nothing until the item singletons exist.
pub fn refresh_owned() {
    let (Some(pouch), Some(storage)) = (cell(POUCH_CELL), cell(BOX_CELL)) else {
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
        // The plain `add` main+0x54ff64 does; a saturating add would emit QADD, which Ryubing cannot run.
        let owned =
            unsafe { in_pouch(pouch, item) }.wrapping_add(unsafe { in_box(storage, item) });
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
}
fn wanted(item: u16) -> bool {
    bit_index(item).is_some_and(|(word, bit)| SHORT[word].load(Ordering::Relaxed) & bit != 0)
}
/// Runs after the normal counter row builder, which the counter's update (vtable slot
/// 0x24, main+0x6e243c) reaches every frame through main+0x54d030. A quest with nothing
/// to show hides the pin that the reused row may still carry from another quest.
pub fn rows(ui: u32, quests: u32) {
    let table = TABLE.load(Ordering::Acquire);
    if table.is_null() {
        return;
    }
    let Some(rows) = gui::quest_rows(ui) else {
        error(1);
        return;
    };
    // SAFETY: the table is leaked at publication and never changes.
    let table = unsafe { &*table };
    let enabled = ENABLED.load(Ordering::Relaxed);
    let step = STEP.load(Ordering::Relaxed);
    for (i, row) in rows.rows.into_iter().enumerate() {
        let Some(row) = row else {
            error(64);
            continue;
        };
        let source = memory::word(quests.wrapping_add(i as u32 * 4))
            .filter(|&data| data != 0 && memory::readable(data, 0x110))
            .and_then(|data| memory::word(data + 8))
            .and_then(|id| cycle(&table.best_by_shape(id, enabled, wanted), step));
        match source {
            Some(source) => {
                let color = COLORS[source].load(Ordering::Relaxed);
                if row.show(rows.texture, color, gui::QUEST_ICONS[shape(source)]).is_err() {
                    error(16);
                }
            }
            None => row.hide(),
        }
    }
}

// The counter's rank and star pages (`work/wishfinder/COUNTER_PAGES.md`). A row stands for every quest
// the game would list under it: only quests that pass the game's own availability test `0x54af8c`
// (progression script, special encounter bits) count, so a quest whose chain has not started never
// marks a row, and a rank row the game shows locked is never marked.
const SELECTOR_CELL: u32 = 0x188ae38;
const CLEAR_CELL: u32 = 0x1897f78; // `0x523da4([cell] + 0x42c, quest)`: cleared
/// Star slot -> quest list, `u8[14]` (slot + 1).
const SLOT_LISTS: u32 = 0x1650a2f;
/// Per star code `{s8 first slot, s8 last slot, special row, special row}` (`0x78484c`, `0x783b48`).
const STAR_CODES: u32 = 0x162cdc5;
/// Star code -> urgent pool index (`0x783b48`).
const URGENT_POOLS: u32 = 0x1650aa0;
const LIST_GET: u32 = 0x3bc96c; // (selector, list) -> u32 quest IDs, at most 99
const LIST_COUNT: u32 = 0x3bc9f8; // (selector, list) -> u16 count
const AVAILABLE: u32 = 0x54af8c; // (quest, category, info) -> 1 when the counter would list it
const RANK_STARS: u32 = 0x78484c; // (counter, star code, u8 rows[8]) -> star slots written
const HUB: u32 = 0x508924; // (_, 2) -> 1 at the hub and pub counters, as the rank confirm `0x7838c0` asks
const PAGE_RANK: u8 = 1;
const PAGE_STARS: u8 = 2;
// Rank row labels (`info+0x1171+row`), as the rank confirm `0x7838c0` switches on them.
const LABEL_LOW: u8 = 0;
const LABEL_HIGH: u8 = 1;
const LABEL_G: u8 = 2;
const LABEL_PERMIT: u8 = 3;
const LABEL_HUNT: u8 = 5;
/// The update count, so a page left and opened again (after a quest, say) is worked out afresh.
pub static UPDATES: AtomicU32 = AtomicU32::new(0);
static PAGE_SEEN: AtomicU32 = AtomicU32::new(0);
static PAGE_KEY: AtomicU32 = AtomicU32::new(0);
/// Per row, `quests::source_mask` of every source its quests have.
static PAGE_SOURCES: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];
/// The downloaded event quests, read from the game's save file by `forge_onUpdate` when a counter page
/// opens (`config::read_event_quests`), because the game loads them only when an Event row is opened.
pub static EVENT_QUESTS: [AtomicU32; wishfinder_core::quests::EVENT_SLOTS] =
    [const { AtomicU32::new(0) }; wishfinder_core::quests::EVENT_SLOTS];
pub static EVENT_COUNT: AtomicU32 = AtomicU32::new(0);
/// Bumped after each read, so the pages are worked out again with the new quests.
pub static EVENT_GENERATION: AtomicU32 = AtomicU32::new(0);
pub static EVENT_WANTED: AtomicBool = AtomicBool::new(false);

/// Runs after the counter's list draw `0x782af8` (`uUIQuestCounter`, reached each update from
/// `0x781e34`). Page byte `counter+0x3c`: 1 the rank page, 2..4 the star page.
pub fn list_pages(counter: u32) {
    let table = TABLE.load(Ordering::Acquire);
    let Some(kind) = byte(counter + 0x3c) else {
        return;
    };
    let page = match kind {
        1 => PAGE_RANK,
        2..=4 => PAGE_STARS,
        _ => return,
    };
    if table.is_null() {
        return;
    }
    // SAFETY: the table is leaked at publication and never changes.
    let table = unsafe { &*table };
    let ui = call2(0x65cb3c, counter, 2);
    if ui == 0 {
        return;
    }
    let info = counter + 0x3c;
    let mut rows = [0xffu8; 8];
    let mut flags = [0u8; 8];
    if page == PAGE_RANK {
        for i in 0..5 {
            rows[i] = byte(info + 0x1171 + i as u32).unwrap_or(6);
            flags[i] = byte(info + 0x116c + i as u32).unwrap_or(0);
        }
    } else {
        for (i, row) in rows.iter_mut().enumerate() {
            *row = byte(info + 0x61 + i as u32).unwrap_or(0xff);
        }
    }
    let code = byte(info + 0x59).unwrap_or(0xff);
    let enabled = ENABLED.load(Ordering::Relaxed);
    // What the marks depend on: the page, its rows, the sources switched on and the short items.
    let mut key = 0x811c_9dc5u32;
    let mut mix = |value: u32| key = (key ^ value).wrapping_mul(0x0100_0193);
    for value in [page as u32, code as u32, enabled, counter, EVENT_GENERATION.load(Ordering::Acquire)] {
        mix(value);
    }
    for (&row, &flag) in rows.iter().zip(&flags) {
        mix(row as u32 | (flag as u32) << 8);
    }
    for word in &SHORT {
        mix(word.load(Ordering::Relaxed));
    }
    let now = UPDATES.load(Ordering::Relaxed);
    let fresh = now.wrapping_sub(PAGE_SEEN.swap(now, Ordering::Relaxed)) > 2;
    if fresh {
        EVENT_WANTED.store(true, Ordering::Release);
    }
    if PAGE_KEY.swap(key, Ordering::Relaxed) != key || fresh {
        work_out_page(&Page { table, counter, enabled }, page, code, &rows, &flags);
    }
    let Some(shown) = gui::list_rows(ui) else {
        error(1);
        return;
    };
    let step = STEP.load(Ordering::Relaxed);
    for (row, sources) in shown.rows.into_iter().zip(&PAGE_SOURCES) {
        let Some(row) = row else {
            error(64);
            continue;
        };
        match cycle_sources(sources.load(Ordering::Relaxed), step) {
            Some(source) => {
                let color = COLORS[source].load(Ordering::Relaxed);
                if row.show(shown.texture, color, gui::QUEST_ICONS[shape(source)]).is_err() {
                    error(16);
                }
            }
            None => row.hide(),
        }
    }
}
struct Page<'a> {
    table: &'a Table<'a>,
    counter: u32,
    enabled: u32,
}
impl Page<'_> {
    /// Adds a quest's sources to `found` (`quests::source_mask`). `check`: the counter's availability
    /// test; off for quests the game lists without it.
    fn quest(&self, quest: u32, check: bool, found: &mut u32) {
        if quest != 0 && (!check || call4(AVAILABLE, quest, 0xff, 0, 0) & 0xff == 1) {
            *found |= source_mask(&self.table.best_by_shape(quest, self.enabled, wanted));
        }
    }
    fn ids(&self, at: u32, count: u32, check: bool, found: &mut u32) {
        if count > 99 || !memory::readable(at, count as usize * 4) {
            return;
        }
        for i in 0..count {
            self.quest(memory::word(at + i * 4).unwrap_or(0), check, found);
        }
    }
    fn list(&self, list: u32, found: &mut u32) {
        let Some(selector) = cell(SELECTOR_CELL) else {
            return;
        };
        let quests = call2(LIST_GET, selector, list);
        if quests != 0 {
            self.ids(quests, call2(LIST_COUNT, selector, list) & 0xffff, true, found);
        }
    }
    /// A star code's urgent pool as `0x783b48` fills the star page's row 16: available and not cleared.
    fn urgent(&self, code: u8, found: &mut u32) {
        let (Some(selector), Some(clear)) = (cell(SELECTOR_CELL), cell(CLEAR_CELL)) else {
            return;
        };
        let Some(pool) = (code <= 4).then(|| memory::word(base() + URGENT_POOLS + code as u32 * 4)).flatten() else {
            return;
        };
        let count = memory::half(selector + 424 + pool * 2).unwrap_or(0) as u32;
        for i in 0..count.min(16) {
            let quest = memory::word(selector + 104 + pool * 64 + i * 4).unwrap_or(0);
            if quest != 0 && call2(0x523da4, clear + 0x42c, quest) & 0xff == 0 {
                self.quest(quest, true, found);
            }
        }
    }
    /// A rank's Event row: the downloaded event quests on that code's row (`quests::event_on`). The game
    /// fills its lists 15..17 only when the row is opened (`0x54dcac`, `0x3bc234`), so they come from the
    /// save file's copy (`EVENT_QUESTS`); event quests skip the availability test, as the game's does.
    fn event(&self, code: u8, found: &mut u32) {
        let count = (EVENT_COUNT.load(Ordering::Acquire) as usize).min(EVENT_QUESTS.len());
        for quest in EVENT_QUESTS[..count].iter().map(|q| q.load(Ordering::Relaxed)) {
            if event_on(quest, code) {
                self.quest(quest, false, found);
            }
        }
    }
    /// One star page row, by its byte, as the page filler `0x54b994` opens it.
    fn star_row(&self, code: u8, row: u8, found: &mut u32) {
        match row {
            0..=13 => self.list(u32::from(byte(base() + SLOT_LISTS + row as u32).unwrap_or(row + 1)), found),
            15 => self.event(code, found),
            16 => self.urgent(code, found),
            19 => self.list(0x17, found),
            _ => {}
        }
    }
    /// Everything a star code's page holds: the stars the game shows, then its special rows.
    fn stars(&self, code: u8, found: &mut u32) {
        let mut slots = [0xffu8; 8];
        let n = (call4(RANK_STARS, self.counter, code as u32, slots.as_mut_ptr() as u32, 0) as i8).clamp(0, 8) as usize;
        let specials = [byte(base() + STAR_CODES + code as u32 * 4 + 2), byte(base() + STAR_CODES + code as u32 * 4 + 3)];
        for row in slots[..n].iter().copied().chain(specials.into_iter().flatten().filter(|&r| r == 15 || r == 16)) {
            self.star_row(code, row, found);
        }
    }
    /// A rank row: what its page would hold. Locked rows (flag 0) and Training stay unmarked.
    fn rank_row(&self, label: u8, flag: u8, found: &mut u32) {
        if flag == 0 {
            return;
        }
        let hub = call2(HUB, 0, 2) & 0xff == 1;
        match label {
            LABEL_LOW => self.stars(if hub { 1 } else { 0 }, found),
            LABEL_HIGH => self.stars(if hub { 3 } else { 2 }, found),
            LABEL_G => self.stars(4, found),
            LABEL_PERMIT => {
                // 18 Special Permit groups of up to 16 quests: `[selector+0x1b4] + 64 * i`, counts at +440.
                let Some(selector) = cell(SELECTOR_CELL) else {
                    return;
                };
                for i in 0..18 {
                    let count = memory::half(selector + 440 + i * 2).unwrap_or(0) as u32;
                    let at = call2(0x3bc9e0, selector, i);
                    if at != 0 {
                        self.ids(at, count.min(16), true, found);
                    }
                }
            }
            LABEL_HUNT => self.list(0x17, found),
            _ => {}
        }
    }
}
fn work_out_page(page: &Page, kind: u8, code: u8, rows: &[u8; 8], flags: &[u8; 8]) {
    for (i, (&row, sources)) in rows.iter().zip(&PAGE_SOURCES).enumerate() {
        let mut found = 0;
        if kind == PAGE_RANK {
            if i < 5 {
                page.rank_row(row, flags[i], &mut found);
            }
        } else if row != 0xff {
            page.star_row(code, row, &mut found);
        }
        sources.store(found, Ordering::Relaxed);
    }
}

// Hunter's Notes: a seventh submenu row and the page it opens. `work/wishfinder/PLAN.md` has the
// static research; the field names below come from the start menu's own code.
const LOBBY_MENU_VTABLE: u32 = 0x177e424;
const QUEST_MENU_VTABLE: u32 = 0x177aeb8;
const NOTES: u32 = 5; // top menu index (+0x4c) of Hunter's Notes
const NOTES_ROW: u32 = 6; // after the game's six rows
const B: u32 = 0x4000;

/// The page's words in the game's language: the session's language byte (+0xa5 of the object behind
/// `SESSION_CELL`), as `cQuestData::getMessage` 0x37a2e4 reads it: 2 French, 3 Spanish, 4 German,
/// 5 Italian, 7 Traditional Chinese, 8 Simplified Chinese, anything else English. Game text is UTF-8.
/// The translations are WishFinder's own (`lang/lang_<code>.txt`); the Chinese use the game's word for decorations.
struct Words {
    label: &'static str,
    titles: [&'static str; 2],
    help: [&'static str; 2],
    remove: &'static str,
    /// The start menu's help line for the WishFinder row.
    row_help: &'static str,
    /// The page's button guide labels for L (the entries) and R (the materials), kept short for the guide.
    guide: [&'static str; 2],
    /// The arrival popup's line around an entry's red name, as (before, after). One wording for every entry: an
    /// upgrade is named by the level it reaches, so it reads as making that level (the tester's choice).
    notice: (&'static str, &'static str),
    /// The smithy's button guide label for the right stick, worded like the game's own "Weapon on/off" (`buttonName` 84).
    toggle: &'static str,
    /// The help line for WishFinder's row on the smithy's top menu.
    smithy_help: &'static str,
}
/// The compiled fallback, until the language file is read or when it cannot be.
const ENGLISH: Words = Words {
    label: "Wishlist\0",
    titles: ["Wishlist\0", "Wishlist Materials\0"],
    help: [
        "The equipment and decorations you want to craft.\r\nGrey means you can't craft it yet.\0",
        "The materials your wishlist needs and how many you own.\r\nA red number means you need more.\0",
    ],
    remove: "Remove\0",
    row_help: "View your wishlist and the materials it needs.\0",
    toggle: "Toggle Wishlist\0",
    guide: ["Wishlist\0", "Material\0"],
    notice: ("", " is ready to craft."),
    smithy_help: "Craft the equipment and decorations on your wishlist.\0",
};
/// The words from the game language's text file (`settings::load_language`), leaked for the process once read.
static LOADED_WORDS: AtomicPtr<Words> = AtomicPtr::new(core::ptr::null_mut());
/// Every set published this session, never freed: the game's UI may still point at an earlier set's text after a
/// language change, and `ours`-style checks recognise WishFinder's text by its address.
static PUBLISHED: [AtomicPtr<Words>; 8] = [const { AtomicPtr::new(core::ptr::null_mut()) }; 8];
fn words() -> &'static Words {
    // SAFETY: published once built and never freed.
    unsafe { LOADED_WORDS.load(Ordering::Acquire).as_ref() }.unwrap_or(&ENGLISH)
}
/// The compiled English and every published set.
fn all_words() -> impl Iterator<Item = &'static Words> {
    // SAFETY: as `words`.
    core::iter::once(&ENGLISH).chain(PUBLISHED.iter().filter_map(|p| unsafe { p.load(Ordering::Acquire).as_ref() }))
}
/// A file value as the game reads it: `\n` as the game's `\r\n`, NUL-terminated, leaked.
fn game_text(value: &str) -> &'static str {
    let mut owned = alloc::string::String::with_capacity(value.len() + 8);
    for (i, part) in value.split('\n').enumerate() {
        if i > 0 {
            owned.push_str("\r\n");
        }
        owned.push_str(part);
    }
    owned.push('\0');
    alloc::boxed::Box::leak(owned.into_boxed_str())
}
/// Publish the in-game words from a parsed language file; a key it lacks keeps the English.
pub fn publish_words(text: &wishfinder_core::lang::Text) {
    let get = |key: &str, english: &'static str| text.get(key).map_or(english, game_text);
    let plain = |value: &str| -> &'static str { alloc::boxed::Box::leak(alloc::string::String::from(value).into_boxed_str()) };
    // The popup's line is one template around `{name}`; its parts go into the line unterminated.
    let notice = text
        .get("popup.line")
        .and_then(|line| line.split_once("{name}"))
        .map_or(ENGLISH.notice, |(before, after)| (plain(before), plain(after)));
    let words = Words {
        label: get("notes.row", ENGLISH.label),
        titles: [get("notes.title", ENGLISH.titles[0]), get("notes.title_materials", ENGLISH.titles[1])],
        help: [get("notes.help", ENGLISH.help[0]), get("notes.help_materials", ENGLISH.help[1])],
        remove: get("notes.remove", ENGLISH.remove),
        row_help: get("notes.row_help", ENGLISH.row_help),
        guide: [get("guide.entries", ENGLISH.guide[0]), get("guide.materials", ENGLISH.guide[1])],
        notice,
        toggle: get("smithy.toggle", ENGLISH.toggle),
        smithy_help: get("smithy.row_help", ENGLISH.smithy_help),
    };
    let words = alloc::boxed::Box::into_raw(alloc::boxed::Box::new(words));
    // shortcut: past eight language changes in one session the oldest set stops being recognised; a session changes
    // language at most once in play.
    if let Some(slot) = PUBLISHED.iter().find(|p| p.load(Ordering::Relaxed).is_null()) {
        slot.store(words, Ordering::Release);
    }
    LOADED_WORDS.store(words, Ordering::Release);
}
/// The game's language as an index into `lang::CODES`: 0 English, 1 French, 2 Spanish, 3 German, 4 Italian,
/// 5 Traditional Chinese, 6 Simplified Chinese, 7 Korean (English with `KOREAN` set); English while the session
/// cannot be read.
pub fn language() -> usize {
    session_language().unwrap_or(0)
}
/// Set by `settings::load_language` when the game's English text is a Korean patch's (`imitation::korean`): the
/// patch replaces the English files, so the session byte still says English.
pub static KOREAN: AtomicBool = AtomicBool::new(false);
/// The same, None until the session object can be read.
pub fn session_language() -> Option<usize> {
    let language = cell(SESSION_CELL).and_then(memory::word).and_then(|session| byte(session.checked_add(0xa5)?))?;
    Some(match Some(language) {
        Some(2) => 1,
        Some(3) => 2,
        Some(4) => 3,
        Some(5) => 4,
        Some(7) => 5,
        Some(8) => 6,
        _ if KOREAN.load(Ordering::Relaxed) => wishfinder_core::lang::KOREAN,
        _ => 0,
    })
}
fn notes_menu(this: u32) -> bool {
    let vtable = memory::word(this).map(|v| v.wrapping_sub(base()));
    matches!(vtable, Some(LOBBY_MENU_VTABLE | QUEST_MENU_VTABLE)) && memory::word(this + 0x4c) == Some(NOTES)
}
fn write_byte(address: u32, value: u8) -> bool {
    memory::writable(address, 1) && {
        unsafe { core::ptr::write_volatile(address as *mut u8, value) };
        true
    }
}
fn write_half(address: u32, value: u16) -> bool {
    address & 1 == 0
        && memory::writable(address, 2)
        && {
            unsafe { core::ptr::write_volatile(address as *mut u16, value) };
            true
        }
}
fn write_word(address: u32, value: u32) -> bool {
    address & 3 == 0
        && memory::writable(address, 4)
        && {
            unsafe { core::ptr::write_volatile(address as *mut u32, value) };
            true
        }
}
/// The row entry WishFinder owns, when this menu shows it: the rows array at +0xb0 holds 8-byte
/// {u8 enabled, u32 text at +4} entries and WishFinder's text pointer is its own label.
fn notes_entry(this: u32) -> Option<u32> {
    let rows = memory::word(this + 0xb0).filter(|&r| r != 0)?;
    let entry = rows + NOTES_ROW * 8;
    let text = memory::word(entry + 4)?;
    all_words().any(|w| w.label.as_ptr() as u32 == text).then_some(entry)
}
/// After slot 0x9c filled the rows. The fill first copies one default entry over all seven, so in
/// six-row mode rows 5 and 6 differ; the in-quest tutorial mode writes only two rows. The help
/// reader 0x66fd7c indexes the help array by the cursor row with no bound and the array's
/// allocation is unread, so the row needs both arrays to hold seven.
pub fn notes_fill(this: u32) {
    if !notes_menu(this) {
        return;
    }
    let (Some(rows), Some(count), Some(help), Some(helps)) = (
        memory::word(this + 0xb0),
        memory::word(this + 0xb4),
        memory::word(this + 0xc8),
        memory::word(this + 0xcc),
    ) else {
        return;
    };
    if rows == 0 || help == 0 || count <= NOTES_ROW || helps <= NOTES_ROW {
        return;
    }
    let row = rows + NOTES_ROW * 8;
    let (Some(fifth), Some(default)) = (memory::word(rows + 5 * 8 + 4), memory::word(row + 4)) else {
        return;
    };
    if fifth == default {
        return;
    }
    // Help entry +4 = 0xff is the reader's "no help line" (`cmp r1,#255; bxeq lr`).
    let _ = write_byte(row, 1)
        && write_word(row + 4, words().label.as_ptr() as u32)
        && write_byte(help + NOTES_ROW * 12 + 4, 0xff);
}
/// After slot 0xb0 sized the submenu cursor (+0xfc) for a top index: six rows become seven when
/// the fill added WishFinder's, through the same setter the game calls, 0x670098(menu, rows, 1).
pub fn notes_count(this: u32, index: u32) {
    if index != NOTES || !notes_menu(this) || memory::half(this + 0xfc + 0x14) != Some(NOTES_ROW as u16) {
        return;
    }
    let (Some(count), Some(helps)) = (memory::word(this + 0xb4), memory::word(this + 0xcc)) else {
        return;
    };
    if count <= NOTES_ROW || helps <= NOTES_ROW {
        return;
    }
    let size: unsafe extern "C" fn(u32, u32, u32) = unsafe { core::mem::transmute((base() + 0x670098) as usize) };
    unsafe { size(this, NOTES_ROW + 1, 1) };
}
/// The help bar's text: CommonMsg 14 is "%s", formatted with WishFinder's line, as 0x65e67c does.
fn help_line(text: &'static str) {
    let help: unsafe extern "C" fn(u32, u32, u32, u32, u32, u32, u32) =
        unsafe { core::mem::transmute((base() + 0x65e5bc) as usize) };
    unsafe { help(4, 0, 1, 14, 0, 1, text.as_ptr() as u32) };
}
/// The button guide (bottom right) is UI object 5 of the manager behind `GUIDE_CELL`, reached as every
/// guide wrapper (`0x65e794`, `0x65e8cc`) reaches it: `0x65cb3c(0x55d2b4(*cell, 0), 5)`. Besides the per-button
/// labels of its preset it has four extra entries at +0x228, {s32 icon, char* label}, icon -1 for a free one;
/// the icon is a `buttonName` message id (table 18), whose text is the glyph. `0x65e8cc(icon, label)` adds an
/// entry in the first free one (`0x644c34`, none when all four are taken) and re-lays the guide out; a preset
/// change (`0x643814`) clears all four. The game has no call that drops one entry: `0x6437d8` drops all four.
const GUIDE_CELL: u32 = 0x1899458;
const GUIDE_OBJECT: u32 = 5;
const GUIDE_EXTRAS: u32 = 0x228;
const GUIDE_FREE: u32 = u32::MAX;
const ICON_L: u32 = 4;
const ICON_R: u32 = 5;
const ICON_ZL: u32 = 128;
const ICON_ZR: u32 = 129;
const ICON_R3: u32 = 131; // `<ICON ANALOG_RB>`, the right stick's click
fn guide() -> Option<u32> {
    let manager = call2(0x55d2b4, cell(GUIDE_CELL)?, 0);
    (manager != 0).then(|| call2(0x65cb3c, manager, GUIDE_OBJECT)).filter(|&g| g != 0)
}
fn wishfinder_label(text: u32) -> bool {
    all_words().any(|w| [w.toggle, w.guide[0], w.guide[1]].iter().any(|l| l.as_ptr() as u32 == text))
}
/// Leaves exactly `want` ({icon, label}) among the guide's extra entries that carry a WishFinder label, adding
/// missing ones in order and leaving the game's own entries alone. An unwanted WishFinder entry is freed by hand
/// (no game call drops one) and the guide re-laid out with its own preset, as the wrappers do (`0x6439ec`).
fn guide_sync(want: &[(u32, &'static str)]) {
    let Some(guide) = guide() else {
        return;
    };
    let mut slots = [(GUIDE_FREE, 0u32); 4];
    for (i, slot) in slots.iter_mut().enumerate() {
        let at = guide + GUIDE_EXTRAS + i as u32 * 8;
        let (Some(icon), Some(text)) = (memory::word(at), memory::word(at + 4)) else {
            return;
        };
        *slot = (icon, text);
    }
    let wanted = |(icon, text): (u32, u32)| want.iter().any(|&(i, l)| i == icon && l.as_ptr() as u32 == text);
    let mut freed = false;
    for (i, slot) in slots.iter_mut().enumerate() {
        if slot.0 != GUIDE_FREE && wishfinder_label(slot.1) && !wanted(*slot) {
            let at = guide + GUIDE_EXTRAS + i as u32 * 8;
            if write_word(at, GUIDE_FREE) && write_word(at + 4, 0) {
                *slot = (GUIDE_FREE, 0);
                freed = true;
            }
        }
    }
    if freed {
        let (Some(preset), Some(flags)) = (memory::word(guide + 0x4c), memory::word(guide + 0x50)) else {
            return;
        };
        call4(0x6439ec, guide, preset, flags, 1);
    }
    for &(icon, label) in want {
        let text = label.as_ptr() as u32;
        if slots.contains(&(icon, text)) {
            continue;
        }
        let Some(free) = slots.iter_mut().find(|s| s.0 == GUIDE_FREE) else {
            return;
        };
        call2(0x65e8cc, icon, text);
        *free = (icon, text);
    }
}
/// The game's L/R setting (`0x65f858`, byte +0x446e of its options) swaps L and R for ZL and ZR, as the
/// pouch's L/R reads (`0x65f8c4`, `0x65f914`) and the start menu's own R label (`0x678214`) follow it.
fn shoulder_icons() -> (u32, u32) {
    if call1(0x65f858, 0) & 1 != 0 { (ICON_ZL, ICON_ZR) } else { (ICON_L, ICON_R) }
}
/// After the submenu's help reader 0x66fd7c (slot 0x8c, run at menu level 1 when the cursor moves):
/// it skips the row's help entry that the fill marked 0xff, so WishFinder writes its row's line. The
/// reader's index is cursor row +0x109 + page +0x10a x rows per page +0x10c.
pub fn notes_help(this: u32) {
    if !notes_menu(this) || memory::word(this + 0x48) != Some(1) || notes_entry(this).is_none() {
        return;
    }
    let (Some(row), Some(page), Some(per)) =
        (byte(this + 0x109), byte(this + 0x10a), memory::half(this + 0x10c))
    else {
        return;
    };
    if (page as u32 * per as u32 + row as u32) & 0xffff == NOTES_ROW {
        help_line(words().row_help);
    }
}
/// Before start menu slot 0x78, the open page's close: the menu's close-all (0x66ffb4, the (+) button)
/// runs it at level 3, and for Hunter's Notes it reaches only 0x678598, which knows the game's own pages.
/// The pouch page's close is 0x671a04, the controller close 0x188bec; WishFinder's page runs it for itself.
pub fn notes_close(this: u32) {
    let pouch = NOTES_POUCH.load(Ordering::Relaxed);
    if pouch == 0
        || !notes_menu(this)
        || memory::word(this + 0x48) != Some(3)
        || memory::word(this + 0x50) != Some(NOTES_ROW)
        || notes_entry(this).is_none()
    {
        return;
    }
    if NOTES_MENU_OPEN.load(Ordering::Relaxed) {
        side_menu(this, pouch, false);
    }
    call1(0x188bec, this + CONTROLLER);
    release(pouch);
}
/// The page shows the game's Item Pouch screen (start menu slot 4, `cUIOItemPouch`), opened with the
/// pouch page's own open step on the controller embedded at menu+0x220 and never stepped, so nothing
/// reads the pouch: WishFinder writes the eight rows. Field and function notes are in DEVELOPMENT.md.
const POUCH_SLOT: u32 = 4;
const CONTROLLER: u32 = 0x220;
const CONTROLLER_CURSOR: u32 = 0xc; // the screen's cursor: rows mode 1 (up/down), pages mode 3 (left/right)
const POUCH_ROWS: u32 = 0x62; // 8 x {u16 item, s16 count, u8, u8}
const POUCH_TITLE: u32 = 0xb8; // char* title, the game's own text when 0
const ROW_INSTANCES: u32 = 0x1770bb0; // the screen's 8 row instance ids
const ROW_NAME_PART: u32 = 2;
const ROW_COUNT_PART: u32 = 3;
// The palette indices 0x550388 picks for a usable row's count (row flag +0x66 set), as the game's fill
// sets it for a usable item; with the flag clear the row's name and count take the "disabled" colours.
const COLOUR_NORMAL: u32 = 0;
const COLOUR_RED: u32 = 3;
const DESCRIPTION: u32 = 0x9c; // the item description window; the fill shows it through slot 0x18
const DESCRIPTION_MODE: u32 = 2; // the mode the village pouch fill passes to 0x5ba1b4
/// A row's equipment as a `cFestaEquip` for the game's equipment icon setter `0x56ea38`, which reads
/// only +4 (type, level counted from 0 in bits 5..9), +6 (number) and +8 (variant, 0 for none).
#[repr(C, align(4))]
struct Gear([u8; 44]);
static mut ROW_GEAR: [Gear; 8] = [const { Gear([0; 44]) }; 8];
const ROWS_PER_PAGE: u32 = 8;
/// Which list the page shows: 0 entries, 1 materials. Game thread only (the runner and draw hooks).
static NOTES_LIST: AtomicU32 = AtomicU32::new(0);
/// The pouch screen object while WishFinder owns it, else 0.
static NOTES_POUCH: AtomicU32 = AtomicU32::new(0);
/// Row names handed to the screen's text setter, NUL-terminated.
static mut ROW_NAMES: [[u8; ROW_NAME_BYTES]; 8] = [[0; ROW_NAME_BYTES]; 8];
/// "[U] " + name + " lv15" + NUL.
const ROW_NAME_BYTES: usize = wishfinder_core::store::NAME_BYTES + 12;
/// Per row: item (0 none), count shown, count needed (0 for no colour rule).
static ROW_ITEMS: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];
/// Per row on the entries list: its key (0 for none).
static ROW_KEYS: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];

fn call0(offset: u32) -> u32 {
    let f: unsafe extern "C" fn() -> u32 = unsafe { core::mem::transmute((base() + offset) as usize) };
    unsafe { f() }
}
fn call1(offset: u32, a: u32) -> u32 {
    let f: unsafe extern "C" fn(u32) -> u32 = unsafe { core::mem::transmute((base() + offset) as usize) };
    unsafe { f(a) }
}
fn call2(offset: u32, a: u32, b: u32) -> u32 {
    let f: unsafe extern "C" fn(u32, u32) -> u32 = unsafe { core::mem::transmute((base() + offset) as usize) };
    unsafe { f(a, b) }
}
fn call4(offset: u32, a: u32, b: u32, c: u32, d: u32) -> u32 {
    let f: unsafe extern "C" fn(u32, u32, u32, u32) -> u32 = unsafe { core::mem::transmute((base() + offset) as usize) };
    unsafe { f(a, b, c, d) }
}
fn row_instance(row: u32) -> Option<u32> {
    memory::word(base() + ROW_INSTANCES + row * 4)
}
/// Pouch plus box, the same sum as `refresh_owned`.
fn owned(item: u16) -> u32 {
    let (Some(pouch), Some(storage)) = (cell(POUCH_CELL), cell(BOX_CELL)) else {
        return 0;
    };
    let total = (call2(0x19c21c, pouch, item as u32) as i32).wrapping_add(call2(0x199048, storage, item as u32) as i32);
    total.max(0) as u32
}
/// Whether entry `i` can be made now: pouch plus box covers its materials together with those of every
/// listed step its chain has to make first (a chain's later step is made after its earlier ones).
fn craftable(i: usize) -> bool {
    let before = (KEY_BEFORE[i][1].load(Ordering::Relaxed) as u64) << 32 | KEY_BEFORE[i][0].load(Ordering::Relaxed) as u64;
    let mut totals = [(0u16, 0u32); MAX_ENTRIES * 4];
    let mut used = 0;
    for j in (0..MAX_ENTRIES).filter(|&j| j == i || before >> j & 1 != 0) {
        for m in &KEY_ITEMS[j] {
            let m = m.load(Ordering::Relaxed);
            let (item, count) = ((m >> 8) as u16, m & 0xff);
            if item == 0 || count == 0 {
                continue;
            }
            match totals[..used].iter().position(|t| t.0 == item) {
                Some(at) => totals[at].1 += count,
                None if used < totals.len() => {
                    totals[used] = (item, count);
                    used += 1;
                }
                None => {}
            }
        }
    }
    totals[..used].iter().all(|&(item, count)| owned(item) >= count)
}
/// Row `i` of the current list: its item for the icon (0 for equipment, which has no item icon), the
/// count shown, the count needed (0: no colour rule) and its name.
fn list_row(list: u32, i: usize) -> Option<(u16, u32, u32, [u8; wishfinder_core::store::NAME_BYTES])> {
    if list == 1 {
        let count = (NEED_COUNT.load(Ordering::Acquire) as usize).min(MAX_NEEDS);
        if i >= count {
            return None;
        }
        let need = NEEDS[i].load(Ordering::Relaxed);
        let item = (need >> 16) as u16;
        return Some((item, owned(item), need & 0xffff, item_name(item).unwrap_or([0; wishfinder_core::store::NAME_BYTES])));
    }
    let count = (KEY_COUNT.load(Ordering::Acquire) as usize).min(MAX_ENTRIES);
    if i >= count {
        return None;
    }
    let key = KEYS[i].load(Ordering::Relaxed);
    let (kind, level, category, number) = ((key >> 30) as u8, (key >> 24 & 0x3f) as u8, (key >> 16 & 0xff) as u16, key as u16);
    // The name stored with the entry; the game's lookup only when the entry has none.
    let mut name = [0; wishfinder_core::store::NAME_BYTES];
    for (chunk, word) in name.chunks_mut(4).zip(&KEY_NAMES[i]) {
        chunk.copy_from_slice(&word.load(Ordering::Relaxed).to_le_bytes());
    }
    if kind == KIND_DECORATION {
        let name = if name[0] != 0 { name } else { item_name(number).unwrap_or(name) };
        return Some((number, owned(number), 0, name));
    }
    let name = if name[0] != 0 { name } else { equipment_name(category, number, level).unwrap_or(name) };
    Some((0, 0, 0, name))
}
fn list_len(list: u32) -> u32 {
    if list == 1 {
        NEED_COUNT.load(Ordering::Acquire).min(MAX_NEEDS as u32)
    } else {
        KEY_COUNT.load(Ordering::Acquire).min(MAX_ENTRIES as u32)
    }
}
/// A row's text: an entry (key != 0) reads "[C] name" for a craft or a decoration and "[U] name" for an upgrade
/// (no tag when `tagged` is false), with " lvN" for a weapon and for any upgrade, N counted from 1 as the game
/// shows it.
fn label(out: &mut [u8; ROW_NAME_BYTES], name: &[u8], key: u32, tagged: bool) {
    let mut len = 0;
    let mut push = |bytes: &[u8], out: &mut [u8; ROW_NAME_BYTES]| {
        let n = bytes.len().min(ROW_NAME_BYTES - 1 - len);
        out[len..len + n].copy_from_slice(&bytes[..n]);
        len += n;
    };
    let (kind, level, category) = ((key >> 30) as u8, key >> 24 & 0x3f, key >> 16 & 0xff);
    if key != 0 && tagged {
        push(if kind == KIND_UPGRADE || kind == KIND_KINSECT { b"[U] " } else { b"[C] " }, out);
    }
    push(&name[..name.iter().position(|&b| b == 0).unwrap_or(name.len())], out);
    if key != 0 && (kind == KIND_UPGRADE || kind == KIND_KINSECT || weapon_category(category)) {
        let n = level + 1;
        let digits = [b' ', b'l', b'v', b'0' + (n / 10) as u8, b'0' + (n % 10) as u8];
        if n >= 10 {
            push(&digits, out);
        } else {
            push(&digits[..3], out);
            push(&digits[4..], out);
        }
    }
    out[len] = 0;
}
/// "owned/needed" and a NUL, in decimal: two u16 values need at most 12 bytes.
fn owned_needed(owned: u32, needed: u32) -> [u8; 16] {
    let mut out = [0u8; 16];
    let mut len = 0;
    for (i, mut n) in [owned, needed].into_iter().enumerate() {
        if i == 1 {
            out[len] = b'/';
            len += 1;
        }
        let mut digits = [0u8; 10];
        let mut d = 0;
        loop {
            digits[d] = b'0' + (n % 10) as u8;
            d += 1;
            n /= 10;
            if n == 0 {
                break;
            }
        }
        for k in (0..d).rev() {
            out[len] = digits[k];
            len += 1;
        }
    }
    out
}
/// Write the eight rows of the cursor's page, and point the description box at the selected row.
fn fill(pouch: u32, cursor: u32) {
    let list = NOTES_LIST.load(Ordering::Relaxed);
    let page = memory::half(cursor + 0x10).unwrap_or(0) as u32;
    let first = page * ROWS_PER_PAGE;
    for row in 0..ROWS_PER_PAGE {
        let index = (first + row) as usize;
        let entry = list_row(list, index);
        let (item, count, need, name) = entry.unwrap_or((0, 0, 0, [0; wishfinder_core::store::NAME_BYTES]));
        let at = pouch + POUCH_ROWS + row * 6;
        if !memory::writable(at, 6) {
            return;
        }
        unsafe {
            core::ptr::write_volatile(at as *mut u16, item);
            core::ptr::write_volatile((at + 2) as *mut i16, count.min(9999) as i16);
            // +0x66 is the game's "usable" flag: normal colours when set, grey when clear. A material row is
            // always usable; an entry is usable when it can be crafted now on its own.
            let usable = entry.is_some() && (list == 1 || craftable(index));
            core::ptr::write_volatile((at + 4) as *mut u8, usable as u8);
            core::ptr::write_volatile((at + 5) as *mut u8, 0);
        }
        ROW_ITEMS[row as usize].store((item as u32) << 16 | need.min(0xffff), Ordering::Relaxed);
        let key = if list == 0 && entry.is_some() { KEYS[index].load(Ordering::Relaxed) } else { 0 };
        ROW_KEYS[row as usize].store(key, Ordering::Relaxed);
        // Equipment rows keep a record for their icon: type and level at +4, number at +6.
        let gear = unsafe { &mut *core::ptr::addr_of_mut!(ROW_GEAR[row as usize]) };
        gear.0 = [0; 44];
        // A kinsect has no equipment record of its own (it lives on a glaive's): its icon is set by ID after the draw.
        if list == 0 && entry.is_some() && item == 0 && (KEYS[index].load(Ordering::Relaxed) >> 30) as u8 != KIND_KINSECT {
            let key = KEYS[index].load(Ordering::Relaxed);
            let (level, category, number) = (key >> 24 & 0x3f, key >> 16 & 0x1f, key & 0xffff);
            gear.0[4..6].copy_from_slice(&((category | level << 5) as u16).to_le_bytes());
            gear.0[6..8].copy_from_slice(&(number as u16).to_le_bytes());
        }
        let text = unsafe { &mut *core::ptr::addr_of_mut!(ROW_NAMES[row as usize]) };
        label(text, &name, if list == 0 && entry.is_some() { KEYS[index].load(Ordering::Relaxed) } else { 0 }, true);
        if let Some(instance) = row_instance(row) {
            call4(0x56e808, pouch, instance, ROW_NAME_PART, text.as_ptr() as u32);
        }
    }
    select(pouch, cursor);
}
/// The smithy's Req. Materials window (`cUIOShopCmnWindow`, vtable `0x176e640`, layout `shop_cmn_win`) beside the
/// entries list, for the selected entry's own four materials. The game's object factory `0x65c1e0(factory, DTI, 0,
/// 0)` makes it as the smithy makes its slot 10: the object finds its layout among the loaded resources (or creation
/// returns 0), gets a GUI holder and binds. Outside the smithy the layout is not loaded, so the page loads it first
/// by path (`sResource::create`, blocking), which registers it under the key the object's lookup uses, and drops its
/// own reference once the window holds one. It draws four 20-byte records through
/// the pointer at `+0x4c` whenever `+0x50 & 1` (`0x58a924`), reading its two title texts from message file 14, which
/// a quest does not load: the text setter clears a text it is given none for (`0x547564`), so the page keeps a copy
/// of both from the town and sets them after each draw the game had none for. Natives are in
/// `work/wishfinder/REQ_MATERIALS.md`.
const UI_FACTORY_CELL: u32 = 0x18a1cd8;
const MATERIALS_DTI: u32 = 0x189a7d8;
const MATERIALS_VTABLE: u32 = 0x176e640;
const MESSAGE_CELL: u32 = 0x1899220;
const SHOP_MESSAGES: u32 = 14;
/// The window's title texts in the shop message file: "Req. Materials" and "Owned/Needed".
const MATERIALS_TITLES: [u32; 2] = [0x1d, 0x99];
/// `sResource` (`create(this, dti, path, mode)` `0xbcad18`, mode 1 a blocking load; `release` `0xbc8414`) and the
/// `rGUI` class object.
const RESOURCE_CELL: u32 = 0x2126a64;
const RGUI_DTI: u32 = 0x212619c;
/// The window's layout by the game's language folder, as its slot 0x28 picks a file ID (`0x16305ac`: English for
/// every language past Italian); `~crc32` of each path is that file's key in the game's table.
const MATERIALS_LAYOUTS: [&core::ffi::CStr; 5] = [
    c"eng\\GUI\\04_lobby\\shop\\shop_cmn_win",
    c"fre\\GUI\\04_lobby\\shop\\shop_cmn_win",
    c"spa\\GUI\\04_lobby\\shop\\shop_cmn_win",
    c"ger\\GUI\\04_lobby\\shop\\shop_cmn_win",
    c"ita\\GUI\\04_lobby\\shop\\shop_cmn_win",
];
/// The title texts as last found loaded (the town), for a quest; empty until then.
static mut MATERIALS_TITLE_TEXT: [[u8; 64]; 2] = [[0; 64]; 2];
/// The game's two title texts, when its shop message file is loaded.
fn materials_titles() -> Option<[u32; 2]> {
    let messages = cell(MESSAGE_CELL)?;
    let texts = MATERIALS_TITLES.map(|id| call4(0x55bc7c, messages, SHOP_MESSAGES, id, 0));
    texts.iter().all(|&t| t != 0).then_some(texts)
}
/// Copy the title texts while the game has them: at each town arrival and each opening of the page.
fn cache_materials_titles() {
    let Some(texts) = materials_titles() else { return };
    for (slot, text) in texts.into_iter().enumerate() {
        let out = unsafe { &mut *core::ptr::addr_of_mut!(MATERIALS_TITLE_TEXT[slot]) };
        let mut len = 0;
        while len < out.len() - 1 && let Some(b) = byte(text + len as u32).filter(|&b| b != 0) {
            out[len] = b;
            len += 1;
        }
        out[len] = 0;
    }
}
/// The live window, 0 when there is none.
static MATERIALS: AtomicU32 = AtomicU32::new(0);
/// What the window draws: a word, then four records {u32 colour, u16 icon, u8 present, u8, u16 needed, u16 owned,
/// u32 0, char* name}, as the smithy's `0x6fa3d8` fills its own at `+0x2e20`.
static mut MATERIALS_BLOCK: [u32; 21] = [0; 21];
fn c_text_is(pointer: u32, text: &[u8]) -> bool {
    memory::readable(pointer, text.len() + 1)
        && unsafe { core::slice::from_raw_parts(pointer as *const u8, text.len() + 1) } == [text, &[0]].concat()
}
/// Make the window, hidden, when the page opens. The first window of a launch is logged; a failure names its step.
fn materials_open() {
    if MATERIALS.load(Ordering::Relaxed) != 0 {
        return;
    }
    cache_materials_titles();
    match materials_make() {
        Ok(object) => {
            MATERIALS.store(object, Ordering::Relaxed);
            static LOGGED: AtomicBool = AtomicBool::new(false);
            if !LOGGED.swap(true, Ordering::Relaxed) {
                log::info!("WishFinder: materials window made");
            }
        }
        Err(step) => log::warn!("WishFinder: no materials window: {step}"),
    }
}
/// The window, hidden and pointed at `MATERIALS_BLOCK`, or the step that failed.
fn materials_make() -> Result<u32, &'static str> {
    if !memory::word(base() + MATERIALS_DTI + 4).is_some_and(|name| c_text_is(name, b"cUIOShopCmnWindow")) {
        return Err("its class is not where 1.4.0 has it");
    }
    let factory = cell(UI_FACTORY_CELL).ok_or("no UI object factory")?;
    let resources = cell(RESOURCE_CELL)
        .filter(|_| memory::word(base() + RGUI_DTI + 4).is_some_and(|name| c_text_is(name, b"rGUI")))
        .ok_or("no resource manager")?;
    let path = MATERIALS_LAYOUTS[if language() < MATERIALS_LAYOUTS.len() { language() } else { 0 }];
    let layout = call4(0xbcad18, resources, base() + RGUI_DTI, path.as_ptr() as u32, 1);
    if layout == 0 {
        return Err("its layout did not load");
    }
    let object = call4(0x65c1e0, factory, base() + MATERIALS_DTI, 0, 0);
    call2(0xbc8414, resources, layout);
    if object == 0 {
        return Err("the game made no window");
    }
    if memory::word(object) != Some(base() + MATERIALS_VTABLE) || !memory::writable(object + 0x20, 0x34) {
        return Err("the game made another object; left alone");
    }
    unsafe {
        *core::ptr::addr_of_mut!(MATERIALS_BLOCK) = [0; 21];
        // Every UI mode may draw it (`0x56e2d8` tests this mask against the manager's mode).
        core::ptr::write_volatile((object + 0x20) as *mut u32, u32::MAX);
        core::ptr::write_volatile((object + 0x4c) as *mut u32, core::ptr::addr_of!(MATERIALS_BLOCK) as u32);
    }
    call1(0x56dfac, object);
    Ok(object)
}
/// Show entry `entry`'s materials, or hide the window for a row that has none (a material row, an empty row).
fn materials_show(entry: Option<usize>) {
    let object = MATERIALS.load(Ordering::Relaxed);
    if object == 0 || memory::word(object) != Some(base() + MATERIALS_VTABLE) {
        return;
    }
    let mut block = [0u32; 21];
    let mut any = false;
    if let (Some(i), Some(items), Some(text)) = (entry.filter(|&i| i < MAX_ENTRIES), cell(ITEM_CELL), cell(ITEM_TEXT_CELL)) {
        for (slot, material) in KEY_ITEMS[i].iter().enumerate() {
            let material = material.load(Ordering::Relaxed);
            let (item, count) = ((material >> 8) as u16, material & 0xff);
            if item == 0 || count == 0 || item as u32 > item_max() {
                continue;
            }
            let record = call2(0x194228, items, item as u32);
            let (Some(icon), Some(colour), Some(index)) = (byte(record + 0x18), byte(record + 0x19), memory::word(record + 8)) else { continue };
            let name = call2(0xb84114, text, index.wrapping_mul(2));
            if name == 0 {
                continue;
            }
            let at = 1 + slot * 5;
            block[at] = call4(0x560d3c, 0, colour as u32, 1, 0);
            // u16 icon, then the present byte.
            block[at + 1] = icon as u32 | 1 << 16;
            // u16 needed, u16 owned.
            block[at + 2] = count | owned(item).min(0xffff) << 16;
            block[at + 4] = name;
            any = true;
        }
    }
    let shown = byte(object + 0x18).unwrap_or(0) != 0;
    if any {
        unsafe {
            *core::ptr::addr_of_mut!(MATERIALS_BLOCK) = block;
            let dirty = (object + 0x50) as *mut u32;
            core::ptr::write_volatile(dirty, core::ptr::read_volatile(dirty) | 1);
        }
        if !shown {
            call1(0x56de60, object);
        }
        // Draw now (vtable slot 0x4c, which also clears the dirty bit), so the titles set next are not cleared by
        // a later draw: the game's own when it has them, the copies when it has none (a quest).
        if let Some(draw) = memory::word(base() + MATERIALS_VTABLE + 0x4c) {
            let f: unsafe extern "C" fn(u32) = unsafe { core::mem::transmute(draw as usize) };
            unsafe { f(object) };
        }
        if materials_titles().is_none() {
            for (part, text) in unsafe { &*core::ptr::addr_of!(MATERIALS_TITLE_TEXT) }.iter().enumerate() {
                if text[0] != 0 {
                    // Instance 1 `Anm_title_m`, parts 1 and 2, as the draw sets them.
                    call4(0x56ea08, object, 1, part as u32 + 1, text.as_ptr() as u32);
                }
            }
        }
    } else if shown {
        call1(0x56dfac, object);
    }
}
/// Destroy the window as the game replaces a slot's object: its deleting destructor, vtable slot 4.
fn materials_close() {
    let object = MATERIALS.swap(0, Ordering::Relaxed);
    if object == 0 || memory::word(object) != Some(base() + MATERIALS_VTABLE) {
        return;
    }
    // A loaded vtable holds absolute addresses.
    if let Some(destroy) = memory::word(base() + MATERIALS_VTABLE + 4) {
        let f: unsafe extern "C" fn(u32) = unsafe { core::mem::transmute(destroy as usize) };
        unsafe { f(object) };
    }
}
/// The description window follows the selected row as the game's fill drives it: shown (slot 0x18) with
/// the item through 0x5ba1b4 for a material or decoration, hidden (slot 0x1c) for equipment, which has no
/// item. Its byte +0x18 says whether it is shown.
fn select(pouch: u32, cursor: u32) {
    let row = byte(cursor + 0xd).unwrap_or(0) as usize;
    let item = ROW_ITEMS.get(row).map(|r| r.load(Ordering::Relaxed) >> 16).unwrap_or(0);
    let Some(window) = memory::word(pouch + DESCRIPTION).filter(|&w| w != 0) else {
        return;
    };
    let shown = byte(window + 0x18).unwrap_or(0) != 0;
    let slot = |offset: u32| memory::word(window).and_then(|vt| memory::word(vt + offset));
    let key = ROW_KEYS.get(row).map(|r| r.load(Ordering::Relaxed)).unwrap_or(0);
    // The materials window follows the selected entry; the materials list has no entries.
    let index = memory::half(cursor + 0x10).unwrap_or(0) as usize * ROWS_PER_PAGE as usize + row;
    materials_show((NOTES_LIST.load(Ordering::Relaxed) == 0 && key != 0).then_some(index));
    if item != 0 || key != 0 {
        if !shown && let Some(show) = slot(0x18) {
            let f: unsafe extern "C" fn(u32) = unsafe { core::mem::transmute(show as usize) };
            unsafe { f(window) };
        }
        if item != 0 {
            call4(0x5ba1b4, window, item, DESCRIPTION_MODE, 0);
        } else {
            equipment_description(window, row, key);
        }
        place_description(pouch, window);
    } else if shown && let Some(hide) = slot(0x1c) {
        let f: unsafe extern "C" fn(u32) = unsafe { core::mem::transmute(hide as usize) };
        unsafe { f(window) };
    }
}
/// Put the description window where the pouch screen's fill puts it (`0x5bb938` at `0x5bbdf4`): the sum
/// of the screen's GUI node positions 0 and 39 (`0x545a04(screen +0x24, node)`, four floats each), set
/// through `0x5ba2b8`. The window is shared, so without this it stays where its last user left it (the
/// tester saw it mid-screen after a quest).
fn place_description(pouch: u32, window: u32) {
    let Some(gui) = memory::word(pouch + 0x24).filter(|&g| g != 0) else {
        return;
    };
    let (first, second) = (call2(0x545a04, gui, 0), call2(0x545a04, gui, 39));
    let (mut a, mut b) = ([0u8; 16], [0u8; 16]);
    if first == 0 || second == 0 || !memory::copy(first, &mut a) || !memory::copy(second, &mut b) {
        return;
    }
    let mut rect = [0f32; 4];
    for (i, out) in rect.iter_mut().enumerate() {
        let f = |v: &[u8; 16]| f32::from_le_bytes([v[i * 4], v[i * 4 + 1], v[i * 4 + 2], v[i * 4 + 3]]);
        *out = f(&a) + f(&b);
    }
    call2(0x5ba2b8, window, rect.as_ptr() as u32);
}
/// The description window for a weapon or armor row, filled part by part as its own draw fills them for an
/// item (`0x5ba1e0`, instance 0): part 2 the icon (the equipment icon setter instead of the item one),
/// part 6 the rarity (`0x56e704`, stored value), part 5 the text; parts 3 and 4 hidden. Its pending
/// item redraw (+0x52) is cleared so it cannot paint over these. The window's draw (`0x5ba0e0`, mode +0x4c
/// 0) shows instance 0 only while its item (u16 +0x50) is not 0, and the pouch's fill on the page's open
/// can leave 0 there (an empty first pouch slot), so an item is set first through the setter.
/// The kinsect name the description window points at while it shows a kinsect entry.
static mut KINSECT_TEXT: [u8; wishfinder_core::store::NAME_BYTES] = [0; wishfinder_core::store::NAME_BYTES];
fn equipment_description(window: u32, row: usize, key: u32) {
    if memory::half(window + 0x50) == Some(0) {
        call4(0x5ba1b4, window, 1, DESCRIPTION_MODE, 0);
    }
    let _ = write_byte(window + 0x52, 0);
    static EMPTY: [u8; 1] = [0];
    if (key >> 30) as u8 == KIND_KINSECT {
        // The kinsect's icon, rarity 0 (shown 1), which the smithy also gives a kinsect (`0x6f9278`), and its name as the
        // text, as the smithy's kinsect card shows it; no glaive text.
        kinsect_icon(window, 0, 2, key as u16);
        call4(0x56e530, window, 0, 3, 0);
        call4(0x56e530, window, 0, 4, 0);
        call4(0x56e704, window, 0, 6, 0);
        let text = unsafe { &mut *core::ptr::addr_of_mut!(KINSECT_TEXT) };
        *text = kinsect_name(key as u16).unwrap_or([0; wishfinder_core::store::NAME_BYTES]);
        text[text.len() - 1] = 0;
        call4(0x56e808, window, 0, 5, text.as_ptr() as u32);
        return;
    }
    let gear = unsafe { &*core::ptr::addr_of!(ROW_GEAR[row]) };
    let icon: unsafe extern "C" fn(u32, u32, u32, u32, u32, u32) =
        unsafe { core::mem::transmute((base() + 0x56ea38) as usize) };
    unsafe { icon(window, 0, 2, gear.0.as_ptr() as u32, 0, 1) };
    call4(0x56e530, window, 0, 3, 0);
    call4(0x56e530, window, 0, 4, 0);
    let (category, number) = ((key >> 16 & 0xff) as u16, key as u16);
    if let Some(rarity) = equipment_virtual(category, number, 0x1c, 0) {
        call4(0x56e704, window, 0, 6, rarity & 0xff);
    }
    call4(0x56e808, window, 0, 5, description(key).unwrap_or(EMPTY.as_ptr() as u32));
}
/// A kinsect's icon on icon sheet 1 (`0x56e6a8(object, instance, part, sheet, id)`): 49 - its `cInsectData` mType, 47
/// for mType 0, the value the kinsect screen keeps beside the kinsect's name (`0x702b7c`, window +0x3094) and the icon
/// its level-up row draws (Bullshroud, mType 2: 47). The colour is `0x560d3c` of 0.
fn kinsect_icon_id(id: u16) -> u32 {
    let data = cell(EQUIP_CELL).map_or(0, |equip| call2(0x13f518, equip, id as u32));
    let kind = if data != 0 { memory::word(data + 4).unwrap_or(0) } else { 0 };
    if kind == 0 { 0x2f } else { 49u32.wrapping_sub(kind) }
}
fn kinsect_icon(object: u32, instance: u32, part: u32, id: u16) {
    let icon = kinsect_icon_id(id);
    let set: unsafe extern "C" fn(u32, u32, u32, u32, u32) = unsafe { core::mem::transmute((base() + 0x56e6a8) as usize) };
    unsafe { set(object, instance, part, 1, icon) };
    call4(0x56e6fc, object, instance, part, call4(0x560d3c, 0, 0, 1, 0));
}
/// Size the cursor for the list: 8 rows a page, its own page count, page and row 0.
fn show_list(pouch: u32, cursor: u32, list: u32) {
    NOTES_LIST.store(list, Ordering::Relaxed);
    let title = words().titles[list as usize & 1].as_ptr() as u32;
    let _ = write_word(pouch + POUCH_TITLE, title);
    help_line(words().help[list as usize & 1]);
    call4(0x54edec, cursor, ROWS_PER_PAGE, 1, 0);
    call4(0x54ee34, cursor, list_len(list).max(1), 3, 0);
    fill(pouch, cursor);
}
/// Give the pouch screen back as the game left it: its own title and eight empty rows, so the game's
/// fill (which sets a row's name only when its item changes) starts from blank rows.
fn release(pouch: u32) {
    let _ = write_word(pouch + POUCH_TITLE, 0);
    for gear in unsafe { &mut *core::ptr::addr_of_mut!(ROW_GEAR) } {
        gear.0 = [0; 44];
    }
    for row in 0..ROWS_PER_PAGE {
        let at = pouch + POUCH_ROWS + row * 6;
        if memory::writable(at, 6) {
            unsafe {
                core::ptr::write_volatile(at as *mut u16, 0);
                core::ptr::write_volatile((at + 2) as *mut i16, 0);
            }
        }
        let text = unsafe { &mut *core::ptr::addr_of_mut!(ROW_NAMES[row as usize]) };
        text[0] = 0;
        if let Some(instance) = row_instance(row) {
            call4(0x56e808, pouch, instance, ROW_NAME_PART, text.as_ptr() as u32);
        }
    }
    NOTES_POUCH.store(0, Ordering::Relaxed);
    NOTES_MENU_OPEN.store(false, Ordering::Relaxed);
    materials_close();
    guide_sync(&[]);
}
/// The pouch's side menu (screen +0xa4, the Discard/Swap/Deliver/Give list): its own cursor is the
/// controller's second one (+0x30), and its entries' enabled bytes are the vector the pouch open links to
/// it (menu +0x588, entries {.., u8 +4, u8 enabled +5}).
const MENU_CURSOR: u32 = 0x30;
const MENU_LIST: u32 = 0xa4;
const MENU_ENABLED: u32 = 0x588;
const A: u32 = 0x2000;
/// Whether the side menu is open, and the list generation the page last filled from.
static NOTES_MENU_OPEN: AtomicBool = AtomicBool::new(false);
static NOTES_GENERATION: AtomicU32 = AtomicU32::new(0);
/// Open or close the side menu as the pouch does (0x5bc188(screen, show, 0) and the menu cursor's state),
/// as a one-entry "Remove" menu.
fn side_menu(menu: u32, pouch: u32, open: bool) {
    let cursor = menu + CONTROLLER + MENU_CURSOR;
    NOTES_MENU_OPEN.store(open, Ordering::Relaxed);
    if !open {
        call2(0x54ecc0, cursor, 2);
        call4(0x5bc188, pouch, 0, 0, 0);
        return;
    }
    call4(0x54edec, cursor, 1, 1, 0);
    call2(0x54ecc0, cursor, 0);
    call4(0x5bc188, pouch, 1, 0, 0);
    let Some(list) = memory::word(pouch + MENU_LIST).filter(|&l| l != 0) else {
        return;
    };
    call2(0x5c5500, list, 1);
    call4(0x5c55b0, list, 0, words().remove.as_ptr() as u32, 0);
    if let Some(entry) = memory::word(menu + MENU_ENABLED).filter(|&e| e != 0) {
        let _ = write_byte(entry + 4, 0) && write_byte(entry + 5, 1);
    }
}
/// Refill after the list changed under the page (a removal), keeping the cursor's place where it can.
fn refill(pouch: u32, cursor: u32) {
    let list = NOTES_LIST.load(Ordering::Relaxed);
    let len = list_len(list).max(1);
    let index = memory::half(cursor + 0x10).unwrap_or(0) as u32 * ROWS_PER_PAGE + byte(cursor + 0xd).unwrap_or(0) as u32;
    call4(0x54ee34, cursor, len, 3, 0);
    let index = index.min(len - 1);
    if memory::writable(cursor + 0xd, 4) {
        unsafe {
            core::ptr::write_volatile((cursor + 0xd) as *mut u8, (index % ROWS_PER_PAGE) as u8);
            core::ptr::write_volatile((cursor + 0x10) as *mut u16, (index / ROWS_PER_PAGE) as u16);
        }
    }
    fill(pouch, cursor);
}
/// Slot 0x68 for the row WishFinder added: 0 keeps the page open, 2 returns to the submenu. `None`
/// leaves every other page to the game. +0x58 is the page step the menu clears before opening.
/// While the page stays, the button guide shows the button for the other list (R on the entries, L on the
/// materials), and nothing in the side menu, where L and R do nothing.
pub fn notes_page(this: u32) -> Option<u32> {
    let step = notes_step(this);
    if step == Some(0) && NOTES_POUCH.load(Ordering::Relaxed) != 0 {
        let (left, right) = shoulder_icons();
        let labels = words().guide;
        let other = if NOTES_LIST.load(Ordering::Relaxed) == 0 { (right, labels[1]) } else { (left, labels[0]) };
        let both = [other];
        let want: &[(u32, &'static str)] = if NOTES_MENU_OPEN.load(Ordering::Relaxed) { &[] } else { &both };
        guide_sync(want);
    }
    step
}
fn notes_step(this: u32) -> Option<u32> {
    if !notes_menu(this) || memory::word(this + 0x50) != Some(NOTES_ROW) || notes_entry(this).is_none() {
        return None;
    }
    let controller = this + CONTROLLER;
    let cursor = controller + CONTROLLER_CURSOR;
    if memory::word(this + 0x58) == Some(0) {
        // The pouch page's open: cursors, the screen's links into the controller, shown.
        call1(0x1869ec, controller);
        let pouch = call2(0x65cb3c, this, POUCH_SLOT);
        if pouch == 0 {
            return Some(2);
        }
        NOTES_POUCH.store(pouch, Ordering::Relaxed);
        write_word(this + 0x58, 1);
        materials_open();
        // What the pouch page's open shows that this page has no use for: the discard Yes/No (0x5bc490)
        // and the quest delivery window (0x5bc304 with 0). The open pushes the pouch's button guide (preset
        // 0xb, with Sort); preset 2 is the one the start menu sets for itself (0x65e794(2, 1)).
        call1(0x5bc490, pouch);
        call2(0x5bc304, pouch, 0);
        call2(0x65e794, 2, 1);
        NOTES_MENU_OPEN.store(false, Ordering::Relaxed);
        NOTES_GENERATION.store(GENERATION.load(Ordering::Acquire), Ordering::Relaxed);
        show_list(pouch, cursor, 0);
        return Some(0);
    }
    let pouch = NOTES_POUCH.load(Ordering::Relaxed);
    if pouch == 0 {
        return Some(2);
    }
    let pad = cell(PAD_CELL);
    let pressed = pad.and_then(|p| memory::word(p + PAD_PRESSED)).unwrap_or(0);
    let repeat = pad.and_then(|p| memory::word(p + 0x6c34)).unwrap_or(0);
    // A removal reaches the list in forge_onUpdate; refill once it is published.
    let generation = GENERATION.load(Ordering::Acquire);
    if NOTES_GENERATION.swap(generation, Ordering::Relaxed) != generation {
        refill(pouch, cursor);
    }
    if NOTES_MENU_OPEN.load(Ordering::Relaxed) {
        // The side menu: A removes the row's entry (refused, with the deny tone, for a step a chain target
        // needs), B closes it.
        if pressed & A != 0 {
            let row = byte(cursor + 0xd).unwrap_or(0) as usize;
            let key = ROW_KEYS.get(row).map(|k| k.load(Ordering::Relaxed)).unwrap_or(0);
            if key == 0 || protected(key) || !REQUESTS.push(wishfinder_core::api::Request::Remove(key)) {
                sound(SOUND_DENY);
            } else {
                sound(SOUND_ACCEPT);
            }
            side_menu(this, pouch, false);
        } else if pressed & B != 0 {
            sound(SOUND_CANCEL);
            side_menu(this, pouch, false);
        }
        return Some(0);
    }
    if pressed & B != 0 {
        sound(SOUND_CANCEL);
        call1(0x188bec, controller);
        release(pouch);
        return Some(2);
    }
    // A on an entry opens the side menu.
    if pressed & A != 0 {
        let row = byte(cursor + 0xd).unwrap_or(0) as usize;
        if NOTES_LIST.load(Ordering::Relaxed) == 0 && ROW_KEYS.get(row).is_some_and(|k| k.load(Ordering::Relaxed) != 0) {
            sound(SOUND_ACCEPT);
            side_menu(this, pouch, true);
        }
        return Some(0);
    }
    // L opens the entries and R the materials (ZL and ZR when the game's L/R setting swaps them).
    let (left, right) = (call1(0x65f8c4, 0), call1(0x65f914, 0));
    if pressed & (left | right) != 0 {
        let list = if pressed & left != 0 { 0 } else { 1 };
        if list != NOTES_LIST.load(Ordering::Relaxed) {
            sound(SOUND_ACCEPT);
            show_list(pouch, cursor, list);
        }
        return Some(0);
    }
    let (row, page) = (byte(cursor + 0xd), memory::half(cursor + 0x10));
    // The game's cursor moves rows with up/down and pages with left/right, with its own sounds.
    call2(0x54ee98, cursor, (repeat & 0xf0) | (pressed & !(left | right)));
    if memory::half(cursor + 0x10) != page {
        fill(pouch, cursor);
    } else if byte(cursor + 0xd) != row {
        select(pouch, cursor);
    }
    Some(0)
}
/// After the pouch screen's draw (`cUIOItemPouch` slot 0x4c, 0x5bb5ac), which colours a count red only
/// at the carry limit: while WishFinder owns the screen, a material count is red below what the list
/// needs and normal at or above it. Seen with WishFinder's title but not owned (the menu closed under
/// the page), the screen is given back.
pub fn notes_pouch_drawn(pouch: u32) {
    let title = memory::word(pouch + POUCH_TITLE);
    let ours = all_words().flat_map(|w| w.titles).any(|t| title == Some(t.as_ptr() as u32));
    if NOTES_POUCH.load(Ordering::Relaxed) != pouch {
        if ours {
            release(pouch);
        }
        return;
    }
    for row in 0..ROWS_PER_PAGE {
        // An equipment row: the draw hid its icon part for having no item; show it with the equipment's
        // own icon, as the game's equipment list sets it (0x56ea38(screen, instance, 1, record, 0, 1)).
        let gear = unsafe { &*core::ptr::addr_of!(ROW_GEAR[row as usize]) };
        if gear.0[4] != 0
            && let Some(instance) = row_instance(row)
        {
            call4(0x56e530, pouch, instance, 1, 1);
            // The name part too: the game's equipment name setter makes its part visible after the text
            // (0x56e810), and in a quest a row with no item draws without its name otherwise.
            call4(0x56e530, pouch, instance, ROW_NAME_PART, 1);
            let icon: unsafe extern "C" fn(u32, u32, u32, u32, u32, u32) =
                unsafe { core::mem::transmute((base() + 0x56ea38) as usize) };
            unsafe { icon(pouch, instance, 1, gear.0.as_ptr() as u32, 0, 1) };
        }
        // A kinsect row: the kinsect icon by ID, and its name part, which the draw hid for having no item.
        if NOTES_LIST.load(Ordering::Relaxed) == 0
            && (ROW_KEYS[row as usize].load(Ordering::Relaxed) >> 30) as u8 == KIND_KINSECT
            && let Some(instance) = row_instance(row)
        {
            call4(0x56e530, pouch, instance, 1, 1);
            call4(0x56e530, pouch, instance, ROW_NAME_PART, 1);
            kinsect_icon(pouch, instance, 1, ROW_KEYS[row as usize].load(Ordering::Relaxed) as u16);
        }
        let packed = ROW_ITEMS[row as usize].load(Ordering::Relaxed);
        let (item, need) = (packed >> 16, packed & 0xffff);
        // On the entries list a decoration shows no count: the draw shows the count part for any item.
        if NOTES_LIST.load(Ordering::Relaxed) == 0
            && item != 0
            && let Some(instance) = row_instance(row)
        {
            call4(0x56e530, pouch, instance, ROW_COUNT_PART, 0);
        }
        if item == 0 || need == 0 {
            continue;
        }
        let count = memory::half(pouch + POUCH_ROWS + row * 6 + 2).unwrap_or(0) as u32;
        let index = if count < need { COLOUR_RED } else { COLOUR_NORMAL };
        if let Some(instance) = row_instance(row) {
            // The draw just wrote the owned count (0x56fde0 formats it into the same text setter); this
            // frame shows "owned/needed" instead.
            let text = owned_needed(count, need);
            call4(0x56e808, pouch, instance, ROW_COUNT_PART, text.as_ptr() as u32);
            let colour = call2(0x560e90, 0, index);
            call4(0x56e6fc, pouch, instance, ROW_COUNT_PART, colour);
        }
    }
}

/// Arrival popups, when the player turns them on: once the main hunter has stood in the village or hub for `ARRIVAL_UPDATES`
/// updates, the first time after the game starts and after each quest (a quest hunter seen since the
/// last popup), not after a move between areas, every own entry that can be made now and is not
/// a step some chain target needs gets one line in the game's centre popup, `cUIOInfoWindow`
/// (UI object 1), up to six lines to a popup. The request is the game's type-2 one, `0x65ddc4(flags 0, DialogMsg 99, text, 0)`:
/// message 99 is `<COL FF0000FF>%s</COL>` in every language and `text` is formatted into it when the
/// line is built, so it lives in a static buffer and closes the colour after the name. A request the
/// game refuses (-1, as while it loads) is tried again on the next update. Lines share a popup only
/// inside a group, `0x65dce4` (begin) .. `0x65dd24` (end), the pair the game's own lists use
/// (`0x3f0f24`); a group past six lines refuses the seventh. Facts and sources:
/// `work/wishfinder/NOTICES.md`.
const ARRIVAL_UPDATES: u32 = 90;
/// Player vtable slot 0x360, the hunter's add-item: `0x28806c` for the village and hub hunter
/// (`uPlayerLobby`), `0x3015e0` for every `uPlayerQuestNN`.
const ADD_ITEM_SLOT: u32 = 0x360;
const TOWN_ADD_ITEM: u32 = 0x28806c;
const QUEST_ADD_ITEM: u32 = 0x3015e0;
/// Set at start-up and whenever a quest hunter is seen; the next arrival uses it up.
static NOTICE_ARMED: AtomicBool = AtomicBool::new(true);
pub static POPUP: AtomicBool = AtomicBool::new(true);
const POPUP_LINES: u32 = 6;
const NOTICE_MESSAGE: u32 = 99;
const NOTICE_BYTES: usize = ROW_NAME_BYTES + 96;
static TOWN_UPDATES: AtomicU32 = AtomicU32::new(0);
static NOTICE_COUNT: AtomicU32 = AtomicU32::new(0);
static NOTICE_NEXT: AtomicU32 = AtomicU32::new(0);
static mut NOTICE_TEXT: [[u8; NOTICE_BYTES]; MAX_ENTRIES] = [[0; NOTICE_BYTES]; MAX_ENTRIES];
/// The main hunter's add-item, main-relative: which kind of hunter it is.
fn hunter_kind() -> Option<u32> {
    main_player()
        .and_then(memory::word)
        .and_then(|vtable| memory::word(vtable.checked_add(ADD_ITEM_SLOT)?))
        .map(|f| f.wrapping_sub(base()))
}
/// One popup line: the name and level in red, the rest in the popup's own colour.
fn notice_text(out: &mut [u8; NOTICE_BYTES], name: &[u8], key: u32) {
    let mut named = [0; ROW_NAME_BYTES];
    label(&mut named, name, key, false);
    let (before, after) = words().notice;
    let named = &named[..named.iter().position(|&b| b == 0).unwrap_or(named.len())];
    let parts: [&[u8]; 7] = if before.is_empty() {
        [named, b"</COL>", after.as_bytes(), b"<COL FF0000FF>", b"", b"", b""]
    } else if after.is_empty() {
        [b"</COL>", before.as_bytes(), b"<COL FF0000FF>", named, b"", b"", b""]
    } else {
        [b"</COL>", before.as_bytes(), b"<COL FF0000FF>", named, b"</COL>", after.as_bytes(), b"<COL FF0000FF>"]
    };
    let mut len = 0;
    for part in parts {
        let n = part.len().min(NOTICE_BYTES - 1 - len);
        out[len..len + n].copy_from_slice(&part[..n]);
        len += n;
    }
    out[len] = 0;
}
/// Called from `forge_onUpdate`.
pub fn notices_update() {
    // How the last window closed, logged here because the render thread and the pad hook only set it.
    match WELCOME_CLOSED_BY.swap(0, Ordering::Relaxed) {
        CLOSED_BY_PLAYER => log::info!("WishFinder: welcome window closed by the player"),
        CLOSED_BY_STALL => log::warn!("WishFinder: welcome window closed: no frame drawn for {STALLED_PAD_FRAMES} pad updates"),
        _ => {}
    }
    let kind = hunter_kind();
    if kind == Some(QUEST_ADD_ITEM) {
        NOTICE_ARMED.store(true, Ordering::Relaxed);
    }
    if kind != Some(TOWN_ADD_ITEM) {
        TOWN_UPDATES.store(0, Ordering::Relaxed);
        // Lines not yet taken when the hunter leaves are dropped, not carried into a quest.
        NOTICE_NEXT.store(NOTICE_COUNT.load(Ordering::Relaxed), Ordering::Relaxed);
        return;
    }
    let stayed = TOWN_UPDATES.load(Ordering::Relaxed);
    if stayed < ARRIVAL_UPDATES {
        TOWN_UPDATES.store(stayed + 1, Ordering::Relaxed);
        // Only while Forge's free-render pass runs (a frame drawn during this stay): nothing else could close
        // the window and end the block.
        let frames = RENDER_FRAMES.load(Ordering::Relaxed);
        if stayed == 0 {
            RENDER_SEEN.store(frames, Ordering::Relaxed);
        }
        let rendering = frames != RENDER_SEEN.load(Ordering::Relaxed);
        if stayed + 1 == ARRIVAL_UPDATES && rendering && SETTINGS_LOADED.load(Ordering::Acquire) && crate::welcome::ready() && WELCOME_PENDING.swap(false, Ordering::Relaxed) && WELCOME.load(Ordering::Acquire) {
            open_welcome("the arrival");
        }
        if stayed + 1 == ARRIVAL_UPDATES {
            cache_materials_titles();
        }
        if stayed + 1 == ARRIVAL_UPDATES && NOTICE_ARMED.swap(false, Ordering::Relaxed) && POPUP.load(Ordering::Acquire) {
            let texts = unsafe { &mut *core::ptr::addr_of_mut!(NOTICE_TEXT) };
            let mut n = 0;
            for i in 0..(KEY_COUNT.load(Ordering::Acquire) as usize).min(MAX_ENTRIES) {
                if PROTECTED[i].load(Ordering::Relaxed) || !craftable(i) {
                    continue;
                }
                let Some((_, _, _, name)) = list_row(0, i) else {
                    continue;
                };
                notice_text(&mut texts[n], &name, KEYS[i].load(Ordering::Relaxed));
                n += 1;
            }
            NOTICE_COUNT.store(n as u32, Ordering::Relaxed);
            NOTICE_NEXT.store(0, Ordering::Relaxed);
        }
    }
    // The Help topic's request (`purple_lib`), whatever `[Welcome] show` says: after the arrival, with frames drawn
    // during this stay, and once the last window has closed and its input block ended.
    if WELCOME_ASKED.load(Ordering::Acquire) {
        let gates = [
            stayed >= ARRIVAL_UPDATES,
            !WELCOME_OPEN.load(Ordering::Acquire),
            !INPUT_BLOCKED.load(Ordering::Acquire),
            RENDER_FRAMES.load(Ordering::Relaxed) != RENDER_SEEN.load(Ordering::Relaxed),
            SETTINGS_LOADED.load(Ordering::Acquire),
            crate::welcome::ready(),
        ];
        if gates.iter().all(|&ok| ok) {
            WELCOME_ASKED.store(false, Ordering::Relaxed);
            open_welcome("the Help topic");
        }
    }
    // The popup waits for the welcome window, which sits over the same place.
    if WELCOME_OPEN.load(Ordering::Acquire) {
        return;
    }
    let (mut next, count) = (NOTICE_NEXT.load(Ordering::Relaxed), NOTICE_COUNT.load(Ordering::Relaxed));
    if next < count {
        call0(0x65dce4);
        let end = count.min(next + POPUP_LINES);
        while next < end {
            let text = unsafe { core::ptr::addr_of!(NOTICE_TEXT[next as usize]) } as u32;
            if call4(0x65ddc4, 0, NOTICE_MESSAGE, text, 0) == u32::MAX {
                break;
            }
            next += 1;
        }
        // An empty group shows nothing (`0x5b4c44` skips a window with no lines).
        call0(0x65dd24);
        NOTICE_NEXT.store(next, Ordering::Relaxed);
    }
}

/// Open the welcome window from `forge_onUpdate`, only while it is closed: the window starts
/// on its first page, and the pictures and names are read again in the window's language (`settings::read_imitation`).
fn open_welcome(by: &str) {
    log::info!("WishFinder: welcome window opened by {by}");
    crate::welcome::reset();
    let old = IMITATION.swap(core::ptr::null_mut(), Ordering::AcqRel);
    if !old.is_null() {
        // SAFETY: published by `settings::read_imitation` with `Box::into_raw`; the render thread reads it only while
        // the window is open (`welcome::atlas_texture`, `welcome::render`), and it is closed.
        drop(unsafe { alloc::boxed::Box::from_raw(old) });
    }
    WELCOME_LANGUAGE.store(language() as u32, Ordering::Relaxed);
    INPUT_BLOCKED.store(true, Ordering::Release);
    WELCOME_OPENS.fetch_add(1, Ordering::Release);
    WELCOME_OPEN.store(true, Ordering::Release);
}
/// The Help topic was picked (`purple_lib`); `notices_update` opens the window when it can.
pub static WELCOME_ASKED: AtomicBool = AtomicBool::new(false);
/// How the last window closed: `CLOSED_BY_PLAYER` (`welcome::input`) or `CLOSED_BY_STALL` (`clear_pads`).
pub static WELCOME_CLOSED_BY: AtomicU32 = AtomicU32::new(0);
pub const CLOSED_BY_PLAYER: u32 = 1;
const CLOSED_BY_STALL: u32 = 2;
/// Windows opened this launch, so `settings::read_imitation` reads the pictures once per opening.
pub static WELCOME_OPENS: AtomicU32 = AtomicU32::new(0);
/// The list file has been read (or found missing or damaged), so `WELCOME` holds the player's choice.
pub static SETTINGS_LOADED: AtomicBool = AtomicBool::new(false);
/// The welcome window setting (`[Welcome] show`).
pub static WELCOME: AtomicBool = AtomicBool::new(true);
/// Once per launch: the first arrival after start-up uses it up.
static WELCOME_PENDING: AtomicBool = AtomicBool::new(true);
/// The window has been drawn at least once this launch (render thread), so closing it frees what it holds.
pub static WELCOME_SHOWN: AtomicBool = AtomicBool::new(false);
/// Set by the arrival, cleared by the window (render thread) when the player closes it.
pub static WELCOME_OPEN: AtomicBool = AtomicBool::new(false);
/// `language()` when the window opened, so the render thread reads no game memory.
pub static WELCOME_LANGUAGE: AtomicU32 = AtomicU32::new(0);
/// The window closed with "Never show again" ticked; `settings::update` saves `show = off`.
pub static WELCOME_NEVER: AtomicBool = AtomicBool::new(false);
/// The game reads no buttons or sticks: set with the window, cleared by the render thread once the
/// window is closed and Forge reads no button held, so the closing press never reaches the game.
pub static INPUT_BLOCKED: AtomicBool = AtomicBool::new(false);

/// Free-render frames drawn (`welcome::render` counts every call), the window's heartbeat.
pub static RENDER_FRAMES: AtomicU32 = AtomicU32::new(0);
static RENDER_SEEN: AtomicU32 = AtomicU32::new(0);
static PAD_SEEN: AtomicU32 = AtomicU32::new(0);
static PAD_STALLED: AtomicU32 = AtomicU32::new(0);
/// Two seconds of the game's 30 fps pad updates.
const STALLED_PAD_FRAMES: u32 = 60;
/// `sFestaPad` (2896-byte `sPad::Pad` records: eight in `mPad` at +0x40, then `Handheld` at +0x5ac0, DTI).
const PADS: u32 = 9;
const PAD_FIRST: u32 = 0x40;
const PAD_SIZE: u32 = 2896;
/// `On` +400, `Old` +408, `Trg` +416, `Rel` +424, `Chg` +432, `Rep` +440 (u64 each), then the sticks `Rx`,
/// `Ry`, `Lx`, `Ly` (s32) and the triggers `Rz/RT` +464, `Lz/LT` +465 (u8): 66 bytes from +400.
const PAD_INPUT: u32 = 400;
const PAD_INPUT_BYTES: usize = 66;
/// After `sPad::move` 0xbaade4, inside `sFestaPad::move` 0x3ddf1c and before it builds the gameplay view
/// (+0x6b98) and the menu view (+0x6bf0) from the selected pad's `On` (`0x3de064`): zeroing the records
/// here leaves both views empty, and `Old` zero means a button still held when the block ends reads as
/// a fresh press, which is why the block outlasts the window until every button is up.
pub fn clear_pads(pad: u32) {
    if !INPUT_BLOCKED.load(Ordering::Acquire) {
        return;
    }
    // A render pass that stops (Forge's graphics gone) would leave the game without input: after
    // `STALLED_PAD_FRAMES` pad updates with no rendered frame, the window closes and the block ends.
    let frames = RENDER_FRAMES.load(Ordering::Relaxed);
    if PAD_SEEN.swap(frames, Ordering::Relaxed) != frames {
        PAD_STALLED.store(0, Ordering::Relaxed);
    } else if PAD_STALLED.fetch_add(1, Ordering::Relaxed) + 1 >= STALLED_PAD_FRAMES {
        if WELCOME_OPEN.swap(false, Ordering::AcqRel) {
            WELCOME_CLOSED_BY.store(CLOSED_BY_STALL, Ordering::Relaxed);
        }
        INPUT_BLOCKED.store(false, Ordering::Release);
        return;
    }
    for i in 0..PADS {
        let Some(at) = pad.checked_add(PAD_FIRST + i * PAD_SIZE + PAD_INPUT) else { return };
        if memory::writable(at, PAD_INPUT_BYTES) {
            unsafe { core::ptr::write_bytes(at as *mut u8, 0, PAD_INPUT_BYTES) };
        }
    }
}

/// The welcome window's imitation assets, read from the game by `settings::read_imitation` when the window opens and
/// published once (never freed). C layout: the adapter test reads `pixels` at offset 0.
#[repr(C)]
pub struct Imitation {
    /// The packed atlas, `imitation::ATLAS_WIDTH * ATLAS_HEIGHT * 4` bytes leaked; the render thread frees it as soon
    /// as a texture holds it. Null when the pieces could not be read.
    pub pixels: AtomicPtr<u8>,
    pub places: [wishfinder_core::texture::Rect; wishfinder_core::imitation::PIECES],
    /// The example names in the game's language; None when the game's tables could not be read.
    pub names: Option<wishfinder_core::imitation::Names>,
}
pub static IMITATION: AtomicPtr<Imitation> = AtomicPtr::new(core::ptr::null_mut());
impl Drop for Imitation {
    /// Pixels no texture took yet.
    fn drop(&mut self) {
        let pixels = *self.pixels.get_mut();
        if !pixels.is_null() {
            let bytes = wishfinder_core::imitation::ATLAS_WIDTH * wishfinder_core::imitation::ATLAS_HEIGHT * 4;
            // SAFETY: leaked as a boxed slice of `bytes` by `settings::read_imitation`, and not yet taken by a texture.
            drop(unsafe { alloc::boxed::Box::from_raw(core::ptr::slice_from_raw_parts_mut(pixels, bytes)) });
        }
    }
}
