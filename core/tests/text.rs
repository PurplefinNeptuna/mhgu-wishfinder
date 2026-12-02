//! The settings file: its format round trip, damaged lines, older files and the save order's failures.
use wishfinder_core::store::{Entry, MAX_ENTRIES, MAX_NEEDS, Material, OWN, name_from};
use wishfinder_core::text::*;

/// One list in the first slot, the others empty.
fn first(entries: &[Entry], targets: &[u32], own: &[u32]) -> [List; SLOTS] {
    let list = List { entries: entries.to_vec(), targets: targets.to_vec(), own: own.to_vec() };
    [list, List::default(), List::default()]
}
const NONE: [List; SLOTS] = [const { List { entries: Vec::new(), targets: Vec::new(), own: Vec::new() } }; SLOTS];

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
    assert!(complete(&format(&Settings::DEFAULT, &NONE)));
    let older = format(&Settings::DEFAULT, &NONE).replace("[Welcome]\nshow = on\n", "");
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
    settings.left_stick = true;
    let entries = [
        entry(0x4207003b, &[(1300, 5), (537, 5)], "Giant's Tower | Lv 1"),
        entry(0x80000b09, &[(341, 1)], ""),
        entry(1, &[], "火竜の剣"),
        Entry { glaive: 1998, ..entry(0xc7140014, &[(1500, 1)], "Bullshroud") },
    ];
    let lists = first(&entries, &[1], &[0x80000b09]);
    let text = format(&settings, &lists);
    assert_eq!(parse(&text), (settings, lists));
    // A mark whose entry is gone, a repeat and a damaged one are dropped.
    let extra = text.clone() + "target = 00000001\ntarget = 00000009\ntarget = zz\nown = 80000B09\nown = 00000009\n";
    let last = &parse(&extra).1[SLOTS - 1];
    assert_eq!((&last.targets, &last.own), (&vec![], &vec![]), "the lines landed in the last slot, which lists none");
    let extra = text.replace("[Hunter 2]\n", concat!(
        "target = 00000001\n",
        "target = 00000009\n",
        "target = zz\n",
        "own = 80000B09\n",
        "own = 00000009\n",
        "[Hunter 2]\n",
    ));
    let slot = &parse(&extra).1[0];
    assert_eq!((&slot.targets, &slot.own), (&vec![1], &vec![0x80000b09]));
    // A glaive line keeps the slot (saved less 1); one for an entry not listed, or damaged, changes nothing.
    assert!(text.contains("glaive = C7140014 1997\n"), "{text}");
    let stray = text.replace("glaive = C7140014 1997\n", "glaive = 00000009 4\nglaive = C7140014 x\n");
    assert_eq!(parse(&stray).1[0].entries.iter().map(|e| e.glaive).collect::<Vec<_>>(), [0, 0, 0, 0]);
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
    let (settings, lists) = parse(text);
    let entries = &lists[0].entries;
    let mut expected = Settings::DEFAULT;
    expected.enabled &= !(1 << 1);
    expected.colors[1] = 0x00FF00;
    assert_eq!(settings, expected);
    assert_eq!(*entries, [entry(4, &[(1, 1)], "good")]);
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
    let (settings, _) = parse(text);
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
    let older = format(&Settings::DEFAULT, &NONE).replace("[Pickup]\njingle = on\n", "");
    assert!(!complete(&older));
}
#[test]
fn the_wishlist_stick_is_the_right_one_unless_the_file_says_left() {
    assert!(!parse("[Popup]\nnotify = on\n").0.left_stick);
    assert!(parse("[Smithy]\nstick = left\n").0.left_stick);
    assert!(!parse("[Smithy]\nstick = up\n").0.left_stick);
    let older = format(&Settings::DEFAULT, &NONE).replace("[Smithy]\nstick = right\n", "");
    assert!(!complete(&older));
}
#[test]
fn plugin_entries_are_not_saved() {
    let mut theirs = entry(2, &[(1, 1)], "theirs");
    theirs.owner = 7;
    let text = format(&Settings::DEFAULT, &first(&[entry(1, &[(1, 1)], "mine"), theirs], &[], &[]));
    assert!(text.contains("| mine") && !text.contains("theirs"));
}
#[test]
fn parsing_stops_at_the_entry_limit() {
    let list: Vec<Entry> = (0..MAX_ENTRIES as u32 + 5).map(|i| entry(i, &[], "x")).collect();
    let lists = parse(&format(&Settings::DEFAULT, &first(&list, &[], &[]))).1;
    assert_eq!(lists[0].entries.len(), MAX_ENTRIES);
    let _ = MAX_NEEDS;
}
#[test]
fn three_full_lists_fit_the_file_limit() {
    let long = "x".repeat(64);
    let list: Vec<Entry> = (0..MAX_ENTRIES as u32)
        .map(|i| entry(i, &[(2990, 255), (2990, 255), (2990, 255), (2990, 255)], &long))
        .collect();
    let targets: Vec<u32> = (0..MAX_ENTRIES as u32).collect();
    let full = List { entries: list, targets: targets.clone(), own: targets };
    let lists = [full.clone(), full.clone(), full];
    assert!(format(&Settings::DEFAULT, &lists).len() <= MAX_FILE_BYTES);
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
    let (settings, lists, complete) = load(&mut disk).unwrap().unwrap();
    assert!(!complete, "a file with only an entry lacks every setting, so it is rewritten");
    assert_eq!(settings, Settings::DEFAULT);
    assert!(lists.iter().all(|list| list.entries.len() == 1));
    assert_eq!(disk.mounts, 0);
    let mut disk = Disk { fail: "mount", ..Default::default() };
    assert_eq!(load(&mut disk), Err(UNAVAILABLE));
    let mut disk = Disk { fail: "read", ..Default::default() };
    assert_eq!(load(&mut disk), Err("read"));
    assert_eq!(disk.mounts, 0);
}
#[test]
fn each_slot_keeps_its_own_list() {
    let lists = [
        List { entries: vec![entry(1, &[(1, 1)], "one")], targets: vec![1], own: vec![1] },
        List::default(),
        List { entries: vec![entry(3, &[(3, 3)], "three"), entry(4, &[], "four")], targets: vec![], own: vec![4] },
    ];
    let text = format(&Settings::DEFAULT, &lists);
    assert!(text.contains("[Hunter 1]\nentry = 00000001") && text.contains("[Hunter 2]\n[Hunter 3]\n"), "{text}");
    assert_eq!(parse(&text).1, lists);
    assert!(complete(&text));
}
#[test]
fn an_older_list_goes_to_every_slot() {
    // A file r149 saved: the list under [WishFinder], no slot headings.
    let older = concat!(
        "[Popup]\n",
        "notify = off\n",
        "[WishFinder]\n",
        "entry = 00000004 1:1 0:0 0:0 0:0 | good\n",
        "target = 00000004\n",
        "glaive = 00000004 7\n",
    );
    let (settings, lists) = parse(older);
    assert!(!settings.popup);
    let good = Entry { glaive: 8, ..entry(4, &[(1, 1)], "good") };
    let list = List { entries: vec![good], targets: vec![4], own: vec![] };
    assert_eq!(lists, [list.clone(), list.clone(), list]);
    assert!(!complete(older), "it lacks the slot headings, so it is rewritten with them");
    // Once a heading is there, list lines before it are left out and the other slots stay empty.
    let lists = parse(&(older.to_owned() + "[Hunter 2]\n")).1;
    assert_eq!(lists, NONE);
    // Headings out of range are not slots.
    assert_eq!(parse("[Hunter 0]\nentry = 00000004 1:1 0:0 0:0 0:0 | x\n[Hunter 4]\n").1[0].entries.len(), 1);
}
