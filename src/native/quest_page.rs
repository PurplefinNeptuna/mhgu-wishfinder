//! WishFinder's pages on the quest detail panel (`cUIOQuestCounterDetail`, vtable `0x1774a24`) of the quest counter
//! and of the quest board: after the game's three pages, one page per `quest_page::COUNTER_LINES` wishlist
//! materials the quest gives. Static research: `work/wishfinder/QUEST_PAGE_PLAN.md`, Known facts.
//!
//! Both screens keep the panel's page as the row of a 36-byte cursor (`0x54edec`): `+0xd` the row, `+0x14` the row
//! count, `+0x18` the row mode. The game sizes it to 3 and its draws fill rows 0..2 only, so a row past them is drawn
//! by nobody. After each draw WishFinder sizes the cursor to 3 plus its own pages (a re-size by the game is raised
//! again on the next frame, the row clamped by the game's own `keep`), and on one of its rows fills the panel with the
//! game's page 2 fill, then writes the title and its lines and hides page 2's other rows.
use super::*;
use wishfinder_core::{
    quest_page::{self, Writer},
    quests::QuestMaterial,
    store::NAME_BYTES,
};

/// The game's pages on both screens; WishFinder's start at this row.
const GAME_PAGES: u32 = 3;
/// Materials listed at most: twelve pages.
pub(super) const MAX_LINES: usize = 96;
const CURSOR_ROW: u32 = 0xd;
const CURSOR_ROWS: u32 = 0x14;
const CURSOR_ROW_MODE: u32 = 0x18;
/// `(cursor, rows, row mode, keep)`; keep 1 clamps the row to the new count.
const SIZE_CURSOR: u32 = 0x54edec;
/// The panel's page 2 fill `(detail, page, cQuestData, bool)`: header, then group 1 with its rows.
const PAGE2_FILL: u32 = 0x613954;
/// `cUIObject` setters: visibility `(object, instance, bool)` and text `(object, instance, char*)` (`0x547564`,
/// which takes a plain NUL-terminated string).
const SET_VISIBLE: u32 = 0x56e528;
const SET_TEXT: u32 = 0x56fc28;
/// Page 2's texts WishFinder writes (`counter_down.gui`): the title in the quest level label `Mes_Lv` (0x16), above
/// the quest level row's rule line `Anm_line_l00`, and every line in the "Main Monsters" label `Mes_name01` (0x19),
/// which does not clip, so one `\r\n`-joined string runs down the page with even spacing. Both are 22-point label
/// text (colour 27, 42, 52); the lines take the value text's brown (78, 50, 11) through a `<COL>` tag.
const TITLE_TEXT: u32 = 0x16;
const LINES_TEXT: u32 = 0x19;
const VALUE_COLOR: &[u8] = b"<COL 4E320BFF>";
const COLOR_END: &[u8] = b"</COL>";
/// Page 2's other rows: the stars (0x17, 0x39, 0x3c), the monsters (0x1b), Requirements (0x1e, 0x1f, 0x3a), Failure
/// (0x22, 0x23). The page 2 fill sets each of them again.
const HIDDEN: [u32; 9] = [0x17, 0x39, 0x3c, 0x1b, 0x1e, 0x1f, 0x3a, 0x22, 0x23];
/// The rule lines under "Main Monsters", Requirements and Failure (`Anm_line_l01`..`l03`, each its own animation 56
/// over the plain `Anm_bg`). No game page sets them, so the panel that last hid them gets them back when it shows a
/// game page (`LINES_HIDDEN`).
const LINES: [u32; 3] = [0x1a, 0x1d, 0x21];
static LINES_HIDDEN: AtomicU32 = AtomicU32::new(0);
/// `uUIQuestBoard` fields (constructor `0x77e060`): the players' panel, the detail panel, the page cursor, the
/// selected posted slot and the bit of `selector + 0x1e6` that hides the slot.
const BOARD_PLAYERS: u32 = 0x13c4;
const BOARD_DETAIL: u32 = 0x13b8;
const BOARD_CURSOR: u32 = 0x1370;
const BOARD_SLOT: u32 = 0x1359;
const BOARD_PLAYER_BIT: u32 = 0x13cc;
const POSTED_STRIDE: u32 = 0x2858;

/// What the last drawn WishFinder page showed, for `log_quest_page`: the quest ID, then its material count, page
/// count and screen (`SCREENS`) as `count | pages << 8 | screen << 16`; and what was last logged.
static DRAWN: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
static LOGGED: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
/// From `forge_onUpdate`: one line each time a WishFinder page shows another quest, list length or page count.
pub fn log_quest_page() {
    let drawn = DRAWN.each_ref().map(|d| d.load(Ordering::Relaxed));
    if drawn[0] == 0 || drawn == LOGGED.each_ref().map(|l| l.load(Ordering::Relaxed)) {
        return;
    }
    LOGGED[0].store(drawn[0], Ordering::Relaxed);
    LOGGED[1].store(drawn[1], Ordering::Relaxed);
    let screen = SCREENS.get((drawn[1] >> 16) as usize).copied().unwrap_or("quest counter");
    log::info!("WishFinder quest page on the {screen}: quest {}, {} materials on {} pages", drawn[0], drawn[1] & 0xff, drawn[1] >> 8 & 0xff);
}

