//! The welcome window's imitation panels and its four pages.
use super::*;

/// An imitation panel at (x, y) in page units, drawn in its own units scaled by `k`, clipped to its `w` x `h`.
pub(super) struct Panel<'a> {
    pub(super) c: &'a Canvas,
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) k: f32,
}
impl Panel<'_> {
    pub(super) fn at(c: &Canvas, x: f32, y: f32, w: f32, h: f32, max_w: f32, max_h: f32) -> Panel<'_> {
        let k = (max_w / w).min(max_h / h);
        c.list.push_clip_rect(c.p(x, y - 6.0 * k), c.p(x + w * k, y + h * k + 6.0 * k), true);
        Panel { c, x, y, k }
    }
    pub(super) fn end(self) {
        self.c.list.pop_clip_rect();
    }
    pub(super) fn px(&self, x: f32) -> f32 {
        self.x + x * self.k
    }
    pub(super) fn py(&self, y: f32) -> f32 {
        self.y + y * self.k
    }
    pub(super) fn rect(&self, x0: f32, y0: f32, x1: f32, y1: f32, color: u32) {
        self.c.rect(self.px(x0), self.py(y0), self.px(x1), self.py(y1), color);
    }
    /// Text whose vertical middle is `mid`, at `size` panel units snapped to the window's sizes.
    pub(super) fn text(&self, x: f32, mid: f32, size: f32, color: u32, align: f32, shadow: bool, text: &str) {
        let size = snap(size * self.k);
        self.c.line(self.px(x), self.py(mid) - size * 0.62, size, color, align, shadow, text);
    }
    pub(super) fn piece(&self, piece: Piece, x: f32, y: f32, w: f32, h: f32, color: u32) {
        self.c.piece(piece, self.px(x), self.py(y), w * self.k, h * self.k, color);
    }
}

/// One row of a menu panel.
pub(super) struct Row<'a> {
    pub(super) icon: Option<(Piece, u32)>,
    pub(super) pin: bool,
    pub(super) name: &'a str,
    pub(super) right: Option<(String, u32)>,
    pub(super) on: bool,
    pub(super) cursor: bool,
}
pub(super) fn row(name: &str) -> Row<'_> {
    Row { icon: None, pin: false, name, right: None, on: true, cursor: false }
}
/// The game's menu list, as the smithy's and the Hunter's Notes pages draw it: rails above and below with their
/// corner pieces, a maroon title bar (its page box left out), dark rows split by lines, the cursor's row gold.
/// Panel units.
pub(super) const ROW_H: f32 = 54.0;
pub(super) fn menu_panel(p: &Panel, w: f32, h: f32, title: Option<&str>, rows: &[Row]) -> f32 {
    p.rect(0.0, 0.0, w, h, rgba(36, 22, 28, 215));
    for (y, flip) in [(0.0f32, false), (h - 14.0, true)] {
        p.rect(0.0, y, w, y + 13.0, BLACK);
        let (red, green) =
            if flip { ((y + 5.0, y + 11.0), (y + 2.0, y + 4.0)) } else { ((y + 3.0, y + 9.0), (y + 9.0, y + 11.0)) };
        p.rect(10.0, red.0, w - 11.0, red.1, RED);
        p.rect(10.0, green.0, w - 11.0, green.1, GREEN);
        for x in [0.0, w - 22.0] {
            p.rect(x, y - 4.0, x + 21.0, y + 17.0, BLACK);
            p.rect(x + 3.0, y - 1.0, x + 18.0, y + 14.0, YELLOW);
            p.rect(x + 7.0, y + 3.0, x + 14.0, y + 10.0, BLACK);
        }
    }
    p.rect(4.0, 14.0, 8.0, h - 15.0, BLACK);
    p.rect(w - 9.0, 14.0, w - 5.0, h - 15.0, BLACK);
    let mut y = 18.0;
    if let Some(title) = title {
        p.rect(9.0, y, w - 10.0, y + 56.0, MAROON);
        p.text(22.0, y + 28.0, 30.0, YELLOW, 0.0, true, title);
        y += 56.0;
    }
    for r in rows {
        p.rect(9.0, y, w - 10.0, y + 3.0, SEPARATOR);
        y += 3.0;
        if r.cursor {
            p.rect(9.0, y, w - 10.0, y + ROW_H - 1.0, rgba(190, 158, 22, 255));
        }
        let mut x = 18.0;
        if let Some((icon, tint)) = r.icon {
            p.piece(icon, x, y + (ROW_H - 44.0) / 2.0, 44.0, 44.0, tint);
            x += 50.0;
        }
        if r.pin {
            // The game's smithy pin sits on the icon's top-left corner, its top level with the row's.
            p.piece(Piece::Shield, 14.0, y + 3.0, 22.0, 29.0, PIN_GOLD);
        }
        let fill = if r.on { WHITE } else { GREY };
        p.text(x, y + ROW_H / 2.0, 29.0, fill, 0.0, true, r.name);
        if let Some((right, color)) = &r.right {
            p.text(w - 24.0, y + ROW_H / 2.0, 29.0, if r.on { *color } else { GREY }, 1.0, true, right);
        }
        y += ROW_H;
    }
    y
}
/// The game's price format (`%dz`) around a number.
pub(super) fn price(c: &Canvas, zenny: u32) -> String {
    let format = c.name(|n| n.common.first().map_or("", String::as_str));
    let format = if format.contains("%d") { format } else { "%dz" };
    format.replacen("%d", &alloc::format!("{zenny}"), 1)
}
pub(super) const PIN_GOLD: u32 = rgba(255, 200, 0, 255);
pub(super) const PIN_ORANGE: u32 = rgba(255, 128, 32, 255);
pub(super) const PIN_RED: u32 = rgba(232, 64, 64, 255);
pub(super) const SHORT: u32 = rgba(230, 40, 30, 255);
/// Example tints, as the game tints these items and weapons (read off the game's screens).
pub(super) const GLAIVE: u32 = rgba(225, 225, 225, 255);

