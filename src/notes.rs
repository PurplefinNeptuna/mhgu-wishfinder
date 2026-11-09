//! The Hunter's Notes Wishlist page, drawn with ImGui over the game while the menu's page runner
//! keeps it open (`native::notes_page`). Colours and geometry are the game's own, sampled from
//! its 1080p list screens. This is the placeholder page: a panel, its title and the way back.
use crate::native;
use alloc::format;
use core::sync::atomic::Ordering;
use forge::imgui::{DrawList, get_io};
use forge::sys::imgui::ImVec2;

/// ImGui colours are 0xAABBGGRR.
const PANEL: u32 = 0xe01b_2637; // row brown #37261b, translucent like the game's panels
const HEADER: u32 = 0xff37_3269; // header bar #693237
const FRAME: u32 = 0xff21_24b5; // frame line #b52421
const TITLE: u32 = 0xff10_c6e0; // title gold #e0c610
const TEXT: u32 = 0xffe6_e6e6;

pub fn draw() {
    let size = get_io().DisplaySize;
    if size.x <= 0.0 || size.y <= 0.0 {
        return;
    }
    // The game's Item Pouch list box at 1080p: (1303,80)-(1882,738).
    let s = size.y / 1080.0;
    let at = |x: f32, y: f32| ImVec2 { x: x * s, y: y * s };
    let list = DrawList::foreground();
    list.add_rect_filled(at(1303.0, 80.0), at(1882.0, 738.0), PANEL, 0.0);
    list.add_rect_filled(at(1303.0, 80.0), at(1882.0, 86.0), FRAME, 0.0);
    list.add_rect_filled(at(1303.0, 86.0), at(1882.0, 150.0), HEADER, 0.0);
    list.add_text(at(1316.0, 104.0), TITLE, "Wishlist");
    let count = native::KEY_COUNT.load(Ordering::Acquire);
    list.add_text(at(1316.0, 170.0), TEXT, &format!("{count} {}", if count == 1 { "entry" } else { "entries" }));
    list.add_text(at(1316.0, 700.0), TEXT, "B: Back");
}
