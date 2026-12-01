//! The smithy's top menu when another plugin draws it from its own copy of the labels.
//!
//! The MHGU SDK (`mhgu-sdk.nro`, the frontier weapons' framework, read at build 559686b6) hooks the shop top
//! panel's update `0x592fe0`. On the smithy's top menu it copies the label header and the game's four rows to its
//! stack, puts its own row at 3 and the game's fourth at 4, points the panel's labels (+0x54) at that copy for the
//! call, and sets five rows when the cursor shows four. Nothing past the game's four rows reaches the copy, so
//! WishFinder's row could never show there. The panel's body `0x592ffc`, which `0x592fe0` tail-calls, runs inside
//! that swap in either load order; WishFinder draws it from a copy of whatever table the panel holds, with its own
//! row added after the five, and restores the pointer after the body.
use super::*;

/// The label header (one word) and seven `{u32 flags, char* text}` rows: `shop_top.gui` has seven panels.
const TABLE_WORDS: usize = 1 + 7 * 2;
/// The copy the panel's body reads during one call. Game thread only, and never kept past the call.
static TABLE: [AtomicU32; TABLE_WORDS] = [const { AtomicU32::new(0) }; TABLE_WORDS];
/// Whether the last top panel drew from another plugin's copy: WishFinder's help line then goes up twice.
pub(super) static FOREIGN_MENU: AtomicBool = AtomicBool::new(false);

/// Before the top panel's body (`panel` is the `cUIOShopTopPanel`): the label pointer to put back after the
/// body, or 0 when WishFinder left the panel alone.
pub fn top_panel_before(panel: u32) -> u32 {
    let Some(cursor) = memory::word(panel + 0x4c) else {
        return 0;
    };
    let Some(window) = cursor.checked_sub(TOP_CURSOR) else {
        return 0;
    };
    let ours = MENU_LABEL.load(Ordering::Relaxed);
    if ours == 0 || !top_menu(window) {
        return 0;
    }
    let Some(labels) = memory::word(panel + 0x54) else {
        return 0;
    };
    let real = window + MENU_LABELS;
    let foreign = labels != real;
    FOREIGN_MENU.store(foreign, Ordering::Relaxed);
    let rows = memory::half(cursor + 0x14).map_or(0, u32::from);
    let text = |row: u32| memory::word(real + 8 + row * 8);
    let at = MENU_ROW + 1;
    if !foreign {
        // The copy stopped coming while WishFinder's row was the sixth after its own fifth: back to five.
        if rows == at + 1 && text(MENU_ROW) == Some(ours) && text(at) == Some(ours) {
            call4(0x54edec, cursor, at, 1, 1);
            MENU_AT.store(MENU_ROW, Ordering::Relaxed);
        }
        return 0;
    }
    // Five rows in the copy, WishFinder's the sixth; the real table holds it too, so `smithy_menu` keeps it.
    if rows != at + 1 || MENU_AT.load(Ordering::Relaxed) != at {
        call4(0x54edec, cursor, at + 1, 1, 1);
        if !(write_word(real + 4 + at * 8, 1) && write_word(real + 8 + at * 8, ours)) {
            return 0;
        }
        MENU_AT.store(at, Ordering::Relaxed);
    }
    let words = 1 + at as usize * 2;
    for (i, slot) in TABLE.iter().take(words).enumerate() {
        let Some(value) = memory::word(labels + i as u32 * 4) else {
            return 0;
        };
        slot.store(value, Ordering::Relaxed);
    }
    TABLE[words].store(1, Ordering::Relaxed);
    TABLE[words + 1].store(ours, Ordering::Relaxed);
    if !write_word(panel + 0x54, TABLE.as_ptr() as u32) {
        return 0;
    }
    labels
}

/// After the top panel's body: the label pointer `top_panel_before` replaced goes back.
pub fn top_panel_after(panel: u32, labels: u32) {
    if labels != 0 {
        let _ = write_word(panel + 0x54, labels);
    }
}
