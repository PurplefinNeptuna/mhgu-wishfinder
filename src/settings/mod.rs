//! Forge callbacks own the list, drafts and file I/O under a mutex. Native hooks
//! never touch this module: they use the atomics and mailboxes in `native`.
mod assets;
mod builds;
mod panel;
use assets::*;
use builds::*;
pub use panel::*;

use crate::{config, memory, native, smithy_tables};
use alloc::{boxed::Box, format, string::String, vec, vec::Vec};
use core::{cell::UnsafeCell, ffi::CStr, sync::atomic::Ordering};
use forge::os::{lock::ScopedLock, mutex::Mutex, once_lock::OnceLock};
use wishfinder_core::{
    api::weapon_category,
    nro,
    quest_build::{self, Builder, Fingerprint},
    quests::{SOURCES, Table},
    store::{Chains, KIND_CRAFT, KIND_DECORATION, KIND_KINSECT, KIND_UPGRADE, MAX_ENTRIES, Need, OWN, Store, Toggle},
    text::{self, List, SLOTS, Settings},
    weapon_build, weapon_path,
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
    /// The shown slot's list, and the plugins' entries.
    store: Store,
    /// The save slot whose list `store` holds, from 0 (`save_slot`); slot 0 until the game has one.
    slot: usize,
    /// The other slots' lists. The shown slot's place is empty: its list is in `store`.
    parked: [List; SLOTS],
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
    /// Rebuilt files the game's save lock kept back (`config::SAVE_BUSY`), written on a later second.
    pending: Vec<(&'static config::Saved, Vec<u8>)>,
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
            slot: 0,
            parked: Default::default(),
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
            pending: Vec::new(),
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
    native::JINGLE.store(settings.jingle, Ordering::Release);
    native::LEFT_STICK.store(settings.left_stick, Ordering::Release);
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
    state.needed = state.store.own().filter_map(|e| Some((e.key, state.store.needed_by(&chains, e.key)?))).collect();
    for ((((((slot, protected), chained), items), names), glaive), entry) in native::KEYS
        .iter()
        .zip(&native::PROTECTED)
        .zip(&native::CHAINED)
        .zip(&native::KEY_ITEMS)
        .zip(&native::KEY_NAMES)
        .zip(&native::KEY_GLAIVES)
        .zip(state.store.own())
    {
        slot.store(entry.key, Ordering::Relaxed);
        glaive.store(entry.glaive as u32, Ordering::Relaxed);
        for (out, bytes) in names.iter().zip(entry.name.chunks(4)) {
            out.store(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]), Ordering::Relaxed);
        }
        for (out, m) in items.iter().zip(&entry.materials) {
            out.store((m.item as u32) << 8 | m.count as u32, Ordering::Relaxed);
        }
        protected.store(state.needed.iter().any(|(key, _)| *key == entry.key), Ordering::Relaxed);
        // In a chain: a step a target needs, or a target with a listed step.
        let target = state.store.targets.contains(&entry.key)
            && state.store.own().any(|e| e.key != entry.key && chains.reaches(entry.key, e.key));
        chained.store(target || state.needed.iter().any(|(key, _)| *key == entry.key), Ordering::Relaxed);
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
fn load_list(state: &mut State) {
    match text::load(&mut config::Storage::new()) {
        Ok(found) => {
            if let Some((settings, lists, complete)) = found {
                state.applied = settings;
                state.draft = settings;
                state.parked = lists;
                // An older file gains the settings and slot headings it lacks on the next save tick.
                state.dirty |= !complete;
            }
            show_slot(state, crate::save_slot::current().unwrap_or(0));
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
/// The player's part of the store: what a slot keeps.
fn own_list(store: &Store) -> List {
    List { entries: store.own().copied().collect(), targets: store.targets.clone(), own: store.own.clone() }
}
/// Park the shown list and show `slot`'s. The plugins' entries stay, since they come from the plugins' syncs.
fn show_slot(state: &mut State, slot: usize) {
    if state.loaded {
        state.parked[state.slot] = own_list(&state.store);
    }
    let List { mut entries, targets, own } = core::mem::take(&mut state.parked[slot]);
    entries.extend(state.store.entries.iter().filter(|e| e.owner != OWN).copied());
    state.store = Store { entries, targets, own, ..Store::default() };
    state.slot = slot;
    log::info!("WishFinder: using the wishlist of save slot {}", slot + 1);
}
fn save(state: &mut State) {
    let mut lists = state.parked.clone();
    lists[state.slot] = own_list(&state.store);
    let document = text::format(&state.applied, &lists);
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
                    glaive: 0,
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
        let elapsed =
            if last == 0 || frequency <= 0 || now < last { 0.0 } else { (now - last) as f32 / frequency as f32 };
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
            write_pending(state);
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
            let (enabled, popup, welcome, jingle, left_stick) = (
                native::ENABLED.load(Ordering::Acquire),
                native::POPUP.load(Ordering::Acquire),
                native::WELCOME.load(Ordering::Acquire),
                native::JINGLE.load(Ordering::Acquire),
                native::LEFT_STICK.load(Ordering::Acquire),
            );
            for settings in [&mut state.applied, &mut state.draft] {
                (settings.enabled, settings.popup, settings.welcome, settings.jingle, settings.left_stick) =
                    (enabled, popup, welcome, jingle, left_stick);
            }
            native::GENERATION.fetch_add(1, Ordering::AcqRel);
            state.options_changed = true;
        }
        if crate::purple_lib::SAVE.swap(false, Ordering::AcqRel) && core::mem::take(&mut state.options_changed) {
            state.dirty = true;
            state.retry = 0.0;
        }
        let mut changed = core::mem::take(&mut state.list_changed);
        // A slot change shows that slot's list. The file already holds every slot's list, so nothing is saved.
        if tick
            && let Some(slot) = crate::save_slot::current()
            && slot != state.slot
        {
            show_slot(state, slot);
            publish_list(state);
            native::refresh_owned();
        }
        let chains = chains();
        while let Some(entry) = native::CAPTURED.pop() {
            changed |= matches!(state.store.toggle(&chains, entry), Toggle::Added | Toggle::Removed);
        }
        while let Some(key) = native::FINISHED.pop() {
            changed |= state.store.remove(key);
        }
        let dropped = native::FINISHED.take_dropped();
        if dropped != 0 {
            log::warn!("WishFinder missed {dropped} finished crafts in one update; their entries stay listed");
        }
        let mut quiet = true;
        while let Some(request) = native::REQUESTS.pop() {
            quiet = false;
            changed |= match request {
                wishfinder_core::api::Request::Add(entry) => state.store.add(entry),
                wishfinder_core::api::Request::Target(entry) => state.store.place_target(&chains, entry),
                wishfinder_core::api::Request::Remove(key) => state.store.withdraw(&chains, key),
                wishfinder_core::api::Request::RemoveChain(key) => state.store.withdraw_chain(&chains, key),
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
