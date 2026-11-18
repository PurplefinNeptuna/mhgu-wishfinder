//! Forge callbacks own the list, drafts and file I/O under a mutex. Native hooks
//! never touch this module: they use the atomics and mailboxes in `native`.
use crate::{config, native, smithy_tables};
use alloc::{boxed::Box, format, string::String, vec, vec::Vec};
use core::{
    cell::UnsafeCell,
    ffi::CStr,
    sync::atomic::Ordering,
};
use forge::os::{lock::ScopedLock, mutex::Mutex, once_lock::OnceLock};
use wishfinder_core::{
    api::weapon_category,
    quest_build::{self, Builder, Fingerprint},
    quests::{SOURCES, Table},
    weapon_build, weapon_path,
    store::{Chains, KIND_CRAFT, KIND_DECORATION, KIND_KINSECT, KIND_UPGRADE, MAX_ENTRIES, Need, OWN, Store, Toggle},
    text::{self, Settings},
};

const RETRY_SECONDS: f32 = 1.0;
const CYCLE_SECONDS: f32 = 1.0;
const TABLE_TRIES: u32 = 30;
/// Quest files read per update while the table builds: 232 updates for 1.4.0's 1,854.
const QUEST_FILES_PER_UPDATE: usize = 8;

/// The quest table: read back from the save when the game's files are unchanged, otherwise
/// built from them a few files per update. Pins wait until it is published.
enum Quests {
    Start,
    Building { builder: Builder, fingerprint: u64, work: Vec<u8>, updates: u32 },
    Done,
}

/// Table entries read per update while the weapon table builds from the game's files: 6 updates.
const WEAPON_ENTRIES_PER_UPDATE: usize = 8;

/// The weapon step table from the game's own files, at every start (47 table entries, so no saved
/// copy). It answers until a town load replaces it with the tables the game has loaded.
enum WeaponFiles {
    Start,
    Building { files: weapon_build::FromFiles, work: Vec<u8> },
    Done,
}

/// The weapon step table from the Smithy tables the game has loaded, once per session, which holds
/// rows a mod appends in memory too.
enum Smithy {
    /// The record count of the last read, 0 before one; a build waits for two reads that agree.
    Waiting(usize),
    Done,
}

