//! The welcome window's colors, frame and drawing surface, in 1920x1080 units.
use super::*;

pub(super) const fn rgba(r: u32, g: u32, b: u32, a: u32) -> u32 {
    a << 24 | b << 16 | g << 8 | r
}
pub(super) const YELLOW: u32 = rgba(236, 200, 40, 255);
pub(super) const WHITE: u32 = rgba(238, 238, 238, 255);
pub(super) const GREY: u32 = rgba(150, 150, 150, 255);
pub(super) const MAROON: u32 = rgba(105, 50, 55, 255);
pub(super) const SEPARATOR: u32 = rgba(63, 63, 65, 255);
pub(super) const GOLD: u32 = rgba(149, 123, 12, 255);
pub(super) const RED: u32 = rgba(181, 36, 33, 255);
pub(super) const GREEN: u32 = rgba(82, 146, 16, 255);
pub(super) const BLACK: u32 = rgba(0, 0, 0, 255);
pub(super) const SHADOW: u32 = rgba(0, 0, 0, 160);
pub(super) const BODY: u32 = rgba(38, 24, 30, 215);
pub(super) const DIM: u32 = rgba(90, 80, 60, 255);

/// The mockup's frame, in 1920x1080 units.
pub(super) const X0: f32 = 360.0;
pub(super) const Y0: f32 = 70.0;
pub(super) const X1: f32 = 1560.0;
pub(super) const Y1: f32 = 1010.0;
pub(super) const BODY_Y: f32 = Y0 + 110.0;
pub(super) const LX: f32 = X0 + 40.0;
pub(super) const WIDTH: f32 = X1 - X0 - 80.0;
pub(super) const FOOTER: f32 = Y1 - 150.0;
pub(super) const CX: f32 = (X0 + X1) / 2.0;

/// The text sizes the window draws, in 1920x1080 units. ImGui bakes every size's glyphs into Forge's shared atlas,
/// which the game's heap holds for the session, so every size snaps to one of these five.
pub(super) const SIZES: [f32; 5] = [16.0, 24.0, 28.0, 34.0, 48.0];
pub(super) fn snap(size: f32) -> f32 {
    SIZES.iter().copied().fold(SIZES[0], |best, s| if (s - size).abs() < (best - size).abs() { s } else { best })
}

