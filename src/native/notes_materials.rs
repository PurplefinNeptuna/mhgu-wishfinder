//! The Hunter's Notes materials window and the description beside the list.
use super::*;
use alloc::vec::Vec;
use wishfinder_core::store::Need;

/// The smithy's Req. Materials window (`cUIOShopCmnWindow`, vtable `0x176e640`, layout `shop_cmn_win`) beside the
/// entries list, for the selected entry's own four materials. The game's object factory `0x65c1e0(factory, DTI, 0,
/// 0)` makes it as the smithy makes its slot 10: the object finds its layout among the loaded resources (or creation
/// returns 0), gets a GUI holder and binds. Outside the smithy the layout is not loaded, so the page loads it first
/// by path (`sResource::create`, blocking), which registers it under the key the object's lookup uses, and drops its
/// own reference once the window holds one. It draws four 20-byte records through
/// the pointer at `+0x4c` whenever `+0x50 & 1` (`0x58a924`), reading its two title texts from message file 14, which
/// a quest does not load: the text setter clears a text it is given none for (`0x547564`), so the page keeps a copy
/// of both from the town and sets them after each draw the game had none for. Natives are in
/// `work/wishfinder/REQ_MATERIALS.md`.
pub(super) const UI_FACTORY_CELL: u32 = 0x18a1cd8;
pub(super) const MATERIALS_DTI: u32 = 0x189a7d8;
pub(super) const MATERIALS_VTABLE: u32 = 0x176e640;
pub(super) const MESSAGE_CELL: u32 = 0x1899220;
pub(super) const SHOP_MESSAGES: u32 = 14;
/// The window's title texts in the shop message file: "Req. Materials" and "Owned/Needed".
pub(super) const MATERIALS_TITLES: [u32; 2] = [0x1d, 0x99];
/// `sResource` (`create(this, dti, path, mode)` `0xbcad18`, mode 1 a blocking load; `release` `0xbc8414`) and the
/// `rGUI` class object.
pub(super) const RESOURCE_CELL: u32 = 0x2126a64;
pub(super) const RGUI_DTI: u32 = 0x212619c;
/// The window's layout by the game's language folder, as its slot 0x28 picks a file ID (`0x16305ac`: English for
/// every language past Italian); `~crc32` of each path is that file's key in the game's table.
pub(super) const MATERIALS_LAYOUTS: [&core::ffi::CStr; 5] = [
    c"eng\\GUI\\04_lobby\\shop\\shop_cmn_win",
    c"fre\\GUI\\04_lobby\\shop\\shop_cmn_win",
    c"spa\\GUI\\04_lobby\\shop\\shop_cmn_win",
    c"ger\\GUI\\04_lobby\\shop\\shop_cmn_win",
    c"ita\\GUI\\04_lobby\\shop\\shop_cmn_win",
];
/// The title texts as last found loaded (the town), for a quest; empty until then.
pub(super) static mut MATERIALS_TITLE_TEXT: [[u8; 64]; 2] = [[0; 64]; 2];
/// The game's two title texts, when its shop message file is loaded.
pub(super) fn materials_titles() -> Option<[u32; 2]> {
    let messages = cell(MESSAGE_CELL)?;
    let texts = MATERIALS_TITLES.map(|id| call4(0x55bc7c, messages, SHOP_MESSAGES, id, 0));
    texts.iter().all(|&t| t != 0).then_some(texts)
}
/// Copy the title texts while the game has them: at each town arrival and each opening of the page.
pub(super) fn cache_materials_titles() {
    let Some(texts) = materials_titles() else { return };
    for (slot, text) in texts.into_iter().enumerate() {
        let out = unsafe { &mut *core::ptr::addr_of_mut!(MATERIALS_TITLE_TEXT[slot]) };
        let mut len = 0;
        while len < out.len() - 1
            && let Some(b) = byte(text + len as u32).filter(|&b| b != 0)
        {
            out[len] = b;
            len += 1;
        }
        out[len] = 0;
    }
}
/// The live window, 0 when there is none.
pub(super) static MATERIALS: AtomicU32 = AtomicU32::new(0);
/// What the window draws: a word, then four records {u32 colour, u16 icon, u8 present, u8, u16 needed, u16 owned,
/// u32 0, char* name}, as the smithy's `0x6fa3d8` fills its own at `+0x2e20`.
pub(super) static mut MATERIALS_BLOCK: [u32; 21] = [0; 21];
pub(super) fn c_text_is(pointer: u32, text: &[u8]) -> bool {
    memory::readable(pointer, text.len() + 1)
        && unsafe { core::slice::from_raw_parts(pointer as *const u8, text.len() + 1) } == [text, &[0]].concat()
}
/// Make the window, hidden, when the page opens. The first window of a launch is logged; a failure names its step.
pub(super) fn materials_open() {
    if MATERIALS.load(Ordering::Relaxed) != 0 {
        return;
    }
    cache_materials_titles();
    match materials_make() {
        Ok(object) => {
            MATERIALS.store(object, Ordering::Relaxed);
            static LOGGED: AtomicBool = AtomicBool::new(false);
            if !LOGGED.swap(true, Ordering::Relaxed) {
                log::info!("WishFinder: materials window made");
            }
        }
        Err(step) => log::warn!("WishFinder: no materials window: {step}"),
    }
}
/// The window, hidden and pointed at `MATERIALS_BLOCK`, or the step that failed.
pub(super) fn materials_make() -> Result<u32, &'static str> {
    if !memory::word(base() + MATERIALS_DTI + 4).is_some_and(|name| c_text_is(name, b"cUIOShopCmnWindow")) {
        return Err("its class is not where 1.4.0 has it");
    }
    let factory = cell(UI_FACTORY_CELL).ok_or("no UI object factory")?;
    let resources = cell(RESOURCE_CELL)
        .filter(|_| memory::word(base() + RGUI_DTI + 4).is_some_and(|name| c_text_is(name, b"rGUI")))
        .ok_or("no resource manager")?;
    let path = MATERIALS_LAYOUTS[if language() < MATERIALS_LAYOUTS.len() { language() } else { 0 }];
    let layout = call4(0xbcad18, resources, base() + RGUI_DTI, path.as_ptr() as u32, 1);
    if layout == 0 {
        return Err("its layout did not load");
    }
    let object = call4(0x65c1e0, factory, base() + MATERIALS_DTI, 0, 0);
    call2(0xbc8414, resources, layout);
    if object == 0 {
        return Err("the game made no window");
    }
    if memory::word(object) != Some(base() + MATERIALS_VTABLE) || !memory::writable(object + 0x20, 0x34) {
        return Err("the game made another object; left alone");
    }
    unsafe {
        *core::ptr::addr_of_mut!(MATERIALS_BLOCK) = [0; 21];
        // Every UI mode may draw it (`0x56e2d8` tests this mask against the manager's mode).
        core::ptr::write_volatile((object + 0x20) as *mut u32, u32::MAX);
        core::ptr::write_volatile((object + 0x4c) as *mut u32, core::ptr::addr_of!(MATERIALS_BLOCK) as u32);
    }
    call1(0x56dfac, object);
    Ok(object)
}
/// The type name the window points at.
static mut TYPE_TEXT: [u8; wishfinder_core::store::NAME_BYTES] = [0; wishfinder_core::store::NAME_BYTES];
/// An entry's material type as one of the window's records, points for counts.
fn type_record(entry: usize) -> Option<[u32; 5]> {
    let cost = type_at(entry);
    let number = type_of(cost.item)?;
    let (data, name) = (types().get(number)?, type_name(number)?);
    let own = items_at(entry).map(|packed| Need { item: (packed >> 8) as u16, count: packed & 0xff });
    let mut needs: Vec<Need> = own.into_iter().filter(|need| need.item != 0).collect();
    needs.push(Need { item: cost.item, count: cost.count as u32 });
    needs.sort_by_key(|need| need.item);
    let held = Held::read();
    let points = types().owned(&needs, |item| held.count(item)).last().copied().unwrap_or(0);
    let text = unsafe { &mut *core::ptr::addr_of_mut!(TYPE_TEXT) };
    *text = name;
    Some([
        call4(0x560d3c, 0, data.color as u32, 1, 0),
        data.icon as u32 | 1 << 16,
        cost.count as u32 | points.min(0xffff) << 16,
        0,
        text.as_ptr() as u32,
    ])
}
/// Show entry `entry`'s materials, or hide the window for a row that has none (a material row, an empty row).
pub(super) fn materials_show(entry: Option<usize>) {
    let object = MATERIALS.load(Ordering::Relaxed);
    if object == 0 || memory::word(object) != Some(base() + MATERIALS_VTABLE) {
        return;
    }
    let mut block = [0u32; 21];
    let mut any = false;
    if let (Some(i), Some(items), Some(text)) =
        (entry, cell(ITEM_CELL), cell(ITEM_TEXT_CELL))
    {
        for (slot, material) in items_at(i).into_iter().enumerate() {
            let (item, count) = ((material >> 8) as u16, material & 0xff);
            if item == 0 || count == 0 || item as u32 > item_max() {
                continue;
            }
            let record = call2(0x194228, items, item as u32);
            let (Some(icon), Some(colour), Some(index)) =
                (byte(record + 0x18), byte(record + 0x19), memory::word(record + 8))
            else {
                continue;
            };
            let name = call2(0xb84114, text, index.wrapping_mul(2));
            if name == 0 {
                continue;
            }
            let at = 1 + slot * 5;
            block[at] = call4(0x560d3c, 0, colour as u32, 1, 0);
            // u16 icon, then the present byte.
            block[at + 1] = icon as u32 | 1 << 16;
            // u16 needed, u16 owned.
            block[at + 2] = count | owned(item).min(0xffff) << 16;
            block[at + 4] = name;
            any = true;
        }
        // After the materials: every recipe with a type has three materials at most.
        if let (Some(record), Some(slot)) = (type_record(i), (0..4).find(|slot| block[2 + slot * 5] == 0)) {
            block[1 + slot * 5..6 + slot * 5].copy_from_slice(&record);
            any = true;
        }
    }
    let shown = byte(object + 0x18).unwrap_or(0) != 0;
    if any {
        unsafe {
            *core::ptr::addr_of_mut!(MATERIALS_BLOCK) = block;
            let dirty = (object + 0x50) as *mut u32;
            core::ptr::write_volatile(dirty, core::ptr::read_volatile(dirty) | 1);
        }
        if !shown {
            call1(0x56de60, object);
        }
        // Draw now (vtable slot 0x4c, which also clears the dirty bit), so the titles set next are not cleared by
        // a later draw: the game's own when it has them, the copies when it has none (a quest).
        if let Some(draw) = memory::word(base() + MATERIALS_VTABLE + 0x4c) {
            let f: unsafe extern "C" fn(u32) = unsafe { core::mem::transmute(draw as usize) };
            unsafe { f(object) };
        }
        if materials_titles().is_none() {
            for (part, text) in unsafe { &*core::ptr::addr_of!(MATERIALS_TITLE_TEXT) }.iter().enumerate() {
                if text[0] != 0 {
                    // Instance 1 `Anm_title_m`, parts 1 and 2, as the draw sets them.
                    call4(0x56ea08, object, 1, part as u32 + 1, text.as_ptr() as u32);
                }
            }
        }
    } else if shown {
        call1(0x56dfac, object);
    }
}
/// Destroy the window as the game replaces a slot's object: its deleting destructor, vtable slot 4.
pub(super) fn materials_close() {
    let object = MATERIALS.swap(0, Ordering::Relaxed);
    if object == 0 || memory::word(object) != Some(base() + MATERIALS_VTABLE) {
        return;
    }
    // A loaded vtable holds absolute addresses.
    if let Some(destroy) = memory::word(base() + MATERIALS_VTABLE + 4) {
        let f: unsafe extern "C" fn(u32) = unsafe { core::mem::transmute(destroy as usize) };
        unsafe { f(object) };
    }
}
/// The description window follows the selected row as the game's fill drives it: shown (slot 0x18) with
/// the item through 0x5ba1b4 for a material or decoration, hidden (slot 0x1c) for equipment, which has no
/// item. Its byte +0x18 says whether it is shown.
pub(super) fn select(pouch: u32, cursor: u32) {
    let row = byte(cursor + 0xd).unwrap_or(0) as usize;
    // A material type has no description to show.
    let item = ROW_ITEMS.get(row).map(|r| r.load(Ordering::Relaxed) >> 16).filter(|&id| type_of(id as u16).is_none());
    let item = item.unwrap_or(0);
    let Some(window) = memory::word(pouch + DESCRIPTION).filter(|&w| w != 0) else {
        return;
    };
    let shown = byte(window + 0x18).unwrap_or(0) != 0;
    let slot = |offset: u32| memory::word(window).and_then(|vt| memory::word(vt + offset));
    let key = ROW_KEYS.get(row).map(|r| r.load(Ordering::Relaxed)).unwrap_or(0);
    // The materials window follows the selected entry; the materials list has no entries.
    let index = memory::half(cursor + 0x10).unwrap_or(0) as usize * ROWS_PER_PAGE as usize + row;
    materials_show((NOTES_LIST.load(Ordering::Relaxed) == 0 && key != 0).then_some(index));
    if item != 0 || key != 0 {
        if !shown && let Some(show) = slot(0x18) {
            let f: unsafe extern "C" fn(u32) = unsafe { core::mem::transmute(show as usize) };
            unsafe { f(window) };
        }
        if item != 0 {
            call4(0x5ba1b4, window, item, DESCRIPTION_MODE, 0);
        } else {
            equipment_description(window, row, key);
        }
        place_description(pouch, window);
    } else if shown && let Some(hide) = slot(0x1c) {
        let f: unsafe extern "C" fn(u32) = unsafe { core::mem::transmute(hide as usize) };
        unsafe { f(window) };
    }
}
/// Put the description window where the pouch screen's fill puts it (`0x5bb938` at `0x5bbdf4`): the sum
/// of the screen's GUI node positions 0 and 39 (`0x545a04(screen +0x24, node)`, four floats each), set
/// through `0x5ba2b8`. The window is shared, so without this it stays where its last user left it (the
/// tester saw it mid-screen after a quest).
pub(super) fn place_description(pouch: u32, window: u32) {
    let Some(gui) = memory::word(pouch + 0x24).filter(|&g| g != 0) else {
        return;
    };
    let (first, second) = (call2(0x545a04, gui, 0), call2(0x545a04, gui, 39));
    let (mut a, mut b) = ([0u8; 16], [0u8; 16]);
    if first == 0 || second == 0 || !memory::copy(first, &mut a) || !memory::copy(second, &mut b) {
        return;
    }
    let mut rect = [0f32; 4];
    for (i, out) in rect.iter_mut().enumerate() {
        let f = |v: &[u8; 16]| f32::from_le_bytes([v[i * 4], v[i * 4 + 1], v[i * 4 + 2], v[i * 4 + 3]]);
        *out = f(&a) + f(&b);
    }
    call2(0x5ba2b8, window, rect.as_ptr() as u32);
}
/// The description window for a weapon or armor row, filled part by part as its own draw fills them for an
/// item (`0x5ba1e0`, instance 0): part 2 the icon (the equipment icon setter instead of the item one),
/// part 6 the rarity (`0x56e704`, stored value), part 5 the text; parts 3 and 4 hidden. Its pending
/// item redraw (+0x52) is cleared so it cannot paint over these. The window's draw (`0x5ba0e0`, mode +0x4c
/// 0) shows instance 0 only while its item (u16 +0x50) is not 0, and the pouch's fill on the page's open
/// can leave 0 there (an empty first pouch slot), so an item is set first through the setter.
/// The kinsect name the description window points at while it shows a kinsect entry.
pub(super) static mut KINSECT_TEXT: [u8; wishfinder_core::store::NAME_BYTES] = [0; wishfinder_core::store::NAME_BYTES];
pub(super) fn equipment_description(window: u32, row: usize, key: u32) {
    if memory::half(window + 0x50) == Some(0) {
        call4(0x5ba1b4, window, 1, DESCRIPTION_MODE, 0);
    }
    let _ = write_byte(window + 0x52, 0);
    static EMPTY: [u8; 1] = [0];
    if (key >> 30) as u8 == KIND_KINSECT {
        // The kinsect's icon, rarity 0 (shown 1), which the smithy also gives a kinsect (`0x6f9278`), and its name as
        // the
        // text, as the smithy's kinsect card shows it; no glaive text.
        kinsect_icon(window, 0, 2, key as u16);
        call4(0x56e530, window, 0, 3, 0);
        call4(0x56e530, window, 0, 4, 0);
        call4(0x56e704, window, 0, 6, 0);
        let text = unsafe { &mut *core::ptr::addr_of_mut!(KINSECT_TEXT) };
        *text = kinsect_name(key as u16).unwrap_or([0; wishfinder_core::store::NAME_BYTES]);
        text[text.len() - 1] = 0;
        call4(0x56e808, window, 0, 5, text.as_ptr() as u32);
        return;
    }
    let gear = unsafe { &*core::ptr::addr_of!(ROW_GEAR[row]) };
    let icon: unsafe extern "C" fn(u32, u32, u32, u32, u32, u32) =
        unsafe { core::mem::transmute((base() + 0x56ea38) as usize) };
    unsafe { icon(window, 0, 2, gear.0.as_ptr() as u32, 0, 1) };
    call4(0x56e530, window, 0, 3, 0);
    call4(0x56e530, window, 0, 4, 0);
    let (category, number) = ((key >> 16 & 0xff) as u16, key as u16);
    if let Some(rarity) = equipment_virtual(category, number, 0x1c, 0) {
        call4(0x56e704, window, 0, 6, rarity & 0xff);
    }
    call4(0x56e808, window, 0, 5, description(key).unwrap_or(EMPTY.as_ptr() as u32));
}
/// A kinsect's icon on icon sheet 1 (`0x56e6a8(object, instance, part, sheet, id)`): 49 - its `cInsectData` mType, 47
/// for mType 0, the value the kinsect screen keeps beside the kinsect's name (`0x702b7c`, window +0x3094) and the icon
/// its level-up row draws (Bullshroud, mType 2: 47). The colour is `0x560d3c` of 0.
pub(super) fn kinsect_icon_id(id: u16) -> u32 {
    let data = cell(EQUIP_CELL).map_or(0, |equip| call2(0x13f518, equip, id as u32));
    let kind = if data != 0 { memory::word(data + 4).unwrap_or(0) } else { 0 };
    if kind == 0 { 0x2f } else { 49u32.wrapping_sub(kind) }
}
pub(super) fn kinsect_icon(object: u32, instance: u32, part: u32, id: u16) {
    sheet_icon(object, instance, part, (1, kinsect_icon_id(id)), 0);
}
/// Icon `(sheet, id)` in the game's item color `color`; items and material types are on sheet 0.
pub(super) fn sheet_icon(object: u32, instance: u32, part: u32, (sheet, icon): (u32, u32), color: u8) {
    let set: unsafe extern "C" fn(u32, u32, u32, u32, u32) =
        unsafe { core::mem::transmute((base() + 0x56e6a8) as usize) };
    unsafe { set(object, instance, part, sheet, icon) };
    call4(0x56e6fc, object, instance, part, call4(0x560d3c, 0, color as u32, 1, 0));
}
