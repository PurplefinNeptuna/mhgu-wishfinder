//! The Smithy lists: R3 (or L3) toggles, pins, the top menu row, and the hooks that report a craft or upgrade.
use super::*;
use wishfinder_core::smithy_list;

pub(super) struct Selected {
    pub(super) key: u32,
    pub(super) kind: u8,
    pub(super) category: u16,
    pub(super) number: u16,
    pub(super) level: u8,
    pub(super) row: u32,
}
/// Whether a decoration row is its item's second recipe. The row builder `0x6fdb84` puts the
/// recipe index at row+4 and looks it up in the table at window+0x1f18 (`0x4c0e60`: count +0x64,
/// 20-byte objects at +0x6c, item from virtual +0x18). `decoCreate.dcd` is sorted by item and its
/// 33 two-recipe decorations sit side by side, so the twin is the object before.
pub(super) fn second_recipe(this: u32, row: u32, item: u16) -> Option<bool> {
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
pub(super) fn selected(this: u32, kind: u8, index: u8) -> Option<Selected> {
    if index >= 8 {
        return None;
    }
    let row = this.checked_add(ROWS + index as u32 * ROW_BYTES)?;
    let category = memory::half(this + 0x5c)?;
    let number = memory::half(row + 2)?;
    let level = if kind == KIND_DECORATION { second_recipe(this, row, number)? as u8 } else { byte(row + 9)? };
    (number != 0).then_some(Selected { key: key(kind, category, number, level), kind, category, number, level, row })
}
/// Whether WishFinder owns this list screen. KatSmithy replaces weapon and armor crafting
/// only, so beside it decorations (state 5) and upgrades (state 7) stay WishFinder's.
pub(super) fn our_screen(state: u8) -> bool {
    !KATSMITHY.load(Ordering::Relaxed) || matches!(state, 5 | 7)
}
/// An Insect Glaive's kinsect screens (level up, jelly feeding): state 7 with +0x5c 0x14 and +0x4a 1. Their rows
/// (`0x70181c`) are the kinsect's: its ID and target level, never a glaive.
pub(super) fn kinsect_screen(this: u32) -> bool {
    memory::half(this + 0x5c) == Some(0x14) && byte(this + 0x4a) == Some(1)
}
/// The kind of row R3 lists on this screen: a list screen WishFinder owns, with the cursor on the rows.
pub(super) fn r3_list(this: u32, state: u32) -> Option<u8> {
    let kind = match (state & 0xff, (state >> 8) & 0xff, (state >> 16) & 0xff) {
        (3, 0, _) => KIND_CRAFT,
        (5, 0, _) => KIND_DECORATION,
        (7, 0x19, 0) if kinsect_screen(this) => KIND_KINSECT,
        (7, 0x19, 0) => KIND_UPGRADE,
        _ => return None,
    };
    our_screen((state & 0xff) as u8).then_some(kind)
}
/// The wishlist toggle is the left stick's click (`[Smithy] stick = left`) in place of the right stick's.
pub static LEFT_STICK: AtomicBool = AtomicBool::new(false);
/// The toggle's menu-pressed bit and its button guide icon.
fn toggle_button() -> (u32, u32) {
    if LEFT_STICK.load(Ordering::Acquire) { (L3, ICON_L3) } else { (R3, ICON_R3) }
}
/// Called after the smithy's update, which sets the screen's button guide: the stick's label shows
/// beside the game's own wherever R3 lists the row, and goes when the screen changes. KatSmithy's crafting
/// screens are its own, so `our_screen` keeps the label off them and on the game's upgrade and decoration lists.
pub fn smithy_guide(this: u32) {
    let shown = memory::word(this) == Some(base() + SMITHY_VTABLE)
        && memory::word(this + 4).is_some_and(|state| r3_list(this, state).is_some());
    // On the page's list (sub-state 0), Y removes the row's entry.
    let page = memory::word(this) == Some(base() + SMITHY_VTABLE)
        && byte(this + 4) == Some(PAGE_STATE)
        && byte(this + 5) == Some(0);
    let want: &[(u32, &'static str)] = if shown {
        &[(toggle_button().1, words().toggle)]
    } else if page {
        &[(ICON_Y, words().remove)]
    } else {
        &[]
    };
    guide_sync(want);
}
/// The smithy's top menu (state 1): its label block at +0x2d14 (byte style 7, u16 +2 = 0, then {u32 flags,
/// char* text} rows at +0x2d18 + row*8, room for 7) and its cursor at +0x1f64, whose row count the top panel
/// draws (`0x592ffc`). The game sets four rows on the open, on B from a submenu and on leaving Upgrade
/// Equipment (`0x54edec(cursor, 4, 1, 0)`), the only writers of state 1, so the fifth goes back on whenever
/// the count reads 4. A on it stores 4 in +0x4c and the game does nothing more; `hold_a` keeps A from it all the same.
pub(super) const MENU_LABELS: u32 = 0x2d14;
pub(super) const TOP_CURSOR: u32 = 0x1f64;
pub(super) const MENU_ROW: u32 = 4;
/// The row WishFinder's entry is on: `MENU_ROW`, or the next one when another plugin's label already holds
/// `MENU_ROW` in a five-row menu. Free Transmog does that after every smithy update (5 rows, its label in row 4,
/// style byte 9), so with it the entry is the sixth row; `shop_top.gui` has seven panels.
pub(super) static MENU_AT: AtomicU32 = AtomicU32::new(MENU_ROW);
/// The label text WishFinder last wrote, which tells its row from another plugin's.
pub(super) static MENU_LABEL: AtomicU32 = AtomicU32::new(0);
/// How many updates in a row WishFinder's help line went up for its row; the game shows its own on every cursor
/// move.
pub(super) static MENU_HELP: AtomicU32 = AtomicU32::new(0);
/// The smithy's top menu, where WishFinder's row goes: state 1, the top label block (style 7, or 9 as Free Transmog
/// stores it).
pub(super) fn top_menu(this: u32) -> bool {
    memory::word(this) == Some(base() + SMITHY_VTABLE)
        && byte(this + 4) == Some(1)
        && matches!(byte(this + MENU_LABELS), Some(7 | 9))
        && memory::half(this + MENU_LABELS + 2) == Some(0)
}
/// The smithy's input lock: while this float is above 0 the game masks A itself (`0x6f1b6c`).
const INPUT_LOCK: u32 = 0xa8;
/// Whether `hold_a` took A out of the pad word for the update that runs now.
static A_HELD: AtomicBool = AtomicBool::new(false);
/// Before the smithy's update: A on WishFinder's top row is kept from it. The game ignores A past its fourth row, but
/// umhguex rewrites that branch (`0x6f23a0`) so that A on any row past the fourth opens Upgrade Equipment. The update
/// copies the pad word into +0x6c, so an A left there beforehand shows when it returned early.
fn hold_a(this: u32, pad: u32) {
    let cursor = this + TOP_CURSOR;
    let row = MENU_AT.load(Ordering::Relaxed);
    let label = MENU_LABEL.load(Ordering::Relaxed);
    let on_ours = label != 0
        && byte(cursor + 0xd) == Some(row as u8)
        && memory::word(this + MENU_LABELS + 8 + row * 8) == Some(label)
        && memory::word(this + INPUT_LOCK).is_some_and(|lock| f32::from_bits(lock) <= 0.0);
    let (Some(pressed), Some(copy)) = (memory::word(pad + PAD_PRESSED), memory::word(this + 0x6c)) else {
        return;
    };
    if on_ours && pressed & A != 0 && write_word(this + 0x6c, copy | A) {
        A_HELD.store(write_word(pad + PAD_PRESSED, pressed & !A), Ordering::Relaxed);
    }
}
/// After the update: A goes back into the pad word. Where the update ran, +0x6c and +0x4c then read as the game leaves
/// them for A on a row; where it returned early, +0x6c has no A, so nothing opens.
fn give_back_a(this: u32) {
    if !A_HELD.swap(false, Ordering::Relaxed) {
        return;
    }
    if let Some(pad) = cell(PAD_CELL) {
        let _ = write_word(pad + PAD_PRESSED, memory::word(pad + PAD_PRESSED).unwrap_or(0) | A);
    }
    let copy = memory::word(this + 0x6c).unwrap_or(0);
    let _ = write_word(this + 0x6c, copy ^ A);
    if copy & A == 0 {
        let _ = write_byte(this + 0x4c, MENU_AT.load(Ordering::Relaxed) as u8);
    }
}
/// The craft and decoration lists' entries in the window (`smithy_list`).
pub(super) fn list_entries(this: u32) -> Option<u32> {
    let offset = smithy_list::entries(memory::word(base() + smithy_list::OFFSET_ADD)?)?;
    this.checked_add(offset)
}
/// Called after the smithy's update: WishFinder's page while it is open, else the fifth top row, its help
/// line, and A on it, which opens the page.
pub fn smithy_menu(this: u32) {
    give_back_a(this);
    if memory::word(this) == Some(base() + SMITHY_VTABLE) && byte(this + 4) == Some(PAGE_STATE) {
        page_step(this);
        return;
    }
    if !top_menu(this) {
        MENU_HELP.store(0, Ordering::Relaxed);
        return;
    }
    let cursor = this + TOP_CURSOR;
    let rows = memory::half(cursor + 0x14).map_or(0, u32::from);
    let ours = Some(MENU_LABEL.load(Ordering::Relaxed));
    let text = |row: u32| memory::word(this + MENU_LABELS + 8 + row * 8);
    let next = MENU_ROW + 1;
    // The game's four rows again beside the MHGU SDK's copy (`smithy_top`): WishFinder's row goes straight to the
    // sixth, and the cursor moves as the SDK moves it when it adds its row at 3, which six rows keep it from doing.
    let beside_copy = rows == MENU_ROW && FOREIGN_MENU.load(Ordering::Relaxed);
    if let Some(at) = byte(cursor + 0xd).filter(|&at| beside_copy && at > 2) {
        let _ = write_byte(cursor + 0xd, at + 1);
    }
    let foreign_fifth = (rows == next + 1 && text(next) == ours) || (rows == next && text(MENU_ROW) != ours);
    let row = if beside_copy || foreign_fifth { next } else { MENU_ROW };
    MENU_AT.store(row, Ordering::Relaxed);
    if rows == row || beside_copy {
        // Keep the player's row (`keep` 1); the label is a plain char*, as the game's message texts are.
        call4(0x54edec, cursor, row + 1, 1, 1);
        let entry = this + MENU_LABELS + 4 + row * 8;
        let label = words().label.as_ptr() as u32;
        if write_word(entry, 1) && write_word(entry + 4, label) {
            MENU_LABEL.store(label, Ordering::Relaxed);
        }
        MENU_HELP.store(0, Ordering::Relaxed);
    }
    if byte(cursor + 0xd) != Some(row as u8) {
        MENU_HELP.store(0, Ordering::Relaxed);
        return;
    }
    // The game's move put its own line up (the help table at 0x16500cc has four rows): replace it once. The MHGU
    // SDK puts the game's fourth line up on a move to any row past its own, after WishFinder when it hooked the
    // smithy later, so beside its copy of the labels the line goes up on the next update too.
    let times = if FOREIGN_MENU.load(Ordering::Relaxed) { 2 } else { 1 };
    let shown = MENU_HELP.load(Ordering::Relaxed);
    if shown < times {
        MENU_HELP.store(shown + 1, Ordering::Relaxed);
        help_line(words().smithy_help);
    }
    if memory::word(this + 0x6c).is_some_and(|pressed| pressed & A != 0) && byte(this + 0x4c) == Some(row as u8) {
        page_open(this);
    }
}
/// The shop list's header block sits at the smithy object's +0x2d50; the list object keeps a pointer to it at +0x50.
pub(super) const LIST_BLOCK: u32 = 0x2d50;
/// Called after the shop list's update (`0x58b908`, every shop's `cUIOFacilityShopMenu`), which sets the header
/// (pane 5, text 1) from a message table by the block's +0xd each frame. On WishFinder's page it reads the wishlist's
/// name.
pub fn shop_list(list: u32) {
    let Some(window) = memory::word(list + 0x50).and_then(|block| block.checked_sub(LIST_BLOCK)) else {
        return;
    };
    // Other shops' lists share the update, so only the smithy's is touched; the picker keeps the game's header.
    let picking = byte(window + 5).is_some_and(|sub| (PICK_LIST..=PICK_TOTAL).contains(&sub));
    if memory::word(window) == Some(base() + SMITHY_VTABLE) && byte(window + 4) == Some(PAGE_STATE) && !picking {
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
    if top_menu(this) {
        hold_a(this, pad);
    }
    if memory::word(pad + PAD_PRESSED).unwrap_or(0) & toggle_button().0 == 0 || !ours {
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
    // A weapon's or armor piece's row names its material type (+6) and the points it needs (+0xa).
    let mut mtype = Material::default();
    if matches!(row.kind, KIND_CRAFT | KIND_UPGRADE)
        && let (Some(number), Some(count)) = (memory::half(row.row + 6), byte(row.row + 0xa))
        && number != 0
        && number & TYPE == 0
        && count != 0
    {
        mtype = Material { item: TYPE | number, count };
        any = true;
    }
    let was_listed = listed(row.key);
    // A step a chain target needs stays until the target goes or the step is made.
    if !any || protected(row.key) {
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
    // A kinsect level-up remembers its glaive: the box slot the screen's box cursor names.
    let glaive =
        if row.kind == KIND_KINSECT { box_cursor_index(this).map_or(0, |slot| slot.saturating_add(1)) } else { 0 };
    let name = name.unwrap_or_else(|| name_from(b"?"));
    let entry = Entry { key: row.key, owner: OWN, materials, mtype, name, glaive };
    CAPTURED.push(entry);
    sound(if was_listed { SOUND_CANCEL } else { SOUND_ACCEPT });
}
/// Called after the smithy's update. A row of the visible list on the list gets a
/// pin, and any other row loses one. Row checks are syscalls, so this does the full
/// pass when the page or list changes and every few frames, which also covers a newly
/// opened menu showing the same page.
pub fn smithy_pins(this: u32) {
    if memory::word(this) != Some(base() + SMITHY_VTABLE)
        || entries().is_empty() && SMITHY_SIGNATURE.load(Ordering::Relaxed) == 0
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
    .filter(|_| our_screen(state));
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
    if SMITHY_SIGNATURE.swap(signature.max(1), Ordering::Relaxed) == signature.max(1) && calls % SMITHY_FULL_PASS != 0 {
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
pub(super) const EQUIP_BOX_CELL: u32 = 0x1856fe8;
/// The box record the weapon upgrade `0x70301c` works on, as it picks it: index
/// `+0x20c0 (u16) * +0x20be * +0x20bf + (+0x20be * +0x20bd + +0x20bc) & 0xff`, low 16 bits, through
/// the getter `0x143894(box, 0, index)`. Returns the record and its u16 +4 (type bits 0..4, level
/// from 0 in bits 5..9) and +6 (number).
pub fn upgrade_record(this: u32) -> Option<(u32, u16, u16)> {
    let index = box_cursor_index(this)? as u32;
    let record = call4(0x143894, cell(EQUIP_BOX_CELL)?, 0, index, 0);
    if record == 0 {
        return None;
    }
    Some((record, memory::half(record + 4)?, memory::half(record + 6)?))
}
/// The box index under the upgrade screen's box cursor, as `0x70301c` computes it.
pub(super) fn box_cursor_index(this: u32) -> Option<u16> {
    let at = |offset: u32| byte(this + offset).map(u32::from);
    let (bc, bd, be, bf) = (at(0x20bc)?, at(0x20bd)?, at(0x20be)?, at(0x20bf)?);
    let c0 = memory::half(this + 0x20c0)? as u32;
    Some(((c0 * be * bf + ((be * bd + bc) & 0xff)) & 0xffff) as u16)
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