/// The smithy's Insect Glaive list with two items pinned and the cursor on one.
/// Its rows only: the game's detail strip under them is left out, so the picture scales up.
pub(super) const SMITHY: (f32, f32) = (600.0, 18.0 + 56.0 + 8.0 * 57.0 + 14.0);
pub(super) fn smithy_panel(c: &Canvas, x: f32, y: f32, max_w: f32, max_h: f32) -> f32 {
    let p = Panel::at(c, x, y, SMITHY.0, SMITHY.1, max_w, max_h);
    let weapon = |i: usize| c.name(move |n| n.weapons.get(i).map_or("", String::as_str));
    let prices = [1275, 1500, 1650, 1350, 1650, 1650, 1650, 1800];
    let rows: alloc::vec::Vec<Row> = (0..8)
        .map(|i| {
            let on = i != 3 && i != 5;
            Row {
                icon: Some((Piece::Glaive, if on { GLAIVE } else { rgba(150, 150, 150, 255) })),
                pin: i == 3 || i == 6,
                name: weapon(i),
                right: Some((price(c, prices[i]), WHITE)),
                on,
                cursor: i == 6,
            }
        })
        .collect();
    let title = c.name(|n| n.common.get(1).map_or("", String::as_str));
    menu_panel(&p, SMITHY.0, SMITHY.1, Some(title), &rows);
    let height = SMITHY.1 * p.k;
    p.end();
    height
}
/// Hunter's Notes with the Wishlist row under Manual, the cursor on it.
pub(super) const NOTES: (f32, f32) = (360.0, 18.0 + 7.0 * 57.0 + 14.0);
pub(super) fn notes_panel(c: &Canvas, words: &Words, x: f32, y: f32, max_w: f32, max_h: f32) -> f32 {
    let p = Panel::at(c, x, y, NOTES.0, NOTES.1, max_w, max_h);
    let mut rows: alloc::vec::Vec<Row> =
        (0..6).map(|i| row(c.name(move |n| n.menu.get(i).map_or("", String::as_str)))).collect();
    rows.push(Row { cursor: true, ..row(words.row) });
    menu_panel(&p, NOTES.0, NOTES.1, None, &rows);
    let height = NOTES.1 * p.k;
    p.end();
    height
}
/// The Wishlist page: an upgrade line under the cursor, white when it can be made now, grey when not.
pub(super) const LIST: (f32, f32) = (500.0, 18.0 + 56.0 + 5.0 * 57.0 + 20.0);
pub(super) fn list_panel(c: &Canvas, words: &Words, x: f32, y: f32, max_w: f32, max_h: f32) -> f32 {
    let p = Panel::at(c, x, y, LIST.0, LIST.1, max_w, max_h);
    let weapon = |i: usize| c.name(move |n| n.weapons.get(i).map_or("", String::as_str));
    let entries = [
        (8, "[U]", 7, rgba(200, 200, 200, 255), false),
        (9, "[U]", 2, rgba(90, 190, 210, 255), false),
        (10, "[C]", 1, rgba(225, 215, 90, 255), true),
        (10, "[U]", 2, rgba(225, 215, 90, 255), false),
        (10, "[U]", 3, rgba(225, 215, 90, 255), false),
    ];
    let names: alloc::vec::Vec<String> =
        entries.iter().map(|&(i, kind, level, _, _)| alloc::format!("{kind} {} lv{level}", weapon(i))).collect();
    let rows: alloc::vec::Vec<Row> = entries
        .iter()
        .zip(&names)
        .enumerate()
        .map(|(k, (&(_, _, _, tint, on), name))| Row {
            icon: Some((Piece::Glaive, tint)),
            on,
            cursor: k == 0,
            ..row(name)
        })
        .collect();
    menu_panel(&p, LIST.0, LIST.1, Some(words.list_title), &rows);
    let height = LIST.1 * p.k;
    p.end();
    height
}
/// The Wishlist's materials as owned/needed, short ones red.
pub(super) fn materials_panel(c: &Canvas, words: &Words, x: f32, y: f32, max_w: f32, max_h: f32) -> f32 {
    let p = Panel::at(c, x, y, LIST.0, LIST.1, max_w, max_h);
    let item = |i: usize| c.name(move |n| n.items.get(i).map_or("", String::as_str));
    let entries = [
        (Piece::Ore, rgba(60, 170, 110, 255), "10/10", false),
        (Piece::Ore, rgba(230, 230, 230, 255), "0/2", true),
        (Piece::Bone, rgba(240, 140, 60, 255), "261/3", false),
        (Piece::Bone, rgba(90, 170, 220, 255), "2/6", true),
        (Piece::Fluid, rgba(220, 70, 80, 255), "0/1", true),
    ];
    let rows: alloc::vec::Vec<Row> = entries
        .iter()
        .enumerate()
        .map(|(i, &(icon, tint, count, short))| Row {
            icon: Some((icon, tint)),
            right: Some((String::from(count), if short { SHORT } else { WHITE })),
            cursor: i == 0,
            ..row(item(i))
        })
        .collect();
    menu_panel(&p, LIST.0, LIST.1, Some(words.materials_title), &rows);
    let height = LIST.1 * p.k;
    p.end();
    height
}
/// The quest counter's star page: the ribbon with stars (its page box left out), paper rows with the hunt icon and
/// pins.
pub(super) const COUNTER: (f32, f32) = (840.0, 630.0);
pub(super) fn counter_panel(c: &Canvas, x: f32, y: f32, max_w: f32, max_h: f32) -> f32 {
    let p = Panel::at(c, x, y, COUNTER.0, COUNTER.1, max_w, max_h);
    let k = p.k;
    c.stretch(
        Piece::Ribbon,
        26.0,
        p.px(20.0),
        p.py(14.0),
        (COUNTER.0 - 20.0) * k,
        64.0 * k,
        WHITE,
        rgba(160, 225, 240, 255),
    );
    for star in 0..7 {
        let (cx, cy, r) = (p.px(100.0 + star as f32 * 36.0), p.py(46.0), 17.0 * k);
        let points: alloc::vec::Vec<ImVec2> = STAR
            .iter()
            .enumerate()
            .map(|(i, &(cos, sin))| {
                let d = if i % 2 == 0 { r } else { r * 0.45 };
                c.p(cx + d * cos, cy + d * sin)
            })
            .collect();
        // Not convex: drawn as five triangles around the centre.
        for i in 0..10 {
            c.list.add_triangle_filled(c.p(cx, cy), points[i], points[(i + 1) % 10], rgba(240, 88, 40, 255));
        }
    }
    let pins = [
        None,
        Some((Piece::Head, PIN_RED)),
        Some((Piece::Head, PIN_RED)),
        Some((Piece::Ticket, PIN_ORANGE)),
        None,
        None,
        Some((Piece::Ticket, PIN_ORANGE)),
        Some((Piece::Ticket, PIN_ORANGE)),
    ];
    for (i, pin) in pins.iter().enumerate() {
        let (row_y, selected) = (92.0 + i as f32 * 64.0, i == 1);
        let row_x = if selected { 20.0 } else { 70.0 };
        let shade = if selected { WHITE } else { rgba(205, 205, 205, 255) };
        c.stretch(
            Piece::Row,
            26.0,
            p.px(row_x),
            p.py(row_y),
            (COUNTER.0 - row_x) * k,
            54.0 * k,
            shade,
            rgba(230, 230, 230, 255),
        );
        p.piece(Piece::Hunt, row_x + 44.0, row_y + 7.0, 40.0, 40.0, rgba(40, 80, 170, 255));
        let name = c.name(move |n| n.quests.get(i).map_or("", String::as_str));
        p.text(
            row_x + 96.0,
            row_y + 27.0,
            36.0,
            if selected { rgba(70, 60, 55, 255) } else { rgba(95, 90, 85, 255) },
            0.0,
            false,
            name,
        );
        if let Some((icon, tint)) = *pin {
            // The counter's pin sits on the row's notched left end, a little above the row, before the hunt icon.
            p.piece(icon, row_x + 8.0, row_y - 2.0, 36.0, 36.0, SHADOW);
            p.piece(icon, row_x + 6.0, row_y - 4.0, 36.0, 36.0, tint);
        }
    }
    let height = COUNTER.1 * k;
    p.end();
    height
}
/// A five-pointed star's ten corners on the unit circle, from the top, clockwise: (cos, sin) of pi * (i / 5 - 1/2).
pub(super) const STAR: [(f32, f32); 10] = [
    (0.000000, -1.000000),
    (0.587785, -0.809017),
    (0.951057, -0.309017),
    (0.951057, 0.309017),
    (0.587785, 0.809017),
    (0.000000, 1.000000),
    (-0.587785, 0.809017),
    (-0.951057, 0.309017),
    (-0.951057, -0.309017),
    (-0.587785, -0.809017),
];
/// The game's center popup: a translucent black box between gold rules, the item's name red.
/// `max_w` wide at most: a line too long at 28 px steps down to 24, then 16, and the box stays inside the window.
pub(super) fn popup(c: &Canvas, words: &Words, cx: f32, y: f32, max_w: f32) {
    let name = alloc::format!("{} lv1", c.name(|n| n.weapons.get(6).map_or("", String::as_str)));
    let (before, after) = words.popup_line.split_once("{name}").unwrap_or(("", words.popup_line));
    let measure = |size: f32| (c.width(size, before), c.width(size, &name), c.width(size, after));
    let fits = |size: f32| {
        let (b, n, a) = measure(size);
        b + n + a + 44.0 <= max_w
    };
    let size = [28.0, 24.0].into_iter().find(|&s| fits(s)).unwrap_or(16.0);
    let (wb, wn, wa) = measure(size);
    let w = wb + wn + wa + 44.0;
    let (x0, h) = ((cx - w / 2.0).max(LX).min(X1 - 40.0 - w), 64.0);
    for ry in [y, y + h + 8.0] {
        c.rect(x0 - 4.0, ry, x0 + w + 4.0, ry + 7.0, rgba(0, 0, 0, 230));
        c.rect(x0 - 2.0, ry + 2.0, x0 + w + 2.0, ry + 5.0, rgba(222, 196, 70, 255));
    }
    c.rect(x0, y + 8.0, x0 + w, y + h + 8.0, rgba(0, 0, 0, 185));
    let ty = y + 8.0 + h / 2.0 - size * 0.62;
    c.text(x0 + 22.0, ty, size, WHITE, 0.0, before);
    c.text(x0 + 22.0 + wb, ty, size, rgba(255, 20, 20, 255), 0.0, &name);
    c.text(x0 + 22.0 + wb + wn, ty, size, WHITE, 0.0, after);
}

