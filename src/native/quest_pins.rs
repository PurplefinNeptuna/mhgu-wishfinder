//! Quest counter pins: the rows WishFinder marks and the rank and star pages it works out.
use super::*;
use wishfinder_core::counter_rows::{APEX_QUEST_BASE, KIND_NONE, LABEL_APEX, rank_rows};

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
pub(super) const SELECTOR_CELL: u32 = 0x188ae38;
pub(super) const CLEAR_CELL: u32 = 0x1897f78; // `0x523da4([cell] + 0x42c, quest)`: cleared
/// Star slot -> quest list, `u8[14]` (slot + 1).
pub(super) const SLOT_LISTS: u32 = 0x1650a2f;
/// Per star code `{s8 first slot, s8 last slot, special row, special row}` (`0x78484c`, `0x783b48`).
pub(super) const STAR_CODES: u32 = 0x162cdc5;
/// Star code -> urgent pool index (`0x783b48`).
pub(super) const URGENT_POOLS: u32 = 0x1650aa0;
pub(super) const LIST_GET: u32 = 0x3bc96c; // (selector, list) -> u32 quest IDs, at most `board_capacity`
/// `movge r0, #stride` in `LIST_GET`: bytes per board, so it bounds a board's count.
pub(super) const BOARD_STRIDE: u32 = 0x3bc9c8;
pub(super) const LIST_COUNT: u32 = 0x3bc9f8; // (selector, list) -> u16 count
pub(super) const AVAILABLE: u32 = 0x54af8c; // (quest, category, info) -> 1 when the counter would list it
pub(super) const RANK_STARS: u32 = 0x78484c; // (counter, star code, u8 rows[8]) -> star slots written
pub(super) const HUB: u32 = 0x508924; // (_, 2) -> 1 at the hub and pub counters, as the rank confirm `0x7838c0` asks
pub(super) const PAGE_RANK: u8 = 1;
pub(super) const PAGE_STARS: u8 = 2;
// Rank row labels (`info+0x1171+row`), as the rank confirm `0x7838c0` switches on them.
pub(super) const LABEL_LOW: u8 = 0;
pub(super) const LABEL_HIGH: u8 = 1;
pub(super) const LABEL_G: u8 = 2;
pub(super) const LABEL_PERMIT: u8 = 3;
pub(super) const LABEL_HUNT: u8 = 5;
/// The category cursor's row count (`counter_rows`).
pub(super) const RANK_ROW_COUNT: u32 = 0x135a;
/// The update count, so a page left and opened again (after a quest, say) is worked out afresh.
pub static UPDATES: AtomicU32 = AtomicU32::new(0);
pub(super) static PAGE_SEEN: AtomicU32 = AtomicU32::new(0);
pub(super) static PAGE_KEY: AtomicU32 = AtomicU32::new(0);
/// Per row, `quests::source_mask` of every source its quests have.
pub(super) static PAGE_SOURCES: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];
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
        let kinds = core::array::from_fn(|i| byte(info + 0x1171 + i as u32).unwrap_or(KIND_NONE));
        let enabled = core::array::from_fn(|i| byte(info + 0x116c + i as u32).unwrap_or(0));
        let shown = byte(counter + RANK_ROW_COUNT).unwrap_or(0);
        for (i, (label, flag)) in rank_rows(kinds, enabled, shown).into_iter().enumerate() {
            rows[i] = label;
            flags[i] = flag;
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
pub(super) struct Page<'a> {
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
    /// Definitive Edition's Apex Deviant quest: its sources, when it is in the table and the counter
    /// would list it. The table is asked first, so the game is only asked about quests that exist.
    fn apex_quest(&self, quest: u32, found: &mut u32) {
        let sources = source_mask(&self.table.best_by_shape(quest, self.enabled, wanted));
        if sources != 0 && call4(AVAILABLE, quest, 0xff, 0, 0) & 0xff == 1 {
            *found |= sources;
        }
    }
    fn each_id(&self, at: u32, count: u32, mut each: impl FnMut(u32)) {
        let capacity = memory::word(base() + BOARD_STRIDE).and_then(wishfinder_core::board_capacity).unwrap_or(0);
        if count > capacity || !memory::readable(at, count as usize * 4) {
            return;
        }
        for i in 0..count {
            each(memory::word(at + i * 4).unwrap_or(0));
        }
    }
    fn ids(&self, at: u32, count: u32, check: bool, found: &mut u32) {
        self.each_id(at, count, |quest| self.quest(quest, check, found));
    }
    /// Every quest in the 18 Special Permit groups of up to 16: `[selector+0x1b4] + 64 * i`, counts at +440.
    /// Definitive Edition points +0x1b4 at its Apex lists only between its row's confirm and the category
    /// menu's next draw, which comes before this one, so these are the game's own groups.
    fn permit_ids(&self, mut each: impl FnMut(u32)) {
        let Some(selector) = cell(SELECTOR_CELL) else {
            return;
        };
        for i in 0..18 {
            let count = memory::half(selector + 440 + i * 2).unwrap_or(0) as u32;
            let at = call2(0x3bc9e0, selector, i);
            if at != 0 {
                self.each_id(at, count.min(16), &mut each);
            }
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
        let specials =
            [byte(base() + STAR_CODES + code as u32 * 4 + 2), byte(base() + STAR_CODES + code as u32 * 4 + 3)];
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
            LABEL_PERMIT => self.permit_ids(|quest| self.quest(quest, true, found)),
            // Each Apex Deviant quest comes from a Special Permit quest, listed once that one is cleared.
            LABEL_APEX => self.permit_ids(|quest| {
                if quest != 0 {
                    self.apex_quest(APEX_QUEST_BASE + quest, found);
                }
            }),
            LABEL_HUNT => self.list(0x17, found),
            _ => {}
        }
    }
}
pub(super) fn work_out_page(page: &Page, kind: u8, code: u8, rows: &[u8; 8], flags: &[u8; 8]) {
    for (i, (&row, sources)) in rows.iter().zip(&PAGE_SOURCES).enumerate() {
        let mut found = 0;
        if kind == PAGE_RANK {
            page.rank_row(row, flags[i], &mut found);
        } else if row != 0xff {
            page.star_row(code, row, &mut found);
        }
        sources.store(found, Ordering::Relaxed);
    }
}
