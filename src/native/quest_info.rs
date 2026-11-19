//! WishFinder's pages in the start menu's Quest Info (`cUIOQuestInfo`, vtable `0x1774b1c`, layout
//! `menu_questconfirm`), in the village, the hub and a quest: after the game's pages, one page per
//! `quest_page::INFO_LINES` wishlist materials of the quest. Static research: `work/wishfinder/QUEST_PAGE_PLAN.md`,
//! Part 2.
//!
//! The menu's page runner `0x6728a8` sizes the window's page cursor (menu `+0x18c`, handed to the window's child
//! `+0x54` at `+0x7c`) to the game's pages with `0x54ee34(cursor, pages, 3)`, moves it with the pad each frame and
//! then runs the draw `0x614b14`, which draws only the game's pages. After that draw WishFinder sizes the cursor to
//! the game's pages plus its own (only when the count differs: the call also sets the page to 0) and draws its own
//! page in the client and summary page's layout (`Anm_page03`) without its label bands, the title on the monsters
//! page's single top band.
use super::*;
use wishfinder_core::{
    quest_page::{self, Writer},
    quests::QuestMaterial,
    store::NAME_BYTES,
};

/// `cursor + 0x14`: the row count `0x54ee34` sets (one row a page here); `+0x1c` its page mode.
const CURSOR_ROWS: u32 = 0x14;
const CURSOR_PAGE_MODE: u32 = 0x1c;
/// `(cursor, rows, page mode)`; it also sets the page to 0.
const SIZE_PAGES: u32 = 0x54ee34;
/// Window `+0x4c`: 1 in town with an accepted quest (3 game pages), 0 in a quest (4: the status page first).
const MODE: u32 = 0x4c;
/// The client and summary page: its group `Null_page03` and its instance `Anm_page03` (animation 32), whose parts
/// are object indices: 1 `TexSet_bg` (both label bands), 3 "Client", 4 "Summary", 6 the client name, 7 the summary.
const PAGE_GROUP: u32 = 0xb;
const PAGE: u32 = 10;
const BANDS: u32 = 1;
const TITLE: u32 = 3;
const SUMMARY_LABEL: u32 = 4;
const LINES: u32 = 6;
const SUMMARY: u32 = 7;
/// `cUIObject` setters: group visibility `(object, instance, bool)`, a part's text `(object, instance, part, char*)`
/// and a part's visibility `(object, instance, part, bool)`.
const SET_GROUP: u32 = 0x56e528;
const SET_PART_TEXT: u32 = 0x56e808;
const SET_PART: u32 = 0x56e530;
/// The accepted quest in town: `0x3bd96c(selector)`, as the page's open `0x672930` reads it.
const ACCEPTED_QUEST: u32 = 0x3bd96c;
/// `sQuest` in a quest; `mpQuestData` (+0xa4) is the running quest's `rQuestData`.
const QUEST_CELL: u32 = 0x188ad90;
const QUEST_DATA: u32 = 0xa4;
/// The parts no game page sets back (the bands, inference for the other two), hidden by WishFinder's page and
/// shown again on a game page of the same window.
const HIDDEN: [u32; 3] = [BANDS, SUMMARY_LABEL, SUMMARY];
/// The title's band: the monsters page's group `Null_page02` (8, at the same place as page 3's) and its instance
/// `Anm_page02` (9, animation 31), whose part 2 `TexSet_bg2` draws one band, (0, 0) to (426, 34), exactly page 3's
/// Client band. Page 2 draws before page 3, so the band sits under the title. Its other parts are hidden on
/// WishFinder's page: 1 `TexSet_bg` (three bands lower down) and the texts 4..8 and 10..13. The game's page 2 sets
/// 2, 4, 5 and 12 each frame it draws; the rest are shown again with page 3's parts.
const BAND_GROUP: u32 = 8;
const BAND_PAGE: u32 = 9;
const BAND: u32 = 2;
const BAND_PAGE_HIDDEN: [u32; 10] = [1, 4, 5, 6, 7, 8, 10, 11, 12, 13];
static PARTS_HIDDEN: AtomicU32 = AtomicU32::new(0);
static mut INFO_TEXT: [u8; quest_page::INFO_LINES * 2 * NAME_BYTES] = [0; quest_page::INFO_LINES * 2 * NAME_BYTES];