pub(super) struct Canvas {
    pub(super) list: DrawList,
    /// The current context's font for this language (`font`), valid for this frame.
    pub(super) font: *mut RawFont,
    /// The imitation atlas (`atlas_texture`), or null.
    pub(super) atlas: *mut ImTextureData,
    pub(super) places: Option<&'static [Rect; imitation::PIECES]>,
    pub(super) names: Option<&'static imitation::Names>,
    pub(super) scale: f32,
    pub(super) left: f32,
    pub(super) top: f32,
}
impl Canvas {
    pub(super) fn p(&self, x: f32, y: f32) -> ImVec2 {
        ImVec2::new(self.left + x * self.scale, self.top + y * self.scale)
    }
    pub(super) fn rect(&self, x0: f32, y0: f32, x1: f32, y1: f32, color: u32) {
        self.list.add_rect_filled(self.p(x0, y0), self.p(x1, y1), color, 0.0);
    }
    pub(super) fn width(&self, size: f32, text: &str) -> f32 {
        // SAFETY: the font belongs to the current context; the range is the slice itself.
        let measured = unsafe {
            ImFont_CalcTextSizeA(
                self.font,
                size * self.scale,
                f32::MAX,
                0.0,
                text.as_ptr().cast(),
                text.as_ptr().add(text.len()).cast(),
                core::ptr::null_mut(),
            )
        };
        measured.x / self.scale
    }
    /// One line, with the mockup's drop shadow when `shadow`; `align` 0 left, 0.5 centred, 1 right, `y` its top.
    pub(super) fn line(&self, x: f32, y: f32, size: f32, color: u32, align: f32, shadow: bool, text: &str) {
        let size = snap(size);
        let x = x - self.width(size, text) * align;
        let passes: &[(f32, u32)] = if shadow { &[(2.0, SHADOW), (0.0, color)] } else { &[(0.0, color)] };
        for &(dx, color) in passes {
            // SAFETY: the draw list and font belong to the current frame's context; the range is the slice.
            unsafe {
                ImDrawList_AddText_FontPtr(
                    self.list.raw(),
                    self.font,
                    size * self.scale,
                    self.p(x + dx, y + dx),
                    color,
                    text.as_ptr().cast(),
                    text.as_ptr().add(text.len()).cast(),
                    0.0,
                    core::ptr::null(),
                )
            };
        }
    }
    pub(super) fn text(&self, x: f32, y: f32, size: f32, color: u32, align: f32, text: &str) {
        self.line(x, y, size, color, align, true, text);
    }
    /// Wrapped lines; returns the y after the last one.
    pub(super) fn paragraph(&self, x: f32, y: f32, width: f32, size: f32, color: u32, align: f32, text: &str) -> f32 {
        let size = snap(size);
        let mut y = y;
        for line in wrap(text, width, |part| self.width(size, part)) {
            self.text(x, y, size, color, align, line);
            y += size * 1.3;
        }
        y
    }
    /// A piece of the imitation atlas over (x0, y0)..(x1, y1), tinted as the game tints it (vertex colour times the
    /// texel), from texel `u0..u1` of its width (0..1 for all of it). False when the atlas is not there.
    pub(super) fn piece_part(
        &self,
        piece: Piece,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        u: (f32, f32),
        color: u32,
    ) -> bool {
        let (Some(places), false) = (self.places, self.atlas.is_null()) else { return false };
        let r = places[piece as usize];
        let (aw, ah) = (imitation::ATLAS_WIDTH as f32, imitation::ATLAS_HEIGHT as f32);
        let (ua, ub) = (r.x as f32 + u.0 * r.w as f32, r.x as f32 + u.1 * r.w as f32);
        // SAFETY: the texture is registered with the current context and lives until `release` or its shutdown.
        let texture = unsafe { ImTextureData_GetTexRef(self.atlas) };
        let (v0, v1) = (r.y as f32 / ah, (r.y + r.h) as f32 / ah);
        self.list.add_image(
            texture,
            self.p(x0, y0),
            self.p(x1, y1),
            ImVec2::new(ua / aw, v0),
            ImVec2::new(ub / aw, v1),
            color,
        );
        true
    }
    pub(super) fn piece(&self, piece: Piece, x: f32, y: f32, w: f32, h: f32, color: u32) -> bool {
        self.piece_part(piece, x, y, x + w, y + h, (0.0, 1.0), color)
    }
    /// The counter's ribbon or row: its notched cap kept to scale, the body stretched to `w`.
    pub(super) fn stretch(&self, piece: Piece, cap: f32, x: f32, y: f32, w: f32, h: f32, color: u32, fallback: u32) {
        let Some(r) = self.places.map(|p| p[piece as usize]) else { return self.rect(x, y, x + w, y + h, fallback) };
        if self.atlas.is_null() || r.w == 0 {
            return self.rect(x, y, x + w, y + h, fallback);
        }
        let left = cap * h / r.h as f32;
        let split = cap / r.w as f32;
        self.piece_part(piece, x, y, x + left, y + h, (0.0, split), color);
        // The body stops a texel short of the edge, as the game's own row does not repeat its right border.
        self.piece_part(piece, x + left, y, x + w, y + h, (split, 1.0 - 1.0 / r.w as f32), color);
    }
    /// A legend or pin icon: the game's own art, or a drawn shape when the art could not be read.
    pub(super) fn icon(&self, piece: Piece, x: f32, y: f32, size: f32, color: u32) {
        if self.piece(piece, x, y, size, size, color) {
            return;
        }
        let k = size / 40.0;
        let s = self.scale * k;
        let l = &self.list;
        let p = |dx: f32, dy: f32| self.p(x + dx * k, y + dy * k);
        match piece {
            Piece::Ticket => {
                l.add_rect_filled(p(2.0, 8.0), p(38.0, 32.0), color, 3.0 * s);
                l.add_circle_filled(p(2.0, 20.0), 5.0 * s, BODY, 12);
                l.add_circle_filled(p(38.0, 20.0), 5.0 * s, BODY, 12);
            }
            Piece::Head => {
                l.add_circle_filled(p(20.0, 23.0), 13.0 * s, color, 20);
                l.add_triangle_filled(p(9.0, 16.0), p(5.0, 3.0), p(17.0, 11.0), color);
                l.add_triangle_filled(p(31.0, 16.0), p(35.0, 3.0), p(23.0, 11.0), color);
            }
            Piece::Pickaxe => {
                l.add_line(p(10.0, 36.0), p(26.0, 10.0), color, 5.0 * s);
                l.add_bezier_quadratic(p(6.0, 18.0), p(22.0, 0.0), p(38.0, 14.0), color, 5.0 * s, 12);
            }
            Piece::Fish => {
                l.add_ellipse_filled(p(17.0, 20.0), ImVec2::new(13.0 * s, 8.0 * s), color, 0.0, 20);
                l.add_triangle_filled(p(27.0, 20.0), p(38.0, 11.0), p(38.0, 29.0), color);
                l.add_circle_filled(p(10.0, 18.0), 2.0 * s, BODY, 8);
            }
            _ => {}
        }
    }
    pub(super) fn name(&self, pick: impl Fn(&imitation::Names) -> &str) -> &str {
        self.names.map_or("", pick)
    }
}

