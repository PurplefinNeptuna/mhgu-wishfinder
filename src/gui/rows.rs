//! The native rows a pin goes on: quest board, item list and smithy rows.
use super::*;
use wishfinder_core::counter_rows::Label;

pub struct Rows {
    pub rows: [Option<Row>; 8],
    pub texture: &'static MtDti,
}
/// A GUI instance by index: the holder's own table, then the added one past its count.
fn instance_at(holder: u32, index: u32) -> Option<u32> {
    let count = memory::word(holder + 0x298).filter(|&c| c <= 512)?;
    let (table, local) = if index < count {
        (memory::word(holder + 0xf8)?, index)
    } else {
        (memory::word(holder + 0x294)?, index - count)
    };
    memory::word(table.checked_add(local.checked_mul(4)?)?)
}
/// Rows hold callback-scoped pointers; nothing is retained past the caller's hook.
fn read_rows(holder: u32, instances: [u32; 8], layout: &'static Layout) -> Option<Rows> {
    if !memory::readable(holder, 0x29c) || method(holder, 0xac).is_none() {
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
            let instance = instance_at(holder, index)?;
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
/// The rows of the rank and star pages: instances 8..14 and 24 (the star builder's table
/// `0x1635118`; the rank builder uses the first five).
const LIST_INSTANCES: [u32; 8] = [8, 9, 10, 11, 12, 13, 14, 24];
pub fn list_rows(ui: u32) -> Option<Rows> {
    read_rows(holder(ui, 4)?, LIST_INSTANCES, &LIST_ROW)
}
/// The row's two label texts: every draw shows one and hides the other (table `0x1635288`).
const LABEL_OBJECTS: [u32; 2] = [3, 4];
/// Stops a damaged glyph list; the longest shipped label has 22 characters, plus a few other nodes.
const MAX_GLYPHS: usize = 256;
/// A text node's kind for a letter, as `0xa45968` tests it.
const LETTER: u32 = 4;
/// What each rank page row shows, as `counter_rows::Label` values, 0 where none can be read. Call it
/// after the page is drawn, when the shown texts are this page's.
pub fn list_labels(ui: u32) -> [u32; 8] {
    let (Some(holder), Some(message)) = (holder(ui, 4), MtDti::find("cGUIObjMessage")) else {
        return [0; 8];
    };
    let dti = message as *const _ as u32;
    LIST_INSTANCES.map(|index| {
        let objects = instance_at(holder, index).and_then(|instance| memory::word(instance + 0xd8));
        LABEL_OBJECTS
            .iter()
            .find_map(|i| {
                let text = memory::word(objects? + i * 4)?;
                // Bit 0 of an object's flags is its displayed state.
                (memory::word(text + 0x54)? & 1 != 0 && is_type(text, dti)).then(|| glyphs(text)).flatten()
            })
            .unwrap_or(0)
    })
}
/// The characters of a `cGUIObjMessage`. The setter `0xa55228` parses its string into the list at +0xa4:
/// each node has the next one at +0 and its kind in the byte at +0x28. A letter (kind 4) has at +0xc its font
/// record, whose first word is the character (`0xa42430`, `0xb82684`). Every list starts with nodes of other
/// kinds, such as the font (0) and the size (1), which keep something else at +0xc (`0xa4146c`).
fn glyphs(text: u32) -> Option<u32> {
    let mut label = Label::new();
    let mut node = memory::word(text + 0xa4)?;
    for _ in 0..MAX_GLYPHS {
        if node == 0 {
            return (label.value() != 0).then_some(label.value());
        }
        if memory::word(node + 0x28)? & 0xff == LETTER {
            let record = memory::word(node + 0xc)?;
            if record != 0 {
                label.push(memory::word(record)?);
            }
        }
        node = memory::word(node)?;
    }
    None
}
/// The list rows of the smithy's menu object: instances 7..14 (table main+0x16254dc).
pub fn smithy_rows(menu: u32) -> Option<Rows> {
    read_rows(memory::word(menu.checked_add(0x24)?)?, core::array::from_fn(|i| 7 + i as u32), &SMITHY_ROW)
}
