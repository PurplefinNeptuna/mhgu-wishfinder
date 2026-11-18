//! The value-material picker on the smithy's Wishlist page. A craft whose game-built row has a value category
//! (row +6, the R, XR, EX and GX armor) pays its value (row +0xa) in materials the player picks, as the Forge
//! list's sub-states 0xb (the list), 0xc (the amount) and 0xd (Yes/No on the total) of `0x6f31d8` do. KatSmithy
//! hooks that function, so the page drives the picker's own pieces from its own state, with the game's sub-state
//! values in +5. The picks stay in +0x84 (count) and +0x2a54 ({u16 item, s16 count} each), where the pay step
//! `0x6fbcfc` spends them when the row has a value category.
use super::*;

pub(super) const PICK_LIST: u8 = 0xb;
pub(super) const PICK_AMOUNT: u8 = 0xc;
pub(super) const PICK_TOTAL: u8 = 0xd;
const PICKS: u32 = 0x84;
const CANDIDATES: u32 = 0x88;
const TOTAL: u32 = 0x8c;
const ROW_CURSOR: u32 = 0x1ff4;
const PAGE_CURSOR: u32 = 0x2018;
/// The fill's candidates (`0x6fcbcc`): {u16 item, s16 count} each, indexed by the row cursor.
const CANDIDATE_ITEMS: u32 = 0x2ad4;
/// The amount input `0x54fa74`: the amount (from 1), its most, the value of one, and a scratch byte for the
/// direction it moved, which the list update clears each frame (`0x6f31fc`).
const AMOUNT: u32 = 0x3202;
const AMOUNT_MOST: u32 = 0x3204;
const AMOUNT_ONE: u32 = 0x3208;
const AMOUNT_MOVE: u32 = 0x320c;
/// Picks a full take-back can undo; the picker list holds six to a page and 0x6fb720 removes one per call.
const MOST_PICKS: u32 = 64;

/// Whether row `row` of the page is one the game built with a value category.
pub(super) fn value_row(this: u32, row: u32) -> bool {
    memory::half(this + ROWS + row * ROW_BYTES + 6).is_some_and(|category| category != 0)
}
fn value(this: u32) -> u32 {
    let row = byte(this + 0x44).unwrap_or(0) as u32;
    byte(this + ROWS + row * ROW_BYTES + 0xa).unwrap_or(0) as u32
}
fn total(this: u32) -> u32 {
    memory::word(this + TOTAL).unwrap_or(0)
}
/// The flag every picker refresh sets on the two list windows (their +0x50 bit 0).
fn lists_dirty(this: u32) {
    for slot in [14, 15] {
        let window = call2(0x65cb3c, this, slot);
        if let Some(flags) = (window != 0).then(|| memory::word(window + 0x50)).flatten() {
            let _ = write_word(window + 0x50, flags | 1);
        }
    }
}
/// The running total and level the picker's header shows (+0x2e6a, +0x2e6c), as each refresh copies them.
fn keep_total(this: u32) {
    let _ = write_half(this + 0x2e6a, total(this) as u16) && write_word(this + 0x2e6c, byte(this + 0x4b).unwrap_or(0) as u32);
}
fn candidate(this: u32) -> u32 {
    let cursor = this + ROW_CURSOR;
    let index = byte(cursor + 0xd).unwrap_or(0) as u32
        + byte(cursor + 0xe).unwrap_or(0) as u32 * memory::half(cursor + 0x10).unwrap_or(0) as u32;
    this + CANDIDATE_ITEMS + (index & 0xffff) * 4
}
/// The list's header block (+0x2d50) for the picker, as `0x6f8e48` writes it: it reads only the state byte +4,
/// once, and gives kind 3 (the picker's columns, no card), header message 30 and +0x2d5e 1 only in state 3 with
/// sub-state 0xb..0xd; in any other state it writes the plain list's (prices, the card). So it runs with +4 at 3.
fn header(this: u32) {
    if write_byte(this + 4, 3) {
        call1(0x6f8e48, this);
        let _ = write_byte(this + 4, PAGE_STATE);
    }
}
/// The game's own help line from message table 14, `0x65e5bc(4, 1, 14, message, 0, 0)`.
fn game_line(message: u32) {
    let line: unsafe extern "C" fn(u32, u32, u32, u32, u32, u32) = unsafe { core::mem::transmute((base() + 0x65e5bc) as usize) };
    unsafe { line(4, 1, 14, message, 0, 0) };
}
/// The list's help line: 94 on a candidate the player has, 95 on an empty one.
fn list_line(this: u32) {
    let count = memory::half(candidate(this) + 2).unwrap_or(0) as i16;
    game_line(if count < 1 { 95 } else { 94 });
}

