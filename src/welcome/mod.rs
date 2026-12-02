//! The welcome window: four pages drawn in Forge's free-render pass, once per launch at the first
//! arrival after loading a save (`native::notices_update` opens it). Render thread only: it reads
//! Forge's own controller state (`forge::input`, read from `nn::hid`, not from the game) and the
//! atomics in `native`, and never game memory. While it is open, `native::clear_pads` keeps the
//! game from reading the same buttons. The layout is the mockup's, in 1920x1080 units scaled to
//! the display; the legend's icons are shapes in each source's colour, so no art ships.
use crate::native;
use alloc::string::String;
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering};
use forge::{
    imgui::{DrawList, ImFont, get_io},
    input::{Button, Input},
    sys::imgui::{
        ImDrawFlags, ImDrawList_AddText_FontPtr, ImFont as RawFont, ImFont_CalcTextSizeA, ImFontConfig_ImFontConfig,
        ImFontConfig_destroy, ImFontFlags, ImGuiBackendFlags, ImGuiContext, ImGuiContextHook, ImGuiContextHookType,
        ImTextureData, ImTextureData_Create, ImTextureData_GetPixels, ImTextureData_GetTexRef,
        ImTextureData_ImTextureData, ImTextureData_SetStatus, ImTextureData_destroy, ImTextureFormat, ImTextureStatus,
        ImVec2, igAddContextHook, igGetCurrentContext, igRegisterUserTexture, igRemoveContextHook,
        igUnregisterUserTexture,
    },
};
use wishfinder_core::{
    imitation::{self, Piece},
    texture::Rect,
    wrap::wrap,
};

mod canvas;
mod pages;
mod resources;
use canvas::*;
use pages::*;
use resources::*;
/// The window's words, from the game language's text file (`lang/lang_<code>.txt`, keys `welcome.*`), leaked once
/// read. The window opens only once they are published, so it never shows partial text.
pub struct Words {
    titles: [&'static str; 4],
    thanks: &'static str,
    intro: &'static str,
    steps: [&'static str; 3],
    smithy: [&'static str; 3],
    /// The second smithy step when the left stick toggles the wishlist (`native::LEFT_STICK`).
    smithy_left: &'static str,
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
    let many = |prefix: &str, n: usize| -> Option<alloc::vec::Vec<&'static str>> {
        (1..=n).map(|i| get(&alloc::format!("{prefix}{i}"))).collect()
    };
    let words = (|| {
        Some(Words {
            titles: many("title", 4)?.try_into().ok()?,
            thanks: get("thanks")?,
            intro: get("intro")?,
            steps: many("step", 3)?.try_into().ok()?,
            smithy: many("smithy", 3)?.try_into().ok()?,
            smithy_left: get("smithy2_left")?,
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
const SHAPES: [Piece; 8] =
    [Piece::Ticket, Piece::Ticket, Piece::Head, Piece::Head, Piece::Head, Piece::Pickaxe, Piece::Fish, Piece::Pickaxe];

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
