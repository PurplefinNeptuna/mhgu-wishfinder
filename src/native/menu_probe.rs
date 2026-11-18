//! Diagnostic, removed once the side menu's width is settled: when Hunter's Notes opens its side menu, the list
//! object's fields and every pouch-layout pane's geometry are copied here, and `forge_onUpdate` logs them once.
//! Pane `n` is reached as `0x5bc188` reaches node 40 (`0x545a04(gui, n)` answers the pane's +0x90): +0x90 x,
//! +0x94 y, +0xa0 width, +0xa4 height (the setters `0xa3682c`, `0xa36858`, `0xa368b0`, `0xa368dc`), +0x54 flags.
use super::*;

const PANES: usize = 80;
/// List words +0x24..+0x94 (28 words), the pouch's gui (+0x24), the rows (+0x70) and parts (+0x80), 4 each.
const LIST_WORDS: usize = 28 + 1 + 8;
static LIST: [AtomicU32; LIST_WORDS] = [const { AtomicU32::new(0) }; LIST_WORDS];
static PANE: [[AtomicU32; 5]; PANES] = [const { [const { AtomicU32::new(0) }; 5] }; PANES];
static TAKEN: AtomicBool = AtomicBool::new(false);
static LOGGED: AtomicBool = AtomicBool::new(false);

pub(super) fn menu_probe(pouch: u32, list: u32) {
    if TAKEN.load(Ordering::Relaxed) {
        return;
    }
    for i in 0..28 {
        LIST[i].store(memory::word(list + 0x24 + i as u32 * 4).unwrap_or(0xdead), Ordering::Relaxed);
    }
    LIST[28].store(memory::word(pouch + 0x24).unwrap_or(0xdead), Ordering::Relaxed);
    for (base_at, from) in [(29, 0x70), (33, 0x80)] {
        let array = memory::word(list + from).unwrap_or(0);
        for i in 0..4 {
            let value = if array == 0 { 0xdead } else { memory::word(array + i * 4).unwrap_or(0xdead) };
            LIST[base_at + i as usize].store(value, Ordering::Relaxed);
        }
    }
    let gui = memory::word(list + 0x24).unwrap_or(0);
    if gui != 0 {
        for (n, pane) in PANE.iter().enumerate() {
            let at = call2(0x545a04, gui, n as u32);
            // A missing node answers 0 + 0x90.
            if at < 0x1000 {
                continue;
            }
            for (slot, offset) in [(0, 0), (1, 4), (2, 0x10), (3, 0x14)] {
                pane[slot].store(memory::word(at + offset).unwrap_or(0), Ordering::Relaxed);
            }
            pane[4].store(memory::word(at - 0x90 + 0x54).unwrap_or(0) | 0x8000_0000, Ordering::Relaxed);
        }
    }
    TAKEN.store(true, Ordering::Release);
}

/// From `forge_onUpdate`: the copy, once.
pub fn log_menu_probe() {
    if !TAKEN.load(Ordering::Acquire) || LOGGED.swap(true, Ordering::Relaxed) {
        return;
    }
    let w = |i: usize| LIST[i].load(Ordering::Relaxed);
    log::info!("WishFinder probe: list gui {:08x}, pouch gui {:08x}", w(0), w(28));
    for row in 0..4 {
        let at = 1 + row * 7;
        log::info!(
            "WishFinder probe: list +{:02x}: {:08x} {:08x} {:08x} {:08x} {:08x} {:08x} {:08x}",
            0x28 + row * 0x1c,
            w(at), w(at + 1), w(at + 2), w(at + 3), w(at + 4), w(at + 5), w(at + 6)
        );
    }
    log::info!("WishFinder probe: rows {:x} {:x} {:x} {:x}, parts {:x} {:x} {:x} {:x}",
        w(29), w(30), w(31), w(32), w(33), w(34), w(35), w(36));
    for (n, pane) in PANE.iter().enumerate() {
        let p = |i: usize| pane[i].load(Ordering::Relaxed);
        if p(4) == 0 {
            continue;
        }
        let f = |i: usize| f32::from_bits(p(i));
        log::info!(
            "WishFinder probe: pane {n}: x {} y {} w {} h {} flags {:08x}",
            f(0), f(1), f(2), f(3), p(4) & 0x7fff_ffff
        );
    }
}