/// A on a value row, as `0x6f4908` enters sub-state 0xb: the list off and dimmed, the panels and preview off,
/// the picker's three windows on and filled from no picks, both of its cursors at their start.
pub(super) fn picker_open(this: u32) {
    for cursor in [TOP_CURSOR, PANEL_CURSOR] {
        call2(0x54ecc0, this + cursor, 1);
    }
    if !(write_word(this + PICKS, 0) && write_word(this + TOTAL, 0) && write_byte(this + 5, PICK_LIST) && write_byte(this + 0x49, 0)) {
        return;
    }
    for slot in [10, 11] {
        call2(HIDE, this, slot);
    }
    // On a value row the materials fill shows window 11 (the materials with their value types); the picker hides it.
    call1(0x6fa3d8, this);
    call2(HIDE, this, 11);
    let _ = write_byte(this + 0x39, 0);
    call2(HIDE, this, 6);
    call2(0x6f9b18, this, 0);
    for slot in [5, 2] {
        call2(HIDE, this, slot);
    }
    for slot in [14, 15, 16] {
        call2(SHOW, this, slot);
    }
    call1(0x6fcbcc, this);
    lists_dirty(this);
    // The page cursor (mode 5, one page with no picks) and the row cursor (8 rows, mode 3 over the candidates).
    call2(0x54ecc0, this + PAGE_CURSOR, 0);
    call4(0x54ee34, this + PAGE_CURSOR, 1, 5, 0);
    call2(0x54ecc0, this + ROW_CURSOR, 0);
    call4(0x54edec, this + ROW_CURSOR, 8, 1, 0);
    call4(0x54ee34, this + ROW_CURSOR, memory::word(this + CANDIDATES).unwrap_or(0).max(1), 3, 0);
    call2(0x6fb8e4, this, 0);
    call2(0x6fcea8, this, memory::half(this + PAGE_CURSOR + 0x10).unwrap_or(0) as u32);
    header(this);
    keep_total(this);
    list_line(this);
    // `0x6f4d94`: the detail view off again and the window beside the lists filled.
    let _ = write_byte(this + 0x49, 0);
    call1(0x6fcfe4, this);
    call2(0x65e794, 2, 0x21);
    sound(SOUND_ACCEPT);
}

/// Back to the page: the picker's windows off and the page filled again, whose selection puts back the list's
/// header and records, the panels and the materials window (`page_select`).
pub(super) fn picker_close(this: u32) {
    windows_off(this);
    page_fill(this);
}
/// The picker's windows off and the list on, the cursors as `0x6f4068` leaves them.
fn windows_off(this: u32) {
    let _ = write_byte(this + 5, 0);
    for cursor in [TOP_CURSOR, PANEL_CURSOR] {
        call2(0x54ecc0, this + cursor, 0);
    }
    for cursor in [ROW_CURSOR, PAGE_CURSOR] {
        call2(0x54ecc0, this + cursor, 2);
    }
    for slot in [14, 15, 16, 17] {
        call2(HIDE, this, slot);
    }
    call2(SHOW, this, 2);
}

pub(super) fn picker_step(this: u32, sub: u8, pressed: u32) {
    match sub {
        PICK_LIST => list_step(this, pressed),
        PICK_AMOUNT => amount_step(this, pressed),
        _ => total_step(this, pressed),
    }
}