pub(super) fn arrow(c: &Canvas, x: f32, y: f32) {
    c.list.add_triangle_filled(c.p(x - 14.0, y - 22.0), c.p(x + 14.0, y), c.p(x - 14.0, y + 22.0), YELLOW);
}

/// Page 1: the thanks and what WishFinder does, then the three steps the next pages explain, each picture centred in a
/// third of the page
/// with its caption under it and an arrow on the border between.
pub(super) fn welcome_page(c: &Canvas, words: &Words) {
    c.text(CX, BODY_Y + 5.0, 28.0, WHITE, 0.5, words.thanks);
    let top = c.paragraph(CX, BODY_Y + 55.0, 1000.0, 28.0, GREY, 0.5, words.intro) + 30.0;
    // Room under the pictures for two lines of caption above the note.
    let band = FOOTER - 60.0 - top - 90.0;
    let column = WIDTH / 3.0;
    let fit = column - 60.0;
    let sizes = [SMITHY, LIST, COUNTER];
    let fitted = |size: (f32, f32)| (fit / size.0).min(band / size.1) * size.1;
    let tallest = sizes.iter().map(|&s| fitted(s)).fold(0.0f32, f32::max);
    // The pictures and their two caption lines as one block, centred in the room above the note.
    let middle = top + (band + 90.0 - (tallest + 20.0 + 73.0)) / 2.0 + tallest / 2.0;
    let caption = middle + tallest / 2.0 + 20.0;
    for (i, size) in sizes.iter().enumerate() {
        let k = (fit / size.0).min(band / size.1);
        let (w, h) = (size.0 * k, size.1 * k);
        let mid = LX + column * (i as f32 + 0.5);
        let (x, y) = (mid - w / 2.0, middle - h / 2.0);
        match i {
            0 => smithy_panel(c, x, y, fit, band),
            1 => list_panel(c, words, x, y, fit, band),
            _ => counter_panel(c, x, y, fit, band),
        };
        c.paragraph(mid, caption, column - 20.0, 28.0, WHITE, 0.5, words.steps[i]);
        if i < 2 {
            arrow(c, LX + column * (i as f32 + 1.0), middle);
        }
    }
}

