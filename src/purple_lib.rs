//! Optional, through Purple-lib: a WishFinder page in Mod Options with every on/off setting, and a WishFinder topic in
//! the village and hub Help (Purple-lib's category 18) that opens the welcome window. Purple-lib calls the plugin's
//! `purplelib_on_register` with its table of functions at its first update; without Purple-lib nothing calls it and
//! the Plugin UI panel and `wishfinder.ini` stay the only way to change the settings.
//!
//! Purple-lib calls `get`, `set`, `closed` and `open` from the game's update, so they touch only atomics: `set` writes
//! the published setting (`native::ENABLED`, `POPUP`, `WELCOME`, `JINGLE`, `LEFT_STICK`) and `EDITED`, `closed` sets
//! `SAVE`, and `open` sets `native::WELCOME_ASKED`; `settings::update` and `native::notices_update` do the rest.
use crate::native;
use alloc::{boxed::Box, ffi::CString};
use core::ffi::{CStr, c_char, c_void};
use core::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
use wishfinder_core::purple_lib::{self as api, Api, Help, OptionRow, Options};
use wishfinder_core::quests::SOURCES;

/// A value changed through Mod Options: `settings::update` copies the published settings into the panel's.
pub static EDITED: AtomicBool = AtomicBool::new(false);
/// The page closed: `settings::update` saves `wishfinder.ini`.
pub static SAVE: AtomicBool = AtomicBool::new(false);

/// The quest pin rows in source order, then the popup, the welcome window, the rare pickup jingle and the smithy's
/// wishlist stick.
const ROWS: usize = SOURCES + 4;
const ROW_POPUP: u32 = SOURCES as u32;
const ROW_WELCOME: u32 = SOURCES as u32 + 1;
const ROW_JINGLE: u32 = SOURCES as u32 + 2;
const ROW_STICK: u32 = SOURCES as u32 + 3;
/// Each source's `welcome.legend` number: the legend lists secret area gathering before fishing.
const LEGEND: [usize; SOURCES] = [1, 2, 3, 4, 5, 6, 8, 7];