/// Sub-state 0xb (`0x6f367c`): B takes back the last pick (`0x6fb720`) or, with none, leaves to the page; A takes
/// the candidate under the cursor (`0x6f3d74`); the page and row cursors move and refresh the lists.
fn list_step(this: u32, pressed: u32) {
    if pressed & B != 0 {
        if memory::word(this + PICKS).is_some_and(|picks| picks != 0) {
            call1(0x6fb720, this);
            call2(0x6fcea8, this, memory::half(this + PAGE_CURSOR + 0x10).unwrap_or(0) as u32);
            lists_dirty(this);
            keep_total(this);
        } else {
            picker_close(this);
            help_line(words().help[0]);
        }
        sound(SOUND_CANCEL);
        return;
    }
    if pressed & A != 0 {
        take(this);
        return;
    }
    let repeat = memory::word(this + 0x70).unwrap_or(0);
    if call2(0x54ee98, this + PAGE_CURSOR, repeat) != 0 {
        call2(0x6fcea8, this, memory::half(this + PAGE_CURSOR + 0x10).unwrap_or(0) as u32);
        lists_dirty(this);
        return;
    }
    let moved = call2(0x54ee98, this + ROW_CURSOR, repeat);
    if moved != 0 {
        if moved & 0xa0 != 0 {
            call2(0x6fb8e4, this, memory::half(this + ROW_CURSOR + 0x10).unwrap_or(0) as u32);
            lists_dirty(this);
        }
        header(this);
        list_line(this);
    }
}

/// A on a candidate (`0x6f3d74`): refused with the deny tone with no candidates, a full box (`0x142a38`), an
/// empty slot or an item outside the table; with the value already reached it asks the total's Yes/No; otherwise
/// the amount input opens on the fewest of this item that reach the value, at most the count held.
fn take(this: u32) {
    let at = candidate(this);
    let (item, count) = (memory::half(at).unwrap_or(0), memory::half(at + 2).unwrap_or(0) as i16);
    let room = cell(EQUIP_BOX_CELL).is_some_and(|box_| call2(0x142a38, box_, 0) != 0);
    if memory::word(this + CANDIDATES).unwrap_or(0) == 0 || !room {
        sound(SOUND_DENY);
        return;
    }
    if value(this) <= total(this) {
        total_open(this);
        call2(0x54ecc0, this + ROW_CURSOR, 1);
        call2(0x65e794, 2, 0x21);
        sound(SOUND_ACCEPT);
        return;
    }
    let record = cell(ITEM_CELL).filter(|_| count != 0 && (1..=VANILLA_ITEM_MAX as u16).contains(&item)).map(|items| call2(0x194228, items, item as u32));
    let Some(record) = record.filter(|&r| r != 0) else {
        sound(SOUND_DENY);
        return;
    };
    let one = byte(record + 0x24).unwrap_or(0) as u32;
    // `0x6f3e7c` `udiv`: the value still missing over the value of one, rounded up.
    let fewest = if one == 0 { 1 } else { (one - 1 + value(this) - total(this)) / one };
    let most = (fewest as i32).min(count as i32);
    let ok = write_byte(this + 5, PICK_AMOUNT) && write_byte(this + 0x43, 0) && write_word(this + AMOUNT_MOVE, 0)
        && write_byte(this + 0x3200, 0) && write_half(this + AMOUNT, 1) && write_half(this + AMOUNT_MOST, most as u16)
        && write_word(this + AMOUNT_ONE, one);
    if !ok {
        return;
    }
    header(this);
    call2(0x54ecc0, this + PAGE_CURSOR, 2);
    call2(HIDE, this, 15);
    call2(SHOW, this, 17);
    call2(0x54ecc0, this + ROW_CURSOR, 1);
    call2(0x65e794, 2, 0x21);
    sound(SOUND_ACCEPT);
}

