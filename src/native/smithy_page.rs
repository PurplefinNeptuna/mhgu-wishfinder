//! The Wishlist page on the Smithy (state 0x57): its rows, the game-built craft rows and the craft dialogs.
use super::*;
use alloc::vec::Vec;

/// WishFinder's page on the smithy's own list screen. It runs in a state of its own, which the smithy update's
/// switch ignores (its shared tail only updates the preview model), so the game's list code does not run on it.
/// The screen is switched as entering a list does (`0x6f31d8` sub-state 9: UI objects 0, 1, 4 hidden; 7, 3, 2, 5
/// and the Req. Materials window 10 shown, 11 hidden) and back with the game's `0x6f4dc4`. The list object (slot
/// 2) draws from the cursor at +0x1f64 and the display block at +0x2d50 alone; the rows are WishFinder's.
pub(super) const PAGE_STATE: u8 = 0x57;
pub(super) const SHOW: u32 = 0x65cba0;
pub(super) const HIDE: u32 = 0x65cbc4;
/// Entries in page order (`makeable_now` first), as indexes into `entries`, and the list generation they came from.
/// Written and read on the game's main thread only.
static mut PAGE_ORDER: Vec<usize> = Vec::new();
pub(super) static PAGE_GENERATION: AtomicU32 = AtomicU32::new(0);
/// The eight rows' names, which the display records point at.
pub(super) static mut PAGE_NAMES: [[u8; ROW_NAME_BYTES]; 8] = [[0; ROW_NAME_BYTES]; 8];
fn order() -> &'static mut Vec<usize> {
    // SAFETY: only the smithy's hooks use it, on the game's main thread, and no caller keeps the reference.
    unsafe { &mut *core::ptr::addr_of_mut!(PAGE_ORDER) }
}
pub(super) fn page_order() -> u32 {
    let held = Held::read();
    let (ready, later): (Vec<usize>, Vec<usize>) =
        (0..entries().len()).partition(|&i| makeable_now(&entries()[i], &held));
    let order = order();
    order.clear();
    order.extend(ready.into_iter().chain(later));
    PAGE_GENERATION.store(GENERATION.load(Ordering::Acquire), Ordering::Relaxed);
    order.len() as u32
}
/// The entry shown in a page row, as an index into `entries`.
pub(super) fn page_entry(this: u32, row: u32) -> Option<usize> {
    let page = memory::half(this + TOP_CURSOR + 0x10)? as u32;
    order().get((page * ROWS_ON_PAGE + row) as usize).copied()
}
/// The smithy's type for an entry's key: its category, 6 (talismans and decorations) for a decoration.
pub(super) fn page_type(key: u32) -> u16 {
    if key == 0 {
        0
    } else if (key >> 30) as u8 == KIND_DECORATION {
        6
    } else if (key >> 30) as u8 == KIND_KINSECT {
        // A kinsect has no equipment type: with 0 the header fill skips its row and the preview draws nothing
        // (`0x6f9b30`),
        // so no glaive with the kinsect's number shows.
        0
    } else {
        (key >> 16 & 0xff) as u16
    }
}
/// An equipment type's icon, from the table the row builder `0x6f8648` reads (main+0x165000c, types 0 to 21). The
/// address comes from the builder's own literal, because umhguex points it at a longer table.
fn type_icon(kind: u16) -> Option<u8> {
    let table = (base() + 0x6f8764).wrapping_add(memory::word(base() + 0x6f89f0)?);
    byte(table.wrapping_add(kind as u32))
}
pub(super) fn page_open(this: u32) {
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
    call4(0x54ee34, cursor, order().len() as u32, 3, 0);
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
/// Back to the top menu with the cursor on WishFinder's row, as B from a submenu leaves it (the labels are still
/// the top menu's: the page never changed them).
pub(super) fn page_close(this: u32) {
    call1(0x6f4dc4, this);
    let _ = write_word(this + 4, 1);
    let cursor = this + TOP_CURSOR;
    let row = MENU_AT.load(Ordering::Relaxed);
    call4(0x54edec, cursor, row + 1, 1, 0);
    let _ = write_byte(cursor + 0xd, row as u8) && write_byte(this + 0x4c, row as u8);
    MENU_HELP.store(0, Ordering::Relaxed);
    call2(0x65e794, 2, 0x21);
    sound(SOUND_CANCEL);
}
pub(super) fn page_step(this: u32) {
    let pressed = memory::word(this + 0x6c).unwrap_or(0);
    match byte(this + 5) {
        Some(sub @ PICK_LIST..=PICK_TOTAL) => return picker_step(this, sub, pressed),
        Some(PAGE_REMOVE) => return remove_step(this, pressed),
        Some(sub) if sub != 0 => return page_dialog(this, pressed),
        _ => {}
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
    if pressed & Y != 0 {
        remove_open(this);
        return;
    }
    let cursor = this + TOP_CURSOR;
    if PAGE_GENERATION.load(Ordering::Relaxed) != GENERATION.load(Ordering::Acquire) {
        let count = page_order().max(1);
        let (row, page) = (byte(cursor + 0xd).unwrap_or(0), memory::half(cursor + 0x10).unwrap_or(0));
        call4(0x54ee34, cursor, count, 3, 0);
        // Keep the cursor's place where the list still reaches it.
        let at = (page as u32 * ROWS_ON_PAGE + row as u32).min(count - 1);
        let _ = write_half(cursor + 0x10, (at / ROWS_ON_PAGE) as u16)
            && write_byte(cursor + 0xd, (at % ROWS_ON_PAGE) as u8);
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
pub(super) const PAGE_CONFIRM: u8 = 1;
pub(super) const PAGE_SCRAPS: u8 = 2;
/// The key being crafted from the page, for `finished` (the pay step runs inside `0x6fb224`).
pub(super) static PAGE_CRAFTING: AtomicU32 = AtomicU32::new(0);
/// A on a row, as the Forge list's A (`0x6f31d8` sub-state 0) or the decoration list's (`0x6f5064`): only a row the
/// game built for a craft or a decoration; refused with the deny tone unless its status is 0 and, for equipment,
/// `0x6fcabc`'s equip warnings (+0x78) take the list's plain path to its confirm. A row with a value category opens
/// the picker first (`smithy_picker`). The confirm is the list's: message 0x44 with the price (+0x7c), Yes/No on +0x43.
pub(super) fn page_craft_ask(this: u32) {
    let row = byte(this + TOP_CURSOR + 0xd).unwrap_or(0) as u32;
    let at = this + ROWS + row * 0x30;
    let game = PAGE_GAME_ROWS.load(Ordering::Relaxed) & 1 << row != 0;
    let ready = game && memory::half(at) == Some(0);
    let picked = ready && value_row(this, row);
    let decoration =
        page_entry(this, row).is_some_and(|i| (key_at(i) >> 30) as u8 == KIND_DECORATION);
    let category = memory::half(this + 0x5c).unwrap_or(0) as u32;
    // The decoration list (`0x6f5064`) and the upgrade list (`0x7045dc`) ask for no equip warnings.
    let unwarned = decoration || upgrade_row(row);
    let warnings = if ready && !unwarned {
        call4(0x6fcabc, this, category, memory::half(at + 2).unwrap_or(0) as u32, 0)
    } else {
        0
    };
    // The list's rule (`0x6f31d8`): no bit 2, not 0, and armor warnings (0xc) only stop it from Forge Armor (+0x4c 1).
    let warned =
        !unwarned && (warnings == 0 || warnings & 2 != 0 || (warnings & 0xc != 0 && byte(this + 0x4c) == Some(1)));
    if !ready || warned {
        let key = page_entry(this, row).map(key_at).unwrap_or(0);
        let status = memory::half(at).unwrap_or(0) as u32 | (game as u32) << 16;
        PAGE_REFUSED.push([key, status, warnings, row]);
        sound(SOUND_DENY);
        return;
    }
    if picked {
        if write_byte(this + 0x44, row as u8) && write_word(this + 0x78, warnings) {
            picker_open(this);
        }
        return;
    }
    if write_byte(this + 0x44, row as u8) && write_word(this + 0x78, warnings) && confirm(this, row) {
        sound(SOUND_ACCEPT);
    }
}
/// The confirm with the row's price (+0x7c): the list's message 0x44 for a craft, the upgrade list's own for an
/// upgrade (`upgrade_confirm`, which may start on No), kept in `UPGRADE_MESSAGE` for redraws.
pub(super) fn confirm(this: u32, row: u32) -> bool {
    let (message, choice, priced) = if upgrade_row(row) {
        let Some(found) = upgrade_confirm(this, row) else {
            return false;
        };
        found
    } else {
        (0x44, 0, true)
    };
    UPGRADE_MESSAGE.store(message, Ordering::Relaxed);
    UPGRADE_PRICED.store(priced, Ordering::Relaxed);
    let price = memory::word(this + ROWS + row * 0x30 + 0x10).unwrap_or(0);
    let ok = write_word(this + 0x7c, price) && write_byte(this + 0x43, choice) && write_byte(this + 5, PAGE_CONFIRM);
    if ok {
        dialog(this, message, priced);
    }
    ok
}
/// Show one of the list's Yes/No messages (table 14) in the help window, as `0x6f31d8` does: `0x65e5bc(0x14, 1, 14,
/// message, choice +0x43, priced, price +0x7c)`.
pub(super) fn dialog(this: u32, message: u32, priced: bool) {
    let show: unsafe extern "C" fn(u32, u32, u32, u32, u32, u32, u32) =
        unsafe { core::mem::transmute((base() + 0x65e5bc) as usize) };
    let choice = byte(this + 0x43).unwrap_or(0) as u32;
    unsafe { show(0x14, 1, 0xe, message, choice, priced as u32, memory::word(this + 0x7c).unwrap_or(0)) };
}
/// The confirm and scraps dialogs, as the list's sub-states 0xe and 0xf: `0x54fd94(&choice, pad, 0x80, 0x20, 0)`
/// answers 1 Yes, 2 back; a moved choice redraws. Yes on the confirm checks the scraps (`0x6fd690`, false: they will
/// not all fit, message 0x7d), then crafts.
pub(super) fn page_dialog(this: u32, pressed: u32) {
    let sub = byte(this + 5).unwrap_or(0);
    let before = byte(this + 0x43);
    let choose: unsafe extern "C" fn(u32, u32, u32, u32, u32) -> u32 =
        unsafe { core::mem::transmute((base() + 0x54fd94) as usize) };
    let answer = unsafe { choose(this + 0x43, pressed, 0x80, 0x20, 0) };
    match answer {
        2 => {
            page_dialog_close(this);
            // After the picker the panels and preview stay off until the page fills again.
            if value_row(this, byte(this + 0x44).unwrap_or(0) as u32) {
                page_fill(this);
            }
        }
        // The decoration list's Yes crafts at once: a decoration row has no scraps.
        1 if sub == PAGE_CONFIRM && !crafting_decoration(this) && call1(0x6fd690, this) == 0 => {
            let _ = write_byte(this + 0x43, 0) && write_byte(this + 5, PAGE_SCRAPS);
            dialog(this, 0x7d, false);
        }
        1 => page_craft(this),
        _ if byte(this + 0x43) != before => {
            let priced = sub == PAGE_CONFIRM && UPGRADE_PRICED.load(Ordering::Relaxed);
            dialog(this, if sub == PAGE_SCRAPS { 0x7d } else { UPGRADE_MESSAGE.load(Ordering::Relaxed) }, priced)
        }
        _ => {}
    }
}
pub(super) fn crafting_decoration(this: u32) -> bool {
    let row = byte(this + 0x44).unwrap_or(0) as u32;
    page_entry(this, row).is_some_and(|i| (key_at(i) >> 30) as u8 == KIND_DECORATION)
}
pub(super) fn page_dialog_close(this: u32) {
    let _ = write_byte(this + 5, 0);
    help_line(words().help[0]);
}
/// Yes: the list's craft `0x6fb224` (adds the item from +0x5c and row +0x44, then pays through `0x6fbcfc`, which
/// `finished` reports from `PAGE_CRAFTING`), with the picker's picks on a value row and none (+0x84 = 0) on
/// another, and the smithy's craft sound
/// (`0x54f260(1, 0x75)`, as `0x6faff0`). The list's "Equip now?" step is not offered. The page refills when the
/// list changes.
pub(super) fn page_craft(this: u32) {
    let row = byte(this + 0x44).unwrap_or(0) as u32;
    let key = page_entry(this, row).map(key_at).unwrap_or(0);
    PAGE_CRAFTING.store(key, Ordering::Relaxed);
    if upgrade_row(row) {
        // An upgrade keeps the picker's picks on a value row and plays its own sound.
        if value_row(this, row) || write_word(this + 0x84, 0) {
            upgrade(this, row);
        }
    } else if (key >> 30) as u8 == KIND_DECORATION {
        // The decoration list's Yes: `0x6fdf14` takes the materials and money of row +0x44, adds the decoration and
        // plays its own sound; `finished` reports it from `PAGE_CRAFTING`.
        call1(0x6fdf14, this);
    } else if value_row(this, row) || write_word(this + 0x84, 0) {
        call1(0x6fb224, this);
        let play: unsafe extern "C" fn(u32, u32) = unsafe { core::mem::transmute((base() + 0x54f260) as usize) };
        unsafe { play(1, 0x75) };
    }
    PAGE_CRAFTING.store(0, Ordering::Relaxed);
    page_dialog_close(this);
    page_fill(this);
}
/// The equipment detail panel's page cursor (UI object 5 holds it at its +0x4c, `0x57e938`).
pub(super) const PANEL_CURSOR: u32 = 0x1f88;
pub(super) const GEAR_CELL: u32 = 0x1885b58;
/// The panel's page cursor for the selected type, as the list fill `0x6f53e4` sizes it (`0x6f57f4`): the page count
/// `0x57edac` gives for the player's gear entry of that type (`0xdae68` slot, 255 none; `0x277454`, `0xdf814`), 1
/// without one, then `0x54edec(cursor, pages, 5, 0)` (mode 5: L and R) and back to page 0. The game sizes it per
/// list; the page's entries differ in type, so it is sized per selection, before the preview re-sizes it from the
/// shown item (`preview`).
pub(super) fn panel_cursor(this: u32) {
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
pub(super) fn preview(this: u32) {
    let row = byte(this + TOP_CURSOR + 0xd).unwrap_or(0) as u32;
    let key = page_entry(this, row).map(key_at).unwrap_or(0);
    // A kinsect entry has type 0, which the game's preview skips; the kinsect window takes its place.
    if key != 0 && (key >> 30) as u8 == KIND_KINSECT {
        if kinsect_panel(this, row, key) {
            call2(SHOW, this, 5);
        }
    } else {
        call2(0x6f9b18, this, 0);
    }
    let _ = write_word(this + PANEL_CURSOR + 0x18, 5);
}
/// The eight rows of the cursor's page: the row block the game's fill would write for what the page uses
/// (status +0, number +2, level +9, four {u16 item, u8 count} at +0x14), 0x10 on an empty row as the fill
/// leaves it; then the selection.
pub(super) fn page_fill(this: u32) {
    if !memory::writable(this + ROWS, (ROWS_ON_PAGE * 0x30) as usize) {
        return;
    }
    // Each game fill zeroes all eight rows, so the blocks are gathered first and written together.
    let mut blocks = [[0u8; 0x30]; ROWS_ON_PAGE as usize];
    let mut game = 0u32;
    for row in 0..ROWS_ON_PAGE {
        let block = &mut blocks[row as usize];
        let key = page_entry(this, row).map(key_at).unwrap_or(0);
        let built = game_upgrade_row(this, key, row).or_else(|| {
            (key != 0).then(|| game_craft_row(this, key).or_else(|| game_decoration_row(this, key))).flatten()
        });
        if let Some(found) = built {
            *block = found;
            game |= 1 << row;
            continue;
        }
        match page_entry(this, row) {
            Some(i) => {
                let key = key_at(i);
                // Not a row the game built, so it cannot be made here now (A refuses it): grey, status 8.
                let status: u16 = 8;
                block[0..2].copy_from_slice(&status.to_le_bytes());
                block[2..4].copy_from_slice(&(key as u16).to_le_bytes());
                block[9] = (key >> 24 & 0x3f) as u8;
                block[0x10..0x14].copy_from_slice(&price(key).to_le_bytes());
                for (slot, material) in items_at(i).into_iter().enumerate() {
                    block[0x14 + slot * 4..0x16 + slot * 4].copy_from_slice(&((material >> 8) as u16).to_le_bytes());
                    block[0x16 + slot * 4] = material as u8;
                }
                // The type (+6), its level (+8) and points (+0xa), which the materials fill `0x6fa3d8` shows.
                let cost = type_at(i);
                if let Some(number) = type_of(cost.item) {
                    block[6..8].copy_from_slice(&number.to_le_bytes());
                    block[8] = types().get(number).map_or(0, |data| data.level);
                    block[0xa] = cost.count;
                }
            }
            None => block[0..2].copy_from_slice(&0x10u16.to_le_bytes()),
        }
    }
    // SAFETY: checked writable above; the smithy object outlives this update.
    unsafe {
        core::ptr::copy_nonoverlapping(blocks.as_ptr() as *const u8, (this + ROWS) as *mut u8, blocks.len() * 0x30)
    };
    PAGE_GAME_ROWS.store(game, Ordering::Relaxed);
    page_select(this);
}
/// Rows of the page the game built (bit per row), the only ones A crafts from.
pub(super) static PAGE_GAME_ROWS: AtomicU32 = AtomicU32::new(0);
/// A weapon or armor craft's row as the Forge list builds it, for every field the craft and pay steps read (status,
/// price, value-material category and value, materials, scraps). The create record is found as the list builder
/// `0x6f9438` walks them: `0x6f9658(window, type, i)`, four pieces a record for armor, one for a weapon, the number
/// being the record's virtual +0x18(piece) and a weapon's level its +4 less 1. It goes in as the list's only entry
/// (`list_entries` {u16 record, u8 piece, u8 status, u16 level}, count +0x62 = 1), scored as `0x6f9a04` scores it
/// (`0x6f9798(window, record, index, piece, 0, level)`) and filled by `0x6f53e4(window, 0, 0)` into row 0, which
/// zeroes the others and leaves the cursors alone. +0x5c is the type meanwhile; `page_select` sets it after.
pub(super) fn game_craft_row(this: u32, key: u32) -> Option<[u8; 0x30]> {
    let (kind, category, number, level) =
        ((key >> 30) as u8, (key >> 16 & 0xff) as u16, key as u16, (key >> 24 & 0x3f) as u16);
    if kind != KIND_CRAFT || !((1..=5).contains(&category) || weapon_category(category as u32)) {
        return None;
    }
    let weapon = category >= 7;
    let pieces = if weapon { 1 } else { 4 };
    write_half(this + 0x5c, category).then_some(())?;
    let mut found = None;
    for index in 0..=u16::MAX as u32 {
        let record = call4(0x6f9658, this, category as u32, index, 0);
        if record == 0 {
            break;
        }
        let vft = memory::word(record)?;
        let number_of = memory::word(vft + 0x18).filter(|&f| memory::executable(f, 4))?;
        let get: unsafe extern "C" fn(u32, u32) -> u32 = unsafe { core::mem::transmute(number_of as usize) };
        let record_level = if weapon { memory::half(record + 4)?.wrapping_sub(1) } else { 0 };
        if let Some(piece) =
            (0..pieces).find(|&piece| unsafe { get(record, piece) } as u16 == number && record_level == level)
        {
            found = Some((record, index, piece, record_level));
            break;
        }
    }
    let (record, index, piece, record_level) = found?;
    let entry = list_entries(this)?;
    let ok = write_half(entry, index as u16)
        && write_byte(entry + 2, piece as u8)
        && write_byte(entry + 3, 0xff)
        && write_half(entry + 4, record_level)
        && write_half(this + 0x62, 1);
    if !ok {
        return None;
    }
    let score: unsafe extern "C" fn(u32, u32, u32, u32, u32, u32) -> u32 =
        unsafe { core::mem::transmute((base() + 0x6f9798) as usize) };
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
/// data, item)` 1), gets no game row. The recipe goes in as the only entry (`list_entries`
/// {u16 id, u8 0, u8 255}, count +0x62 1), is scored by `0x6fad14` (from +0x68, done count +0x6a, gate +0x3c: 2 box
/// full, 4 money, 8 materials) and filled by `0x6fdb84(window, 0, 0)` into row 0 (number +2, recipe +4, price +0x10,
/// materials +0x14).
pub(super) fn game_decoration_row(this: u32, key: u32) -> Option<[u8; 0x30]> {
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
    for id in 0..=u16::MAX as u32 {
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
    let entry = list_entries(this)?;
    let ok = write_half(entry, id as u16)
        && write_byte(entry + 2, 0)
        && write_byte(entry + 3, 0xff)
        && write_half(this + 0x62, 1)
        && write_half(this + 0x68, 0)
        && write_half(this + 0x6a, 0)
        && write_byte(this + 0x3c, 1);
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
pub(super) fn page_select(this: u32) {
    let row = byte(this + TOP_CURSOR + 0xd).unwrap_or(0) as u32;
    let key = page_entry(this, row).map(key_at).unwrap_or(0);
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
        // The header still writes the card's flags; its rows are skipped (type 0). Panel 5 stays hidden unless the
        // preview draws the kinsect window in it (`kinsect_panel`), which needs the row's source glaive.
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
        let count =
            if kinsect { kinsect_owned(key as u16, level) } else { owned_at(key >> 16 & 0xff, key as u16, level + 1) };
        let count = count.min(999);
        let _ = write_half(this + LIST_BLOCK + 6, count as u16);
    }
    page_records(this);
    // The type level the materials fill shows (+0x4b), from the selected row (+8) as the lists keep it.
    let level = byte(this + ROWS + row * ROW_BYTES + 8).unwrap_or(0);
    let _ = write_byte(this + 0x4b, level);
    call1(0x6fa3d8, this);
    panel_cursor(this);
    preview(this);
    help_line(words().help[0]);
}
/// Each row's display record (0x18 bytes at +0x2d60 + row*0x18, as `0x6f8648` writes them): +0 rarity colour,
/// +4 icon id, +6 flags (1 craftable, 2 grey), +8 price (`price`), +0x10 and +0x14 the name.
pub(super) fn page_records(this: u32) {
    let names = unsafe { &mut *core::ptr::addr_of_mut!(PAGE_NAMES) };
    for row in 0..ROWS_ON_PAGE {
        let at = this + 0x2d60 + row * 0x18;
        let Some(i) = page_entry(this, row) else {
            continue;
        };
        let key = key_at(i);
        let (kind, category, number) = ((key >> 30) as u8, (key >> 16 & 0xff) as u16, key as u16);
        let name = list_row(0, i).map(|(_, _, _, name)| name).unwrap_or([0; wishfinder_core::store::NAME_BYTES]);
        label(&mut names[row as usize], &name, key, true);
        // A decoration is an item, as the decoration list draws it (`0x6f8a08`): the item's own icon (+0x18) and
        // colour (+0x19); equipment takes its type's icon from the type table and its rarity's colour.
        let (colour, icon) = if kind == KIND_KINSECT {
            (call4(0x560d3c, 0, 0, 1, 0), kinsect_icon_id(number) as u8)
        } else if kind == KIND_DECORATION {
            let record = cell(ITEM_CELL).map(|items| call2(0x194228, items, number as u32)).unwrap_or(0);
            (
                byte(record + 0x19).map(|c| call4(0x560d3c, 0, c as u32, 1, 0)).unwrap_or(0),
                byte(record + 0x18).unwrap_or(0),
            )
        } else {
            let colour =
                equipment_virtual(category, number, 0x1c, 0).map(|rarity| call4(0x560ef0, 0, rarity & 0xff, 1, 0));
            (colour.unwrap_or(0), type_icon(page_type(key)).unwrap_or(0))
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
