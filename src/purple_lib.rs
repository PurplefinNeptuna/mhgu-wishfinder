//! Optional: a WishFinder topic in the village and hub Help (Purple-lib's category 18) that opens the welcome window.
//! Purple-lib calls the plugin's `purplelib_on_register` with its table of functions at its first update; without
//! Purple-lib nothing calls it and this module does nothing.
//!
//! Purple-lib calls `open` from the game's update when the player picks the topic, so it only sets
//! `native::WELCOME_ASKED`; `native::notices_update` opens the window.
use crate::native;
use core::ffi::{c_char, c_void};
use core::sync::atomic::{AtomicBool, Ordering};
use wishfinder_core::purple_lib::{self as api, Api, Help};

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
static HELP: Shared<Help> = Shared(Help {
    size: core::mem::size_of::<Help>() as u32,
    context: core::ptr::null_mut(),
    category: api::HELP_CATEGORY,
    page_count: 1,
    title: Some(title),
    page: Some(page),
    open: Some(open),
});

/// Add the topic through Purple-lib's table, from `purplelib_on_register`: the one time Purple-lib accepts records.
pub fn register(purple: &Api) {
    static CALLED: AtomicBool = AtomicBool::new(false);
    // A later Purple-lib still reads the record, by its `size`; an older one lacks this table's end.
    if purple.version < api::API_VERSION {
        log::warn!("WishFinder: Purple-lib API version {} is older than {}; no Help topic", purple.version, api::API_VERSION);
        return;
    }
    if CALLED.swap(true, Ordering::AcqRel) {
        return;
    }
    if (purple.add_help)(&HELP.0) {
        log::info!("WishFinder: welcome window topic added to the village and hub Help");
    } else {
        log::warn!("WishFinder: Purple-lib refused the Help topic");
    }
}