struct State {
    store: Store,
    /// (entry, the chain target that needs it), worked out when the list is published.
    needed: Vec<(u32, u32)>,
    needs: Vec<Need>,
    names: Vec<(u16, String)>,
    applied: Settings,
    draft: Settings,
    loaded: bool,
    dirty: bool,
    /// Mod Options changed a setting since its page last closed.
    options_changed: bool,
    list_changed: bool,
    /// The event quest read's outcome has been logged once.
    events_logged: bool,
    /// `native::WELCOME_OPENS` when the pictures were last read: once per opening.
    icons_read: u32,
    /// The language whose text file was last read, and whether a failure was logged.
    language: Option<usize>,
    language_logged: bool,
    /// Whether the game's English text was checked for a Korean patch (once per launch).
    korean_checked: bool,
    retry: f32,
    cycle: f32,
    last_tick: u64,
    table_tries: u32,
    quests: Quests,
    smithy: Smithy,
    weapon_files: WeaponFiles,
    feedback: &'static str,
    reported: &'static str,
}
struct Shared {
    lock: Mutex,
    value: UnsafeCell<State>,
}
// SAFETY: value is accessed exclusively through with_state under its Forge mutex.
unsafe impl Sync for Shared {}
unsafe impl Send for Shared {}
static STATE: OnceLock<Shared> = OnceLock::new();
pub fn init() {
    STATE.get_or_init(|| Shared {
        lock: Mutex::new(),
        value: UnsafeCell::new(State {
            store: Store::default(),
            needed: Vec::new(),
            needs: Vec::new(),
            names: Vec::new(),
            applied: Settings::DEFAULT,
            draft: Settings::DEFAULT,
            loaded: false,
            dirty: false,
            options_changed: false,
            list_changed: false,
            events_logged: false,
            icons_read: 0,
            language: None,
            language_logged: false,
            korean_checked: false,
            retry: 0.0,
            cycle: 0.0,
            last_tick: 0,
            table_tries: 0,
            quests: Quests::Start,
            smithy: Smithy::Waiting(0),
            weapon_files: WeaponFiles::Start,
            feedback: "",
            reported: "",
        }),
    });
    publish_settings(&Settings::DEFAULT);
}
fn with_state(f: impl FnOnce(&mut State)) {
    if let Some(shared) = STATE.get() {
        let _guard = ScopedLock::new(&shared.lock);
        f(unsafe { &mut *shared.value.get() });
    }
}
fn publish_settings(settings: &Settings) {
    native::ENABLED.store(settings.enabled, Ordering::Release);
    native::POPUP.store(settings.popup, Ordering::Release);
    native::WELCOME.store(settings.welcome, Ordering::Release);
    for (slot, color) in native::COLORS.iter().zip(settings.colors) {
        slot.store(text::native_color(color), Ordering::Release);
    }
}
/// The weapon table as the chain rules read it, once loaded.
fn chains() -> Option<&'static weapon_path::Table<'static>> {
    // SAFETY: published by `load_weapon_table` from bytes leaked for the whole process.
    unsafe { native::WEAPON_TABLE.load(Ordering::Acquire).as_ref() }
}
/// Hide the counts while they change, so a hook sees the old list or the new one.
fn publish_list(state: &mut State) {
    state.needs = state.store.needs();
    native::KEY_COUNT.store(0, Ordering::Release);
    native::EXT_COUNT.store(0, Ordering::Release);
    native::NEED_COUNT.store(0, Ordering::Release);
    let chains = chains();
    state.needed = state
        .store
        .own()
        .filter_map(|e| Some((e.key, state.store.needed_by(&chains, e.key)?)))
        .collect();
    for ((((slot, protected), items), names), entry) in native::KEYS
        .iter()
        .zip(&native::PROTECTED)
        .zip(&native::KEY_ITEMS)
        .zip(&native::KEY_NAMES)
        .zip(state.store.own())
    {
        slot.store(entry.key, Ordering::Relaxed);
        for (out, bytes) in names.iter().zip(entry.name.chunks(4)) {
            out.store(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]), Ordering::Relaxed);
        }
        for (out, m) in items.iter().zip(&entry.materials) {
            out.store((m.item as u32) << 8 | m.count as u32, Ordering::Relaxed);
        }
        protected.store(state.needed.iter().any(|(key, _)| *key == entry.key), Ordering::Relaxed);
    }
    // Each entry's earlier steps: listed entries its chain passes through, which have to be made first.
    let own: Vec<u32> = state.store.own().map(|e| e.key).collect();
    for (i, (mask, &key)) in native::KEY_BEFORE.iter().zip(&own).enumerate() {
        let bits = own
            .iter()
            .enumerate()
            .filter(|&(j, &step)| j != i && chains.reaches(key, step))
            .fold(0u64, |bits, (j, _)| bits | 1 << j);
        mask[0].store(bits as u32, Ordering::Relaxed);
        mask[1].store((bits >> 32) as u32, Ordering::Relaxed);
    }
    let plugins = state.store.entries.iter().filter(|e| e.owner != OWN);
    for ((key, owner), entry) in native::EXT_KEYS.iter().zip(&native::EXT_OWNERS).zip(plugins.clone()) {
        key.store(entry.key, Ordering::Relaxed);
        owner.store(entry.owner, Ordering::Relaxed);
    }
    for ((slot, need), owned) in native::NEEDS.iter().zip(&state.needs).zip(&native::OWNED) {
        slot.store((need.item as u32) << 16 | need.count as u32, Ordering::Relaxed);
        owned.store(native::OWNED_UNKNOWN, Ordering::Relaxed);
    }
    native::KEY_COUNT.store(state.store.own().count() as u32, Ordering::Release);
    native::EXT_COUNT.store(plugins.count() as u32, Ordering::Release);
    native::NEED_COUNT.store(state.needs.len() as u32, Ordering::Release);
    native::GENERATION.fetch_add(1, Ordering::AcqRel);
}
fn report(state: &mut State, message: &'static str) {
    state.feedback = message;
    if state.reported != message {
        state.reported = message;
        log::error!("WishFinder: {message}");
    }
}
/// The files the table is built from, fingerprinted by name and size, and the quest and Definitive Edition
/// package file names. `DE_DIR` exists only with Definitive Edition installed; absent, it lists as empty.
fn list_quest_files() -> Option<(u64, Vec<String>, Vec<String>)> {
    let mut fingerprint = Fingerprint::default();
    let mut quests = None;
    for dir in [quest_build::QUEST_DIR, quest_build::ENEMY_DIR, quest_build::MAP_DIR] {
        let mut files = config::list_files(&format!("app:/nativeNX/{dir}"))?;
        fingerprint.directory(dir, &mut files);
        if dir == quest_build::QUEST_DIR {
            quests = Some(files.into_iter().map(|(name, _)| name).collect());
        }
    }
    for list in [quest_build::QUEST_LIST, quest_build::RESULT_LIST] {
        fingerprint.file(list, config::file_size(&format!("app:/nativeNX/{list}"))?);
    }
    let mut packages = config::list_files(&format!("app:/nativeNX/{}", quest_build::DE_DIR)).unwrap_or_default();
    fingerprint.directory(quest_build::DE_DIR, &mut packages);
    Some((fingerprint.value(), quests?, packages.into_iter().map(|(name, _)| name).collect()))
}
fn publish_table(bytes: Vec<u8>) -> bool {
    // The bytes and view live for the process: rows read them from hooks.
    let bytes: &'static [u8] = Box::leak(bytes.into_boxed_slice());
    match Table::parse(bytes) {
        Some(table) => {
            native::TABLE.store(Box::into_raw(Box::new(table)), Ordering::Release);
            true
        }
        None => false,
    }
}
/// Once a second until it starts: the save data is mounted once the list has loaded.
fn start_quests(state: &mut State) {
    if !matches!(state.quests, Quests::Start) || state.table_tries >= TABLE_TRIES {
        return;
    }
    state.table_tries += 1;
    let Some((fingerprint, names, packages)) = list_quest_files() else {
        if state.table_tries >= TABLE_TRIES {
            state.quests = Quests::Done;
            report(state, "the game's quest files could not be listed; quest pins are off");
        }
        return;
    };
    let mut saved = Vec::new();
    if let Ok(true) = config::read_saved(&config::QUESTS, &mut saved)
        && let Some(table) = quest_build::cache_table(&saved, fingerprint)
        && publish_table(table.to_vec())
    {
        log::info!("WishFinder quest table read from the save");
        state.quests = Quests::Done;
        return;
    }
    let builder = Builder::new(names).with_de_packages(packages);
    log::info!("WishFinder building the quest table from {} quest files", builder.total());
    state.quests = Quests::Building { builder, fingerprint, work: vec![0; config::ZLIB_WORK], updates: 0 };
}
/// One progress bar for the start's work, shown only while the quest table builds: the weapon
/// table's entries and the quest files together, so it only ever fills.
fn publish_progress(state: &State) {
    let Quests::Building { builder, .. } = &state.quests else {
        native::BUILD_TOTAL.store(0, Ordering::Release);
        return;
    };
    let weapon = match &state.weapon_files {
        WeaponFiles::Building { files, .. } => files.done(),
        _ => weapon_build::ENTRIES,
    };
    native::BUILD_DONE.store((weapon + builder.done()) as u32, Ordering::Relaxed);
    native::BUILD_TOTAL.store((weapon_build::ENTRIES + builder.total()) as u32, Ordering::Release);
}
/// Every update while either table builds, each by its own share; the rest of the update waits for
/// nothing here.
fn run_builds(state: &mut State) {
    if matches!(state.weapon_files, WeaponFiles::Start) {
        state.weapon_files = WeaponFiles::Building { files: Default::default(), work: vec![0; config::ZLIB_WORK] };
    }
    if let WeaponFiles::Building { files, work } = &mut state.weapon_files {
        let step = files.step(&mut config::GameFiles::new(work), WEAPON_ENTRIES_PER_UPDATE);
        match step.and_then(|done| if done { files.finish().map(Some) } else { Ok(None) }) {
            Ok(None) => {}
            Ok(Some(bytes)) => {
                state.weapon_files = WeaponFiles::Done;
                publish_weapon_table(state, bytes, "the game's files");
            }
            Err(error) => {
                state.weapon_files = WeaponFiles::Done;
                report(state, error.message());
            }
        }
    }
    build_quests(state);
    publish_progress(state);
}
/// Publish a weapon step table, replacing the one before. The bytes live for the process: readers
/// keep the table the pointer named when they loaded it.
fn publish_weapon_table(state: &mut State, bytes: Vec<u8>, from: &str) {
    let bytes: &'static [u8] = Box::leak(bytes.into_boxed_slice());
    match weapon_path::Table::load(bytes) {
        Ok(table) => {
            log::info!("WishFinder weapon table built from {from}: {} rows", table.rows());
            native::WEAPON_TABLE.store(Box::into_raw(Box::new(table)), Ordering::Release);
            // Chain targets loaded before the table protect their steps from now on.
            if state.loaded {
                publish_list(state);
            }
        }
        Err(_) => report(state, "the weapon table built from the smithy tables is damaged"),
    }
}
fn build_quests(state: &mut State) {
    let Quests::Building { builder, fingerprint, work, updates } = &mut state.quests else { return };
    *updates += 1;
    // The last step also writes the table; its monster and map files are cached by then (`Builder::finish`).
    let step = {
        let mut files = config::GameFiles::new(work);
        builder.step(&mut files, QUEST_FILES_PER_UPDATE).and_then(|done| if done { builder.finish(&mut files).map(Some) } else { Ok(None) })
    };
    let (fingerprint, updates) = (*fingerprint, *updates);
    match step {
        Ok(None) => {}
        Ok(Some(table)) => {
            let (files, skipped) = (builder.total(), builder.skipped);
            state.quests = Quests::Done;
            let saved = quest_build::cache_bytes(fingerprint, &table);
            if !publish_table(table) {
                report(state, "the quest table built from the game's files is empty; quest pins are off");
                return;
            }
            log::info!("WishFinder quest table built: {files} quest files, {skipped} skipped, {updates} updates");
            if let Err(reason) = config::write_saved(&config::QUESTS, &saved) {
                report(state, reason);
            }
        }
        Err(error) => {
            state.quests = Quests::Done;
            report(state, error.message());
        }
    }
}
/// Once a second until built: the Smithy tables load with each town area, so this waits for one.
fn build_weapon_table(state: &mut State) {
    let Smithy::Waiting(last) = state.smithy else { return };
    let Some((weapons, armor)) = smithy_tables::read() else {
        state.smithy = Smithy::Waiting(0);
        return;
    };
    let size = smithy_tables::size(&weapons, &armor);
    if size != last {
        state.smithy = Smithy::Waiting(size);
        return;
    }
    state.smithy = Smithy::Done;
    match weapon_build::build(&weapons, &armor) {
        Ok(bytes) => publish_weapon_table(state, bytes, "the loaded smithy tables"),
        Err(error) => report(state, error.message()),
    }
}
fn load_list(state: &mut State) {
    match text::load(&mut config::Storage::new()) {
        Ok(found) => {
            if let Some((settings, entries, targets, own, complete)) = found {
                state.applied = settings;
                state.draft = settings;
                state.store.entries = entries;
                state.store.targets = targets;
                state.store.own = own;
                // An older file gains the settings it lacks (such as `[Welcome] show`) on the next save tick.
                state.dirty |= !complete;
            }
            state.loaded = true;
            publish_settings(&state.applied);
            native::SETTINGS_LOADED.store(true, Ordering::Release);
            publish_list(state);
        }
        Err(text::UNAVAILABLE) => {}
        Err(reason) => {
            // A file that cannot be read gives defaults, and the next save replaces it.
            state.loaded = true;
            publish_settings(&state.applied);
            native::SETTINGS_LOADED.store(true, Ordering::Release);
            publish_list(state);
            report(state, reason);
        }
    }
}
fn save(state: &mut State) {
    let document = text::format(&state.applied, &state.store.entries, &state.store.targets, &state.store.own);
    match text::save(&mut config::Storage::new(), &document) {
        Ok(()) => state.dirty = false,
        Err(text::UNAVAILABLE) => {}
        Err(reason) => report(state, reason),
    }
}
/// One name per update, only while the list needs it. Names are not saved.
fn resolve_name(state: &mut State) {
    for need in &state.needs {
        if !state.names.iter().any(|(item, _)| *item == need.item) {
            if let Some(bytes) = native::item_name(need.item) {
                let entry = wishfinder_core::store::Entry {
                    key: 0,
                    owner: OWN,
                    materials: Default::default(),
                    name: bytes,
                };
                state.names.push((need.item, String::from(entry.name_str())));
            }
            return;
        }
    }
}
/// Timing uses the system tick: Forge's update argument counts frames.
pub fn update() {
    with_state(|state| {
        let (now, frequency) = crate::memory::clock();
        let last = core::mem::replace(&mut state.last_tick, now);
        let elapsed = if last == 0 || frequency <= 0 || now < last {
            0.0
        } else {
            (now - last) as f32 / frequency as f32
        };
        // A long stall (loading, a suspended emulator) counts as one second at most.
        let elapsed = if elapsed.is_finite() && elapsed > 0.0 { elapsed.min(1.0) } else { 0.0 };
        state.retry -= elapsed;
        // Quest pins that can show more than one shape change shape on each step.
        state.cycle += elapsed;
        if state.cycle >= CYCLE_SECONDS {
            state.cycle -= CYCLE_SECONDS;
            native::STEP.fetch_add(1, Ordering::Relaxed);
        }
        let tick = state.retry <= 0.0;
        if tick {
            state.retry = RETRY_SECONDS;
            native::refresh_item_max();
            if !state.loaded {
                load_list(state);
            }
            if state.loaded {
                start_quests(state);
                build_weapon_table(state);
            }
        }
        run_builds(state);
        read_event_quests(state);
        read_imitation(state);
        if tick {
            load_language(state);
        }
        if !state.loaded {
            return;
        }
        // "Never show again" from the welcome window: saved like a panel change, pending panel edits kept.
        if native::WELCOME_NEVER.swap(false, Ordering::AcqRel) {
            state.applied.welcome = false;
            state.draft.welcome = false;
            native::WELCOME.store(false, Ordering::Release);
            state.dirty = true;
            state.retry = 0.0;
        }
        // Mod Options (`purple_lib`) already published its change; the panel follows, pending panel edits of other
        // settings kept, and the file saves when the page closes.
        if crate::purple_lib::EDITED.swap(false, Ordering::AcqRel) {
            let (enabled, popup, welcome) =
                (native::ENABLED.load(Ordering::Acquire), native::POPUP.load(Ordering::Acquire), native::WELCOME.load(Ordering::Acquire));
            for settings in [&mut state.applied, &mut state.draft] {
                (settings.enabled, settings.popup, settings.welcome) = (enabled, popup, welcome);
            }
            native::GENERATION.fetch_add(1, Ordering::AcqRel);
            state.options_changed = true;
        }
        if crate::purple_lib::SAVE.swap(false, Ordering::AcqRel) && core::mem::take(&mut state.options_changed) {
            state.dirty = true;
            state.retry = 0.0;
        }
        let mut changed = core::mem::take(&mut state.list_changed);
        let chains = chains();
        while let Some(entry) = native::CAPTURED.pop() {
            changed |= matches!(state.store.toggle(&chains, entry), Toggle::Added | Toggle::Removed);
        }
        while let Some(key) = native::FINISHED.pop() {
            changed |= state.store.remove(key);
        }
        let mut quiet = true;
        while let Some(request) = native::REQUESTS.pop() {
            quiet = false;
            changed |= match request {
                wishfinder_core::api::Request::Add(entry) => state.store.add(entry),
                wishfinder_core::api::Request::Target(entry) => {
                    let added = state.store.add(entry);
                    state.store.target(entry.key) | added
                }
                wishfinder_core::api::Request::Remove(key) => state.store.withdraw(&chains, key),
            };
        }
        // A chain's steps and its target can arrive over more than one update; marks wait for a quiet one.
        if quiet && !state.store.fresh.is_empty() {
            state.store.settle(&chains);
            changed = true;
        }
        while let Some(batch) = native::SYNC.pop() {
            changed |= state.store.sync(batch.owner, &batch.entries[..batch.count.min(batch.entries.len())]);
        }
        if changed {
            state.dirty = true;
            publish_list(state);
        }
        native::ADDS_QUEUED.store(0, Ordering::Relaxed);
        native::kinsect_probe_log();
        // A change always refreshes, so an emptied list clears its short items too.
        if changed || (tick && !state.needs.is_empty()) {
            native::refresh_owned();
        }
        // A changed list saves now; a failed save retries once per second.
        if state.dirty && (tick || changed) {
            save(state);
        }
        resolve_name(state);
    });
}
struct Tree;
impl Drop for Tree {
    fn drop(&mut self) {
        forge::imgui::tree_pop();
    }
}
fn rgb(value: u32) -> [f32; 3] {
    [
        (value >> 16) as f32 / 255.0,
        ((value >> 8) & 255) as f32 / 255.0,
        (value & 255) as f32 / 255.0,
    ]
}
fn packed(value: [f32; 3]) -> Option<u32> {
    if value.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let c = value.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32);
    Some((c[0] << 16) | (c[1] << 8) | c[2])
}
const SOURCE_LABELS: [(&CStr, &CStr); SOURCES] = [
    (c"Reward: guaranteed##wl-on0", c"##wl-color0"),
    (c"Reward: chance##wl-on1", c"##wl-color1"),
    (c"Monster: large##wl-on2", c"##wl-color2"),
    (c"Monster: small##wl-on3", c"##wl-color3"),
    (c"Monster: large intruder##wl-on4", c"##wl-color4"),
    (c"Gathering##wl-on5", c"##wl-color5"),
    (c"Fishing##wl-on6", c"##wl-color6"),
    (c"Gathering: secret area##wl-on7", c"##wl-color7"),
];
fn kind_label(key: u32) -> &'static str {
    match (key >> 30) as u8 {
        KIND_UPGRADE => "Upgrade",
        KIND_DECORATION => "Decoration",
        KIND_KINSECT => "Kinsect",
        _ => "Craft",
    }
}
/// The level a weapon key names, as the Smithy shows it (the key holds the row byte, which counts
/// from 0, so row 0 is lv1). Armor row levels are unverified and decoration keys hold none, so only
/// weapon-category keys get a level in the panel line.
fn level_label(key: u32) -> String {
    let (kind, level, category) = ((key >> 30) as u8, (key >> 24) & 0x3f, (key >> 16) & 0xff);
    if matches!(kind, KIND_UPGRADE | KIND_CRAFT) && weapon_category(category) || kind == KIND_KINSECT {
        format!(" lv{}", level + 1)
    } else {
        String::new()
    }
}
const REMOVE_LABELS: usize = MAX_ENTRIES;
/// Forge's free-render pass, every frame on the render thread: while the quest table builds, a small
/// window at the bottom left with the files read so far, and nothing otherwise. It reads only the
/// two progress atomics and mints no ImGui object (no font, texture or context call), so MHGU
/// Recomp's shared mirror pool keeps its size; the viewport it reads is one reused mirror.
pub fn progress() {
    use forge::{
        imgui as ui,
        sys::imgui::{ImGuiCond, ImGuiWindowFlags as W, ImVec2, igGetMainViewport},
    };
    let total = native::BUILD_TOTAL.load(Ordering::Acquire);
    if total == 0 {
        return;
    }
    let done = native::BUILD_DONE.load(Ordering::Relaxed).min(total);
    // SAFETY: the current ImGui context is Forge's; the viewport lives for the whole frame.
    let Some(viewport) = (unsafe { igGetMainViewport().as_ref() }) else { return };
    const MARGIN: f32 = 16.0;
    let corner = ImVec2 { x: viewport.WorkPos.x + MARGIN, y: viewport.WorkPos.y + viewport.WorkSize.y - MARGIN };
    ui::set_next_window_pos(corner, ImGuiCond::Always, ImVec2 { x: 0.0, y: 1.0 });
    ui::set_next_window_bg_alpha(0.75);
    let flags = W::NoDecoration | W::NoInputs | W::AlwaysAutoResize | W::NoSavedSettings | W::NoFocusOnAppearing | W::NoNav;
    if ui::begin(c"##wishfinder-quest-table", None, flags) {
        ui::text(&format!("WishFinder is reading the game's files ({done} of {total})"));
        // -FLT_MIN fills the content width, so the bar ends where the text line does and both sides keep
        // the window's own padding.
        ui::progress_bar(done as f32 / total as f32, ImVec2 { x: -f32::MIN_POSITIVE, y: 0.0 }, None);
    }
    ui::end();
}
/// Invoked inside Forge's Plugin UI. The paired guard preserves TreePop on every
/// opened path; closing this tree never disables capture or pins.
pub fn panel() {
    use forge::{
        imgui as ui,
        sys::imgui::{ImGuiColorEditFlags as Flags, ImVec2},
    };
    if !ui::tree_node(c"WishFinder###wishfinder") {
        return;
    }
    let _tree = Tree;
    with_state(|state| {
        let mut removed = None;
        let chains = chains();
        ui::text(&format!("WishFinder ({}/{})", state.store.own().count(), REMOVE_LABELS));
        for (i, entry) in state.store.entries.iter().enumerate() {
            let mut what = format!("{}: {}{}", kind_label(entry.key), entry.name_str(), level_label(entry.key));
            if entry.owner == OWN && state.store.targets.contains(&entry.key) {
                what.push_str(" (chain)");
            }
            if entry.owner != OWN {
                // Another mod's entry: it changes only through that mod.
                let mut tag = [0; 4];
                ui::text(&format!("[{}] {what}", wishfinder_core::api::owner_label(entry.owner, &mut tag)));
                continue;
            }
            // A step its chain target still needs has no Remove: it goes with the target.
            if let Some(&(_, target)) = state.needed.iter().find(|(key, _)| *key == entry.key) {
                let name = state.store.own().find(|e| e.key == target).map_or("", |e| e.name_str());
                ui::text(&format!("{what} (needed for {name}{})", level_label(target)));
                continue;
            }
            ui::push_id(ui::Id::Int(i as u32));
            if ui::button(c"Remove##wl-remove", ImVec2::new(0.0, 0.0)) {
                removed = Some(entry.key);
            }
            ui::pop_id();
            ui::same_line(0.0, -1.0);
            ui::text(&what);
        }
        if let Some(key) = removed {
            state.store.withdraw(&chains, key);
            state.dirty = true;
            publish_list(state);
            state.retry = 0.0;
            state.list_changed = true;
        }
        ui::separator();
        ui::text("Materials (owned / needed)");
        for (i, need) in state.needs.iter().enumerate() {
            let name = state
                .names
                .iter()
                .find(|(item, _)| *item == need.item)
                .map_or("...", |(_, name)| name.as_str());
            let owned = native::OWNED[i].load(Ordering::Relaxed);
            if owned == native::OWNED_UNKNOWN {
                ui::text(&format!("{name}: ? / {}", need.count));
            } else {
                ui::text(&format!("{name}: {owned} / {}", need.count));
            }
        }
        ui::separator();
        ui::text("Quest pins");
        let mut draft = state.draft;
        let mut changed = false;
        for (i, (toggle, color)) in SOURCE_LABELS.iter().enumerate() {
            let mut on = draft.enabled & (1 << i) != 0;
            let mut components = rgb(draft.colors[i]);
            if ui::color_edit3(
                color,
                &mut components,
                Flags::DisplayHex | Flags::Uint8 | Flags::NoInputs,
            ) && let Some(value) = packed(components)
            {
                draft.colors[i] = value;
                changed = true;
            }
            ui::same_line(0.0, -1.0);
            if ui::checkbox(toggle, &mut on) {
                draft.enabled = (draft.enabled & !(1 << i)) | u32::from(on) << i;
                changed = true;
            }
        }
        ui::separator();
        if ui::checkbox(c"Popup when an entry can be made##wl-popup", &mut draft.popup) {
            changed = true;
        }
        if ui::checkbox(c"Welcome window after loading a save##wl-welcome", &mut draft.welcome) {
            changed = true;
        }
        if ui::button(c"Reset defaults##wl-reset", ImVec2::new(0.0, 0.0)) {
            draft = Settings::DEFAULT;
            changed = true;
        }
        if changed {
            state.draft = draft;
            state.feedback = "Pending changes; Save & apply to use them";
        }
        if ui::button(c"Save & apply##wl-save", ImVec2::new(0.0, 0.0)) {
            state.applied = state.draft;
            publish_settings(&state.applied);
            native::GENERATION.fetch_add(1, Ordering::AcqRel);
            state.dirty = true;
            state.feedback = "Applied; saved to wishfinder.ini";
        }
        if !state.feedback.is_empty() {
            ui::text(state.feedback);
        }
    });
}
/// The game language's text file, when the session first shows the language and whenever it changes: the in-game
/// words (their English stays compiled in as the fallback) and the welcome window's. A missing file falls back to
/// English's; without that the welcome window stays closed. The first failure is logged. The first time the session
/// shows English, the game's English text is checked for a Korean patch (one 13 KB table), which then reads as Korean.
fn load_language(state: &mut State) {
    let Some(mut language) = native::session_language() else { return };
    if language == 0 && !state.korean_checked {
        state.korean_checked = true;
        let mut work = vec![0; config::ZLIB_WORK];
        match wishfinder_core::imitation::korean(&mut config::GameFiles::new(&mut work)) {
            Ok(true) => {
                native::KOREAN.store(true, Ordering::Relaxed);
                language = wishfinder_core::lang::KOREAN;
                log::info!("WishFinder: the game's English text is Korean; using lang_kor.txt");
            }
            Ok(false) => {}
            Err(reason) => log::error!("WishFinder: {reason}; the Korean patch check stays English"),
        }
    }
    if state.language == Some(language) {
        return;
    }
    state.language = Some(language);
    let code = wishfinder_core::lang::CODES[language];
    let (file, used) = match config::read_lang(code) {
        Ok(Some(file)) => (Ok(file), code),
        Ok(None) if code != "eng" => (config::read_lang("eng").and_then(|f| f.ok_or("no English text file")), "eng"),
        Ok(None) => (Err("no English text file"), code),
        Err(reason) => (Err(reason), code),
    };
    let reason = match file {
        Ok(file) => {
            let text = wishfinder_core::lang::parse(&file, used);
            native::publish_words(&text);
            crate::purple_lib::publish(&text);
            if crate::welcome::publish(&text) {
                if used == code {
                    return;
                }
                "this language has no text file; using English"
            } else {
                "the text file lacks a welcome window line; the window stays closed"
            }
        }
        Err(reason) => reason,
    };
    if !state.language_logged {
        state.language_logged = true;
        log::error!("WishFinder: lang_{code}.txt: {reason}");
    }
}
/// The welcome window's imitation assets, once, when the window first opens: the texture pieces (each texture entry
/// streamed, only the pieces kept) and the example names in the window's language (each text table unpacked whole,
/// at most 330 KB, then dropped). Either can fail alone; the window then draws plain shapes or leaves names out, and
/// the reason is logged once.
fn read_imitation(state: &mut State) {
    use wishfinder_core::imitation;
    let opens = native::WELCOME_OPENS.load(Ordering::Acquire);
    if state.icons_read == opens || !native::WELCOME_OPEN.load(Ordering::Acquire) {
        return;
    }
    state.icons_read = opens;
    let code = wishfinder_core::lang::GAME_CODES[(native::WELCOME_LANGUAGE.load(Ordering::Relaxed) as usize).min(wishfinder_core::lang::KOREAN)];
    // Cutting the pictures takes about 2 seconds on MHGU Recomp, so a copy is kept in the save, keyed by the
    // language and its source archives' sizes. None when a source cannot be opened: then nothing is saved.
    let fingerprint = imitation::sources(code)
        .into_iter()
        .map(|path| config::file_size(&format!("app:/nativeNX/{path}")).map(|size| (path, size)))
        .collect::<Option<Vec<_>>>()
        .map(|sizes| imitation::fingerprint(code, &sizes));
    let mut saved = Vec::new();
    let found = fingerprint.is_some() && matches!(config::read_saved(&config::WELCOME, &mut saved), Ok(true));
    let cached = fingerprint.filter(|_| found).and_then(|f| imitation::from_cache(&saved, f));
    drop(saved);
    if cached.is_none() {
        let why = if fingerprint.is_none() {
            "a source archive could not be opened"
        } else if !found {
            "none saved"
        } else {
            "the saved copy is for other files or another language"
        };
        log::info!("WishFinder cutting the welcome pictures from the game's files ({why})");
    }
    let (atlas, names) = match cached {
        Some((atlas, names)) => {
            log::info!("WishFinder welcome pictures read from the save");
            (Ok(atlas), Ok(names))
        }
        None => {
            // The stream needs no SDK work buffer (`GameFiles::inflate_each`); whole tables do.
            let atlas = imitation::atlas(&mut config::GameFiles::new(&mut []));
            let mut work = vec![0; config::ZLIB_WORK];
            let names = imitation::names(&mut config::GameFiles::new(&mut work), code);
            if let (Some(f), Ok(atlas), Ok(names)) = (fingerprint, &atlas, &names)
                && let Err(reason) = config::write_saved(&config::WELCOME, &imitation::cache_bytes(f, atlas, names))
            {
                log::error!("WishFinder: {reason}");
            }
            (atlas, names)
        }
    };
    let (pixels, places) = match atlas {
        Ok(atlas) => (Box::leak(atlas.pixels.into_boxed_slice()).as_mut_ptr(), atlas.places),
        Err(reason) => {
            log::error!("WishFinder: {reason}; the welcome window draws plain shapes");
            (core::ptr::null_mut(), [wishfinder_core::texture::rect(0, 0, 0, 0); imitation::PIECES])
        }
    };
    let names = names.map_err(|reason| log::error!("WishFinder: {reason}; the welcome window's pictures go without names")).ok();
    let assets = native::Imitation { pixels: core::sync::atomic::AtomicPtr::new(pixels), places, names };
    native::IMITATION.store(Box::into_raw(Box::new(assets)), Ordering::Release);
}
/// The downloaded event quests, once each time a counter page opens: one read of the game's save file's
/// slot headers. The first failure is logged; the rows then go without event quests.
fn read_event_quests(state: &mut State) {
    if !native::EVENT_WANTED.swap(false, Ordering::AcqRel) {
        return;
    }
    let mut quests = alloc::vec::Vec::new();
    match config::read_event_quests(&mut quests) {
        Ok(()) => {
            for (slot, &quest) in native::EVENT_QUESTS.iter().zip(&quests) {
                slot.store(quest, Ordering::Relaxed);
            }
            native::EVENT_COUNT.store(quests.len() as u32, Ordering::Release);
            if !state.events_logged {
                state.events_logged = true;
                log::info!("WishFinder read {} downloaded event quests from the save", quests.len());
            }
        }
        Err(reason) => {
            if !state.events_logged {
                state.events_logged = true;
                log::error!("WishFinder: no event quests for the counter's Event rows: {reason}");
            }
        }
    }
    native::EVENT_GENERATION.fetch_add(1, Ordering::Release);
}
