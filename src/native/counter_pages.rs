//! Marks on the quest counter's rank, star and Deviant pages. A row stands for every quest the game
//! would list under it: only quests that pass the game's own availability test `0x54af8c` (progression
//! script, special encounter bits) count, so a quest whose chain has not started never marks a row.
use super::*;
use alloc::{boxed::Box, vec::Vec};
use wishfinder_core::counter_rows::{APEX_QUEST_BASE, KIND_NONE, KIND_PERMIT, RankRow, label_of, rank_rows};

pub(super) const SELECTOR_CELL: u32 = 0x188ae38;
/// `0x523da4([cell] + 0x42c, quest)`: cleared.
pub(super) const CLEAR_CELL: u32 = 0x1897f78;
/// Star slot -> quest list, `u8[14]` (slot + 1).
const SLOT_LISTS: u32 = 0x1650a2f;
/// Per star code `{s8 first slot, s8 last slot, special row, special row}` (`0x78484c`, `0x783b48`).
const STAR_CODES: u32 = 0x162cdc5;
/// Star code -> urgent pool index (`0x783b48`).
const URGENT_POOLS: u32 = 0x1650aa0;
/// (selector, list) -> u32 quest IDs, at most `board_capacity`.
const LIST_GET: u32 = 0x3bc96c;
/// `movge r0, #stride` in `LIST_GET`: bytes per board, so it bounds a board's count.
const BOARD_STRIDE: u32 = 0x3bc9c8;
/// (selector, list) -> u16 count.
const LIST_COUNT: u32 = 0x3bc9f8;
/// (selector, Deviant) -> its quest IDs, `[selector + 0x1b4] + 64 * Deviant`.
const GROUP_GET: u32 = 0x3bc9e0;
/// The Deviants' quest counts, u16 each.
const GROUP_COUNTS: u32 = 440;
const GROUPS: u32 = 18;
/// (quest, category, info) -> 1 when the counter would list it.
const AVAILABLE: u32 = 0x54af8c;
/// (counter, star code, u8 rows[8]) -> star slots written.
const RANK_STARS: u32 = 0x78484c;
/// (_, 2) -> 1 at the hub and pub counters, as the rank confirm `0x7838c0` asks.
const HUB: u32 = 0x508924;
const HUNT_LIST: u32 = 0x17;
/// The category cursor: its row count, and the row the player is on.
const RANK_ROW_COUNT: u32 = 0x135a;
const RANK_CURSOR: u32 = 0x1359;
/// The Deviant page's cursor: rows a page and the page, which give its first record (`0x782c60`).
const DEVIANT_ROWS: u32 = 0x13a2;
const DEVIANT_PAGE: u32 = 0x13a4;
/// The Deviant page's records in the info block, `{u16 monster, u16 clears, u8 Deviant, u8}`; a monster
/// past the names ends them (`0x618004`).
const DEVIANT_RECORDS: u32 = 0x117a;
const DEVIANT_MONSTERS: u16 = 137;
/// (quest file `rQuestData`, 0) -> its `cQuestData`, or 0.
const QUEST_DATA: u32 = 0x39b848;
/// The current list's row byte for a Deviant's quests.
const PERMIT_LIST: u8 = 17;
/// The rank rows' own texts per kind (`0x616164`): `{u8 0 or 1 = getter 0x55bc4c or 0x55bc7c, u8 table}`
/// and the u32 message.
const LABEL_SOURCES: u32 = 0x1635294;
const LABEL_MESSAGES: u32 = 0x16352a0;
pub(super) const MESSAGE_CELL: u32 = 0x1899220;

