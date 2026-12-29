//! The game language's text file, the welcome window's pictures and the event quest list.
use super::*;

/// The game language's text file, when the session first shows the language and whenever it changes: the in-game
/// words (their English stays compiled in as the fallback) and the welcome window's. A missing file falls back to
/// English's; without that the welcome window stays closed. The first failure is logged. The first time the session
/// shows English, the game's English text is checked for a Korean patch (one 13 KB table), which then reads as Korean.
pub(super) fn load_language(state: &mut State) {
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
pub(super) fn read_imitation(state: &mut State) {
    use wishfinder_core::imitation;
    let opens = native::WELCOME_OPENS.load(Ordering::Acquire);
    if state.icons_read == opens || !native::WELCOME_OPEN.load(Ordering::Acquire) {
        return;
    }
    state.icons_read = opens;
    let code = wishfinder_core::lang::GAME_CODES
        [(native::WELCOME_LANGUAGE.load(Ordering::Relaxed) as usize).min(wishfinder_core::lang::KOREAN)];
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
            if let (Some(f), Ok(atlas), Ok(names)) = (fingerprint, &atlas, &names) {
                write_or_keep(state, &config::WELCOME, imitation::cache_bytes(f, atlas, names));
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
    let names = names
        .map_err(|reason| log::error!("WishFinder: {reason}; the welcome window's pictures go without names"))
        .ok();
    let assets = native::Imitation { pixels: core::sync::atomic::AtomicPtr::new(pixels), places, names };
    native::IMITATION.store(Box::into_raw(Box::new(assets)), Ordering::Release);
}
/// The event quests, once each time a counter page opens: one read of the game's save file's slot headers, and
/// Definitive Edition's own list. The first failure is logged; the rows then go without downloaded event quests.
pub(super) fn read_event_quests(state: &mut State) {
    if !native::EVENT_WANTED.swap(false, Ordering::AcqRel) {
        return;
    }
    let log = !core::mem::replace(&mut state.events_logged, true);
    let mut quests = alloc::vec::Vec::new();
    let saved = config::read_event_quests(&mut quests);
    match saved {
        Ok(()) if log => log::info!("WishFinder read {} downloaded event quests from the save", quests.len()),
        Err(reason) if log => log::error!("WishFinder: no event quests for the counter's Event rows: {reason}"),
        _ => {}
    }
    if saved.is_err() {
        quests.clear();
    }
    let added = wishfinder_core::de_events::de_events(&mut config::GameFiles::new(&mut []));
    if log && !added.is_empty() {
        log::info!("WishFinder read {} event quests from Definitive Edition's files", added.len());
    }
    // A failed read keeps what an earlier one found, unless Definitive Edition's list is there to show.
    if saved.is_ok() || !added.is_empty() {
        quests.extend(added);
        native::publish_event_quests(quests);
    }
    native::EVENT_GENERATION.fetch_add(1, Ordering::Release);
}
