//! The Hunter's Notes WishFinder page: the menu row, the pouch list and its paging.
use super::*;

// Hunter's Notes: a seventh submenu row and the page it opens. `work/wishfinder/PLAN.md` has the
// static research; the field names below come from the start menu's own code.
pub(super) const LOBBY_MENU_VTABLE: u32 = 0x177e424;
pub(super) const QUEST_MENU_VTABLE: u32 = 0x177aeb8;
pub(super) const NOTES: u32 = 5; // top menu index (+0x4c) of Hunter's Notes
pub(super) const NOTES_ROW: u32 = 6; // after the game's six rows
pub(super) const B: u32 = 0x4000;

pub(super) fn notes_menu(this: u32) -> bool {
    let vtable = memory::word(this).map(|v| v.wrapping_sub(base()));
    matches!(vtable, Some(LOBBY_MENU_VTABLE | QUEST_MENU_VTABLE)) && memory::word(this + 0x4c) == Some(NOTES)
}
/// The row entry WishFinder owns, when this menu shows it: the rows array at +0xb0 holds 8-byte
/// {u8 enabled, u32 text at +4} entries and WishFinder's text pointer is its own label.
pub(super) fn notes_entry(this: u32) -> Option<u32> {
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
    let (Some(rows), Some(count), Some(help), Some(helps)) =
        (memory::word(this + 0xb0), memory::word(this + 0xb4), memory::word(this + 0xc8), memory::word(this + 0xcc))
    else {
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
/// After the submenu's help reader 0x66fd7c (slot 0x8c, run at menu level 1 when the cursor moves):
/// it skips the row's help entry that the fill marked 0xff, so WishFinder writes its row's line. The
/// reader's index is cursor row +0x109 + page +0x10a x rows per page +0x10c.
pub fn notes_help(this: u32) {
    if !notes_menu(this) || memory::word(this + 0x48) != Some(1) || notes_entry(this).is_none() {
        return;
    }
    let (Some(row), Some(page), Some(per)) = (byte(this + 0x109), byte(this + 0x10a), memory::half(this + 0x10c))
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
pub(super) const POUCH_SLOT: u32 = 4;
pub(super) const CONTROLLER: u32 = 0x220;
pub(super) const CONTROLLER_CURSOR: u32 = 0xc; // the screen's cursor: rows mode 1 (up/down), pages mode 3 (left/right)
pub(super) const POUCH_ROWS: u32 = 0x62; // 8 x {u16 item, s16 count, u8, u8}
pub(super) const POUCH_TITLE: u32 = 0xb8; // char* title, the game's own text when 0
pub(super) const ROW_INSTANCES: u32 = 0x1770bb0; // the screen's 8 row instance ids
pub(super) const ROW_NAME_PART: u32 = 2;
pub(super) const ROW_COUNT_PART: u32 = 3;
// The palette indices 0x550388 picks for a usable row's count (row flag +0x66 set), as the game's fill
// sets it for a usable item; with the flag clear the row's name and count take the "disabled" colours.
pub(super) const COLOUR_NORMAL: u32 = 0;
pub(super) const COLOUR_RED: u32 = 3;
pub(super) const DESCRIPTION: u32 = 0x9c; // the item description window; the fill shows it through slot 0x18
pub(super) const DESCRIPTION_MODE: u32 = 2; // the mode the village pouch fill passes to 0x5ba1b4
/// A row's equipment as a `cFestaEquip` for the game's equipment icon setter `0x56ea38`, which reads
/// only +4 (type, level counted from 0 in bits 5..9), +6 (number) and +8 (variant, 0 for none).
#[repr(C, align(4))]
pub(super) struct Gear(pub(super) [u8; 44]);
pub(super) static mut ROW_GEAR: [Gear; 8] = [const { Gear([0; 44]) }; 8];
pub(super) const ROWS_PER_PAGE: u32 = 8;
/// Which list the page shows: 0 entries, 1 materials. Game thread only (the runner and draw hooks).
pub(super) static NOTES_LIST: AtomicU32 = AtomicU32::new(0);
/// The pouch screen object while WishFinder owns it, else 0.
pub(super) static NOTES_POUCH: AtomicU32 = AtomicU32::new(0);
/// Row names handed to the screen's text setter, NUL-terminated.
pub(super) static mut ROW_NAMES: [[u8; ROW_NAME_BYTES]; 8] = [[0; ROW_NAME_BYTES]; 8];
/// "[U] " + name + " lv15" + NUL.
pub(super) const ROW_NAME_BYTES: usize = wishfinder_core::store::NAME_BYTES + 12;
/// Per row: item (0 none), count shown, count needed (0 for no colour rule).
pub(super) static ROW_ITEMS: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];
/// Per row on the entries list: its key (0 for none).
pub(super) static ROW_KEYS: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];

pub(super) fn row_instance(row: u32) -> Option<u32> {
    memory::word(base() + ROW_INSTANCES + row * 4)
}
/// Pouch plus box, the same sum as `refresh_owned`.
pub(super) fn owned(item: u16) -> u32 {
    let (Some(pouch), Some(storage)) = (cell(POUCH_CELL), cell(BOX_CELL)) else {
        return 0;
    };
    let total = (call2(0x19c21c, pouch, item as u32) as i32).wrapping_add(call2(0x199048, storage, item as u32) as i32);
    total.max(0) as u32
}
/// Whether entry `i` can be made now: pouch plus box covers its materials together with those of every
/// listed step its chain has to make first (a chain's later step is made after its earlier ones).
pub(super) fn craftable(i: usize) -> bool {
    craftable_with(i, owned)
}
/// `craftable` with `have` giving each material's count in place of `owned`.
pub(super) fn craftable_with(i: usize, have: impl Fn(u16) -> u32) -> bool {
    let before =
        (KEY_BEFORE[i][1].load(Ordering::Relaxed) as u64) << 32 | KEY_BEFORE[i][0].load(Ordering::Relaxed) as u64;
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
    totals[..used].iter().all(|&(item, count)| have(item) >= count)
}
/// Row `i` of the current list: its item for the icon (0 for equipment, which has no item icon), the
/// count shown, the count needed (0: no colour rule) and its name.
pub(super) fn list_row(list: u32, i: usize) -> Option<(u16, u32, u32, [u8; wishfinder_core::store::NAME_BYTES])> {
    if list == 1 {
        let count = (NEED_COUNT.load(Ordering::Acquire) as usize).min(MAX_NEEDS);
        if i >= count {
            return None;
        }
        let need = NEEDS[i].load(Ordering::Relaxed);
        let item = (need >> 16) as u16;
        return Some((
            item,
            owned(item),
            need & 0xffff,
            item_name(item).unwrap_or([0; wishfinder_core::store::NAME_BYTES]),
        ));
    }
    let count = (KEY_COUNT.load(Ordering::Acquire) as usize).min(MAX_ENTRIES);
    if i >= count {
        return None;
    }
    let key = KEYS[i].load(Ordering::Relaxed);
    let (kind, level, category, number) =
        ((key >> 30) as u8, (key >> 24 & 0x3f) as u8, (key >> 16 & 0xff) as u16, key as u16);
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
pub(super) fn list_len(list: u32) -> u32 {
    if list == 1 {
        NEED_COUNT.load(Ordering::Acquire).min(MAX_NEEDS as u32)
    } else {
        KEY_COUNT.load(Ordering::Acquire).min(MAX_ENTRIES as u32)
    }
}
/// A row's text: an entry (key != 0) reads "[C] name" for a craft or a decoration and "[U] name" for an upgrade
/// (no tag when `tagged` is false), with " lvN" for a weapon and for any upgrade, N counted from 1 as the game
/// shows it.
pub(super) fn label(out: &mut [u8; ROW_NAME_BYTES], name: &[u8], key: u32, tagged: bool) {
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
pub(super) fn owned_needed(owned: u32, needed: u32) -> [u8; 16] {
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
pub(super) fn fill(pouch: u32, cursor: u32) {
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
        if list == 0
            && entry.is_some()
            && item == 0
            && (KEYS[index].load(Ordering::Relaxed) >> 30) as u8 != KIND_KINSECT
        {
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
/// Size the cursor for the list: 8 rows a page, its own page count, page and row 0.
pub(super) fn show_list(pouch: u32, cursor: u32, list: u32) {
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
pub(super) fn release(pouch: u32) {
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
    // The menu stays wide while the page owns the screen (the game re-places it on each open).
    if let Some(gui) = memory::word(pouch + 0x24).filter(|&g| g != 0) {
        narrow_menu(gui);
    }
    NOTES_POUCH.store(0, Ordering::Relaxed);
    NOTES_MENU_OPEN.store(false, Ordering::Relaxed);
    materials_close();
    guide_sync(&[]);
}
/// The pouch's side menu (screen +0xa4, the Discard/Swap/Deliver/Give list): its own cursor is the
/// controller's second one (+0x30), and its entries' enabled bytes are the vector the pouch open links to
/// it (menu +0x588, entries {.., u8 +4, u8 enabled +5}).
pub(super) const MENU_CURSOR: u32 = 0x30;
pub(super) const MENU_LIST: u32 = 0xa4;
pub(super) const MENU_ENABLED: u32 = 0x588;
pub(super) const A: u32 = 0x2000;
/// Whether the side menu is open, and the list generation the page last filled from.
pub(super) static NOTES_MENU_OPEN: AtomicBool = AtomicBool::new(false);
/// Whether the open menu's entry is in a chain: the menu then reads "Remove chain" and removes the whole chain.
pub(super) static NOTES_MENU_CHAIN: AtomicBool = AtomicBool::new(false);
pub(super) static NOTES_GENERATION: AtomicU32 = AtomicU32::new(0);
/// Open or close the side menu as the pouch does (0x5bc188(screen, show, 0) and the menu cursor's state),
/// as a one-entry "Remove" menu, or "Remove chain" for an entry in a chain (`NOTES_MENU_CHAIN`).
pub(super) fn side_menu(menu: u32, pouch: u32, open: bool) {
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
    if let Some(gui) = memory::word(pouch + 0x24).filter(|&g| g != 0) {
        widen_menu(gui);
    }
    let label = if NOTES_MENU_CHAIN.load(Ordering::Relaxed) { words().remove_chain } else { words().remove };
    call4(0x5c55b0, list, 0, label.as_ptr() as u32, 0);
    if let Some(entry) = memory::word(menu + MENU_ENABLED).filter(|&e| e != 0) {
        let _ = write_byte(entry + 4, 0) && write_byte(entry + 5, 1);
    }
}
/// Refill after the list changed under the page (a removal), keeping the cursor's place where it can.
pub(super) fn refill(pouch: u32, cursor: u32) {
    let list = NOTES_LIST.load(Ordering::Relaxed);
    let len = list_len(list).max(1);
    let index =
        memory::half(cursor + 0x10).unwrap_or(0) as u32 * ROWS_PER_PAGE + byte(cursor + 0xd).unwrap_or(0) as u32;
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
pub(super) fn notes_step(this: u32) -> Option<u32> {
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
        // The side menu: A removes the row's entry, or for an entry in a chain the whole chain
        // (`Request::RemoveChain`); a lone step a chain target needs is refused with the deny tone. B closes it.
        if pressed & A != 0 {
            let row = byte(cursor + 0xd).unwrap_or(0) as usize;
            let key = ROW_KEYS.get(row).map(|k| k.load(Ordering::Relaxed)).unwrap_or(0);
            let chain = NOTES_MENU_CHAIN.load(Ordering::Relaxed);
            let request = if chain {
                wishfinder_core::api::Request::RemoveChain(key)
            } else {
                wishfinder_core::api::Request::Remove(key)
            };
            if key == 0 || (!chain && protected(key)) || !REQUESTS.push(request) {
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
        let key = ROW_KEYS.get(row).map(|k| k.load(Ordering::Relaxed)).unwrap_or(0);
        if NOTES_LIST.load(Ordering::Relaxed) == 0 && key != 0 {
            NOTES_MENU_CHAIN.store(chained(key), Ordering::Relaxed);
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