pub(super) fn frame(c: &Canvas, words: &Words, page: u32) {
    // No dimming or blur behind the window: MHGU's own menus have none.
    c.rect(X0, Y0, X1, Y1, BODY);
    c.list.add_rect(c.p(X0, Y0), c.p(X1, Y1), BLACK, 0.0, 6.0 * c.scale, ImDrawFlags::None);
    rails(c, X0, X1, Y0 - 14.0, Y1 + 1.0, 8.0);
    for (x, y) in [(X0, Y0 - 7.0), (X1, Y0 - 7.0), (X0, Y1 + 7.0), (X1, Y1 + 7.0)] {
        c.rect(x - 15.0, y - 15.0, x + 15.0, y + 15.0, BLACK);
        c.rect(x - 11.0, y - 11.0, x + 11.0, y + 11.0, YELLOW);
        c.rect(x - 6.0, y - 6.0, x + 6.0, y + 6.0, BLACK);
    }
    c.rect(X0 + 6.0, Y0 + 6.0, X1 - 6.0, Y0 + 76.0, MAROON);
    c.text(X0 + 26.0, Y0 + 21.0, 34.0, YELLOW, 0.0, words.titles[page as usize]);
    let label = alloc::format!("{}  /  {PAGES}", page + 1);
    let right = X1 - 70.0;
    c.text(right, Y0 + 21.0, 34.0, WHITE, 1.0, &label);
    let w = c.width(34.0, &label);
    for (x, sign, on) in [(right - w - 30.0, -1.0f32, page > 0), (right + 25.0, 1.0, page + 1 < PAGES)] {
        let color = if on { YELLOW } else { DIM };
        let (tip, back) =
            (c.p(x + 10.0 * sign, Y0 + 41.0), [c.p(x - 8.0 * sign, Y0 + 25.0), c.p(x - 8.0 * sign, Y0 + 57.0)]);
        c.list.add_triangle_filled(tip, back[0], back[1], color);
    }
    c.rect(X0 + 6.0, Y0 + 76.0, X1 - 6.0, Y0 + 80.0, SEPARATOR);
}

/// The game's menu rails: a black band with a red rail over a green one on top, flipped below.
pub(super) fn rails(c: &Canvas, x0: f32, x1: f32, top: f32, bottom: f32, inset: f32) {
    for (y, flip) in [(top, false), (bottom, true)] {
        c.rect(x0, y, x1, y + 13.0, BLACK);
        let (red, green) =
            if flip { ((y + 5.0, y + 11.0), (y + 2.0, y + 4.0)) } else { ((y + 3.0, y + 9.0), (y + 9.0, y + 11.0)) };
        c.rect(x0 + inset, red.0, x1 - inset, red.1, RED);
        c.rect(x0 + inset, green.0, x1 - inset, green.1, GREEN);
    }
}

pub(super) fn footer(c: &Canvas, words: &Words) {
    let on_close = ON_CLOSE.load(Ordering::Relaxed);
    c.text(CX, FOOTER - 36.0, 24.0, GREY, 0.5, words.note);
    c.rect(X0 + 6.0, FOOTER, X1 - 6.0, FOOTER + 4.0, SEPARATOR);
    if !on_close {
        c.rect(X0 + 6.0, FOOTER + 4.0, X1 - 6.0, FOOTER + 72.0, GOLD);
    }
    let (bx, by) = (X0 + 34.0, FOOTER + 22.0);
    c.rect(bx, by, bx + 30.0, by + 30.0, BLACK);
    c.rect(bx + 3.0, by + 3.0, bx + 27.0, by + 27.0, rgba(200, 190, 170, 255));
    c.rect(bx + 5.0, by + 5.0, bx + 25.0, by + 25.0, rgba(20, 14, 16, 255));
    if CHECKED.load(Ordering::Relaxed) {
        let points = [c.p(bx + 7.0, by + 15.0), c.p(bx + 13.0, by + 23.0), c.p(bx + 25.0, by + 6.0)];
        c.list.add_polyline(&points, YELLOW, 5.0 * c.scale, ImDrawFlags::None);
    }
    c.text(bx + 48.0, by - 1.0, 28.0, WHITE, 0.0, words.never);
    c.rect(X0 + 6.0, FOOTER + 72.0, X1 - 6.0, FOOTER + 76.0, SEPARATOR);
    if on_close {
        c.rect(X0 + 6.0, FOOTER + 76.0, X1 - 6.0, Y1 - 6.0, GOLD);
    }
    c.text(CX, (FOOTER + 76.0 + Y1 - 6.0) / 2.0 - 20.0, 34.0, WHITE, 0.5, words.close);
}
