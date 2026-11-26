//! WishFinder. Forge supplies lifecycle, allocation and logging.
#![no_std]
extern crate alloc;
mod api;
mod config;
mod gui;
mod call_hooks;
mod hooks;
mod memory;
mod native;
mod purple_lib;
mod save_lock;
mod save_slot;
mod settings;
mod signatures;
mod smithy_tables;
mod welcome;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};
static REPORTED: AtomicU32 = AtomicU32::new(0);
static REGISTERED: AtomicBool = AtomicBool::new(false);
/// The smithy hook still to install once the smithy's own mod has taken its hook; see `hooks`.
static SMITHY_LATER: AtomicBool = AtomicBool::new(false);
/// Updates spent waiting for that. My Weapon Tree takes the smithy update at start-up and
/// KatSmithy at its first update, so WishFinder only needs to be last. The wait is the way
/// back for a mod whose probe is switched off in its own settings file: 90 updates is a
/// little over three seconds of the game's 30 fps.
const SMITHY_WAIT_UPDATES: u32 = 90;
static SMITHY_WAITS: AtomicU32 = AtomicU32::new(0);
const MWT_FILE: &str = "app:/nativeNX/plugins/my_weapon_tree.nro";
/// KatSmithy draws its own smithy lists over the game's and hooks the smithy update
/// through KatLib, refusing a site whose first two words are not the game's own.
/// My Weapon Tree and KatSmithy conflict with each other, so only one is ever present.
const KATSMITHY_FILE: &str = "app:/nativeNX/plugins/katsmithy.nro";
/// Free Transmog hooks the smithy update in its `forge_onInit` only if the first word is still the game's,
/// and installs none of its hooks otherwise, so WishFinder waits for it too. It owns no smithy lists.
const FREE_TRANSMOG_FILE: &str = "app:/nativeNX/plugins/free_transmog.nro";
// forge-rs exposes only the six-byte version prefix. The matching native loader
// also owns name[64] at offset 6 and hides empty names in its Loaded Plugins list.
#[repr(C)]
struct PluginMetadata {
    version: forge::ForgeVersion,
    name: [u8; 64],
}
const _: () = assert!(
    core::mem::size_of::<PluginMetadata>() == 70
        && core::mem::offset_of!(PluginMetadata, name) == 6
);
#[unsafe(no_mangle)]
pub unsafe extern "C" fn forge_onLoad(params: *mut forge::PluginInitParams) {
    if params.is_null() {
        return;
    }
    let mut name = [0; 64];
    let label = concat!("WishFinder ", env!("WISHFINDER_VERSION")).as_bytes();
    name[..label.len()].copy_from_slice(label);
    // The pinned Forge loader provides the complete writable 70-byte record.
    unsafe {
        params.cast::<PluginMetadata>().write(PluginMetadata {
            version: forge::ForgeVersion {
                major: 1,
                minor: 5,
                patch: 1,
            },
            name,
        });
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn forge_onInit() {
    forge::log::init().expect("Failed to initialize Forge logger");
    settings::init();
    let mwt = forge::fs::file_exists(MWT_FILE);
    let kat = forge::fs::file_exists(KATSMITHY_FILE);
    // One of the two owns the smithy's lists and hooks its update, and each refuses a
    // site that is already covered, so WishFinder's waits for the site to be theirs and
    // chains onto it. My Weapon Tree and KatSmithy conflict with each other, so at most
    // one of these files is ever installed.
    let owner = if kat {
        native::OWNER_KATSMITHY
    } else if mwt {
        native::OWNER_MWT
    } else {
        native::OWNER_NONE
    };
    native::SMITHY_OWNER.store(owner, Ordering::Relaxed);
    let transmog = forge::fs::file_exists(FREE_TRANSMOG_FILE);
    let smithy_theirs = owner != native::OWNER_NONE || transmog;
    let set: &[usize] = if smithy_theirs { &[0, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22] } else { &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22] };
    match hooks::prepare().and_then(|()| hooks::install(set)) {
        Ok(owner) => {
            core::mem::forget(owner);
            SMITHY_LATER.store(smithy_theirs, Ordering::Relaxed);
            log::info!(concat!("WishFinder ", env!("WISHFINDER_VERSION"), " loaded"));
            if mwt {
                log::info!("WishFinder: My Weapon Tree found; R3 and smithy pins stay on decorations and armor upgrades");
            }
            if kat {
                log::info!("WishFinder: KatSmithy found; R3 and smithy pins stay on decorations and upgrades");
            }
            if transmog {
                log::info!("WishFinder: Free Transmog found; WishFinder hooks the smithy after it");
            }
        }
        Err(reason) => log::error!("WishFinder: {reason}"),
    }
}
/// Hooks publish failure bits only. Report each genuine failure once here;
/// successful row updates never generate log lines.
/// Purple-lib's call at its first update (`purple_lib`).
/// # Safety
/// `api` is null or Purple-lib's table, which stays valid for the whole run.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn purplelib_on_register(api: *const wishfinder_core::purple_lib::Api) {
    // SAFETY: the caller's contract.
    if let Some(api) = unsafe { api.as_ref() } {
        purple_lib::register(api);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn forge_onUpdate(_delta: f32) {
    // Forge passes sMain::mDeltaTime (main+0x68), which counts frames, not seconds.
    if SMITHY_LATER.load(Ordering::Relaxed)
        && (hooks::smithy_covered()
            || SMITHY_WAITS.fetch_add(1, Ordering::Relaxed) >= SMITHY_WAIT_UPDATES)
    {
        SMITHY_LATER.store(false, Ordering::Relaxed);
        match hooks::install(&[hooks::SMITHY]) {
            Ok(owner) => core::mem::forget(owner),
            Err(reason) => log::error!("WishFinder smithy hook: {reason}"),
        }
    }
    // Every plugin has run its `forge_onInit` by the first update, in any load order.
    if !REGISTERED.swap(true, Ordering::Relaxed) {
        log::info!("WishFinder: wishfinder_on_register called in {} plugins", api::call_plugins());
    }
    native::UPDATES.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
    settings::update();
    // Arrival in the village or hub: one popup line per entry that can be made now.
    native::notices_update();
    native::log_page_refusals();
    native::pickup_update();
    // The plugin API's node clock.
    native::node_update();
    native::cache_descriptions();
    let errors = native::take_errors();
    let old = REPORTED.fetch_or(errors, Ordering::Relaxed);
    for (bit, message) in [
        (1, "counter GUI holder unavailable"),
        (16, "native pin allocation or initialization failed"),
        (64, "native row or atlas validation failed"),
    ] {
        if errors & !old & bit != 0 {
            if bit == 16 || bit == 64 {
                let stage = gui::take_failure();
                log::error!("WishFinder pins hidden: {message}; stage={stage}");
            } else {
                log::error!("WishFinder pins hidden: {message}");
            }
        }
    }
}

/// Forge supplies the live ImGui context and its matching allocator pair. They
/// remain loader-owned; no game GUI pointers enter the settings interface.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn forge_onImGuiInit(
    ctx: *mut core::ffi::c_void,
    alloc: *mut core::ffi::c_void,
    free: *mut core::ffi::c_void,
) {
    if ctx.is_null() || alloc.is_null() || free.is_null() {
        return;
    }
    unsafe {
        forge::imgui::set_current_context(&mut *ctx.cast());
        forge::imgui::set_allocator_functions(
            core::mem::transmute(alloc),
            core::mem::transmute(free),
        );
    }
}
#[forge::imgui_render]
fn panel() {
    settings::panel();
}
#[forge::imgui_free_render]
fn progress() {
    settings::progress();
    welcome::render();
}
