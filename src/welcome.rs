//! The welcome window: four pages drawn in Forge's free-render pass, once per launch at the first
//! arrival after loading a save (`native::notices_update` opens it). Render thread only: it reads
//! Forge's own controller state (`forge::input`, read from `nn::hid`, not from the game) and the
//! atomics in `native`, and never game memory. While it is open, `native::clear_pads` keeps the
//! game from reading the same buttons. The layout is the mockup's, in 1920x1080 units scaled to
//! the display; the legend's icons are shapes in each source's colour, so no art ships.
use crate::native;
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering};
use forge::{
    imgui::{DrawList, ImFont, get_io},
    input::{Button, Input},
    sys::imgui::{
        ImDrawFlags, ImDrawList_AddText_FontPtr, ImGuiBackendFlags, ImTextureData, ImTextureData_Create,
        ImTextureData_GetPixels, ImTextureData_GetTexRef, ImTextureData_ImTextureData, ImTextureData_destroy,
        ImTextureFormat, ImTextureStatus, ImTextureData_SetStatus, igRegisterUserTexture,
        igRemoveContextHook, igUnregisterUserTexture, ImFont as RawFont, ImFontConfig_ImFontConfig, ImFontConfig_destroy,
        ImFontFlags, ImFont_CalcTextSizeA, ImGuiContext, ImGuiContextHook, ImGuiContextHookType, ImVec2,
        igAddContextHook, igGetCurrentContext,
    },
};
use alloc::string::String;
use wishfinder_core::{
    imitation::{self, Piece},
    texture::Rect,
    wrap::wrap,
};