/// Page 2: the smithy list beside the three steps.
pub(super) fn smithy_page(c: &Canvas, words: &Words) {
    let k = (560.0 / SMITHY.0).min(600.0 / SMITHY.1);
    smithy_panel(c, LX, BODY_Y, 560.0, 600.0);
    let tx = LX + SMITHY.0 * k + 60.0;
    let mut y = BODY_Y + 10.0;
    let left = native::LEFT_STICK.load(Ordering::Relaxed);
    for (i, &step) in words.smithy.iter().enumerate() {
        let step = if i == 1 && left { words.smithy_left } else { step };
        y = c.paragraph(tx, y, X1 - 40.0 - tx, 28.0, WHITE, 0.0, step) + 30.0;
    }
}

/// Page 3: the menu path, the Wishlist page and its materials, each with its step below.
pub(super) fn list_page(c: &Canvas, words: &Words) {
    let cw = (WIDTH - 60.0) / 3.0;
    let max_h = 400.0;
    let sizes = [NOTES, LIST, LIST];
    let tall = sizes.iter().map(|&(w, h)| (cw - 10.0) / w * h).fold(0.0f32, f32::max).min(max_h);
    for (i, step) in words.list.iter().enumerate() {
        let x = LX + i as f32 * (cw + 30.0);
        let (w, h) = sizes[i];
        let k = ((cw - 10.0) / w).min(max_h / h);
        let (px, py) = (x + (cw - w * k) / 2.0, BODY_Y + tall - h * k);
        match i {
            0 => notes_panel(c, words, px, py, cw - 10.0, max_h),
            1 => list_panel(c, words, px, py, cw - 10.0, max_h),
            _ => materials_panel(c, words, px, py, cw - 10.0, max_h),
        };
        c.paragraph(x + 5.0, BODY_Y + tall + 24.0, cw - 10.0, 24.0, WHITE, 0.0, step);
    }
}

