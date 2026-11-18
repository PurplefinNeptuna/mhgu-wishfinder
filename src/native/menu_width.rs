//! Hunter's Notes' side menu at the width of the pouch layout's wider twin, so "Remove chain" fits.
//! `menu_itemPouch.gui` has the narrow menu the pouch uses (node 6 `Null_choice`, frame 7 at scale 5.9,
//! separators 25 drawn 114 wide, cursor 49 at scale 57) and a twin 62 wider to its left (`Null_choice_player`
//! 62 further left, frame 29 at 9, separators 176 wide, cursor 48 at 88). All four draw rightward from their
//! node's origin, so the narrow menu takes the twin's scales and moves 62 left, keeping its right edge.
//! Pane `n` is `0x545a04(gui, n)` - 0x90: x at +0x90, x scale at +0xa0; the setters (`0xa3682c`, `0xa368b0`)
//! store the float and set dirty bit 0x10000 at +0x54. The plugin is soft-float, so it writes them as they do.
use super::*;

const SHIFT: f32 = 62.0;
/// (node, wide x scale): the frame, the separators (176 / 114) and the cursor.
const WIDE: [(u32, f32); 3] = [(7, 9.0), (25, 176.0 / 114.0), (49, 88.0)];
const POSITION: u32 = 6;
/// The narrow values while widened: x of node 6, then the three scales; 0 = not widened.
static SAVED: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];

fn pane(gui: u32, node: u32) -> Option<u32> {
    let at = call2(0x545a04, gui, node);
    (at >= 0x1000 && memory::writable(at - 0x90, 0xa8)).then_some(at - 0x90)
}
fn set(pane: u32, offset: u32, value: f32) {
    let _ = write_word(pane + offset, value.to_bits());
    let flags = memory::word(pane + 0x54).unwrap_or(0);
    let _ = write_word(pane + 0x54, flags | 0x10000);
}

/// After the game placed and filled the menu (`0x5bc188`, `0x5c5500`): widen it to the left.
pub(super) fn widen_menu(gui: u32) {
    let Some(position) = pane(gui, POSITION) else { return };
    let mut panes = [0; 3];
    for (slot, (node, _)) in panes.iter_mut().zip(WIDE) {
        let Some(p) = pane(gui, node) else { return };
        *slot = p;
    }
    let x = memory::word(position + 0x90).unwrap_or(0);
    // Already wide (opened twice without a close): keep the narrow values saved first.
    if SAVED[0].load(Ordering::Relaxed) == 0 {
        SAVED[0].store(x, Ordering::Relaxed);
        for (i, p) in panes.iter().enumerate() {
            SAVED[i + 1].store(memory::word(p + 0xa0).unwrap_or(0), Ordering::Relaxed);
        }
    }
    set(position, 0x90, f32::from_bits(SAVED[0].load(Ordering::Relaxed)) - SHIFT);
    for (p, (_, scale)) in panes.iter().zip(WIDE) {
        set(*p, 0xa0, scale);
    }
}

/// On close or release: the narrow values back, so the pouch's own menu is as the game left it.
pub(super) fn narrow_menu(gui: u32) {
    let x = SAVED[0].swap(0, Ordering::Relaxed);
    if x == 0 {
        return;
    }
    if let Some(p) = pane(gui, POSITION) {
        set(p, 0x90, f32::from_bits(x));
    }
    for (i, (node, _)) in WIDE.iter().enumerate() {
        let scale = SAVED[i + 1].load(Ordering::Relaxed);
        if let Some(p) = pane(gui, *node) {
            set(p, 0xa0, f32::from_bits(scale));
        }
    }
}