const SCREENS: [&str; 3] = ["quest counter", "quest board", "Quest Info"];
pub(super) const SCREEN_INFO: u32 = 2;
pub(super) fn record_drawn(quest: u32, count: usize, pages: u32, screen: u32) {
    DRAWN[1].store(count as u32 | pages << 8 | screen << 16, Ordering::Relaxed);
    DRAWN[0].store(memory::word(quest.wrapping_add(8)).unwrap_or(0), Ordering::Relaxed);
}
/// The quest's material lines into `found` (`quests::Table::materials` over the short items and enabled sources);
/// None while the quest table is not published.
pub(super) fn quest_materials(quest: u32, found: &mut [QuestMaterial]) -> Option<usize> {
    // SAFETY: the table is leaked at publication and never changes.
    let table = unsafe { TABLE.load(Ordering::Acquire).as_ref() }?;
    Some(memory::word(quest.wrapping_add(8)).map_or(0, |id| table.materials(id, ENABLED.load(Ordering::Relaxed), wanted, found)))
}
/// Page `page` of the list at `per` lines a page into `out`, or the still-reading or empty line.
pub(super) fn page_text(out: &mut Writer, found: &[QuestMaterial], count: Option<usize>, page: usize, per: usize) {
    let words = words();
    match count {
        None => out.push(words.quest_reading.as_bytes()),
        Some(0) => out.push(words.quest_empty.as_bytes()),
        Some(_) => {}
    }
    let count = count.unwrap_or(0);
    for m in &found[quest_page::page_range(count, page, per)] {
        let name = item_name(m.item).unwrap_or([0; NAME_BYTES]);
        let (owned, needed) = need(m.item);
        quest_page::line(out, &name, owned, needed, words.sources[m.source as usize % SOURCES], m.percent);
    }
}

/// The page's lines handed to the text setter, rebuilt each frame the page shows; the two screens never draw in the
/// same frame. Room for the colour tags beside the lines.
const PAGE_BYTES: usize = quest_page::COUNTER_LINES * 2 * NAME_BYTES + 32;
static mut PAGE_TEXT: [u8; PAGE_BYTES] = [0; PAGE_BYTES];

/// After the counter's detail dispatcher `0x54d674(list, info, mode)` (village and hub, every frame): the quest
/// and its bool as the dispatcher reads them. The dispatcher ends with `0x613d8c(detail, mode == 1 && info+1 == 1)`,
/// which shows instances 2, 0x40 and 0x3e by detail `+0x58` and that condition; the page fill's `0x612fe8` sets
/// them by `+0x58` alone, so the page runs it again after its fill.
pub fn counter_detail(list: u32, info: u32, mode: u32) {
    let Some(detail) = memory::word(list.wrapping_add(0x50)).filter(|&d| d != 0) else { return };
    let Some(index) = memory::half(info.wrapping_add(8)).map(|i| i as i16 as i32 as u32) else { return };
    let Some(data) = memory::word(info.wrapping_add(0x38).wrapping_add(index.wrapping_mul(4))).filter(|&d| d != 0) else {
        return;
    };
    // rQuestData::getData(data, 0)
    let quest = call2(0x39b848, data, 0);
    let flag = byte(info.wrapping_add(index).wrapping_add(0x1154)).is_some_and(|b| b != 0);
    let tail = (mode == 1 && byte(info.wrapping_add(1)) == Some(1)) as u32;
    if quest != 0 {
        show(detail, list.wrapping_add(0x28), quest, flag, None, Some(tail));
    }
}

/// After the quest board's detail draw `0x780bc4(board, show)`: the posted quest, under the tests the draw makes
/// before it shows anything.
pub fn board_detail(board: u32) {
    let Some(selector) = cell(quest_pins::SELECTOR_CELL) else { return };
    let posted = call1(0x3be79c, selector);
    let Some(slot) = byte(board.wrapping_add(BOARD_SLOT)).map(u32::from) else { return };
    if posted == 0 || memory::word(posted.wrapping_add(slot * POSTED_STRIDE)).is_none_or(|w| w == 0) {
        return;
    }
    let shift = byte(board.wrapping_add(BOARD_PLAYER_BIT)).map_or(0, |b| b as i8 as u32 & 0xff);
    if byte(selector.wrapping_add(0x1e6)).is_none_or(|bits| bits as u32 & 1u32.checked_shl(shift).unwrap_or(0) != 0) {
        return;
    }
    let (Some(detail), Some(players), Some(clear)) = (
        memory::word(board.wrapping_add(BOARD_DETAIL)).filter(|&d| d != 0),
        memory::word(board.wrapping_add(BOARD_PLAYERS)).filter(|&p| p != 0),
        cell(quest_pins::CLEAR_CELL),
    ) else {
        return;
    };
    let id = call2(0x3bf718, selector, slot);
    let quest = call2(0x3b9fd4, selector, id);
    let flag = call2(0x523da4, clear + 0x42c, id) & 0xff != 0;
    if quest != 0 {
        show(detail, board.wrapping_add(BOARD_CURSOR), quest, flag, Some(players), None);
    }
}

