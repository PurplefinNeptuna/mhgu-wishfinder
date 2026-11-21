//! The primary file: settings and the list as one small text document.
use crate::{
    quests::SOURCES,
    store::{Entry, MAX_ENTRIES, Material, name_from},
};
use alloc::{string::String, vec::Vec};
use core::fmt::Write;

pub const MAX_FILE_BYTES: usize = 32 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Bit per source, in `quests` order.
    pub enabled: u32,
    /// RRGGBB per source.
    pub colors: [u32; SOURCES],
    /// The ready-to-craft popup on arrival in the village or hub; on unless the player turns it off.
    /// Saved as `notify`: the older `ready` line held a default of off that nobody chose, so it is ignored.
    pub popup: bool,
    /// The welcome window at the first arrival after start-up; its "Never show again" turns it off.
    pub welcome: bool,
    /// Picking up a material the list still needs plays the rare pickup jingle (`item_gets02`) in place of the
    /// usual one; on unless the player turns it off.
    pub jingle: bool,
}
impl Settings {
    pub const DEFAULT: Self = Self {
        enabled: (1 << SOURCES) - 1,
        colors: [0xFFC800, 0xFF8020, 0xE84040, 0x40C860, 0xB060FF, 0x40C8D8, 0x5080FF, 0xFFC800],
        popup: true,
        welcome: true,
        jingle: true,
    };
}
impl Default for Settings {
    fn default() -> Self {
        Self::DEFAULT
    }
}
/// The game's vertex colours are 0xAABBGGRR. Native alpha stays opaque.
pub const fn native_color(rgb: u32) -> u32 {
    0xff00_0000 | (rgb & 0xff) << 16 | (rgb & 0xff00) | (rgb >> 16) & 0xff
}

const NAMES: [&str; SOURCES] = [
    "guaranteed",
    "reward",
    "large_monster",
    "small_monster",
    "large_monster_chance",
    "gathering",
    "fishing",
    "secret_gathering",
];

/// `targets` are the entries marked as chain targets, one `target = KEY` line each after the entries, and `own`
/// the entries listed on their own, one `own = KEY` line each; a kinsect level-up's glaive is a `glaive = KEY SLOT`
/// line (the equipment-box slot). An older WishFinder skips those lines as unknown and keeps the entries.
pub fn format(settings: &Settings, entries: &[Entry], targets: &[u32], own: &[u32]) -> String {
    let mut out = String::from("[Sources]\n");
    for (i, name) in NAMES.iter().enumerate() {
        let on = settings.enabled & (1 << i) != 0;
        let _ = writeln!(
            out,
            "{name} = {} {:06X}",
            if on { "on" } else { "off" },
            settings.colors[i] & 0xff_ffff
        );
    }
    let _ = writeln!(out, "[Popup]\nnotify = {}", if settings.popup { "on" } else { "off" });
    let _ = writeln!(out, "[Welcome]\nshow = {}", if settings.welcome { "on" } else { "off" });
    let _ = writeln!(out, "[Pickup]\njingle = {}", if settings.jingle { "on" } else { "off" });
    out.push_str("[WishFinder]\n");
    // Plugins' entries come back on their next sync, so only the player's are saved.
    for entry in entries.iter().filter(|e| e.owner == crate::store::OWN) {
        let _ = write!(out, "entry = {:08X}", entry.key);
        for material in &entry.materials {
            let _ = write!(out, " {}:{}", material.item, material.count);
        }
        let _ = writeln!(out, " | {}", entry.name_str());
    }
    for target in targets {
        let _ = writeln!(out, "target = {target:08X}");
    }
    for key in own {
        let _ = writeln!(out, "own = {key:08X}");
    }
    for entry in entries.iter().filter(|e| e.owner == crate::store::OWN && e.glaive != 0) {
        let _ = writeln!(out, "glaive = {:08X} {}", entry.key, entry.glaive - 1);
    }
    out
}

fn parse_entry(value: &str) -> Option<Entry> {
    let (fields, name) = value.split_once(" | ").unwrap_or((value, ""));
    let mut fields = fields.split_ascii_whitespace();
    let key = u32::from_str_radix(fields.next()?, 16).ok()?;
    let mut materials = [Material::default(); 4];
    for slot in &mut materials {
        let (item, count) = fields.next()?.split_once(':')?;
        *slot = Material {
            item: item.parse().ok()?,
            count: count.parse().ok()?,
        };
    }
    fields.next().is_none().then_some(Entry {
        key,
        owner: crate::store::OWN,
        materials,
        name: name_from(name.as_bytes()),
        glaive: 0,
    })
}

