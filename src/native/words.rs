//! The words the native screens show, per game language.
use super::*;

/// The page's words in the game's language: the session's language byte (+0xa5 of the object behind
/// `SESSION_CELL`), as `cQuestData::getMessage` 0x37a2e4 reads it: 2 French, 3 Spanish, 4 German,
/// 5 Italian, 7 Traditional Chinese, 8 Simplified Chinese, anything else English. Game text is UTF-8.
/// The translations are WishFinder's own (`lang/lang_<code>.txt`); the Chinese use the game's word for decorations.
pub(super) struct Words {
    pub(super) label: &'static str,
    pub(super) titles: [&'static str; 2],
    pub(super) help: [&'static str; 2],
    pub(super) remove: &'static str,
    /// Hunter's Notes' menu entry for an entry in a chain: it removes the whole chain.
    pub(super) remove_chain: &'static str,
    /// The start menu's help line for the WishFinder row.
    pub(super) row_help: &'static str,
    /// The page's button guide labels for L (the entries) and R (the materials), kept short for the guide.
    pub(super) guide: [&'static str; 2],
    /// The arrival popup's line around an entry's red name, as (before, after). One wording for every entry: an
    /// upgrade is named by the level it reaches, so it reads as making that level (the tester's choice).
    pub(super) notice: (&'static str, &'static str),
    /// What follows a material type's name for its high and G levels, unterminated: "Ore (High)".
    pub(super) type_levels: [&'static str; 2],
    /// The popup when the list could not be saved, one popup line per line, unterminated.
    pub(super) save_failed: &'static str,
    /// The smithy's button guide label for the right stick, worded like the game's own "Weapon on/off" (`buttonName`
    /// 84).
    pub(super) toggle: &'static str,
    /// The help line for WishFinder's row on the smithy's top menu.
    pub(super) smithy_help: &'static str,
    /// The smithy page's Y: the Yes/No for removing an entry, and for removing its whole upgrade chain.
    pub(super) remove_ask: [&'static str; 2],
    /// The quest pages: the title (NUL-terminated), the line for a quest with nothing on the list and the line
    /// while the quest table builds (both unterminated), and each source's label in `quests::SOURCES` order,
    /// unterminated, `{n}` the reward's percent.
    pub(super) quest_title: &'static str,
    pub(super) quest_empty: &'static str,
    pub(super) quest_reading: &'static str,
    pub(super) sources: [&'static str; SOURCES],
}
/// The `lang` keys of `Words::sources`, in source order.
const SOURCE_KEYS: [&str; SOURCES] = [
    "quest.reward_sure",
    "quest.reward",
    "quest.large",
    "quest.small",
    "quest.intruder",
    "quest.gathering",
    "quest.fishing",
    "quest.secret",
];
/// The compiled fallback, until the language file is read or when it cannot be.
pub(super) const ENGLISH: Words = Words {
    label: "Wishlist\0",
    titles: ["Wishlist\0", "Wishlist Materials\0"],
    help: [
        "The equipment and decorations you want to craft.\r\nGrey means you can't craft it yet.\0",
        "The materials your wishlist needs and how many you own.\r\nA red number means you need more.\0",
    ],
    remove: "Remove\0",
    remove_chain: "Remove chain\0",
    row_help: "View your wishlist and the materials it needs.\0",
    toggle: "Toggle Wishlist\0",
    guide: ["Wishlist\0", "Material\0"],
    notice: ("", " is ready to craft."),
    type_levels: ["High", "G"],
    save_failed: "Couldn't save your wishlist.\nThe save data may be full.",
    smithy_help: "Craft the equipment and decorations on your wishlist.\0",
    remove_ask: ["Remove this from your wishlist?\0", "Remove this whole upgrade chain from your wishlist?\0"],
    quest_title: "Wishlist\0",
    quest_empty: "No wishlist materials from this quest.",
    quest_reading: "Still reading quests...",
    sources: [
        "Reward (100%)",
        "Reward ({n}%)",
        "Monster (Large)",
        "Monster (Small)",
        "Monster (Intruder)",
        "Gathering",
        "Fishing",
        "Gathering (Secret)",
    ],
};
/// The words from the game language's text file (`settings::load_language`), leaked for the process once read.
pub(super) static LOADED_WORDS: AtomicPtr<Words> = AtomicPtr::new(core::ptr::null_mut());
/// Every set published this session, never freed: the game's UI may still point at an earlier set's text after a
/// language change, and `ours`-style checks recognise WishFinder's text by its address.
pub(super) static PUBLISHED: [AtomicPtr<Words>; 8] = [const { AtomicPtr::new(core::ptr::null_mut()) }; 8];
pub(super) fn words() -> &'static Words {
    // SAFETY: published once built and never freed.
    unsafe { LOADED_WORDS.load(Ordering::Acquire).as_ref() }.unwrap_or(&ENGLISH)
}
/// The compiled English and every published set.
pub(super) fn all_words() -> impl Iterator<Item = &'static Words> {
    // SAFETY: as `words`.
    core::iter::once(&ENGLISH).chain(PUBLISHED.iter().filter_map(|p| unsafe { p.load(Ordering::Acquire).as_ref() }))
}
/// A file value as the game reads it: `\n` as the game's `\r\n`, NUL-terminated, leaked.
pub(super) fn game_text(value: &str) -> &'static str {
    let mut owned = alloc::string::String::with_capacity(value.len() + 8);
    for (i, part) in value.split('\n').enumerate() {
        if i > 0 {
            owned.push_str("\r\n");
        }
        owned.push_str(part);
    }
    owned.push('\0');
    alloc::boxed::Box::leak(owned.into_boxed_str())
}
/// Publish the in-game words from a parsed language file; a key it lacks keeps the English.
pub fn publish_words(text: &wishfinder_core::lang::Text) {
    let get = |key: &str, english: &'static str| text.get(key).map_or(english, game_text);
    let plain =
        |value: &str| -> &'static str { alloc::boxed::Box::leak(alloc::string::String::from(value).into_boxed_str()) };
    // The popup's line is one template around `{name}`; its parts go into the line unterminated.
    let notice = text
        .get("popup.line")
        .and_then(|line| line.split_once("{name}"))
        .map_or(ENGLISH.notice, |(before, after)| (plain(before), plain(after)));
    let words = Words {
        label: get("notes.row", ENGLISH.label),
        titles: [get("notes.title", ENGLISH.titles[0]), get("notes.title_materials", ENGLISH.titles[1])],
        help: [get("notes.help", ENGLISH.help[0]), get("notes.help_materials", ENGLISH.help[1])],
        remove: get("notes.remove", ENGLISH.remove),
        remove_chain: get("notes.remove_chain", ENGLISH.remove_chain),
        row_help: get("notes.row_help", ENGLISH.row_help),
        guide: [get("guide.entries", ENGLISH.guide[0]), get("guide.materials", ENGLISH.guide[1])],
        notice,
        type_levels: [
            text.get("type.high").map_or(ENGLISH.type_levels[0], plain),
            text.get("type.g").map_or(ENGLISH.type_levels[1], plain),
        ],
        save_failed: text.get("popup.save_failed").map_or(ENGLISH.save_failed, plain),
        toggle: get("smithy.toggle", ENGLISH.toggle),
        smithy_help: get("smithy.row_help", ENGLISH.smithy_help),
        remove_ask: [get("smithy.remove", ENGLISH.remove_ask[0]), get("smithy.remove_chain", ENGLISH.remove_ask[1])],
        quest_title: get("quest.title", ENGLISH.quest_title),
        quest_empty: text.get("quest.empty").map_or(ENGLISH.quest_empty, plain),
        quest_reading: text.get("quest.reading").map_or(ENGLISH.quest_reading, plain),
        sources: core::array::from_fn(|i| text.get(SOURCE_KEYS[i]).map_or(ENGLISH.sources[i], plain)),
    };
    let words = alloc::boxed::Box::into_raw(alloc::boxed::Box::new(words));
    // shortcut: past eight language changes in one session the oldest set stops being recognised; a session changes
    // language at most once in play.
    if let Some(slot) = PUBLISHED.iter().find(|p| p.load(Ordering::Relaxed).is_null()) {
        slot.store(words, Ordering::Release);
    }
    LOADED_WORDS.store(words, Ordering::Release);
}
/// The game's language as an index into `lang::CODES`: 0 English, 1 French, 2 Spanish, 3 German, 4 Italian,
/// 5 Traditional Chinese, 6 Simplified Chinese, 7 Korean (English with `KOREAN` set); English while the session
/// cannot be read.
pub fn language() -> usize {
    session_language().unwrap_or(0)
}
/// Set by `settings::load_language` when the game's English text is a Korean patch's (`imitation::korean`): the
/// patch replaces the English files, so the session byte still says English.
pub static KOREAN: AtomicBool = AtomicBool::new(false);
/// The same, None until the session object can be read.
pub fn session_language() -> Option<usize> {
    let language = cell(SESSION_CELL).and_then(memory::word).and_then(|session| byte(session.checked_add(0xa5)?))?;
    Some(match Some(language) {
        Some(2) => 1,
        Some(3) => 2,
        Some(4) => 3,
        Some(5) => 4,
        Some(7) => 5,
        Some(8) => 6,
        _ if KOREAN.load(Ordering::Relaxed) => wishfinder_core::lang::KOREAN,
        _ => 0,
    })
}