/// Size the cursor for the quest's list and, on one of WishFinder's rows, draw that page. On the board the page
/// shows the panel and hides the players' panel, as the board's own detail pages do (vtable `+0x20` / `+0x24`);
/// on the counter `tail` is the argument of the dispatcher's closing `0x613d8c`.
fn show(detail: u32, cursor: u32, quest: u32, flag: bool, players: Option<u32>, tail: Option<u32>) {
    let mut found = [QuestMaterial::default(); MAX_LINES];
    let count = quest_materials(quest, &mut found);
    let rows = GAME_PAGES + quest_page::pages(count.unwrap_or(0), quest_page::COUNTER_LINES) as u32;
    if memory::half(cursor.wrapping_add(CURSOR_ROWS)) != Some(rows as u16) {
        let mode = memory::word(cursor.wrapping_add(CURSOR_ROW_MODE)).unwrap_or(0);
        call4(SIZE_CURSOR, cursor, rows, mode, 1);
    }
    let Some(row) = byte(cursor.wrapping_add(CURSOR_ROW)).map(u32::from).filter(|&r| r >= GAME_PAGES && r < rows) else {
        if LINES_HIDDEN.load(Ordering::Relaxed) == detail {
            LINES_HIDDEN.store(0, Ordering::Relaxed);
            for instance in LINES {
                call4(SET_VISIBLE, detail, instance, 1, 0);
            }
        }
        return;
    };
    record_drawn(quest, count.unwrap_or(0), rows - GAME_PAGES, players.is_some() as u32);
    if let Some(players) = players {
        virtual_call(detail, 0x20);
        virtual_call(players, 0x24);
    }
    call4(PAGE2_FILL, detail, 1, quest, flag as u32);
    for instance in HIDDEN.into_iter().chain(LINES) {
        call4(SET_VISIBLE, detail, instance, 0, 0);
    }
    LINES_HIDDEN.store(detail, Ordering::Relaxed);
    let words = words();
    // SAFETY: only the game's main thread runs these hooks.
    let text = unsafe { &mut *core::ptr::addr_of_mut!(PAGE_TEXT) };
    // The lines without the opening tag, which `line` would take for an earlier line and break before.
    let mut out = Writer::new(&mut text[VALUE_COLOR.len()..PAGE_BYTES - COLOR_END.len()]);
    page_text(&mut out, &found, count, (row - GAME_PAGES) as usize, quest_page::COUNTER_LINES);
    let end = VALUE_COLOR.len() + out.len();
    text[..VALUE_COLOR.len()].copy_from_slice(VALUE_COLOR);
    text[end..end + COLOR_END.len()].copy_from_slice(COLOR_END);
    text[end + COLOR_END.len()] = 0;
    call4(SET_TEXT, detail, TITLE_TEXT, words.quest_title.as_ptr() as u32, 0);
    call4(SET_TEXT, detail, LINES_TEXT, text.as_ptr() as u32, 0);
    if let Some(tail) = tail {
        call4(0x613d8c, detail, tail, 0, 0);
    }
}

/// The item's owned and needed counts from the list's needs (`NEEDS`, `OWNED`), 0 for an item not listed.
fn need(item: u16) -> (u32, u32) {
    let count = (NEED_COUNT.load(Ordering::Acquire) as usize).min(MAX_NEEDS);
    NEEDS[..count]
        .iter()
        .zip(&OWNED)
        .find(|(need, _)| need.load(Ordering::Relaxed) >> 16 == item as u32)
        .map_or((0, 0), |(need, owned)| {
            let owned = owned.load(Ordering::Relaxed);
            (if owned == OWNED_UNKNOWN { 0 } else { owned }, need.load(Ordering::Relaxed) & 0xffff)
        })
}

/// `object`'s virtual at `slot`, with the object as its only argument; nothing when the slot holds no code.
pub(super) fn virtual_call(object: u32, slot: u32) {
    let Some(f) = memory::word(object).and_then(|v| memory::word(v.wrapping_add(slot))).filter(|&f| memory::executable(f, 4)) else {
        return;
    };
    let f: unsafe extern "C" fn(u32) = unsafe { core::mem::transmute(f as usize) };
    unsafe { f(object) };
}
