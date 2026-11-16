//! Optional: a WishFinder topic in the village and hub Help that opens the welcome window, through Purple-lib (its
//! `API.md`). Purple-lib calls the plugin's `purplelib_on_register` with its table of functions; without Purple-lib
//! nothing here runs and the window still opens at the arrival while `[Welcome] show` is on. The records and the
//! table mirror Purple-lib's API version 4 (Purple-lib r19 and later); a later API version still reads them.
use core::ffi::{CStr, c_char, c_void};

pub const API_VERSION: u32 = 4;

#[repr(C)]
/// Only for `Options`'s layout: WishFinder adds no Mod Options page.
pub struct OptionRow {
    pub name: *const c_char,
    pub help: *const c_char,
    pub labels: *const *const c_char,
    pub label_count: u32,
    pub kind: u32,
    pub value_count: u32,
    pub first: i32,
    pub step: i32,
    pub suffix: *const c_char,
    pub flags: u32,
}

#[repr(C)]
/// Only for the table's layout: WishFinder adds no Mod Options page.
pub struct Options {
    pub size: u32,
    pub context: *mut c_void,
    pub title: Option<extern "C" fn(*mut c_void, u32) -> *const c_char>,
    pub row_count: u32,
    pub row: Option<extern "C" fn(*mut c_void, u32, u32, *mut OptionRow) -> bool>,
    pub get: Option<extern "C" fn(*mut c_void, u32) -> u32>,
    pub set: Option<extern "C" fn(*mut c_void, u32, u32)>,
    pub closed: Option<extern "C" fn(*mut c_void)>,
    pub value_text: Option<extern "C" fn(*mut c_void, u32, u32, u32) -> *const c_char>,
    pub action: Option<extern "C" fn(*mut c_void, u32)>,
}

#[repr(C)]
pub struct Help {
    pub size: u32,
    pub context: *mut c_void,
    pub category: u32,
    pub page_count: u32,
    pub title: Option<extern "C" fn(*mut c_void, u32) -> *const c_char>,
    pub page: Option<extern "C" fn(*mut c_void, u32, u32) -> *const c_char>,
    pub open: Option<extern "C" fn(*mut c_void)>,
}

/// Purple-lib's functions, as it passes them to `purplelib_on_register`; valid for the whole run.
#[repr(C)]
pub struct Api {
    pub version: u32,
    pub add_options: extern "C" fn(*const Options) -> bool,
    pub add_help: extern "C" fn(*const Help) -> bool,
    pub hold_input: extern "C" fn(),
    pub options_shown: extern "C" fn(*const Options) -> bool,
    pub options_row: extern "C" fn(*const Options) -> i32,
    pub add_set_help: extern "C" fn(*const Options, *const Help) -> bool,
    pub help_shown: extern "C" fn(*const Options) -> bool,
}

#[cfg(target_pointer_width = "32")]
const _: () = assert!(
    core::mem::size_of::<Options>() == 40
        && core::mem::size_of::<Help>() == 28
        && core::mem::size_of::<OptionRow>() == 40
        && core::mem::size_of::<Api>() == 32
);

/// The topic's name in every language: the mod's name. Its one page is never shown, because choosing a topic with
/// `open` closes the help and opens the window instead, but Purple-lib requires one.
pub const TITLE: &CStr = c"WishFinder";
/// Purple-lib's category 18: the Help in the village and the hub.
pub const HELP_CATEGORY: u32 = 18;

/// A legend line as a row name: the part before its bracket, so "Large monster (break, carve, capture)" reads
/// "Large monster" (ASCII brackets, or the full-width `（` of the Chinese files).
pub fn short_name(legend: &str) -> &str {
    legend.split(['(', '（']).next().unwrap_or(legend).trim_end()
}

/// Help-bar columns a line holds before it is broken: the box showed 59 Latin characters on one line, and 48 keeps
/// the lines even with room to spare. A wide (CJK, Hangul) character counts as two.
pub const HELP_COLUMNS: usize = 48;
fn columns(c: char) -> usize {
    if c >= '\u{1100}' { 2 } else { 1 }
}
/// `text` broken into help-bar lines joined with "\r\n", as the game's help bar takes them: at the last space that
/// keeps a line within `width` columns, or anywhere when a line has no space (Chinese). A break already in the text
/// ("\n" in the files) is kept.
pub fn help_lines(text: &str, width: usize) -> alloc::string::String {
    let mut out = alloc::string::String::new();
    for (i, paragraph) in text.split('\n').enumerate() {
        if i > 0 {
            out.push_str("\r\n");
        }
        let mut line = alloc::string::String::new();
        let mut used = 0;
        for c in paragraph.trim_end_matches('\r').chars() {
            if used + columns(c) > width && !line.is_empty() {
                let cut = line.rfind(' ').filter(|_| c != ' ');
                let rest = match cut {
                    Some(at) => {
                        let rest = alloc::string::String::from(&line[at + 1..]);
                        line.truncate(at);
                        rest
                    }
                    None => alloc::string::String::new(),
                };
                out.push_str(line.trim_end());
                out.push_str("\r\n");
                line = rest;
                used = line.chars().map(columns).sum();
                if c == ' ' {
                    continue;
                }
            }
            line.push(c);
            used += columns(c);
        }
        out.push_str(&line);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_legend_line_loses_its_bracket() {
        assert_eq!(short_name("Large monster (break, carve, capture)"), "Large monster");
        assert_eq!(short_name("大型怪物（破坏、剥取、捕获）"), "大型怪物");
        assert_eq!(short_name("Fishing"), "Fishing");
    }
    #[test]
    fn help_breaks_at_spaces_or_anywhere_in_chinese() {
        let text = "Opens the welcome window the first time you arrive after loading a save.";
        assert_eq!(help_lines(text, HELP_COLUMNS), "Opens the welcome window the first time you\r\narrive after loading a save.");
        assert_eq!(help_lines("读取存档后第一次抵达时打开欢迎窗口。", 10), "读取存档后\r\n第一次抵达\r\n时打开欢迎\r\n窗口。");
        assert_eq!(help_lines("a\nb", HELP_COLUMNS), "a\r\nb");
        for line in help_lines("Nach dem Laden des Spielstands und nach jeder Quest zeigt ein Fenster, was du jetzt schmieden kannst.", HELP_COLUMNS).split("\r\n") {
            assert!(!line.is_empty() && line.chars().count() <= HELP_COLUMNS && !line.starts_with(' ') && !line.ends_with(' '), "{line:?}");
        }
    }
}
