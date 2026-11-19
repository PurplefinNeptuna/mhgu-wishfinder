//! WishFinder's text files, `lang_<code>.txt` beside the plugin: UTF-8, `[key]` sections each holding the English
//! (`eng = ...`) and, in the other languages' files, its translation (`<code> = ...`). An empty or missing
//! translation shows the English. `\n` in a value is a line break. Lines starting with `#` are comments.
use alloc::{string::String, vec::Vec};

/// The text files' language codes in `native::language` order: the game's seven language folders, then Korean.
pub const CODES: [&str; 8] = ["eng", "fre", "spa", "ger", "ita", "chT", "chS", "kor"];
/// The game's language folder (`<code>/arc/resident_<code>.arc`) for each of `CODES`. The Korean patch replaces the
/// English files, so Korean reads the game's `eng` ones.
pub const GAME_CODES: [&str; 8] = ["eng", "fre", "spa", "ger", "ita", "chT", "chS", "eng"];
/// Index of Korean in `CODES`.
pub const KOREAN: usize = 7;
pub const MAX_FILE_BYTES: usize = 64 * 1024;

/// Every key with the text to show, in file order.
#[derive(Default, Debug, PartialEq, Eq)]
pub struct Text(Vec<(String, String)>);
impl Text {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

fn unescape(value: &str) -> String {
    value.replace("\\n", "\n")
}

/// The text `code` shows. A section with neither line is left out.
pub fn parse(file: &str, code: &str) -> Text {
    let mut out = Vec::new();
    let mut key: Option<&str> = None;
    let (mut eng, mut own): (Option<&str>, Option<&str>) = (None, None);
    let close = |key: Option<&str>, eng: Option<&str>, own: Option<&str>, out: &mut Vec<(String, String)>| {
        if let Some(key) = key
            && let Some(value) = own.filter(|v| !v.is_empty()).or(eng)
            && !out.iter().any(|(k, _): &(String, String)| k == key)
        {
            out.push((String::from(key), unescape(value)));
        }
    };
    for line in file.lines() {
        let line = line.trim_end_matches('\r');
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            close(key, eng, own, &mut out);
            (key, eng, own) = (Some(name.trim()), None, None);
        } else if let Some((name, value)) = line.split_once('=') {
            let (name, value) = (name.trim(), value.strip_prefix(' ').unwrap_or(value).trim_end());
            if name == "eng" {
                eng = Some(value);
            }
            if name == code && code != "eng" {
                own = Some(value);
            }
        }
    }
    close(key, eng, own, &mut out);
    Text(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    const FILE: &str = "# comment\n[a]\neng = Hello\nfre = Bonjour\n\n[b]\neng = Line one\\nLine two\nfre =\r\n[c]\nfre = Seul\n[d]\n[a]\neng = again\n";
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
        assert_eq!(english.len(), 60);
        for (file, code) in FILES.iter().zip(CODES) {
            assert!(file.len() <= MAX_FILE_BYTES);
            let text = parse(file, code);
            for (key, value) in &english.0 {
                let own = text.get(key).unwrap_or_else(|| panic!("{code} {key}"));
                assert!(code == "eng" || own != value, "{code} {key} is still the English");
                assert_eq!(own.contains("{name}"), key == "popup.line", "{code} {key}");
                assert_eq!(own.contains("{n}"), key == "quest.reward", "{code} {key}");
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
}
