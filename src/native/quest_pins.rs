//! Quest counter pins on the quest rows. The pages above them are in `counter_pages`.
use super::*;

/// Runs after the normal counter row builder, which the counter's update (vtable slot
/// 0x24, main+0x6e243c) reaches every frame through main+0x54d030. A quest with nothing
/// to show hides the pin that the reused row may still carry from another quest.
pub fn rows(ui: u32, quests: u32) {
    pin_rows(ui, core::array::from_fn(|i| memory::word(quests.wrapping_add(i as u32 * 4)).unwrap_or(0)));
}
/// Marks the eight quest rows by their `cQuestData`, 0 for a row with no quest.
pub(super) fn pin_rows(ui: u32, quests: [u32; 8]) {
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
    let rank = hunter_rank();
    let step = STEP.load(Ordering::Relaxed);
    for (row, data) in rows.rows.into_iter().zip(quests) {
        let Some(row) = row else {
            error(64);
            continue;
        };
        let source = Some(data)
            .filter(|&data| data != 0 && memory::readable(data, 0x110))
            .and_then(|data| memory::word(data + 8))
            .and_then(|id| cycle(&table.best_by_shape(id, enabled, rank, wanted), step));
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
