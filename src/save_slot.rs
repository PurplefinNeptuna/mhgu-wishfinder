//! Which of the game's three save slots is loaded. `sFestaSaveData` (cell `0x188c76c`, object vtable `0x1754b20`,
//! 140 bytes, constructor `0x3df014`) keeps the slot its save and load windows work on at +0x40, a u32 counted
//! from 0. Its save flow 2 (`0x3e1308`) writes that slot (`0x3e1648` calls the slot writer `0x3e0980`) and never
//! sets it, so through play it holds the slot the game loaded (inference from the bytes). The title screen's
//! windows set it from the slot cursor (`0x3e2a68`). Research: the mhgu-understanding `references/save-data.md`.
use crate::memory;
use core::sync::atomic::Ordering;

const SAVE_DATA_CELL: u32 = 0x188c76c;
const SAVE_DATA_VTABLE: u32 = 0x1754b20;
const SLOT: u32 = 0x40;

/// The slot from 0, or None while there is no `sFestaSaveData` (or the cell holds something else) or the field
/// holds no slot.
pub fn current() -> Option<usize> {
    let base = memory::BASE.load(Ordering::Relaxed);
    let object = memory::word(base + SAVE_DATA_CELL).filter(|&object| object != 0)?;
    if memory::word(object) != Some(base + SAVE_DATA_VTABLE) {
        return None;
    }
    let slot = memory::word(object + SLOT)? as usize;
    (slot < wishfinder_core::text::SLOTS).then_some(slot)
}