/// The update count, so a page left and opened again (after a quest, say) is worked out afresh.
pub static UPDATES: AtomicU32 = AtomicU32::new(0);
static PAGE_SEEN: AtomicU32 = AtomicU32::new(0);
static PAGE_KIND: AtomicU32 = AtomicU32::new(0);
static PAGE_KEY: AtomicU32 = AtomicU32::new(0);
/// Per row, `quests::source_mask` of every source its quests have.
static PAGE_SOURCES: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];
/// The event quests, read by `forge_onUpdate` when a counter page opens: the downloaded ones from the game's save
/// file (`config::read_event_quests`), because the game loads them only when an Event row is opened, and Definitive
/// Edition's own (`de_events`).
static EVENT_QUESTS: AtomicPtr<Vec<u32>> = AtomicPtr::new(core::ptr::null_mut());
pub fn publish_event_quests(quests: Vec<u32>) {
    let old = EVENT_QUESTS.swap(Box::into_raw(Box::new(quests)), Ordering::AcqRel);
    if !old.is_null() {
        // SAFETY: only `Box::into_raw` stores a pointer, and the swap gave this call the only copy.
        drop(unsafe { Box::from_raw(old) });
    }
}
/// Bumped after each read, so the pages are worked out again with the new quests.
pub static EVENT_GENERATION: AtomicU32 = AtomicU32::new(0);
pub static EVENT_WANTED: AtomicBool = AtomicBool::new(false);

/// The labels the rank page shows and the game's own per kind, read when the page opens or changes.
static ROW_LABELS: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];
static GAME_LABELS: [AtomicU32; 6] = [const { AtomicU32::new(0) }; 6];
static LABELS_KEY: AtomicU32 = AtomicU32::new(0);

/// The added row the player opened, by its label, 0 for none, and the last update the counter drew.
static OPEN_ROW: AtomicU32 = AtomicU32::new(0);
static COUNTER_SEEN: AtomicU32 = AtomicU32::new(0);
/// The opened row has listed nothing yet, so what it listed before still stands.
static OPEN_NEW: AtomicBool = AtomicBool::new(false);
static OPEN_KEY: AtomicU32 = AtomicU32::new(0);
/// What each added row's pages listed when it was last opened, until the game closes. Only the counter's draw
/// uses it.
static OPENED: AtomicPtr<Vec<Opened>> = AtomicPtr::new(core::ptr::null_mut());
struct Opened {
    label: u32,
    quests: Vec<u32>,
}
/// Takes the list out of `cell` while `f` uses it, then puts it back unless a newer one was published meanwhile.
fn with_list<E, T>(cell: &AtomicPtr<Vec<E>>, f: impl FnOnce(&mut Vec<E>) -> T) -> T {
    let taken = cell.swap(core::ptr::null_mut(), Ordering::Acquire);
    // SAFETY: only `Box::into_raw` stores a pointer, and the swap gave this call the only copy.
    let mut list = if taken.is_null() { Box::default() } else { unsafe { Box::from_raw(taken) } };
    let result = f(&mut list);
    let mine = Box::into_raw(list);
    if cell.compare_exchange(core::ptr::null_mut(), mine, Ordering::Release, Ordering::Relaxed).is_err() {
        // SAFETY: `mine` was not stored, so this is still the only copy.
        drop(unsafe { Box::from_raw(mine) });
    }
    result
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Rank = 1,
    Stars = 2,
    Deviants = 3,
}

/// FNV-1a over whole words: what a page's marks depend on.
#[derive(Clone, Copy)]
struct Key(u32);
impl Key {
    fn new(words: impl IntoIterator<Item = u32>) -> Self {
        let mut key = Self(0x811c_9dc5);
        key.mix(words);
        key
    }
    fn mix(&mut self, words: impl IntoIterator<Item = u32>) {
        words.into_iter().for_each(|w| self.0 = (self.0 ^ w).wrapping_mul(0x0100_0193));
    }
}