/// The window's words, from the game language's text file (`lang/lang_<code>.txt`, keys `welcome.*`), leaked once
/// read. The window opens only once they are published, so it never shows partial text.
pub struct Words {
    titles: [&'static str; 4],
    thanks: &'static str,
    intro: &'static str,
    steps: [&'static str; 3],
    smithy: [&'static str; 3],
    list: [&'static str; 3],
    quests: &'static str,
    /// In `LEGEND` order.
    legend: [&'static str; 8],
    popup: &'static str,
    /// Under the pages: the pictures are WishFinder's imitations of the game's screens.
    note: &'static str,
    never: &'static str,
    close: &'static str,
    /// The in-game words the pictures show: the Hunter's Notes row, the two page titles, the popup's line.
    row: &'static str,
    list_title: &'static str,
    materials_title: &'static str,
    popup_line: &'static str,
}
static WORDS: AtomicPtr<Words> = AtomicPtr::new(core::ptr::null_mut());
pub fn ready() -> bool {
    !WORDS.load(Ordering::Acquire).is_null()
}
/// Publish the window's words from a parsed language file. False (nothing published) when a key is missing.
pub fn publish(text: &wishfinder_core::lang::Text) -> bool {
    fn leak(value: &str) -> &'static str {
        alloc::boxed::Box::leak(alloc::string::String::from(value).into_boxed_str())
    }
    let get = |key: &str| text.get(&alloc::format!("welcome.{key}")).map(leak);
    let many = |prefix: &str, n: usize| -> Option<alloc::vec::Vec<&'static str>> { (1..=n).map(|i| get(&alloc::format!("{prefix}{i}"))).collect() };
    let words = (|| {
        Some(Words {
            titles: many("title", 4)?.try_into().ok()?,
            thanks: get("thanks")?,
            intro: get("intro")?,
            steps: many("step", 3)?.try_into().ok()?,
            smithy: many("smithy", 3)?.try_into().ok()?,
            list: many("list", 3)?.try_into().ok()?,
            quests: get("quests")?,
            legend: many("legend", 8)?.try_into().ok()?,
            popup: get("popup")?,
            note: get("note")?,
            never: get("never")?,
            close: get("close")?,
            row: text.get("notes.row").map(leak)?,
            list_title: text.get("notes.title").map(leak)?,
            materials_title: text.get("notes.title_materials").map(leak)?,
            popup_line: text.get("popup.line").map(leak)?,
        })
    })();
    match words {
        Some(words) => {
            WORDS.store(alloc::boxed::Box::into_raw(alloc::boxed::Box::new(words)), Ordering::Release);
            true
        }
        None => false,
    }
}

/// The legend's sources, in `quests` order, as the README lists them with secret area gathering beside
/// gathering; and the shape each one draws.
const LEGEND: [usize; 8] = [0, 1, 2, 3, 4, 5, 7, 6];
/// Each source's pin: the game's piece, by `quests` order.
const SHAPES: [Piece; 8] = [Piece::Ticket, Piece::Ticket, Piece::Head, Piece::Head, Piece::Head, Piece::Pickaxe, Piece::Fish, Piece::Pickaxe];

/// The CJK subsets beside the NRO, Traditional Chinese, Simplified Chinese and Korean (languages 5, 6, 7), each cut by
/// `scripts/cjk_fonts.py` to the characters its language shows. Forge's own font (Roboto) has no CJK glyphs.
const CJK_FILES: [&str; 3] = ["cjk-hant.otf", "cjk-hans.otf", "cjk-kore.otf"];

const PAGES: u32 = 4;
static PAGE: AtomicU32 = AtomicU32::new(0);
/// The cursor's row: false "Never show again", true "Close Menu".
static ON_CLOSE: AtomicBool = AtomicBool::new(true);
static CHECKED: AtomicBool = AtomicBool::new(false);
/// The left stick's last direction (0 none, 1 right, 2 left, 3 up, 4 down), so a push moves once.
static STICK: AtomicU32 = AtomicU32::new(0);
/// Set when the window opens: input waits until every button is up, so the press that opened it (the Help topic's
/// A) does not also act on it.
static WAIT_RELEASE: AtomicBool = AtomicBool::new(false);
/// From `forge_onUpdate` before the window opens (closed, so the render thread does not use these): its first page,
/// the cursor on Close, "Never show again" unticked, and a fresh release countdown.
pub fn reset() {
    PAGE.store(0, Ordering::Relaxed);
    ON_CLOSE.store(true, Ordering::Relaxed);
    CHECKED.store(false, Ordering::Relaxed);
    STICK.store(0, Ordering::Relaxed);
    CLOSED_FRAMES.store(0, Ordering::Relaxed);
    HELD_FRAMES.store(0, Ordering::Relaxed);
    WAIT_RELEASE.store(true, Ordering::Release);
}

/// The loaded CJK fonts belong to the context they were added to. A shutdown hook advances the epoch,
/// so a context reusing a freed one's address still loads its own (the Damage Numbers pattern).
static FONTS: [AtomicPtr<RawFont>; 3] = [const { AtomicPtr::new(core::ptr::null_mut()) }; 3];
static TRIED: [AtomicBool; 3] = [const { AtomicBool::new(false) }; 3];
static CONTEXT: AtomicPtr<ImGuiContext> = AtomicPtr::new(core::ptr::null_mut());
static EPOCH: AtomicU32 = AtomicU32::new(0);
static CONTEXT_EPOCH: AtomicU32 = AtomicU32::new(u32::MAX);
static FONT_WARNED: AtomicBool = AtomicBool::new(false);

unsafe extern "C" fn context_ended(_context: *mut ImGuiContext, _hook: *mut ImGuiContextHook) {
    EPOCH.fetch_add(1, Ordering::Relaxed);
}

/// The font for this language: Forge's for the Latin ones, a CJK subset for Chinese and Korean, loaded once per
/// context on first use. A missing file logs once and falls back to Forge's font.
/// Forget the fonts and the icon texture of a context that ended or was replaced (their memory went with it).
fn this_context() {
    let context = unsafe { igGetCurrentContext() };
    let epoch = EPOCH.load(Ordering::Relaxed);
    if CONTEXT.load(Ordering::Relaxed) != context || CONTEXT_EPOCH.load(Ordering::Relaxed) != epoch {
        CONTEXT.store(context, Ordering::Relaxed);
        CONTEXT_EPOCH.store(epoch, Ordering::Relaxed);
        for (font, tried) in FONTS.iter().zip(&TRIED) {
            font.store(core::ptr::null_mut(), Ordering::Relaxed);
            tried.store(false, Ordering::Relaxed);
        }
        ATLAS_TEXTURE.store(core::ptr::null_mut(), Ordering::Relaxed);
        // SAFETY: the hook record is copied by ImGui; the callback touches only an atomic.
        unsafe {
            let hook = ImGuiContextHook {
                HookId: 0,
                Type: ImGuiContextHookType::Shutdown,
                Owner: 0,
                Callback: Some(context_ended),
                UserData: core::ptr::null_mut(),
            };
            igAddContextHook(context, &hook);
        }
    }
}

/// The imitation atlas (`native::IMITATION`'s pieces) as a texture of this context, made once the pieces are read; its
/// pixels go back to the heap as soon as the texture holds them. Null until then, or when the pieces could not be read
/// or the renderer cannot take textures: the window then draws plain shapes in their place.
static ATLAS_TEXTURE: AtomicPtr<ImTextureData> = AtomicPtr::new(core::ptr::null_mut());
/// The texture's context shutdown hook, removed when the window frees the texture itself.
static ATLAS_HOOK: AtomicU32 = AtomicU32::new(0);
fn atlas_texture() -> *mut ImTextureData {
    let mut made = ATLAS_TEXTURE.load(Ordering::Relaxed);
    // A window opened again soon after the last closed finds that one's texture still being given back (`release`):
    // marked to die but not yet freed, it is kept; already freed by the renderer, it goes and a new one is made.
    // SAFETY: the texture is this context's, registered by this function; the renderer changes its status only on
    // this thread.
    unsafe {
        if let Some(t) = made.as_mut() {
            match t.Status {
                ImTextureStatus::WantDestroy => {
                    ImTextureData_SetStatus(made, ImTextureStatus::OK);
                    t.UnusedFrames = 0;
                }
                ImTextureStatus::Destroyed => {
                    igRemoveContextHook(igGetCurrentContext(), ATLAS_HOOK.load(Ordering::Relaxed));
                    igUnregisterUserTexture(made);
                    ImTextureData_destroy(made);
                    ATLAS_TEXTURE.store(core::ptr::null_mut(), Ordering::Relaxed);
                    made = core::ptr::null_mut();
                }
                _ => {}
            }
        }
    }
    // SAFETY: replaced only by `native::open_welcome`, while the window is closed.
    let Some(assets) = (unsafe { native::IMITATION.load(Ordering::Acquire).as_ref() }) else { return made };
    let pixels = assets.pixels.load(Ordering::Acquire);
    if !made.is_null() || pixels.is_null() || get_io().BackendFlags.0 & ImGuiBackendFlags::RendererHasTextures.0 == 0 {
        return made;
    }
    let bytes = imitation::ATLAS_WIDTH * imitation::ATLAS_HEIGHT * 4;
    // SAFETY: Forge's context and allocator are current; the pixels are `bytes` leaked by `settings::read_imitation`;
    // the texture is registered with this context and destroyed by `release` or its shutdown hook.
    unsafe {
        let texture = ImTextureData_ImTextureData();
        if texture.is_null() {
            return texture;
        }
        ImTextureData_Create(texture, ImTextureFormat::RGBA32, imitation::ATLAS_WIDTH as i32, imitation::ATLAS_HEIGHT as i32);
        let to = ImTextureData_GetPixels(texture).cast::<u8>();
        if to.is_null() {
            ImTextureData_destroy(texture);
            return core::ptr::null_mut();
        }
        core::ptr::copy_nonoverlapping(pixels, to, bytes);
        if assets.pixels.compare_exchange(pixels, core::ptr::null_mut(), Ordering::AcqRel, Ordering::Relaxed).is_ok() {
            drop(alloc::boxed::Box::from_raw(core::ptr::slice_from_raw_parts_mut(pixels, bytes)));
        }
        igRegisterUserTexture(texture);
        let hook = ImGuiContextHook {
            HookId: 0,
            Type: ImGuiContextHookType::Shutdown,
            Owner: 0,
            Callback: Some(texture_ended),
            UserData: texture.cast(),
        };
        ATLAS_HOOK.store(igAddContextHook(igGetCurrentContext(), &hook), Ordering::Relaxed);
        ATLAS_TEXTURE.store(texture, Ordering::Relaxed);
        texture
    }
}
/// Frames since the window closed. On closing the window gives back what it holds: the
/// icon texture (after `RELEASE_FRAMES`, so no frame still in flight samples it: Forge's backend frees a texture in
/// `WantDestroy` once `UnusedFrames` > 0, and ImGui counts those only for its own atlases). The CJK font stays for the
/// session: MHGU Recomp's `ImFontAtlas_RemoveFont` reads the font after ImGui frees it and crashes the game.
static CLOSED_FRAMES: AtomicU32 = AtomicU32::new(0);
const RELEASE_FRAMES: u32 = 3;
fn release() {
    if CLOSED_FRAMES.load(Ordering::Relaxed) < RELEASE_FRAMES {
        CLOSED_FRAMES.fetch_add(1, Ordering::Relaxed);
        return;
    }
    let texture = ATLAS_TEXTURE.load(Ordering::Relaxed);
    // SAFETY: the texture is this context's (`this_context` forgets it otherwise), registered by `atlas_texture`.
    unsafe {
        if let Some(t) = texture.as_mut() {
            match t.Status {
                ImTextureStatus::Destroyed => {
                    igRemoveContextHook(igGetCurrentContext(), ATLAS_HOOK.load(Ordering::Relaxed));
                    igUnregisterUserTexture(texture);
                    ImTextureData_destroy(texture);
                    ATLAS_TEXTURE.store(core::ptr::null_mut(), Ordering::Relaxed);
                }
                ImTextureStatus::WantDestroy => {}
                _ => {
                    ImTextureData_SetStatus(texture, ImTextureStatus::WantDestroy);
                    t.UnusedFrames = 1;
                }
            }
        }
    }
}
unsafe extern "C" fn texture_ended(_context: *mut ImGuiContext, hook: *mut ImGuiContextHook) {
    // SAFETY: registration hands this texture to its context's shutdown exactly once.
    unsafe {
        let texture = (*hook).UserData.cast::<ImTextureData>();
        igUnregisterUserTexture(texture);
        ImTextureData_destroy(texture);
    }
}

fn font(language: usize) -> *mut RawFont {
    let current = ImFont::current().raw();
    let Some(slot) = language.checked_sub(5).filter(|&i| i < CJK_FILES.len()) else { return current };
    if !TRIED[slot].swap(true, Ordering::Relaxed) {
        let path = alloc::ffi::CString::new(alloc::format!(
            "{}:/nativeNX/plugins/wishfinder/{}",
            forge::fs::romfs::mount_point(),
            CJK_FILES[slot]
        ))
        .unwrap();
        // SAFETY: the configuration uses Forge's ImGui allocator and is destroyed after the call; the atlas
        // owns the file data. NoLoadError makes a missing file return null instead of asserting.
        unsafe {
            let cfg = ImFontConfig_ImFontConfig();
            if !cfg.is_null() {
                (*cfg).FontDataOwnedByAtlas = true;
                (*cfg).Flags |= ImFontFlags::NoLoadError;
                if let Some(loaded) = ImFont::load_with(&path, 0.0, &*cfg, None) {
                    FONTS[slot].store(loaded.raw(), Ordering::Relaxed);
                }
                ImFontConfig_destroy(cfg);
            }
        }
        if FONTS[slot].load(Ordering::Relaxed).is_null() && !FONT_WARNED.swap(true, Ordering::Relaxed) {
            log::error!("WishFinder: {} missing; the welcome window uses Forge's font", CJK_FILES[slot]);
        }
    }
    let loaded = FONTS[slot].load(Ordering::Relaxed);
    if loaded.is_null() { current } else { loaded }
}

const fn rgba(r: u32, g: u32, b: u32, a: u32) -> u32 {
    a << 24 | b << 16 | g << 8 | r
}
const YELLOW: u32 = rgba(236, 200, 40, 255);
const WHITE: u32 = rgba(238, 238, 238, 255);
const GREY: u32 = rgba(150, 150, 150, 255);
const MAROON: u32 = rgba(105, 50, 55, 255);
const SEPARATOR: u32 = rgba(63, 63, 65, 255);
const GOLD: u32 = rgba(149, 123, 12, 255);
const RED: u32 = rgba(181, 36, 33, 255);
const GREEN: u32 = rgba(82, 146, 16, 255);
const BLACK: u32 = rgba(0, 0, 0, 255);
const SHADOW: u32 = rgba(0, 0, 0, 160);
const BODY: u32 = rgba(38, 24, 30, 215);
const DIM: u32 = rgba(90, 80, 60, 255);

/// The mockup's frame, in 1920x1080 units.
const X0: f32 = 360.0;
const Y0: f32 = 70.0;
const X1: f32 = 1560.0;
const Y1: f32 = 1010.0;
const BODY_Y: f32 = Y0 + 110.0;
const LX: f32 = X0 + 40.0;
const WIDTH: f32 = X1 - X0 - 80.0;
const FOOTER: f32 = Y1 - 150.0;
const CX: f32 = (X0 + X1) / 2.0;

/// The text sizes the window draws, in 1920x1080 units. ImGui bakes every size's glyphs into Forge's shared atlas,
/// which the game's heap holds for the session, so every size snaps to one of these five.
const SIZES: [f32; 5] = [16.0, 24.0, 28.0, 34.0, 48.0];
fn snap(size: f32) -> f32 {
    SIZES.iter().copied().fold(SIZES[0], |best, s| if (s - size).abs() < (best - size).abs() { s } else { best })
}

struct Canvas {
    list: DrawList,
    /// The current context's font for this language (`font`), valid for this frame.
    font: *mut RawFont,
    /// The imitation atlas (`atlas_texture`), or null.
    atlas: *mut ImTextureData,
    places: Option<&'static [Rect; imitation::PIECES]>,
    names: Option<&'static imitation::Names>,
    scale: f32,
    left: f32,
    top: f32,
}
impl Canvas {
    fn p(&self, x: f32, y: f32) -> ImVec2 {
        ImVec2::new(self.left + x * self.scale, self.top + y * self.scale)
    }
    fn rect(&self, x0: f32, y0: f32, x1: f32, y1: f32, color: u32) {
        self.list.add_rect_filled(self.p(x0, y0), self.p(x1, y1), color, 0.0);
    }
    fn width(&self, size: f32, text: &str) -> f32 {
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
    fn line(&self, x: f32, y: f32, size: f32, color: u32, align: f32, shadow: bool, text: &str) {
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
    fn text(&self, x: f32, y: f32, size: f32, color: u32, align: f32, text: &str) {
        self.line(x, y, size, color, align, true, text);
    }
    /// Wrapped lines; returns the y after the last one.
    fn paragraph(&self, x: f32, y: f32, width: f32, size: f32, color: u32, align: f32, text: &str) -> f32 {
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
    fn piece_part(&self, piece: Piece, x0: f32, y0: f32, x1: f32, y1: f32, u: (f32, f32), color: u32) -> bool {
        let (Some(places), false) = (self.places, self.atlas.is_null()) else { return false };
        let r = places[piece as usize];
        let (aw, ah) = (imitation::ATLAS_WIDTH as f32, imitation::ATLAS_HEIGHT as f32);
        let (ua, ub) = (r.x as f32 + u.0 * r.w as f32, r.x as f32 + u.1 * r.w as f32);
        // SAFETY: the texture is registered with the current context and lives until `release` or its shutdown.
        let texture = unsafe { ImTextureData_GetTexRef(self.atlas) };
        let (v0, v1) = (r.y as f32 / ah, (r.y + r.h) as f32 / ah);
        self.list.add_image(texture, self.p(x0, y0), self.p(x1, y1), ImVec2::new(ua / aw, v0), ImVec2::new(ub / aw, v1), color);
        true
    }
    fn piece(&self, piece: Piece, x: f32, y: f32, w: f32, h: f32, color: u32) -> bool {
        self.piece_part(piece, x, y, x + w, y + h, (0.0, 1.0), color)
    }
    /// The counter's ribbon or row: its notched cap kept to scale, the body stretched to `w`.
    fn stretch(&self, piece: Piece, cap: f32, x: f32, y: f32, w: f32, h: f32, color: u32, fallback: u32) {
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
    fn icon(&self, piece: Piece, x: f32, y: f32, size: f32, color: u32) {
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
    fn name(&self, pick: impl Fn(&imitation::Names) -> &str) -> &str {
        self.names.map_or("", pick)
    }
}

/// Whether any of these buttons went down this frame (`Button` is not `Copy`, so each is named).
macro_rules! pressed {
    ($($button:ident),+) => { false $(|| Input::is_button_pressed(Button::$button))+ };
}
/// Buttons only: a stick still pushed after the window closes just moves the hunter, and a drifting
/// stick must not hold the block.
fn any_held() -> bool {
    macro_rules! held {
        ($($button:ident),+) => { false $(|| Input::is_button_down(Button::$button))+ };
    }
    held!(A, B, X, Y, StickL, StickR, L, R, ZL, ZR, Plus, Minus, Left, Up, Right, Down)
}
/// Frames since the window closed with a button still held; a button held this long ends the block anyway.
static HELD_FRAMES: AtomicU32 = AtomicU32::new(0);
const HELD_LIMIT: u32 = 180;

/// The player's input this frame: page turns, the cursor, A and B.
fn input() {
    if WAIT_RELEASE.load(Ordering::Acquire) {
        if any_held() {
            return;
        }
        WAIT_RELEASE.store(false, Ordering::Relaxed);
    }
    let (x, y) = Input::get_stick_l();
    let direction = if x > 0.6 {
        1
    } else if x < -0.6 {
        2
    } else if y > 0.6 {
        3
    } else if y < -0.6 {
        4
    } else {
        0
    };
    let pushed = if STICK.swap(direction, Ordering::Relaxed) == direction { 0 } else { direction };
    let page = PAGE.load(Ordering::Relaxed);
    if (pushed == 1 || pressed!(Right, R, ZR)) && page + 1 < PAGES {
        PAGE.store(page + 1, Ordering::Relaxed);
    }
    if (pushed == 2 || pressed!(Left, L, ZL)) && page > 0 {
        PAGE.store(page - 1, Ordering::Relaxed);
    }
    if pushed == 3 || pushed == 4 || pressed!(Up, Down) {
        ON_CLOSE.fetch_xor(true, Ordering::Relaxed);
    }
    let close = if pressed!(A) {
        if ON_CLOSE.load(Ordering::Relaxed) {
            true
        } else {
            CHECKED.fetch_xor(true, Ordering::Relaxed);
            false
        }
    } else {
        pressed!(B, Plus)
    };
    if close {
        if CHECKED.load(Ordering::Relaxed) {
            native::WELCOME_NEVER.store(true, Ordering::Release);
        }
        native::WELCOME_OPEN.store(false, Ordering::Release);
        native::WELCOME_CLOSED_BY.store(native::CLOSED_BY_PLAYER, Ordering::Relaxed);
    }
}

/// Every frame from `forge_onImGuiFreeRender`.
pub fn render() {
    native::RENDER_FRAMES.fetch_add(1, Ordering::Relaxed);
    if !native::WELCOME_OPEN.load(Ordering::Acquire) {
        // The closing press, and anything else still held, stays from the game until it is let go.
        if native::INPUT_BLOCKED.load(Ordering::Acquire)
            && (!any_held() || HELD_FRAMES.fetch_add(1, Ordering::Relaxed) + 1 >= HELD_LIMIT)
        {
            HELD_FRAMES.store(0, Ordering::Relaxed);
            native::INPUT_BLOCKED.store(false, Ordering::Release);
        }
        if native::WELCOME_SHOWN.load(Ordering::Relaxed) {
            this_context();
            release();
        }
        return;
    }
    native::WELCOME_SHOWN.store(true, Ordering::Relaxed);
    input();
    if !native::WELCOME_OPEN.load(Ordering::Acquire) {
        return;
    }
    let display = get_io().DisplaySize;
    if !(display.x > 0.0 && display.y > 0.0) {
        return;
    }
    this_context();
    let language = native::WELCOME_LANGUAGE.load(Ordering::Relaxed) as usize;
    // SAFETY: published once and never freed; the window opens only after it is.
    let Some(words) = (unsafe { WORDS.load(Ordering::Acquire).as_ref() }) else { return };
    let scale = (display.x / 1920.0).min(display.y / 1080.0);
    // SAFETY: published once, never freed.
    let assets = unsafe { native::IMITATION.load(Ordering::Acquire).as_ref() };
    let canvas = Canvas {
        list: DrawList::background(),
        font: font(language),
        atlas: atlas_texture(),
        places: assets.map(|a| &a.places),
        names: assets.and_then(|a| a.names.as_ref()),
        scale,
        left: (display.x - 1920.0 * scale) / 2.0,
        top: (display.y - 1080.0 * scale) / 2.0,
    };
    let page = PAGE.load(Ordering::Relaxed);
    frame(&canvas, words, page);
    match page {
        0 => welcome_page(&canvas, words),
        1 => smithy_page(&canvas, words),
        2 => list_page(&canvas, words),
        _ => quests_page(&canvas, words),
    }
    footer(&canvas, words);
}

fn frame(c: &Canvas, words: &Words, page: u32) {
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
        let (tip, back) = (c.p(x + 10.0 * sign, Y0 + 41.0), [c.p(x - 8.0 * sign, Y0 + 25.0), c.p(x - 8.0 * sign, Y0 + 57.0)]);
        c.list.add_triangle_filled(tip, back[0], back[1], color);
    }
    c.rect(X0 + 6.0, Y0 + 76.0, X1 - 6.0, Y0 + 80.0, SEPARATOR);
}

/// The game's menu rails: a black band with a red rail over a green one on top, flipped below.
fn rails(c: &Canvas, x0: f32, x1: f32, top: f32, bottom: f32, inset: f32) {
    for (y, flip) in [(top, false), (bottom, true)] {
        c.rect(x0, y, x1, y + 13.0, BLACK);
        let (red, green) = if flip { ((y + 5.0, y + 11.0), (y + 2.0, y + 4.0)) } else { ((y + 3.0, y + 9.0), (y + 9.0, y + 11.0)) };
        c.rect(x0 + inset, red.0, x1 - inset, red.1, RED);
        c.rect(x0 + inset, green.0, x1 - inset, green.1, GREEN);
    }
}

fn footer(c: &Canvas, words: &Words) {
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

/// An imitation panel at (x, y) in page units, drawn in its own units scaled by `k`, clipped to its `w` x `h`.
struct Panel<'a> {
    c: &'a Canvas,
    x: f32,
    y: f32,
    k: f32,
}
impl Panel<'_> {
    fn at(c: &Canvas, x: f32, y: f32, w: f32, h: f32, max_w: f32, max_h: f32) -> Panel<'_> {
        let k = (max_w / w).min(max_h / h);
        c.list.push_clip_rect(c.p(x, y - 6.0 * k), c.p(x + w * k, y + h * k + 6.0 * k), true);
        Panel { c, x, y, k }
    }
    fn end(self) {
        self.c.list.pop_clip_rect();
    }
    fn px(&self, x: f32) -> f32 {
        self.x + x * self.k
    }
    fn py(&self, y: f32) -> f32 {
        self.y + y * self.k
    }
    fn rect(&self, x0: f32, y0: f32, x1: f32, y1: f32, color: u32) {
        self.c.rect(self.px(x0), self.py(y0), self.px(x1), self.py(y1), color);
    }
    /// Text whose vertical middle is `mid`, at `size` panel units snapped to the window's sizes.
    fn text(&self, x: f32, mid: f32, size: f32, color: u32, align: f32, shadow: bool, text: &str) {
        let size = snap(size * self.k);
        self.c.line(self.px(x), self.py(mid) - size * 0.62, size, color, align, shadow, text);
    }
    fn piece(&self, piece: Piece, x: f32, y: f32, w: f32, h: f32, color: u32) {
        self.c.piece(piece, self.px(x), self.py(y), w * self.k, h * self.k, color);
    }
}

/// One row of a menu panel.
struct Row<'a> {
    icon: Option<(Piece, u32)>,
    pin: bool,
    name: &'a str,
    right: Option<(String, u32)>,
    on: bool,
    cursor: bool,
}
fn row(name: &str) -> Row<'_> {
    Row { icon: None, pin: false, name, right: None, on: true, cursor: false }
}
/// The game's menu list, as the smithy's and the Hunter's Notes pages draw it: rails above and below with their
/// corner pieces, a maroon title bar (its page box left out), dark rows split by lines, the cursor's row gold.
/// Panel units.
const ROW_H: f32 = 54.0;
fn menu_panel(p: &Panel, w: f32, h: f32, title: Option<&str>, rows: &[Row]) -> f32 {
    p.rect(0.0, 0.0, w, h, rgba(36, 22, 28, 215));
    for (y, flip) in [(0.0f32, false), (h - 14.0, true)] {
        p.rect(0.0, y, w, y + 13.0, BLACK);
        let (red, green) = if flip { ((y + 5.0, y + 11.0), (y + 2.0, y + 4.0)) } else { ((y + 3.0, y + 9.0), (y + 9.0, y + 11.0)) };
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
fn price(c: &Canvas, zenny: u32) -> String {
    let format = c.name(|n| n.common.first().map_or("", String::as_str));
    let format = if format.contains("%d") { format } else { "%dz" };
    format.replacen("%d", &alloc::format!("{zenny}"), 1)
}
const PIN_GOLD: u32 = rgba(255, 200, 0, 255);
const PIN_ORANGE: u32 = rgba(255, 128, 32, 255);
const PIN_RED: u32 = rgba(232, 64, 64, 255);
const SHORT: u32 = rgba(230, 40, 30, 255);
/// Example tints, as the game tints these items and weapons (read off the game's screens).
const GLAIVE: u32 = rgba(225, 225, 225, 255);

/// The smithy's Insect Glaive list with two items pinned and the cursor on one.
/// Its rows only: the game's detail strip under them is left out, so the picture scales up.
const SMITHY: (f32, f32) = (600.0, 18.0 + 56.0 + 8.0 * 57.0 + 14.0);
fn smithy_panel(c: &Canvas, x: f32, y: f32, max_w: f32, max_h: f32) -> f32 {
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
const NOTES: (f32, f32) = (360.0, 18.0 + 7.0 * 57.0 + 14.0);
fn notes_panel(c: &Canvas, words: &Words, x: f32, y: f32, max_w: f32, max_h: f32) -> f32 {
    let p = Panel::at(c, x, y, NOTES.0, NOTES.1, max_w, max_h);
    let mut rows: alloc::vec::Vec<Row> = (0..6).map(|i| row(c.name(move |n| n.menu.get(i).map_or("", String::as_str)))).collect();
    rows.push(Row { cursor: true, ..row(words.row) });
    menu_panel(&p, NOTES.0, NOTES.1, None, &rows);
    let height = NOTES.1 * p.k;
    p.end();
    height
}
/// The Wishlist page: an upgrade line under the cursor, white when it can be made now, grey when not.
const LIST: (f32, f32) = (500.0, 18.0 + 56.0 + 5.0 * 57.0 + 20.0);
fn list_panel(c: &Canvas, words: &Words, x: f32, y: f32, max_w: f32, max_h: f32) -> f32 {
    let p = Panel::at(c, x, y, LIST.0, LIST.1, max_w, max_h);
    let weapon = |i: usize| c.name(move |n| n.weapons.get(i).map_or("", String::as_str));
    let entries = [(8, "[U]", 7, rgba(200, 200, 200, 255), false), (9, "[U]", 2, rgba(90, 190, 210, 255), false), (10, "[C]", 1, rgba(225, 215, 90, 255), true), (10, "[U]", 2, rgba(225, 215, 90, 255), false), (10, "[U]", 3, rgba(225, 215, 90, 255), false)];
    let names: alloc::vec::Vec<String> = entries.iter().map(|&(i, kind, level, _, _)| alloc::format!("{kind} {} lv{level}", weapon(i))).collect();
    let rows: alloc::vec::Vec<Row> = entries
        .iter()
        .zip(&names)
        .enumerate()
        .map(|(k, (&(_, _, _, tint, on), name))| Row { icon: Some((Piece::Glaive, tint)), on, cursor: k == 0, ..row(name) })
        .collect();
    menu_panel(&p, LIST.0, LIST.1, Some(words.list_title), &rows);
    let height = LIST.1 * p.k;
    p.end();
    height
}
/// The Wishlist's materials as owned/needed, short ones red.
fn materials_panel(c: &Canvas, words: &Words, x: f32, y: f32, max_w: f32, max_h: f32) -> f32 {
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
/// The quest counter's star page: the ribbon with stars (its page box left out), paper rows with the hunt icon and pins.
const COUNTER: (f32, f32) = (840.0, 630.0);
fn counter_panel(c: &Canvas, x: f32, y: f32, max_w: f32, max_h: f32) -> f32 {
    let p = Panel::at(c, x, y, COUNTER.0, COUNTER.1, max_w, max_h);
    let k = p.k;
    c.stretch(Piece::Ribbon, 26.0, p.px(20.0), p.py(14.0), (COUNTER.0 - 20.0) * k, 64.0 * k, WHITE, rgba(160, 225, 240, 255));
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
    let pins = [None, Some((Piece::Head, PIN_RED)), Some((Piece::Head, PIN_RED)), Some((Piece::Ticket, PIN_ORANGE)), None, None, Some((Piece::Ticket, PIN_ORANGE)), Some((Piece::Ticket, PIN_ORANGE))];
    for (i, pin) in pins.iter().enumerate() {
        let (row_y, selected) = (92.0 + i as f32 * 64.0, i == 1);
        let row_x = if selected { 20.0 } else { 70.0 };
        let shade = if selected { WHITE } else { rgba(205, 205, 205, 255) };
        c.stretch(Piece::Row, 26.0, p.px(row_x), p.py(row_y), (COUNTER.0 - row_x) * k, 54.0 * k, shade, rgba(230, 230, 230, 255));
        p.piece(Piece::Hunt, row_x + 44.0, row_y + 7.0, 40.0, 40.0, rgba(40, 80, 170, 255));
        let name = c.name(move |n| n.quests.get(i).map_or("", String::as_str));
        p.text(row_x + 96.0, row_y + 27.0, 36.0, if selected { rgba(70, 60, 55, 255) } else { rgba(95, 90, 85, 255) }, 0.0, false, name);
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
const STAR: [(f32, f32); 10] = [(0.000000, -1.000000), (0.587785, -0.809017), (0.951057, -0.309017), (0.951057, 0.309017), (0.587785, 0.809017), (0.000000, 1.000000), (-0.587785, 0.809017), (-0.951057, 0.309017), (-0.951057, -0.309017), (-0.587785, -0.809017)];
/// The game's centre popup: a translucent black box between gold rules, the item's name red.
/// `max_w` wide at most: a line too long at 28 px steps down to 24, then 16, and the box stays inside the window.
fn popup(c: &Canvas, words: &Words, cx: f32, y: f32, max_w: f32) {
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

fn arrow(c: &Canvas, x: f32, y: f32) {
    c.list.add_triangle_filled(c.p(x - 14.0, y - 22.0), c.p(x + 14.0, y), c.p(x - 14.0, y + 22.0), YELLOW);
}

/// Page 1: the thanks and what WishFinder does, then the three steps the next pages explain, each picture centred in a third of the page
/// with its caption under it and an arrow on the border between.
fn welcome_page(c: &Canvas, words: &Words) {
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
fn smithy_page(c: &Canvas, words: &Words) {
    let k = (560.0 / SMITHY.0).min(600.0 / SMITHY.1);
    smithy_panel(c, LX, BODY_Y, 560.0, 600.0);
    let tx = LX + SMITHY.0 * k + 60.0;
    let mut y = BODY_Y + 10.0;
    for step in &words.smithy {
        y = c.paragraph(tx, y, X1 - 40.0 - tx, 28.0, WHITE, 0.0, step) + 30.0;
    }
}

/// Page 3: the menu path, the Wishlist page and its materials, each with its step below.
fn list_page(c: &Canvas, words: &Words) {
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
fn quests_page(c: &Canvas, words: &Words) {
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
        let end = c.paragraph(tx + 46.0, y + 3.0, tw - 46.0, 24.0, if on { WHITE } else { GREY }, 0.0, words.legend[row]);
        y = (end + 9.0).max(y + 40.0);
    }
    // The popup goes under the counter, in its column, so a font that wraps the legend longer never pushes it
    // into the note (MHGU Recomp draws with ImGui's own, wider font when no mod ships Forge's Roboto).
    let _ = y;
    let y = c.paragraph(LX, BODY_Y + height + 22.0, 560.0, 24.0, GREY, 0.0, words.popup);
    popup(c, words, LX + 280.0, y + 4.0, 560.0);
}