/// Unknown or damaged lines are skipped, so one bad line costs only itself.
/// A target or own mark is kept only when its entry is listed.
pub fn parse(text: &str) -> (Settings, Vec<Entry>, Vec<u32>, Vec<u32>) {
    let mut settings = Settings::DEFAULT;
    let mut entries: Vec<Entry> = Vec::new();
    let mut targets: Vec<u32> = Vec::new();
    let mut own: Vec<u32> = Vec::new();
    let mut glaives: Vec<(u32, u16)> = Vec::new();
    for line in text.lines() {
        let Some((key, value)) = line.split_once(" = ") else {
            continue;
        };
        if key == "entry" {
            if let Some(entry) = parse_entry(value)
                && entries.len() < MAX_ENTRIES
                && !entries.iter().any(|e| e.key == entry.key)
            {
                entries.push(entry);
            }
        } else if key == "target" {
            if let Ok(target) = u32::from_str_radix(value, 16)
                && !targets.contains(&target)
            {
                targets.push(target);
            }
        } else if key == "own" {
            if let Ok(key) = u32::from_str_radix(value, 16)
                && !own.contains(&key)
            {
                own.push(key);
            }
        } else if key == "glaive" {
            // Applied after the loop: the entry's line comes first in the file, but a glaive line keeps its own.
            if let Some((entry, slot)) = value.split_once(' ')
                && let (Ok(entry), Ok(slot)) = (u32::from_str_radix(entry, 16), slot.parse::<u16>())
                && slot < u16::MAX
            {
                glaives.push((entry, slot + 1));
            }
        } else if key == "notify" && (value == "on" || value == "off") {
            settings.popup = value == "on";
        } else if key == "show" && (value == "on" || value == "off") {
            settings.welcome = value == "on";
        } else if key == "jingle" && (value == "on" || value == "off") {
            settings.jingle = value == "on";
        } else if let Some(index) = NAMES.iter().position(|n| *n == key)
            && let Some((state, color)) = value.split_once(' ')
            && let Ok(color) = u32::from_str_radix(color, 16)
            && color <= 0xff_ffff
            && (state == "on" || state == "off")
        {
            settings.colors[index] = color;
            if state == "on" {
                settings.enabled |= 1 << index;
            } else {
                settings.enabled &= !(1 << index);
            }
        }
    }
    for (key, glaive) in glaives {
        if let Some(entry) = entries.iter_mut().find(|e| e.key == key) {
            entry.glaive = glaive;
        }
    }
    targets.retain(|target| entries.iter().any(|e| e.key == *target));
    own.retain(|key| entries.iter().any(|e| e.key == *key));
    (settings, entries, targets, own)
}

/// Storage operations, so the save order and its failures are testable off the game.
pub trait Files {
    fn mount(&mut self) -> bool;
    fn unmount(&mut self);
    fn read(&mut self, out: &mut Vec<u8>) -> Result<bool, &'static str>;
    fn write(&mut self, bytes: &[u8]) -> Result<(), &'static str>;
    fn commit(&mut self) -> bool;
}
struct Mounted<'a, F: Files>(&'a mut F);
impl<F: Files> Drop for Mounted<'_, F> {
    fn drop(&mut self) {
        self.0.unmount();
    }
}
pub const UNAVAILABLE: &str = "Save storage is not available yet";