/// Runs after the counter's list draw `0x782af8` (`uUIQuestCounter`, reached each update from
/// `0x781e34`). Page byte `counter+0x3c`: 1 the rank page, 2..4 the star page, 5, 7 and 11 the quest
/// list, 10 the Deviant list. Pages 8 and 9 and the Deviant list draw on the quest list's row elements.
pub fn list_pages(counter: u32) {
    let table = TABLE.load(Ordering::Acquire);
    let Some(state) = byte(counter + 0x3c) else {
        return;
    };
    if table.is_null() {
        return;
    }
    // SAFETY: the table is leaked at publication and never changes.
    let table = unsafe { &*table };
    let enabled = ENABLED.load(Ordering::Relaxed);
    let page = Page { table, counter, info: counter + 0x3c, enabled, rank: hunter_rank() };
    let now = UPDATES.load(Ordering::Relaxed);
    if now.wrapping_sub(COUNTER_SEEN.swap(now, Ordering::Relaxed)) > 2 {
        OPEN_ROW.store(0, Ordering::Relaxed);
    }
    let kind = match state {
        1 => Kind::Rank,
        2..=4 => Kind::Stars,
        10 => Kind::Deviants,
        5 | 7 | 8 | 9 | 11 => return page.quest_rows(state),
        _ => return,
    };
    let ui = call2(0x65cb3c, counter, 2);
    if ui == 0 {
        return;
    }
    let back = now.wrapping_sub(PAGE_SEEN.swap(now, Ordering::Relaxed)) > 2;
    let fresh = PAGE_KIND.swap(kind as u32, Ordering::Relaxed) != kind as u32 || back;
    if back {
        EVENT_WANTED.store(true, Ordering::Release);
    }
    let mut key = Key::new([kind as u32, page.enabled, page.rank as u32, counter]);
    key.mix([EVENT_GENERATION.load(Ordering::Acquire)]);
    key.mix(SHORT.iter().map(|word| word.load(Ordering::Relaxed)));
    let found = match kind {
        Kind::Rank => {
            let rows = page.rank_rows(ui, fresh, now);
            let row = byte(counter + RANK_CURSOR).and_then(|row| rows.get(row as usize));
            let opens = if let Some(&RankRow::Added(label)) = row { label } else { 0 };
            OPEN_ROW.store(opens, Ordering::Relaxed);
            OPEN_NEW.store(true, Ordering::Relaxed);
            OPEN_KEY.store(0, Ordering::Relaxed);
            key.mix(rows.iter().flat_map(|&row| match row {
                RankRow::Empty => [0, 0],
                RankRow::Game { kind, open } => [1 + open as u32, kind as u32],
                RankRow::Added(label) => [3, label],
            }));
            let alone = rows.iter().filter(|row| matches!(row, RankRow::Added(_))).count() == 1;
            page.work_out(key, fresh, |row, each| page.rank_row(rows[row], alone, each))
        }
        Kind::Stars => {
            let code = byte(page.info + 0x59).unwrap_or(0xff);
            let rows = page.star_rows();
            key.mix([code as u32]);
            key.mix(rows.map(u32::from));
            let sources = page.work_out(key, fresh, |row, each| page.star_row(code, rows[row], each));
            page.remember(key, |each| rows.iter().for_each(|&row| page.star_row(code, row, each)));
            sources
        }
        Kind::Deviants => {
            let rows = page.deviant_rows();
            key.mix(rows.map(|row| row.unwrap_or(GROUPS)));
            // Definitive Edition's Apex row puts its own lists behind the same pointer.
            key.mix(cell(SELECTOR_CELL).and_then(|selector| memory::word(selector + 0x1b4)));
            let sources = page.work_out(key, fresh, |row, each| {
                if let Some(deviant) = rows[row] {
                    page.deviant(deviant, each);
                }
            });
            page.remember(key, |each| (0..GROUPS).for_each(|deviant| page.deviant(deviant, each)));
            sources
        }
    };
    let shown = if kind == Kind::Deviants { gui::quest_rows(ui) } else { gui::list_rows(ui) };
    let Some(shown) = shown else {
        error(1);
        return;
    };
    let step = STEP.load(Ordering::Relaxed);
    for (row, sources) in shown.rows.into_iter().zip(found) {
        let Some(row) = row else {
            error(64);
            continue;
        };
        match cycle_sources(sources, step) {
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

/// A quest ID taker: what every page row hands its listed quests to.
type Each<'a> = &'a mut dyn FnMut(u32);
struct Page<'a> {
    table: &'a Table<'a>,
    counter: u32,
    info: u32,
    enabled: u32,
    rank: u16,
}
impl Page<'_> {
    /// Each row's sources, worked out again when the key changes or the page opens.
    fn work_out(&self, key: Key, fresh: bool, row_quests: impl Fn(usize, Each)) -> [u32; 8] {
        if PAGE_KEY.swap(key.0, Ordering::Relaxed) != key.0 || fresh {
            for (row, sources) in PAGE_SOURCES.iter().enumerate() {
                let mut found = 0;
                row_quests(row, &mut |quest| {
                    found |= source_mask(&self.table.best_by_shape(quest, self.enabled, self.rank, wanted));
                });
                sources.store(found, Ordering::Relaxed);
            }
        }
        core::array::from_fn(|row| PAGE_SOURCES[row].load(Ordering::Relaxed))
    }

    // What the added row the player opened lists.

    /// Adds `quests` to what the opened row listed; its first quests replace the last opening's.
    fn remember(&self, key: Key, quests: impl FnOnce(Each)) {
        let label = OPEN_ROW.load(Ordering::Relaxed);
        if label == 0 || OPEN_KEY.swap(key.0, Ordering::Relaxed) == key.0 {
            return;
        }
        with_list(&OPENED, |opened| {
            let at = opened.iter().position(|o| o.label == label).unwrap_or_else(|| {
                opened.push(Opened { label, quests: Vec::new() });
                opened.len() - 1
            });
            let mine = &mut opened[at].quests;
            quests(&mut |quest| {
                if OPEN_NEW.swap(false, Ordering::Relaxed) {
                    mine.clear();
                }
                if let Err(at) = mine.binary_search(&quest) {
                    mine.insert(at, quest);
                }
            });
        });
    }
    /// The pages on the quest rows. The row hook marks the quest list, but the game draws a Deviant's quests
    /// with its own `0x618324` (`0x54d2d0`), so those rows are marked here. Pages 8 and 9 list no quests and
    /// only drop the pins the rows still carry.
    fn quest_rows(&self, state: u8) {
        let listed = !matches!(state, 8 | 9);
        let data: [u32; 8] = core::array::from_fn(|i| {
            memory::word(self.info + 0x38 + i as u32 * 4)
                .filter(|&file| listed && file != 0)
                .map_or(0, |file| call2(QUEST_DATA, file, 0))
        });
        if listed {
            self.remember_quests(data);
        }
        if !listed || byte(self.info + 7) == Some(PERMIT_LIST) {
            let ui = call2(0x65cb3c, self.counter, 2);
            if ui != 0 {
                pin_rows(ui, data);
            }
        }
    }
    /// The quest list's page: the whole list its row number names, and the quests on screen, which are
    /// all there is to read of a list the mod keeps itself.
    fn remember_quests(&self, data: [u32; 8]) {
        if OPEN_ROW.load(Ordering::Relaxed) == 0 {
            return;
        }
        let shown = data.map(|data| if data == 0 { 0 } else { memory::word(data + 8).unwrap_or(0) });
        let (code, row) = (byte(self.info + 0x59).unwrap_or(0xff), byte(self.info + 7).unwrap_or(0xff));
        self.remember(Key::new(shown.into_iter().chain([code as u32, row as u32])), |each| {
            self.star_row(code, row, each);
            shown.into_iter().filter(|&quest| quest != 0).for_each(each);
        });
    }

    // The rows and what the game lists under each.

    /// The counter would list this quest.
    fn available(&self, quest: u32) -> bool {
        quest != 0 && call4(AVAILABLE, quest, 0xff, 0, 0) & 0xff == 1
    }
    /// The rank page's rows. Their labels are read once per opening, and again while one can't be read:
    /// a row's text may show a frame or more after the page does.
    fn rank_rows(&self, ui: u32, fresh: bool, now: u32) -> [RankRow; 8] {
        let kinds: [u8; 5] = core::array::from_fn(|i| byte(self.info + 0x1171 + i as u32).unwrap_or(KIND_NONE));
        let enabled: [u8; 5] = core::array::from_fn(|i| byte(self.info + 0x116c + i as u32).unwrap_or(0));
        let shown = byte(self.counter + RANK_ROW_COUNT).unwrap_or(0);
        let slots = kinds.into_iter().chain(enabled).chain([shown]).map(u32::from);
        let key = Key::new(slots).0;
        let unread = ROW_LABELS.iter().take(shown as usize).any(|label| label.load(Ordering::Relaxed) == 0);
        if LABELS_KEY.swap(key, Ordering::Relaxed) != key || fresh || (unread && now % 8 == 0) {
            for (kind, label) in GAME_LABELS.iter().enumerate() {
                label.store(game_label(kind as u32), Ordering::Relaxed);
            }
            for (label, value) in ROW_LABELS.iter().zip(gui::list_labels(ui)) {
                label.store(value, Ordering::Relaxed);
            }
        }
        let labels = core::array::from_fn(|i| ROW_LABELS[i].load(Ordering::Relaxed));
        let game = core::array::from_fn(|i| GAME_LABELS[i].load(Ordering::Relaxed));
        rank_rows(labels, game, kinds, enabled, shown)
    }
    /// A rank row: what its page would hold. Locked rows and Training stay unmarked.
    fn rank_row(&self, row: RankRow, alone: bool, each: Each) {
        let kind = match row {
            RankRow::Game { kind, open: true } => kind,
            RankRow::Added(label) => return self.added(label, alone, each),
            _ => return,
        };
        let hub = call2(HUB, 0, 2) & 0xff == 1;
        match kind {
            0 => self.stars(hub as u8, each),
            1 => self.stars(2 + hub as u8, each),
            2 => self.stars(4, each),
            KIND_PERMIT => (0..GROUPS).for_each(|deviant| self.deviant(deviant, each)),
            5 => self.list(HUNT_LIST, each),
            _ => {}
        }
    }
    /// A row a mod added: what it listed when it was last opened. Definitive Edition's Apex Deviants is
    /// known before that when it is the only added row, and always follows the game's current unlocks.
    fn added(&self, label: u32, alone: bool, each: Each) {
        with_list(&OPENED, |opened| {
            let quests = opened.iter().find(|o| o.label == label).map_or(&[][..], |o| &o.quests);
            let apex = |&quest: &u32| quest / 100_000 == APEX_QUEST_BASE / 100_000 && self.table.contains(quest);
            if quests.is_empty() && alone || !quests.is_empty() && quests.iter().all(apex) {
                self.apex(each);
            } else {
                quests.iter().copied().for_each(each);
            }
        });
    }
    /// Definitive Edition's Apex Deviant quests, each Deviant's up to the first locked one. It points the
    /// selector at its own lists only while its row is open, so here the groups are the game's.
    fn apex(&self, each: Each) {
        for deviant in 0..GROUPS {
            self.group(deviant, |quest| {
                let apex = APEX_QUEST_BASE + quest;
                let listed = !self.table.contains(apex) || self.available(apex);
                if listed && self.table.contains(apex) {
                    each(apex);
                }
                listed
            });
        }
    }
    /// A Deviant's quests as its page lists them: in order, up to the first locked one (`0x783fb0`).
    fn deviant(&self, deviant: u32, each: Each) {
        self.group(deviant, |quest| {
            let listed = self.available(quest);
            if listed {
                each(quest);
            }
            listed
        });
    }
    /// A Deviant's quest IDs in order, until `go` says to stop: at most 16, the room each group has.
    fn group(&self, deviant: u32, mut go: impl FnMut(u32) -> bool) {
        let Some(selector) = cell(SELECTOR_CELL) else {
            return;
        };
        let count = memory::half(selector + GROUP_COUNTS + deviant * 2).unwrap_or(0) as u32;
        let at = call2(GROUP_GET, selector, deviant);
        for i in 0..count.min(16) {
            if at == 0 || !memory::word(at + i * 4).is_some_and(&mut go) {
                return;
            }
        }
    }
    /// The Deviant behind each row of the Deviant page.
    fn deviant_rows(&self) -> [Option<u32>; 8] {
        let rows = byte(self.counter + DEVIANT_ROWS).unwrap_or(0) as u32;
        // The draw passes the product on as a byte.
        let first = rows * memory::half(self.counter + DEVIANT_PAGE).unwrap_or(0) as u32 & 0xff;
        let mut ended = false;
        core::array::from_fn(|i| {
            let record = first + i as u32;
            let at = self.info + DEVIANT_RECORDS + record * 6;
            ended |= record >= GROUPS || memory::half(at).is_none_or(|monster| monster >= DEVIANT_MONSTERS);
            if ended { None } else { byte(at + 4).map(u32::from).filter(|&deviant| deviant < GROUPS) }
        })
    }
    fn list(&self, list: u32, each: Each) {
        let Some(selector) = cell(SELECTOR_CELL) else {
            return;
        };
        let at = call2(LIST_GET, selector, list);
        let count = call2(LIST_COUNT, selector, list) & 0xffff;
        let capacity = memory::word(base() + BOARD_STRIDE).and_then(wishfinder_core::board_capacity).unwrap_or(0);
        if at == 0 || count > capacity || !memory::readable(at, count as usize * 4) {
            return;
        }
        for quest in (0..count).filter_map(|i| memory::word(at + i * 4)) {
            if self.available(quest) {
                each(quest);
            }
        }
    }
    /// A star code's urgent pool as `0x783b48` fills the star page's row 16: available and not cleared.
    fn urgent(&self, code: u8, each: Each) {
        let (Some(selector), Some(clear)) = (cell(SELECTOR_CELL), cell(CLEAR_CELL)) else {
            return;
        };
        let Some(pool) = (code <= 4).then(|| memory::word(base() + URGENT_POOLS + code as u32 * 4)).flatten() else {
            return;
        };
        let count = memory::half(selector + 424 + pool * 2).unwrap_or(0) as u32;
        for i in 0..count.min(16) {
            let quest = memory::word(selector + 104 + pool * 64 + i * 4).unwrap_or(0);
            if quest != 0 && call2(0x523da4, clear + 0x42c, quest) & 0xff == 0 && self.available(quest) {
                each(quest);
            }
        }
    }
    /// A rank's Event row: the event quests on that code's row (`quests::event_on`). The game fills its lists
    /// 15..17 only when the row is opened (`0x54dcac`, `0x3bc234`), so they come from `EVENT_QUESTS`. They skip the
    /// availability test, as the game's list does.
    fn event(&self, code: u8, each: Each) {
        with_list(&EVENT_QUESTS, |quests| quests.iter().copied().filter(|&q| event_on(q, code)).for_each(each));
    }
    /// The star page's row bytes.
    fn star_rows(&self) -> [u8; 8] {
        core::array::from_fn(|i| byte(self.info + 0x61 + i as u32).unwrap_or(0xff))
    }
    /// One star page row, by its byte, as the page filler `0x54b994` opens it.
    fn star_row(&self, code: u8, row: u8, each: Each) {
        match row {
            0..=13 => self.list(u32::from(byte(base() + SLOT_LISTS + row as u32).unwrap_or(row + 1)), each),
            15 => self.event(code, each),
            16 => self.urgent(code, each),
            19 => self.list(HUNT_LIST, each),
            _ => {}
        }
    }
    /// Everything a star code's page holds: the stars the game shows, then its special rows.
    fn stars(&self, code: u8, each: Each) {
        let mut slots = [0xffu8; 8];
        let n = (call4(RANK_STARS, self.counter, code as u32, slots.as_mut_ptr() as u32, 0) as i8).clamp(0, 8) as usize;
        let specials =
            [byte(base() + STAR_CODES + code as u32 * 4 + 2), byte(base() + STAR_CODES + code as u32 * 4 + 3)];
        for row in slots[..n].iter().copied().chain(specials.into_iter().flatten().filter(|&r| r == 15 || r == 16)) {
            self.star_row(code, row, each);
        }
    }
}

/// The game's own label for a rank row kind, in its current language, 0 when it has none loaded.
fn game_label(kind: u32) -> u32 {
    (|| {
        let source = base() + LABEL_SOURCES + kind * 2;
        let getter = [0x55bc4c, 0x55bc7c][byte(source)? as usize & 1];
        let message = memory::word(base() + LABEL_MESSAGES + kind * 4)?;
        let text = call4(getter, cell(MESSAGE_CELL)?, byte(source + 1)? as u32, message, 0);
        let mut label = [0; 128];
        let mut length = 0;
        while text != 0 && length < label.len() {
            match byte(text + length as u32)? {
                0 => break,
                c => label[length] = c,
            }
            length += 1;
        }
        Some(label_of(&label[..length]))
    })()
    .unwrap_or(0)
}
