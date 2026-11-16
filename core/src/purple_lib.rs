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