/// The page's words in the game's language, C strings kept for the whole run (Purple-lib and the game keep the
/// pointers): published by `publish` from the loaded text file, English (`ENGLISH`) until then.
struct Words {
    names: [&'static CStr; ROWS],
    help: [&'static CStr; ROWS],
    labels: [*const c_char; 2],
    /// The stick row's values: 0 the right stick, 1 the left.
    sticks: [*const c_char; 2],
}
// SAFETY: built once per publish, never written again; the pointers are to leaked or static C strings.
unsafe impl Sync for Words {}
static ENGLISH: Words = Words {
    names: [
        c"Guaranteed quest reward",
        c"Probable quest reward",
        c"Large monster",
        c"Small monster",
        c"Intruder monster",
        c"Gathering",
        c"Fishing",
        c"Secret area gathering",
        c"Ready-to-craft popup",
        c"Welcome window",
        c"Wishlist pickup sound",
        c"Wishlist button",
    ],
    help: [
        SOURCE_HELP,
        SOURCE_HELP,
        SOURCE_HELP,
        SOURCE_HELP,
        SOURCE_HELP,
        SOURCE_HELP,
        SOURCE_HELP,
        SOURCE_HELP,
        c"After you load your save and after each quest, a\r\npopup lists what you can craft now.",
        c"Opens the welcome window the first time you\r\narrive after loading a save.",
        c"Plays the rare item jingle when you pick up a\r\nmaterial your wishlist still needs.",
        c"Click this stick in the smithy's lists to add an\r\nitem to your wishlist or take it off.",
    ],
    labels: [c"Off".as_ptr(), c"On".as_ptr()],
    sticks: [c"R Stick".as_ptr(), c"L Stick".as_ptr()],
};
const SOURCE_HELP: &CStr = c"Marks the quests that can give a missing\r\nmaterial this way.";
static WORDS: AtomicPtr<Words> = AtomicPtr::new(core::ptr::null_mut());
fn words() -> &'static Words {
    // SAFETY: published once per language by `publish` and never freed.
    unsafe { WORDS.load(Ordering::Acquire).as_ref() }.unwrap_or(&ENGLISH)
}
/// The page's words from the game language's text file (`settings::load_language`), each missing one in English:
/// a legend line without its bracket as a row name, help lines broken for the help bar (`api::help_lines`).
pub fn publish(text: &wishfinder_core::lang::Text) {
    fn leak(word: &str, english: &'static CStr) -> &'static CStr {
        CString::new(word).map_or(english, |w| Box::leak(w.into_boxed_c_str()))
    }
    fn word(text: &wishfinder_core::lang::Text, key: &str, english: &'static CStr) -> &'static CStr {
        text.get(key).map_or(english, |w| leak(w, english))
    }
    fn name(text: &wishfinder_core::lang::Text, key: &str, english: &'static CStr) -> &'static CStr {
        text.get(key).map_or(english, |w| leak(api::short_name(w), english))
    }
    fn lines(text: &wishfinder_core::lang::Text, key: &str, english: &'static CStr) -> &'static CStr {
        text.get(key).map_or(english, |w| leak(&api::help_lines(w, api::HELP_COLUMNS), english))
    }
    let mut names = ENGLISH.names;
    let mut help = ENGLISH.help;
    for (i, legend) in LEGEND.iter().enumerate() {
        names[i] = name(text, &alloc::format!("welcome.legend{legend}"), ENGLISH.names[i]);
        help[i] = lines(text, "options.source_help", SOURCE_HELP);
    }
    names[ROW_POPUP as usize] = word(text, "options.popup", ENGLISH.names[ROW_POPUP as usize]);
    help[ROW_POPUP as usize] = lines(text, "welcome.popup", ENGLISH.help[ROW_POPUP as usize]);
    names[ROW_WELCOME as usize] = word(text, "options.welcome", ENGLISH.names[ROW_WELCOME as usize]);
    help[ROW_WELCOME as usize] = lines(text, "options.welcome_help", ENGLISH.help[ROW_WELCOME as usize]);
    names[ROW_JINGLE as usize] = word(text, "options.jingle", ENGLISH.names[ROW_JINGLE as usize]);
    help[ROW_JINGLE as usize] = lines(text, "options.jingle_help", ENGLISH.help[ROW_JINGLE as usize]);
    names[ROW_STICK as usize] = word(text, "options.stick", ENGLISH.names[ROW_STICK as usize]);
    help[ROW_STICK as usize] = lines(text, "options.stick_help", ENGLISH.help[ROW_STICK as usize]);
    let labels = [word(text, "options.off", c"Off").as_ptr(), word(text, "options.on", c"On").as_ptr()];
    let sticks = [
        word(text, "options.right_stick", c"R Stick").as_ptr(),
        word(text, "options.left_stick", c"L Stick").as_ptr(),
    ];
    WORDS.store(Box::into_raw(Box::new(Words { names, help, labels, sticks })), Ordering::Release);
}

extern "C" fn row(_: *mut c_void, _: u32, index: u32, out: *mut OptionRow) -> bool {
    let words = words();
    let (Some(name), Some(help)) = (words.names.get(index as usize), words.help.get(index as usize)) else {
        return false;
    };
    if out.is_null() {
        return false;
    }
    // SAFETY: Purple-lib passes a writable, zeroed `OptionRow`: a labels row uses the first four fields.
    unsafe {
        (*out).name = name.as_ptr();
        (*out).help = help.as_ptr();
        (*out).labels = if index == ROW_STICK { words.sticks.as_ptr() } else { words.labels.as_ptr() };
        (*out).label_count = 2;
    }
    true
}
/// 0 off, 1 on (the stick row: 0 right, 1 left): what the game uses now.
extern "C" fn get(_: *mut c_void, index: u32) -> u32 {
    match index {
        ROW_POPUP => native::POPUP.load(Ordering::Acquire) as u32,
        ROW_WELCOME => native::WELCOME.load(Ordering::Acquire) as u32,
        ROW_JINGLE => native::JINGLE.load(Ordering::Acquire) as u32,
        ROW_STICK => native::LEFT_STICK.load(Ordering::Acquire) as u32,
        i if (i as usize) < SOURCES => native::ENABLED.load(Ordering::Acquire) >> i & 1,
        _ => 0,
    }
}
/// Applied at once: the pins, popup, window, jingle and smithy toggle read these atomics.
extern "C" fn set(_: *mut c_void, index: u32, value: u32) {
    let on = value != 0;
    match index {
        ROW_POPUP => native::POPUP.store(on, Ordering::Release),
        ROW_WELCOME => native::WELCOME.store(on, Ordering::Release),
        ROW_JINGLE => native::JINGLE.store(on, Ordering::Release),
        ROW_STICK => native::LEFT_STICK.store(on, Ordering::Release),
        i if (i as usize) < SOURCES => {
            if on {
                native::ENABLED.fetch_or(1 << i, Ordering::AcqRel);
            } else {
                native::ENABLED.fetch_and(!(1 << i), Ordering::AcqRel);
            }
        }
        _ => return,
    }
    EDITED.store(true, Ordering::Release);
}
extern "C" fn closed(_: *mut c_void) {
    SAVE.store(true, Ordering::Release);
}

extern "C" fn title(_: *mut c_void, _: u32) -> *const c_char {
    api::TITLE.as_ptr()
}
extern "C" fn page(_: *mut c_void, _: u32, index: u32) -> *const c_char {
    if index == 0 { api::TITLE.as_ptr() } else { core::ptr::null() }
}
extern "C" fn open(_: *mut c_void) {
    native::WELCOME_ASKED.store(true, Ordering::Release);
}

/// A read-only record of static data; its context is never dereferenced.
struct Shared<T>(T);
// SAFETY: see above.
unsafe impl<T> Sync for Shared<T> {}
static OPTIONS: Shared<Options> = Shared(Options {
    size: core::mem::size_of::<Options>() as u32,
    context: core::ptr::null_mut(),
    title: Some(title),
    row_count: ROWS as u32,
    row: Some(row),
    get: Some(get),
    set: Some(set),
    closed: Some(closed),
    value_text: None,
    action: None,
});
static HELP: Shared<Help> = Shared(Help {
    size: core::mem::size_of::<Help>() as u32,
    context: core::ptr::null_mut(),
    category: api::HELP_CATEGORY,
    page_count: 1,
    title: Some(title),
    page: Some(page),
    open: Some(open),
});

/// Add the page and the topic through Purple-lib's table, from `purplelib_on_register`: the one time Purple-lib accepts
/// records.
pub fn register(purple: &Api) {
    static CALLED: AtomicBool = AtomicBool::new(false);
    // A later Purple-lib still reads the record, by its `size`; an older one lacks this table's end.
    if purple.version < api::API_VERSION {
        log::warn!(
            "WishFinder: Purple-lib API version {} is older than {}; no Mod Options page or Help topic",
            purple.version,
            api::API_VERSION
        );
        return;
    }
    if CALLED.swap(true, Ordering::AcqRel) {
        return;
    }
    if (purple.add_options)(&OPTIONS.0) {
        log::info!("WishFinder: settings added to Mod Options");
    } else {
        log::warn!("WishFinder: Purple-lib refused the Mod Options page");
    }
    if (purple.add_help)(&HELP.0) {
        log::info!("WishFinder: welcome window topic added to the village and hub Help");
    } else {
        log::warn!("WishFinder: Purple-lib refused the Help topic");
    }
}
