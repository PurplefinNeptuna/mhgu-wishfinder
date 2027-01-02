//! Equipment and item facts: names, owned counts, box records, prices, descriptions, the smithy node.
use super::*;
use alloc::{boxed::Box, vec::Vec};
use wishfinder_core::{equip_box, store::Need};

/// # Safety
/// `name` is a NUL-terminated singleton class name that Forge only reads.
pub(super) unsafe fn singleton(name: &core::ffi::CStr) -> Option<u32> {
    // Raw Forge lookup: no borrowed game object ever leaves here.
    let address = unsafe { forge::sys::singleton::forge_singleton_getInstanceByName(name.as_ptr().cast()) } as u32;
    (address != 0).then_some(address)
}

/// Publishes the row the player stands on the forge list with. Called from the smithy hook before
/// the R3 gate, so a plugin that owns the list still gets the node; only the forge-list screen of
/// the game's own smithy object fills it, and an empty row still stores the state.
pub(super) fn node(this: u32, state: u32) {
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
        let (item, count) =
            pair.filter(|&(item, count)| item != 0 && item as u32 <= item_max() && count != 0).unwrap_or((0, 0));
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
pub(super) fn main_player_param() -> Option<u32> {
    // The member holds the address of the gear pack, not the pack: the factory at main+0x275d44
    // computes `base + 0x5bdc + player * 1376` and stores it at `player + PLAYER_PARAM`.
    memory::word(main_player()?.checked_add(PLAYER_PARAM)?)
}
/// The main player object, as `sPlayer::getMainPlayer` (main+0x276278) finds it.
pub(super) fn main_player() -> Option<u32> {
    let players = unsafe { singleton(c"sPlayer")? };
    let session = cell(SESSION_CELL)?;
    let member = memory::word(session)?;
    let index = memory::word(member.checked_add(PLAYER_INDEX)?)?;
    if index >= PLAYER_SLOTS {
        return None;
    }
    memory::word(players.checked_add(index * 4 + PLAYER_ARRAY)?).filter(|&p| p != 0)
}

/// The player's hunter rank, read as the game's intruder roll reads it (`0x3ab594`): the hunter or Palico block
/// `0x275a30` picks from `sPlayer`, and 0 without one.
pub(super) fn hunter_rank() -> u16 {
    cell(PLAYER_CELL)
        .map(|players| call1(0x275a30, players))
        .filter(|&block| block != 0)
        .and_then(|block| memory::half(block.wrapping_add(0x554)))
        .unwrap_or(0)
}

/// The highest level of `category`/`number` the player owns: the equipment-box records and the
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
pub(super) fn owned_at(category: u32, number: u16, level: u8) -> u32 {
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
pub(super) fn kinsect_owned(id: u16, level: u8) -> u32 {
    let mut count = 0;
    each_box_record(|kind, _, _, record| {
        if kind == 20
            && record.get(0x10).copied() == Some(id as u8)
            && id < 256
            && record.get(0x11).copied() == Some(level)
        {
            count += 1;
        }
    });
    count
}
/// Every equipment-box record as (type, shown level, number). Stops at a chunk it cannot read (false), so a count
/// is never a guess beyond what was read.
pub(super) fn each_box_record(mut visit: impl FnMut(u32, u8, u32, &[u8])) -> bool {
    let Some(equip_box) = (unsafe { singleton(c"sEquipBox") }) else {
        return false;
    };
    let base = equip_box + BOX_KIND_LEVEL;
    let box_records = box_records();
    let mut records = [0u8; BOX_RECORD_BYTES as usize * BOX_RECORDS_PER_READ as usize];
    let mut chunk = 0;
    while chunk < box_records {
        let count = BOX_RECORDS_PER_READ.min(box_records - chunk);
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

/// The records `sEquipBox` holds: 2000, or more once Definitive Edition or umhguex has grown it (`equip_box`).
fn box_records() -> u32 {
    let word = |offset| memory::word(base() + offset).unwrap_or(0);
    equip_box::records(word(equip_box::SIZE_MOVW), word(equip_box::SIZE_MOVT), word(equip_box::COUNT_MOV))
}

/// One 44-byte gear entry at `entry`, read the same way as a box record.
pub(super) fn gear_entry(entry: u32) -> Option<(u32, u8, u32)> {
    let mut record = [0u8; 8];
    memory::copy(entry, &mut record).then(|| record_entry(&record)).flatten()
}

/// A gear record's type (bits 0..4 of the u16 at +4), level and number (u16 at +6). Bits 5..9 hold
/// the level minus one, written straight from the smithy row's byte at main+0x6f9f00, so the level
/// returned is the one the player sees and the tables' `mLevel` counts.
pub(super) fn record_entry(record: &[u8]) -> Option<(u32, u8, u32)> {
    let raw = u16::from_le_bytes([*record.get(4)?, *record.get(5)?]);
    let number = u16::from_le_bytes([*record.get(6)?, *record.get(7)?]);
    Some((u32::from(raw & 0x1f), ((raw >> 5) & 0x1f) as u8 + 1, u32::from(number)))
}

/// Copy a bounded native string one byte at a time, so a string ending at the
/// edge of its mapping cannot fault.
pub(super) fn name_at(pointer: u32) -> [u8; wishfinder_core::store::NAME_BYTES] {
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
    let data: unsafe extern "C" fn(u32, u32) -> u32 = unsafe { core::mem::transmute((base() + 0x194228) as usize) };
    let record = unsafe { data(items, item as u32) };
    let index = memory::word(record.checked_add(8)?)?;
    let message: unsafe extern "C" fn(u32, u32) -> u32 = unsafe { core::mem::transmute((base() + 0xb84114) as usize) };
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
pub fn equipment_name(category: u16, number: u16, level: u8) -> Option<[u8; wishfinder_core::store::NAME_BYTES]> {
    let pointer = equipment_virtual(category, number, 0xbc, level as u32)?;
    (pointer != 0).then(|| name_at(pointer))
}
/// One virtual of the equipment table object for a type and number: +0x1c stored rarity (shown minus
/// one), +0xbc(level) name, +0xc0(level) description. Names and descriptions read the message table at
/// cell `0x1856b1c`, which is 0 in a quest.
pub(super) fn equipment_virtual(category: u16, number: u16, slot: u32, argument: u32) -> Option<u32> {
    equipment_virtual3(category, number, slot, [argument, 0, 0])
}
/// The same with three arguments after the object (slot 0x158 takes level, flag, extra).
pub(super) fn equipment_virtual3(category: u16, number: u16, slot: u32, arguments: [u32; 3]) -> Option<u32> {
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
pub(super) fn price(key: u32) -> u32 {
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
pub(super) const DESCRIPTION_BYTES: usize = 384;
/// Each own entry's equipment description, copied while the game's equipment text is loaded (not in a
/// quest), with the key it belongs to. A text keeps its address, which the game is given. Written and read on the
/// game's main thread only.
static mut DESCRIPTIONS: Vec<(u32, Box<[u8; DESCRIPTION_BYTES]>)> = Vec::new();
fn descriptions() -> &'static mut Vec<(u32, Box<[u8; DESCRIPTION_BYTES]>)> {
    // SAFETY: only the game's main thread uses it, and no caller keeps the reference.
    unsafe { &mut *core::ptr::addr_of_mut!(DESCRIPTIONS) }
}
pub(super) static DESCRIPTION_GENERATION: AtomicU32 = AtomicU32::new(u32::MAX);
/// From `forge_onUpdate`: copy the descriptions of the list's weapons and armor once per list change,
/// whenever the equipment text table is loaded. A quest keeps the copies made before it.
pub fn cache_descriptions() {
    let generation = GENERATION.load(Ordering::Acquire);
    if DESCRIPTION_GENERATION.load(Ordering::Relaxed) == generation || cell(0x1856b1c).is_none() {
        return;
    }
    let kept = descriptions();
    // The slots whose key is no longer listed.
    let mut free: Vec<usize> = (0..kept.len()).filter(|&i| !listed(kept[i].0)).collect();
    for row in entries() {
        let key = row.key.load(Ordering::Relaxed);
        if (key >> 30) as u8 == KIND_DECORATION || kept.iter().any(|k| k.0 == key) {
            continue;
        }
        let Some(pointer) = equipment_virtual((key >> 16 & 0xff) as u16, key as u16, 0xc0, key >> 24 & 0x3f) else {
            continue;
        };
        let slot = free.pop().unwrap_or_else(|| {
            kept.push((0, Box::new([0; DESCRIPTION_BYTES])));
            kept.len() - 1
        });
        let (owner, text) = &mut kept[slot];
        **text = [0; DESCRIPTION_BYTES];
        for (i, out) in text[..DESCRIPTION_BYTES - 1].iter_mut().enumerate() {
            match byte(pointer.wrapping_add(i as u32)) {
                Some(0) | None => break,
                Some(value) => *out = value,
            }
        }
        *owner = key;
    }
    DESCRIPTION_GENERATION.store(generation, Ordering::Relaxed);
}
pub(super) fn description(key: u32) -> Option<u32> {
    let (_, text) = descriptions().iter().find(|k| k.0 == key)?;
    (text[0] != 0).then_some(text.as_ptr() as u32)
}

/// What the player owns toward each need, and the items still wanted: a short item, and every material of a short
/// type. Called from forge_onUpdate, so it does nothing until the item singletons exist.
pub fn refresh_owned() {
    if cell(POUCH_CELL).is_none() || cell(BOX_CELL).is_none() {
        return;
    }
    let held = Held::read();
    let rows = NEEDS.get();
    let read = |row: &NeedRow| Need {
        item: row.item.load(Ordering::Relaxed) as u16,
        count: row.count.load(Ordering::Relaxed),
    };
    let needs: Vec<Need> = rows.iter().map(read).collect();
    let mut short = [0u32; BIT_WORDS];
    let mut want = |item: u16| {
        if let Some((word, bit)) = bit_index(item) {
            short[word] |= bit;
        }
    };
    for ((row, need), owned) in rows.iter().zip(&needs).zip(types().owned(&needs, |item| held.count(item))) {
        row.owned.store(owned, Ordering::Relaxed);
        if owned < need.count {
            match type_of(need.item) {
                Some(number) => types().fitting(number).iter().for_each(|&(item, _)| want(item)),
                None => want(need.item),
            }
        }
    }
    for (out, value) in SHORT.iter().zip(short) {
        out.store(value, Ordering::Relaxed);
    }
}
pub(super) fn wanted(item: u16) -> bool {
    bit_index(item).is_some_and(|(word, bit)| SHORT[word].load(Ordering::Relaxed) & bit != 0)
}
