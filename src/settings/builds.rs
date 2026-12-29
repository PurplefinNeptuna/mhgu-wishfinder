//! The quest table and weapon table builds, a few files per update.
use super::*;

/// The files the table is built from, fingerprinted by name and size, and the quest and Definitive Edition
/// package file names. `DE_DIR` exists only with Definitive Edition installed; absent, it lists as empty.
pub(super) fn list_quest_files() -> Option<(u64, Vec<String>, Vec<String>)> {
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
pub(super) fn publish_table(bytes: Vec<u8>) -> bool {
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
pub(super) fn start_quests(state: &mut State) {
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
    // Definitive Edition's code decides its quests too: a new build of it builds the table again.
    let image = de_image(&packages);
    let fingerprint = match &image {
        Some((base, bytes)) => {
            let code = bytes.get(..memory::mapping_size(*base) as usize).unwrap_or(bytes);
            let mut mixed = Fingerprint::default();
            mixed.bytes(&fingerprint.to_le_bytes());
            mixed.bytes(code);
            mixed.value()
        }
        None => fingerprint,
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
    let mut builder = Builder::new(names).with_de_packages(packages);
    if let Some((base, bytes)) = image {
        builder = builder.with_de_image(base, bytes);
    }
    log::info!("WishFinder building the quest table from {} quest files", builder.total());
    state.quests = Quests::Building { builder, fingerprint, work: vec![0; config::ZLIB_WORK], updates: 0 };
}
/// A copy of the module that holds Definitive Edition's code, found by one of its package names (`<name>\0` after a
/// zero byte), and its base. The game's own code is skipped. None without the mod or when no module holds the name.
/// The copy ends where the module's uninitialized data starts, so it holds what its file holds (as `tests/de_scan.py`
/// reads it), and no buffer the mod fills at run time or mapping after it can pass for one of its tables.
fn de_image(packages: &[String]) -> Option<(u32, Vec<u8>)> {
    let stem = packages.iter().find_map(|name| name.strip_suffix(".bin").filter(|stem| !stem.is_empty()))?;
    let needle: Vec<u8> = [&[0], stem.as_bytes(), &[0]].concat();
    let main = memory::BASE.load(Ordering::Relaxed);
    let mut found = None;
    memory::code_mappings(|base| {
        if found.is_some() || base == main {
            return;
        }
        let Some(size) = nro::module_data_size(&mut memory::Process, base).filter(|&s| s <= memory::module_size(base))
        else {
            return;
        };
        if holds(base, size, &needle) {
            let mut bytes = vec![0; size as usize];
            found = memory::copy_across(base, &mut bytes).then_some((base, bytes));
        }
    });
    found
}
/// Whether `size` bytes at `base` hold `needle`, read 64 KiB at a time.
fn holds(base: u32, size: u32, needle: &[u8]) -> bool {
    const CHUNK: u32 = 0x10000;
    let mut chunk = vec![0; CHUNK as usize + needle.len()];
    let mut at = 0;
    while at < size {
        let n = (size - at).min(chunk.len() as u32) as usize;
        if !memory::copy_across(base + at, &mut chunk[..n]) {
            return false;
        }
        // Every loaded module is searched at each start: compare whole windows only where the first two bytes match.
        let found = (0..n.saturating_sub(needle.len() - 1))
            .any(|i| chunk[i] == 0 && chunk[i + 1] == needle[1] && chunk[i..i + needle.len()] == *needle);
        if found {
            return true;
        }
        at += CHUNK;
    }
    false
}
/// One progress bar for the start's work, shown only while the quest table builds: the weapon
/// table's entries and the quest files together, so it only ever fills.
pub(super) fn publish_progress(state: &State) {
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
pub(super) fn run_builds(state: &mut State) {
    if matches!(state.weapon_files, WeaponFiles::Start) {
        state.weapon_files = WeaponFiles::Building { files: Default::default(), work: vec![0; config::ZLIB_WORK] };
    }
    if let WeaponFiles::Building { files, work } = &mut state.weapon_files {
        let step = files.step(&mut config::GameFiles::new(work), WEAPON_ENTRIES_PER_UPDATE);
        match step.and_then(|done| if done { files.finish().map(Some) } else { Ok(None) }) {
            Ok(None) => {}
            Ok(Some((bytes, skipped, costs))) => {
                state.weapon_files = WeaponFiles::Done;
                publish_weapon_table(state, bytes, skipped, costs, "the game's files");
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
pub(super) fn publish_weapon_table(
    state: &mut State,
    bytes: Vec<u8>,
    skipped: weapon_build::Skipped,
    costs: Costs,
    from: &str,
) {
    if skipped.wide_parents > 0 {
        let n = skipped.wide_parents;
        log::warn!("WishFinder left {n} weapon upgrades out of its chains: each starts from a weapon past number 255");
    }
    if skipped.loops > 0 {
        let n = skipped.loops;
        log::warn!("WishFinder left {n} weapon upgrades out of its chains: each leads back to its own weapon");
    }
    let bytes: &'static [u8] = Box::leak(bytes.into_boxed_slice());
    match weapon_path::Table::load(bytes) {
        Ok(table) => {
            let (rows, with_type) = (table.rows(), costs.len());
            log::info!("WishFinder weapon table built from {from}: {rows} rows, {with_type} with a material type");
            native::COSTS.store(Box::into_raw(Box::new(costs)), Ordering::Release);
            native::WEAPON_TABLE.store(Box::into_raw(Box::new(table)), Ordering::Release);
            // Chain targets loaded before the table protect their steps from now on.
            if state.loaded {
                publish_list(state);
            }
        }
        Err(_) => report(state, "the weapon table built from the smithy tables is damaged"),
    }
}
pub(super) fn build_quests(state: &mut State) {
    let Quests::Building { builder, fingerprint, work, updates } = &mut state.quests else { return };
    *updates += 1;
    // The last step also writes the table; its monster and map files are cached by then (`Builder::finish`).
    let step = {
        let mut files = config::GameFiles::new(work);
        builder
            .step(&mut files, QUEST_FILES_PER_UPDATE)
            .and_then(|done| if done { builder.finish(&mut files).map(Some) } else { Ok(None) })
    };
    let (fingerprint, updates) = (*fingerprint, *updates);
    match step {
        Ok(None) => {}
        Ok(Some(table)) => {
            let (files, skipped) = (builder.total(), builder.skipped);
            let scanned = builder.de_scanned.as_ref().map(|s| {
                let added = s.guest_adds.values().map(Vec::len).sum::<usize>();
                let upgraded = s.upgrades.values().map(Vec::len).sum::<usize>();
                (s.quests.len(), s.monsters, s.maps, added, upgraded, s.frenzy.monsters())
            });
            let de = builder.has_de().then_some(scanned);
            if let Some(s) = &builder.de_scanned {
                for &(quest, id) in &s.skipped_guests {
                    let lead = "WishFinder left out Definitive Edition's added intruder";
                    log::warn!("{lead} {id:#x} in quest {quest}: its record names two slots");
                }
                for message in &s.frenzy.skipped {
                    log::warn!("WishFinder {message}");
                }
            }
            state.quests = Quests::Done;
            let saved = quest_build::cache_bytes(fingerprint, &table);
            if !publish_table(table) {
                report(state, "the quest table built from the game's files is empty; quest pins are off");
                return;
            }
            log::info!("WishFinder quest table built: {files} quest files, {skipped} skipped, {updates} updates");
            match de {
                Some(Some((quests, monsters, maps, added, upgraded, frenzied))) => log::info!(
                    "WishFinder read Definitive Edition's quest list from the mod's code: {quests} quests, \
                     {monsters} monsters, {maps} maps, {added} added intruders, {upgraded} upgraded monsters, \
                     {frenzied} frenzied or Apex monsters"
                ),
                Some(None) => log::warn!(
                    "WishFinder could not read Definitive Edition's quest list from the mod's code; it uses its \
                     built-in list from version 3.1.1"
                ),
                None => {}
            }
            write_or_keep(state, &config::QUESTS, saved);
        }
        Err(error) => {
            state.quests = Quests::Done;
            report(state, error.message());
        }
    }
}
/// Write a rebuilt file now, or keep it for `write_pending` while the game is saving. The quest table's
/// failures show in the panel; the welcome pictures' only in the log.
pub(super) fn write_or_keep(state: &mut State, file: &'static config::Saved, bytes: Vec<u8>) {
    match config::write_saved(file, &bytes) {
        Ok(()) => {}
        Err(config::SAVE_BUSY) => state.pending.push((file, bytes)),
        Err(reason) if file.is(&config::QUESTS) => report(state, reason),
        Err(reason) => log::error!("WishFinder: {reason}"),
    }
}
/// Once a second, the files `write_or_keep` kept, oldest first; one still blocked stays for the next second.
pub(super) fn write_pending(state: &mut State) {
    for (file, bytes) in core::mem::take(&mut state.pending) {
        write_or_keep(state, file, bytes);
    }
}
/// Once a second until built: the Smithy tables load with each town area, so this waits for one.
pub(super) fn build_weapon_table(state: &mut State) {
    let Smithy::Waiting(last) = state.smithy else { return };
    let Some((weapons, armor, costs)) = smithy_tables::read() else {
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
        Ok((bytes, skipped)) => publish_weapon_table(state, bytes, skipped, costs, "the loaded smithy tables"),
        Err(error) => report(state, error.message()),
    }
}