/// After the Quest Info draw `0x614b14(window)`.
pub fn quest_info(window: u32) {
    let Some(cursor) = memory::word(window.wrapping_add(0x54))
        .filter(|&c| c != 0)
        .and_then(|child| memory::word(child.wrapping_add(0x7c)))
        .filter(|&c| c != 0)
    else {
        return;
    };
    let game_pages = match memory::word(window.wrapping_add(MODE)) {
        Some(1) => 3,
        Some(0) => 4,
        _ => return,
    };
    let quest = if game_pages == 3 {
        cell(quest_pins::SELECTOR_CELL).map_or(0, |selector| call1(ACCEPTED_QUEST, selector))
    } else {
        cell(QUEST_CELL)
            .and_then(|quest| memory::word(quest.wrapping_add(QUEST_DATA)))
            .filter(|&data| data != 0)
            .map_or(0, |data| call2(0x39b848, data, 0))
    };
    if quest == 0 {
        return;
    }
    let mut found = [QuestMaterial::default(); MAX_LINES];
    let count = quest_materials(quest, &mut found);
    let pages = quest_page::pages(count.unwrap_or(0), quest_page::INFO_LINES) as u32;
    let rows = game_pages + pages;
    if memory::half(cursor.wrapping_add(CURSOR_ROWS)) != Some(rows as u16) {
        let mode = memory::word(cursor.wrapping_add(CURSOR_PAGE_MODE)).unwrap_or(3);
        call4(SIZE_PAGES, cursor, rows, mode, 0);
    }
    // The page as the draw reads it: the cursor's virtual +0x24.
    let Some(get) = memory::word(cursor).and_then(|v| memory::word(v.wrapping_add(0x24))).filter(|&f| memory::executable(f, 4))
    else {
        return;
    };
    let get: unsafe extern "C" fn(u32) -> u32 = unsafe { core::mem::transmute(get as usize) };
    let page = unsafe { get(cursor) };
    if page < game_pages || page >= rows {
        if PARTS_HIDDEN.load(Ordering::Relaxed) == window {
            PARTS_HIDDEN.store(0, Ordering::Relaxed);
            for part in HIDDEN {
                call4(SET_PART, window, PAGE, part, 1);
            }
            for part in BAND_PAGE_HIDDEN {
                call4(SET_PART, window, BAND_PAGE, part, 1);
            }
        }
        return;
    }
    record_drawn(quest, count.unwrap_or(0), pages, SCREEN_INFO);
    // The draw's group reset `0x614c7c` hid every page group; show the client and summary page's.
    call4(SET_GROUP, window, PAGE_GROUP, 1, 0);
    for part in HIDDEN {
        call4(SET_PART, window, PAGE, part, 0);
    }
    call4(SET_GROUP, window, BAND_GROUP, 1, 0);
    for part in BAND_PAGE_HIDDEN {
        call4(SET_PART, window, BAND_PAGE, part, 0);
    }
    call4(SET_PART, window, BAND_PAGE, BAND, 1);
    PARTS_HIDDEN.store(window, Ordering::Relaxed);
    // SAFETY: only the game's main thread runs these hooks.
    let text = unsafe { &mut *core::ptr::addr_of_mut!(INFO_TEXT) };
    let mut out = Writer::new(text);
    page_text(&mut out, &found, count, (page - game_pages) as usize, quest_page::INFO_LINES);
    call4(SET_PART_TEXT, window, PAGE, TITLE, words().quest_title.as_ptr() as u32);
    call4(SET_PART_TEXT, window, PAGE, LINES, text.as_ptr() as u32);
    for part in [TITLE, LINES] {
        call4(SET_PART, window, PAGE, part, 1);
    }
}
