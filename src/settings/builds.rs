//! The quest table and weapon table builds, a few files per update.
use super::*;
use wishfinder_core::part_names::Expansion;

/// The files the table is built from, fingerprinted by name and size, and the quest and Definitive Edition
/// package file names, then umhguex's monster files. `DE_DIR` and `umhguex::ENEMY_DIR` exist only with those mods
/// installed; absent, they list as empty.
pub(super) fn list_quest_files() -> Option<(Fingerprint, Vec<String>, [Vec<String>; 2])> {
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
    let added = [quest_build::DE_DIR, umhguex::ENEMY_DIR].map(|dir| {
        let mut files = config::list_files(&format!("app:/nativeNX/{dir}")).unwrap_or_default();
        // Definitive Edition's always counts, so tables saved without umhguex stay good.
        if dir == quest_build::DE_DIR || !files.is_empty() {
            fingerprint.directory(dir, &mut files);
        }
        files.into_iter().map(|(name, _)| name).collect()
    });
    Some((fingerprint, quests?, added))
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
    let Some((mut fingerprint, names, [packages, enemies])) = list_quest_files() else {
        if state.table_tries >= TABLE_TRIES {
            state.quests = Quests::Done;
            report(state, "the game's quest files could not be listed; quest pins are off");
        }
        return;
    };
    // A changed list builds the table again, even at the same size.
    let size = config::file_size(&format!("app:/nativeNX/{}", quest_spawns::FILE));
    let listed = size.and_then(|size| {
        let mut bytes = vec![0; size as usize];
        config::GameFiles::new(&mut []).read(quest_spawns::FILE, 0, &mut bytes).then_some(bytes)
    });
    let spawns = listed.as_deref().and_then(quest_spawns::parse);
    if let Some(bytes) = &listed {
        fingerprint.bytes(bytes);
    }
    let expansion = crate::umhguex::added();
    if let Some(added) = &expansion {
        let (quests, breaks) = (added.quests.len(), added.breaks.len());
        log::info!("WishFinder found umhguex: {quests} quests, {breaks} reward lists");
        fingerprint.bytes(&added.build);
        added.quests.iter().for_each(|quest| fingerprint.bytes(&quest.to_le_bytes()));
    } else if crate::umhguex::installed() {
        log::warn!("WishFinder could not read umhguex's tables; its quests and new weapon types are left out");
    }
    let installed = match (&expansion, packages.is_empty()) {
        (Some(_), _) => Expansion::Umhguex,
        (None, false) => Expansion::DefinitiveEdition,
        (None, true) => Expansion::None,
    };
    native::EXPANSION.store(installed as u8, Ordering::Relaxed);
    let fingerprint = fingerprint.value();
    if !packages.is_empty() && spawns.is_none() {
        report(
            state,
            if size.is_none() {
                "MHGU Definitive Edition must be 6.1.0 or later for its quests to show the right monsters"
            } else {
                "MHGU Definitive Edition's quest list could not be read; its quests may show the wrong monsters"
            },
        );
    }
    let mut saved = Vec::new();
    if let Ok(true) = config::read_saved(&config::QUESTS, &mut saved)
        && let Some(table) = quest_build::cache_table(&saved, fingerprint)
        && publish_table(table.to_vec())
    {
        log::info!("WishFinder quest table read from the save");
        state.quests = Quests::Done;
        return;
    }
    let mut builder = Builder::new(names).with_de_packages(packages).with_spawns(spawns.unwrap_or_default());
    if let Some(added) = expansion {
        builder = builder.with_umhguex(added, enemies);
    }
    log::info!("WishFinder building the quest table from {} quest files", builder.total());
    state.quests = Quests::Building { builder, fingerprint, work: vec![0; config::ZLIB_WORK], updates: 0 };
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
    if skipped.types > 0 {
        let n = skipped.types;
        log::warn!("WishFinder left {n} of umhguex's weapon types out: their tables have rows it can't follow");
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
            let (release, listed) = (builder.spawns().release.clone(), builder.spawns().quests.len());
            let (mismatched, missed) = (builder.mismatched, builder.missed);
            state.quests = Quests::Done;
            let saved = quest_build::cache_bytes(fingerprint, &table);
            if !publish_table(table) {
                report(state, "the quest table built from the game's files is empty; quest pins are off");
                return;
            }
            log::info!("WishFinder quest table built: {files} quest files, {skipped} skipped, {updates} updates");
            if listed != 0 {
                log::info!("WishFinder read Definitive Edition {release}'s quest list: {listed} quests");
            }
            if mismatched != 0 {
                log::warn!("WishFinder: {mismatched} of those quests have another mod's file and show what it names");
            }
            if missed != 0 {
                // Not saved, so the next start asks for them again.
                log::warn!("WishFinder: {missed} of umhguex's quests could not be read this time");
                return;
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