/// Sub-state 0xc (`0x6f3770`): `0x54fa74(&amount, most, pressed, repeat, &moved)` answers 1 take, 2 back, 0 still
/// choosing (a move refreshes the window, `0x6f8e48`). A take adds the pick (`0x6fd448`); reaching the value asks
/// the total's Yes/No (`0x6f440c`), otherwise the list comes back.
fn amount_step(this: u32, pressed: u32) {
    let _ = write_word(this + AMOUNT_MOVE, 0);
    let choose: unsafe extern "C" fn(u32, u32, u32, u32, u32) -> u32 = unsafe { core::mem::transmute((base() + 0x54fa74) as usize) };
    let most = memory::half(this + AMOUNT_MOST).unwrap_or(0) as i16 as i32 as u32;
    let repeat = memory::word(this + 0x70).unwrap_or(0);
    match unsafe { choose(this + AMOUNT, most, pressed, repeat, this + AMOUNT_MOVE) } {
        0 if byte(this + AMOUNT_MOVE).is_some_and(|moved| moved & 0xf0 != 0) => {
            header(this);
        }
        1 => {
            call1(0x6fd448, this);
            call2(0x6fcea8, this, memory::half(this + PAGE_CURSOR + 0x10).unwrap_or(0) as u32);
            keep_total(this);
            lists_dirty(this);
            if value(this) <= total(this) {
                total_open(this);
                call2(SHOW, this, 15);
                call2(HIDE, this, 17);
            } else {
                back_to_list(this);
            }
            sound(SOUND_ACCEPT);
        }
        2 => {
            back_to_list(this);
            sound(SOUND_CANCEL);
        }
        _ => {}
    }
}

/// The list again after the amount input (`0x6f3f80`).
fn back_to_list(this: u32) {
    let _ = write_byte(this + 5, PICK_LIST);
    call2(0x54ecc0, this + ROW_CURSOR, 0);
    for slot in [14, 15] {
        call2(SHOW, this, slot);
    }
    call2(HIDE, this, 17);
    list_line(this);
    lists_dirty(this);
}

/// The total's Yes/No (`0x6f44f4`, `0x6f440c`): +0x80 the game's message 98 (the value reached) or 99 (passed),
/// which its table at `0x16500cc` shows as message 96 or 97 of table 14, a Yes/No without the price.
fn total_open(this: u32) {
    let message = if value(this) < total(this) { 99 } else { 98 };
    let ok = write_byte(this + 5, PICK_TOTAL) && write_byte(this + 0x43, 0) && write_word(this + 0x80, message)
        && write_word(this + 0xa8, 0x40f0_0000);
    if ok {
        dialog(this, message - 2, false);
    }
}

/// Sub-state 0xd (`0x6f37b0`): `0x54fbb0(&choice, pressed, 0x80, 0x20, 0)`. No takes back every pick and returns
/// to the list (`0x6f3bfc`); Yes leaves the picker for the page's own craft confirm with the row's price, where Yes
/// crafts with the picks.
fn total_step(this: u32, pressed: u32) {
    let before = byte(this + 0x43);
    let choose: unsafe extern "C" fn(u32, u32, u32, u32, u32) -> u32 = unsafe { core::mem::transmute((base() + 0x54fbb0) as usize) };
    match unsafe { choose(this + 0x43, pressed, 0x80, 0x20, 0) } {
        2 => {
            let _ = write_byte(this + 5, PICK_LIST);
            call2(0x54ecc0, this + ROW_CURSOR, 0);
            for _ in 0..MOST_PICKS {
                if memory::word(this + PICKS).is_none_or(|picks| picks == 0) {
                    break;
                }
                call1(0x6fb720, this);
            }
            call2(SHOW, this, 14);
            lists_dirty(this);
            keep_total(this);
            list_line(this);
        }
        1 => {
            let row = byte(this + 0x44).unwrap_or(0) as u32;
            let price = memory::word(this + ROWS + row * ROW_BYTES + 0x10).unwrap_or(0);
            // The selection alone puts the page back: a refill runs the game's list fill, which could clear the
            // picks before the pay step spends them.
            windows_off(this);
            page_select(this);
            let ok = write_byte(this + 0x44, row as u8) && write_word(this + 0x7c, price) && write_byte(this + 0x43, 0)
                && write_byte(this + 5, PAGE_CONFIRM);
            if ok {
                dialog(this, 0x44, true);
            }
        }
        _ if byte(this + 0x43) != before => {
            let message = memory::word(this + 0x80).unwrap_or(98);
            dialog(this, message - 2, false);
        }
        _ => {}
    }
}