/// Page 4: the counter with the popup under it, beside the legend.
pub(super) fn quests_page(c: &Canvas, words: &Words) {
    let height = counter_panel(c, LX, BODY_Y, 560.0, 430.0);
    let tx = LX + 560.0 + 40.0;
    let tw = X1 - 40.0 - tx;
    let mut y = c.paragraph(tx, BODY_Y, tw, 24.0, WHITE, 0.0, words.quests) + 4.0;
    let enabled = native::ENABLED.load(Ordering::Relaxed);
    for (row, &source) in LEGEND.iter().enumerate() {
        let on = enabled & (1 << source) != 0;
        // The colour each source's icons use (`native::COLORS` is 0xAABBGGRR, ImGui's order); an icon turned off
        // in the settings shows faded.
        let color = native::COLORS[source].load(Ordering::Relaxed);
        let color = if on { color } else { color & 0x00ff_ffff | 0x5000_0000 };
        c.icon(SHAPES[source], tx + 2.0, y + 2.0, 34.0, SHADOW);
        c.icon(SHAPES[source], tx, y, 34.0, color);
        let end =
            c.paragraph(tx + 46.0, y + 3.0, tw - 46.0, 24.0, if on { WHITE } else { GREY }, 0.0, words.legend[row]);
        y = (end + 9.0).max(y + 40.0);
    }
    // The popup goes under the counter, in its column, so a font that wraps the legend longer never pushes it
    // into the note (MHGU Recomp draws with ImGui's own, wider font when no mod ships Forge's Roboto).
    let _ = y;
    let y = c.paragraph(LX, BODY_Y + height + 22.0, 560.0, 24.0, GREY, 0.0, words.popup);
    popup(c, words, LX + 280.0, y + 4.0, 560.0);
}
