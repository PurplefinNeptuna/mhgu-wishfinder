//! The settings file: its format round trip, damaged lines, older files and the save order's failures.
use wishfinder_core::store::{Entry, MAX_ENTRIES, MAX_NEEDS, Material, OWN, name_from};
use wishfinder_core::text::*;

fn entry(key: u32, materials: &[(u16, u8)], name: &str) -> Entry {
    let mut out = [Material::default(); 4];
    for (slot, &(item, count)) in out.iter_mut().zip(materials) {
        *slot = Material { item, count };
    }
    Entry { key, owner: OWN, materials: out, name: name_from(name.as_bytes()), glaive: 0 }
}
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
    assert_eq!(parse(&text), (settings, entries.to_vec(), vec![1], vec![0x80000b09]));
    // A mark whose entry is gone, a repeat and a damaged one are dropped.
    let extra = text.clone() + "target = 00000001\ntarget = 00000009\ntarget = zz\nown = 80000B09\nown = 00000009\n";
    assert_eq!((parse(&extra).2, parse(&extra).3), (vec![1], vec![0x80000b09]));
    // A glaive line keeps the slot (saved less 1); one for an entry not listed, or damaged, changes nothing.
    assert!(text.contains("glaive = C7140014 1997\n"), "{text}");
    let stray = text.replace("glaive = C7140014 1997\n", "glaive = 00000009 4\nglaive = C7140014 x\n");
    assert_eq!(parse(&stray).1.iter().map(|e| e.glaive).collect::<Vec<_>>(), [0, 0, 0, 0]);
}
#[test]
fn damaged_lines_cost_only_themselves() {
    let text = concat!(
        "[Sources]\n",
        "reward = off 00FF00\n",
        "fishing = maybe 00FF00\n",
        "gathering = on nothex\n",
        "small_monster = on 1FFFFFF\n",
        "unknown = on 00FF00\n",
        "entry = zz 1:1 2:2 3:3 4:4 | bad\n",
        "entry = 00000001 1:1 2:2 | short\n",
        "entry = 00000002 1:1 2:2 3:3 4:300 | range\n",
        "entry = 00000003 1:1 2:2 3:3 4:4 5:5 | long\n",
        "entry = 00000004 1:1 0:0 0:0 0:0 | good\n",
        "entry = 00000004 9:9 0:0 0:0 0:0 | duplicate\n",
    );
    let (settings, entries, _, _) = parse(text);
    let mut expected = Settings::DEFAULT;
    expected.enabled &= !(1 << 1);
    expected.colors[1] = 0x00FF00;
    assert_eq!(settings, expected);
    assert_eq!(entries, [entry(4, &[(1, 1)], "good")]);
}
#[test]
fn an_older_file_keeps_its_settings_and_gets_the_new_source() {
    let text = concat!(
        "[Sources]\n",
        "guaranteed = on FFC800\n",
        "reward = off 00FF00\n",
        "large_monster = on E84040\n",
        "small_monster = on 40C860\n",
        "gathering = off 40C8D8\n",
        "fishing = on 5080FF\n",
    );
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
    disk.bytes = Some(vec![0xff, 0xfe]);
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
