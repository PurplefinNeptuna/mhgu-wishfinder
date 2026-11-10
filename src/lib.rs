//! Wishlist. Forge supplies lifecycle, allocation and logging.
#![no_std]
extern crate alloc;
mod api;
mod config;
mod gui;
mod hooks;
mod memory;
mod native;
mod settings;
mod signatures;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};
static REPORTED: AtomicU32 = AtomicU32::new(0);
/// The smithy hook still to install once the smithy's own mod has taken its hook; see `hooks`.
static SMITHY_LATER: AtomicBool = AtomicBool::new(false);
/// Updates spent waiting for that. My Weapon Tree takes the smithy update at start-up and
/// KatSmithy at its first update, so Wishlist only needs to be last. The wait is the way
/// back for a mod whose probe is switched off in its own settings file: 90 updates is a
/// little over three seconds of the game's 30 fps.
const SMITHY_WAIT_UPDATES: u32 = 90;
static SMITHY_WAITS: AtomicU32 = AtomicU32::new(0);
static NOTES_LOGGED: AtomicBool = AtomicBool::new(false);
const MWT_FILE: &str = "app:/nativeNX/plugins/my_weapon_tree.nro";
/// KatSmithy draws its own smithy lists over the game's and hooks the smithy update
/// through KatLib, refusing a site whose first two words are not the game's own.
/// My Weapon Tree and KatSmithy conflict with each other, so only one is ever present.
const KATSMITHY_FILE: &str = "app:/nativeNX/plugins/katsmithy.nro";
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
    let label = concat!("Wishlist ", env!("WISHLIST_VERSION")).as_bytes();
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
    // site that is already covered, so Wishlist's waits for the site to be theirs and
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
    let smithy_theirs = owner != native::OWNER_NONE;
    let set: &[usize] = if smithy_theirs { &[0, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15] } else { &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15] };
    match hooks::prepare().and_then(|()| hooks::install(set)) {
        Ok(owner) => {
            core::mem::forget(owner);
            SMITHY_LATER.store(smithy_theirs, Ordering::Relaxed);
            log::info!(concat!("Wishlist ", env!("WISHLIST_VERSION"), " loaded"));
            if mwt {
                log::info!("Wishlist: My Weapon Tree found; R3 and smithy pins stay on decorations and armor upgrades");
            }
            if kat {
                log::info!("Wishlist: KatSmithy found; R3 and smithy pins stay on decorations and upgrades");
            }
        }
        Err(reason) => log::error!("Wishlist: {reason}"),
    }
}
/// Hooks publish failure bits only. Report each genuine failure once here;
/// successful row updates never generate log lines.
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
            Err(reason) => log::error!("Wishlist smithy hook: {reason}"),
        }
    }
    settings::update();
    native::UPDATES.fetch_add(1, Ordering::Relaxed);
    // Arrival in the village or hub: one popup line per entry that can be made now.
    if let Some(lines) = native::notices_update() {
        log::info!("Wishlist arrival: {lines} ready lines queued");
    }
    // Each pickup jingle, with the needed item the add-item noted before it (0 for none).
    while let Some((kind, item, swapped)) = native::JINGLES.pop() {
        log::info!("Wishlist pickup jingle kind={kind} needed item={item} swapped={swapped}");
    }
    // Diagnostic: the quest hunter's adds and the sound requests around them.
    native::sound_watch();
    while let Some((item, amount, needed)) = native::ADD_LOG.pop() {
        log::info!("Wishlist add item={item} amount={amount} needed={needed} at={}", native::UPDATES.load(Ordering::Relaxed));
    }
    while let Some((table, a, b, at)) = native::SOUND_LOG.pop() {
        if table == 1 {
            log::info!("Wishlist sound slot kind={a} id={b} at={at}");
        } else {
            log::info!("Wishlist sound realtime word={a:08X} id={b} at={at}");
        }
    }
    // The plugin API's node clock, and the two diagnostic lines that go with it. Both log at most
    // once per visit to the Smithy, and never from a hook.
    if let Some(fills) = native::node_update() {
        log::info!("Wishlist smithy node: {fills} fills in that session");
    }
    native::node_gear_log();
    native::cache_descriptions();
    // Hunter's Notes: how many equipment names of the last page came back empty, once per fill.
    let names = native::NOTES_NAMES.swap(0, Ordering::Relaxed);
    if names != 0 {
        log::info!(
            "Wishlist Hunter's Notes: equipment rows={} empty names={} first empty key={:08X}",
            names >> 8 & 0xff,
            names & 0xff,
            native::NOTES_EMPTY_KEY.load(Ordering::Relaxed)
        );
    }
    // Hunter's Notes: the menu's row and help array sizes, once. Seven or more each is the row's gate.
    let counts = native::NOTES_COUNTS.load(Ordering::Relaxed);
    if counts != 0 && !NOTES_LOGGED.swap(true, Ordering::Relaxed) {
        log::info!("Wishlist Hunter's Notes: rows={} help={}", counts >> 16, counts & 0xffff);
    }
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
                log::error!("Wishlist pins hidden: {message}; stage={stage}");
            } else {
                log::error!("Wishlist pins hidden: {message}");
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
