//! The native rows a pin goes on: quest board, item list and smithy rows.
use super::*;

pub struct Rows {
    pub rows: [Option<Row>; 8],
    pub texture: &'static MtDti,
}
/// Rows hold callback-scoped pointers; nothing is retained past the caller's hook.
fn read_rows(holder: u32, instances: [u32; 8], layout: &'static Layout) -> Option<Rows> {
    if !memory::readable(holder, 0x29c) || method(holder, 0xac).is_none() {
        return None;
    }
    let count = memory::word(holder + 0x298)?;
    if count > 512 {
        return None;
    }
    let texture = MtDti::find("cGUIObjTexture")?;
    let root = MtDti::find("cGUIObjRoot")?;
    if texture.size() != TEXTURE_BYTES || root.size() != 176 {
        return None;
    }
    let mut rows = [None; 8];
    for (row, index) in rows.iter_mut().zip(instances) {
        *row = (|| {
            let (table, local) = if index < count {
                (memory::word(holder + 0xf8)?, index)
            } else {
                (memory::word(holder + 0x294)?, index - count)
            };
            if !memory::readable(table, (local as usize + 1) * 4) {
                return None;
            }
            let instance = memory::word(table.checked_add(local * 4)?)?;
            Row::read(
                instance,
                layout,
                root as *const _ as u32,
                texture as *const _ as u32,
            )
        })();
    }
    Some(Rows { rows, texture })
}
/// The eight rows of the normal counter list, after its builder ran.
pub fn quest_rows(ui: u32) -> Option<Rows> {
    read_rows(holder(ui, 5)?, core::array::from_fn(|i| 16 + i as u32), &QUEST_ROW)
}
/// The quest list's GUI holder when it shows GUI identity `identity`: 5 the quest rows, 4 the
/// rank and star rows (the builders `0x616164` and `0x616574` select it through `0x56e61c`).
fn holder(ui: u32, identity: u32) -> Option<u32> {
    let holder = memory::word(ui.checked_add(0x24)?)?;
    if !memory::readable(holder, 0x29c) {
        return None;
    }
    let get: unsafe extern "C" fn(u32) -> u32 =
        unsafe { core::mem::transmute((base() + 0x546f28) as usize) };
    (unsafe { get(holder) } == identity).then_some(holder)
}
/// The eight rows of the rank and star pages: instances 8..14 and 24 (the star builder's table
/// `0x1635118`; the rank builder uses the first five).
pub fn list_rows(ui: u32) -> Option<Rows> {
    read_rows(holder(ui, 4)?, [8, 9, 10, 11, 12, 13, 14, 24], &LIST_ROW)
}
/// The list rows of the smithy's menu object: instances 7..14 (table main+0x16254dc).
pub fn smithy_rows(menu: u32) -> Option<Rows> {
    read_rows(memory::word(menu.checked_add(0x24)?)?, core::array::from_fn(|i| 7 + i as u32), &SMITHY_ROW)
}
