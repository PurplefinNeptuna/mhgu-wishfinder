//! Tests for `wishfinder_core::lang`.
use wishfinder_core::{lang::*, quest_words::WORDS};
const FILE: &str = concat!(
    "# comment\n[a]\neng = Hello\nfre = Bonjour\n\n",
    "[b]\neng = Line one\\nLine two\nfre =\r\n[c]\nfre = Seul\n[d]\n[a]\neng = again\n",
);
/// The shipped files, as the plugin reads them.
const FILES: [&str; 8] = [
    include_str!("../../lang/lang_eng.txt"),
    include_str!("../../lang/lang_fre.txt"),
    include_str!("../../lang/lang_spa.txt"),
    include_str!("../../lang/lang_ger.txt"),
    include_str!("../../lang/lang_ita.txt"),
    include_str!("../../lang/lang_chT.txt"),
    include_str!("../../lang/lang_chS.txt"),
    include_str!("../../lang/lang_kor.txt"),
];
#[test]
fn every_shipped_file_translates_every_english_key() {
    let english = parse(FILES[0], "eng");
    assert_eq!(english.len(), 110);
    for (file, code) in FILES.iter().zip(CODES) {
        assert!(file.len() <= MAX_FILE_BYTES);
        let text = parse(file, code);
        for (key, value) in &english.0 {
            let own = text.get(key).unwrap_or_else(|| panic!("{code} {key}"));
            // A pattern of signs, G rank and a few words are written the same in several languages.
            let same = ["type.g", "quest.percent", "quest.from", "quest.camp", "quest.monster", "quest.area"];
            let same = same.contains(&key.as_str()) || (code, key.as_str()) == ("ger", "part.horn");
            assert!(code == "eng" || same || own != value, "{code} {key} is still the English");
            for mark in ["{name}", "{n}", "{way}", "{part}", "{bait}"] {
                assert_eq!(own.contains(mark), value.contains(mark), "{code} {key} {mark}");
            }
        }
        for (key, words) in WORDS {
            assert!(text.get(key).is_some(), "{code} {key}");
            assert!(code != "eng" || text.get(key) == Some(words), "{key} differs from the compiled English");
        }
    }
}
#[test]
fn the_translation_shows_and_falls_back_to_english() {
    let fre = parse(FILE, "fre");
    assert_eq!(fre.get("a"), Some("Bonjour"));
    assert_eq!(fre.get("b"), Some("Line one\nLine two"), "an empty translation shows the English");
    assert_eq!(fre.get("c"), Some("Seul"), "a translation with no English still shows");
    assert_eq!(fre.get("d"), None);
    assert_eq!(fre.len(), 3, "a repeated key keeps its first section");
    let eng = parse(FILE, "eng");
    assert_eq!((eng.get("a"), eng.get("c")), (Some("Hello"), None));
    let ger = parse(FILE, "ger");
    assert_eq!(ger.get("a"), Some("Hello"), "another language's line is not this one's");
}