/// Ok(None) means no file yet. A file that is too large or not text gives defaults.
/// The settings, entries and targets, and whether every setting had its line (`complete`).
pub type Loaded = (Settings, Vec<Entry>, Vec<u32>, Vec<u32>, bool);
/// Every setting `format` writes has a line here: an older file lacks the newer ones (`[Welcome] show`), and the
/// caller rewrites it so the player sees them.
pub fn complete(text: &str) -> bool {
    NAMES.iter().chain(&["notify", "show", "jingle"]).all(|key| text.lines().any(|l| l.strip_prefix(key).is_some_and(|rest| rest.starts_with(" = "))))
}
pub fn load(files: &mut impl Files) -> Result<Option<Loaded>, &'static str> {
    if !files.mount() {
        return Err(UNAVAILABLE);
    }
    let files = Mounted(files);
    let mut bytes = Vec::new();
    if !files.0.read(&mut bytes)? {
        return Ok(None);
    }
    Ok(match core::str::from_utf8(&bytes) {
        Ok(text) => {
            let (settings, entries, targets, own) = parse(text);
            Some((settings, entries, targets, own, complete(text)))
        }
        Err(_) => None,
    })
}
/// Write, read back, compare, commit. The caller keeps its session state on failure.
pub fn save(files: &mut impl Files, text: &str) -> Result<(), &'static str> {
    if text.len() > MAX_FILE_BYTES {
        return Err("WishFinder file would be too large");
    }
    if !files.mount() {
        return Err(UNAVAILABLE);
    }
    let files = Mounted(files);
    files.0.write(text.as_bytes())?;
    let mut back = Vec::new();
    if !files.0.read(&mut back)? || back != text.as_bytes() {
        return Err("WishFinder file read back differently");
    }
    if !files.0.commit() {
        return Err("Could not commit the save data");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{MAX_NEEDS, entry};
    #[derive(Default)]
    struct Disk {
        bytes: Option<Vec<u8>>,
        fail: &'static str,
        mounts: i32,
        commits: u32,
    }
    impl Files for Disk {
        fn mount(&mut self) -> bool {
            if self.fail == "mount" {
                return false;
            }
            self.mounts += 1;
            true
        }
        fn unmount(&mut self) {
            self.mounts -= 1;
        }
        fn read(&mut self, out: &mut Vec<u8>) -> Result<bool, &'static str> {
            if self.fail == "read" {
                return Err("read");
            }
            match &self.bytes {
                Some(bytes) => {
                    out.extend_from_slice(bytes);
                    if self.fail == "verify" {
                        out[0] ^= 1;
                    }
                    Ok(true)
                }
                None => Ok(false),
            }
        }
        fn write(&mut self, bytes: &[u8]) -> Result<(), &'static str> {
            if self.fail == "write" {
                return Err("write");
            }
            self.bytes = Some(bytes.to_vec());
            Ok(())
        }
        fn commit(&mut self) -> bool {
            self.commits += 1;
            self.fail != "commit"
        }
    }
    #[test]
    fn a_file_without_a_newer_setting_is_not_complete() {
        assert!(complete(&format(&Settings::DEFAULT, &[], &[], &[])));
        let older = format(&Settings::DEFAULT, &[], &[], &[]).replace("[Welcome]\nshow = on\n", "");
        assert!(!complete(&older));
        assert!(!complete(&older.replace("fishing = ", "fishing=")));
    }
    #[test]
    fn colors_convert_to_the_native_order() {
        assert_eq!(native_color(0x006305), 0xff056300);
        assert_eq!(native_color(0xA30000), 0xff0000a3);
    }
    #[test]
    fn text_round_trips_settings_and_entries() {
        let mut settings = Settings::DEFAULT;
        settings.enabled &= !(1 << 3);
        settings.colors[5] = 0x123456;
        settings.popup = false;
        settings.welcome = false;
        settings.jingle = false;
        let entries = [
            entry(0x4207003b, &[(1300, 5), (537, 5)], "Giant's Tower | Lv 1"),
            entry(0x80000b09, &[(341, 1)], ""),
            entry(1, &[], "火竜の剣"),
            Entry { glaive: 1998, ..entry(0xc7140014, &[(1500, 1)], "Bullshroud") },
        ];
        let text = format(&settings, &entries, &[1], &[0x80000b09]);
        assert_eq!(parse(&text), (settings, entries.to_vec(), alloc::vec![1], alloc::vec![0x80000b09]));
        // A mark whose entry is gone, a repeat and a damaged one are dropped.
        let extra = text.clone() + "target = 00000001\ntarget = 00000009\ntarget = zz\nown = 80000B09\nown = 00000009\n";
        assert_eq!((parse(&extra).2, parse(&extra).3), (alloc::vec![1], alloc::vec![0x80000b09]));
        // A glaive line keeps the slot (saved less 1); one for an entry not listed, or damaged, changes nothing.
        assert!(text.contains("glaive = C7140014 1997\n"), "{text}");
        let stray = text.replace("glaive = C7140014 1997\n", "glaive = 00000009 4\nglaive = C7140014 x\n");
        assert_eq!(parse(&stray).1.iter().map(|e| e.glaive).collect::<alloc::vec::Vec<_>>(), [0, 0, 0, 0]);
    }
    #[test]
    fn damaged_lines_cost_only_themselves() {
        let text = "[Sources]\nreward = off 00FF00\nfishing = maybe 00FF00\ngathering = on nothex\nsmall_monster = on 1FFFFFF\nunknown = on 00FF00\nentry = zz 1:1 2:2 3:3 4:4 | bad\nentry = 00000001 1:1 2:2 | short\nentry = 00000002 1:1 2:2 3:3 4:300 | range\nentry = 00000003 1:1 2:2 3:3 4:4 5:5 | long\nentry = 00000004 1:1 0:0 0:0 0:0 | good\nentry = 00000004 9:9 0:0 0:0 0:0 | duplicate\n";
        let (settings, entries, _, _) = parse(text);
        let mut expected = Settings::DEFAULT;
        expected.enabled &= !(1 << 1);
        expected.colors[1] = 0x00FF00;
        assert_eq!(settings, expected);
        assert_eq!(entries, [entry(4, &[(1, 1)], "good")]);
    }
    #[test]
    fn an_older_file_keeps_its_settings_and_gets_the_new_source() {
        let text = "[Sources]\nguaranteed = on FFC800\nreward = off 00FF00\nlarge_monster = on E84040\nsmall_monster = on 40C860\ngathering = off 40C8D8\nfishing = on 5080FF\n";
        let (settings, _, _, _) = parse(text);
        let mut expected = Settings::DEFAULT;
        expected.enabled &= !(1 << 1 | 1 << 5);
        expected.colors[1] = 0x00FF00;
        assert_eq!(settings, expected);
    }
    #[test]
    fn the_popup_is_on_unless_notify_says_off() {
        // An older file's `ready = off` was a default nobody chose: it no longer turns the popup off.
        assert!(parse("[Popup]\nready = off\n").0.popup);
        assert!(!parse("[Popup]\nnotify = off\n").0.popup);
        assert!(parse("[Popup]\nnotify = maybe\n").0.popup);
    }
    #[test]
    fn the_jingle_is_on_unless_the_file_says_off() {
        assert!(parse("[Popup]\nnotify = on\n").0.jingle);
        assert!(!parse("[Pickup]\njingle = off\n").0.jingle);
        // A file from before the setting lacks its line, so it is rewritten with the default.
        let older = format(&Settings::DEFAULT, &[], &[], &[]).replace("[Pickup]\njingle = on\n", "");
        assert!(!complete(&older));
    }
    #[test]
    fn plugin_entries_are_not_saved() {
        let mut theirs = entry(2, &[(1, 1)], "theirs");
        theirs.owner = 7;
        let text = format(&Settings::DEFAULT, &[entry(1, &[(1, 1)], "mine"), theirs], &[], &[]);
        assert!(text.contains("| mine") && !text.contains("theirs"));
    }
    #[test]
    fn parsing_stops_at_the_entry_limit() {
        let list: Vec<Entry> = (0..MAX_ENTRIES as u32 + 5).map(|i| entry(i, &[], "x")).collect();
        assert_eq!(parse(&format(&Settings::DEFAULT, &list, &[], &[])).1.len(), MAX_ENTRIES);
        let _ = MAX_NEEDS;
    }
    #[test]
    fn a_full_list_fits_the_file_limit() {
        let long = "x".repeat(64);
        let list: Vec<Entry> = (0..MAX_ENTRIES as u32)
            .map(|i| entry(i, &[(2990, 255), (2990, 255), (2990, 255), (2990, 255)], &long))
            .collect();
        let targets: Vec<u32> = (0..MAX_ENTRIES as u32).collect();
        assert!(format(&Settings::DEFAULT, &list, &targets, &targets).len() <= MAX_FILE_BYTES);
    }
    #[test]
    fn save_writes_verifies_commits_and_balances_the_mount() {
        let mut disk = Disk::default();
        save(&mut disk, "hello").unwrap();
        assert_eq!(disk.bytes.as_deref(), Some(&b"hello"[..]));
        assert_eq!((disk.mounts, disk.commits), (0, 1));
    }
    #[test]
    fn save_failures_report_and_balance_the_mount() {
        for fail in ["mount", "write", "read", "verify", "commit"] {
            let mut disk = Disk { fail, ..Default::default() };
            assert!(save(&mut disk, "hello").is_err(), "{fail}");
            assert_eq!(disk.mounts, 0, "{fail}");
            assert_eq!(disk.commits, u32::from(fail == "commit"), "{fail}");
        }
        assert!(save(&mut Disk::default(), &"x".repeat(MAX_FILE_BYTES + 1)).is_err());
    }
    #[test]
    fn load_handles_missing_damaged_and_unavailable_files() {
        let mut disk = Disk::default();
        assert_eq!(load(&mut disk), Ok(None));
        disk.bytes = Some(alloc::vec![0xff, 0xfe]);
        assert_eq!(load(&mut disk), Ok(None));
        disk.bytes = Some(b"entry = 00000004 1:1 0:0 0:0 0:0 | good\n".to_vec());
        let (settings, entries, _, _, complete) = load(&mut disk).unwrap().unwrap();
        assert!(!complete, "a file with only an entry lacks every setting, so it is rewritten");
        assert_eq!(settings, Settings::DEFAULT);
        assert_eq!(entries.len(), 1);
        assert_eq!(disk.mounts, 0);
        let mut disk = Disk { fail: "mount", ..Default::default() };
        assert_eq!(load(&mut disk), Err(UNAVAILABLE));
        let mut disk = Disk { fail: "read", ..Default::default() };
        assert_eq!(load(&mut disk), Err("read"));
        assert_eq!(disk.mounts, 0);
    }
}
