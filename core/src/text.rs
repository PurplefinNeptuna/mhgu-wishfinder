//! The primary file: settings and the list as one small text document.
use crate::{
    material_types::{TYPE, type_of},
    quests::SOURCES,
    store::{Entry, Material, name_from},
};
use alloc::{string::String, vec::Vec};
use core::fmt::Write;

/// The game's save slots, each with its own list. The file's `[Hunter 1]` to `[Hunter 3]` count from 1, as the
/// game's load screen does; a `[List; SLOTS]` index and the game's slot field count from 0.
pub const SLOTS: usize = 3;

/// One save slot's list: the player's entries, the chain targets among them and the ones listed on their own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct List {
    pub entries: Vec<Entry>,
    pub targets: Vec<u32>,
    pub own: Vec<u32>,
}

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
    /// The smithy lists' wishlist toggle is the left stick's click (L3) in place of the right stick's (R3).
    pub left_stick: bool,
}
impl Settings {
    pub const DEFAULT: Self = Self {
        enabled: (1 << SOURCES) - 1,
        colors: [0xFFC800, 0xFF8020, 0xE84040, 0x40C860, 0xB060FF, 0x40C8D8, 0x5080FF, 0xFFC800],
        popup: true,
        welcome: true,
        jingle: true,
        left_stick: false,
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

/// Each slot's list follows the settings under its `[Hunter N]` heading. `targets` are the entries marked as chain
/// targets, one `target = KEY` line each after the entries, and `own` the entries listed on their own, one
/// `own = KEY` line each; a kinsect level-up's glaive is a `glaive = KEY SLOT` line (the equipment-box slot), and an
/// entry's material type a `type = KEY TYPE:POINTS` line.
pub fn format(settings: &Settings, lists: &[List; SLOTS]) -> String {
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
    let _ = writeln!(out, "[Smithy]\nstick = {}", if settings.left_stick { "left" } else { "right" });
    for (slot, list) in lists.iter().enumerate() {
        let _ = writeln!(out, "[Hunter {}]", slot + 1);
        format_list(&mut out, list);
    }
    out
}

fn format_list(out: &mut String, list: &List) {
    let List { entries, targets, own } = list;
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
    for entry in entries.iter().filter(|e| e.owner == crate::store::OWN) {
        if let Some(number) = type_of(entry.mtype.item) {
            let _ = writeln!(out, "type = {:08X} {number}:{}", entry.key, entry.mtype.count);
        }
    }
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
        mtype: Material::default(),
        name: name_from(name.as_bytes()),
        glaive: 0,
    })
}

/// The entry and material type of a `type` line's value.
fn parse_type(value: &str) -> Option<(u32, Material)> {
    let (entry, cost) = value.split_once(' ')?;
    let (number, points) = cost.split_once(':')?;
    let (number, count) = (number.parse::<u16>().ok()?, points.parse::<u8>().ok()?);
    let known = number != 0 && number & TYPE == 0 && count != 0;
    known.then_some((u32::from_str_radix(entry, 16).ok()?, Material { item: TYPE | number, count }))
}

/// One list's lines as read, before the glaives and types are applied and the stray marks dropped.
#[derive(Clone, Default)]
struct Read {
    list: List,
    glaives: Vec<(u32, u16)>,
    types: Vec<(u32, Material)>,
}
impl Read {
    /// Returns false for a key that is not a list line.
    fn line(&mut self, key: &str, value: &str) -> bool {
        let List { entries, targets, own } = &mut self.list;
        if key == "entry" {
            if let Some(entry) = parse_entry(value)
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
            // Applied at the end: the entry's line comes first in the file, but a glaive line keeps its own.
            if let Some((entry, slot)) = value.split_once(' ')
                && let (Ok(entry), Ok(slot)) = (u32::from_str_radix(entry, 16), slot.parse::<u16>())
                && slot < u16::MAX
            {
                self.glaives.push((entry, slot + 1));
            }
        } else if key == "type" {
            self.types.extend(parse_type(value));
        } else {
            return false;
        }
        true
    }
    /// A target or own mark is kept only when its entry is listed.
    fn finish(self) -> List {
        let List { mut entries, mut targets, mut own } = self.list;
        for (key, glaive) in self.glaives {
            if let Some(entry) = entries.iter_mut().find(|e| e.key == key) {
                entry.glaive = glaive;
            }
        }
        for (key, mtype) in self.types {
            if let Some(entry) = entries.iter_mut().find(|e| e.key == key) {
                entry.mtype = mtype;
            }
        }
        targets.retain(|target| entries.iter().any(|e| e.key == *target));
        own.retain(|key| entries.iter().any(|e| e.key == *key));
        List { entries, targets, own }
    }
}

/// The slot index of a `[Hunter N]` heading, N from 1 to `SLOTS`.
fn hunter_heading(line: &str) -> Option<usize> {
    let number: usize = line.strip_prefix("[Hunter ")?.strip_suffix(']')?.parse().ok()?;
    (1..=SLOTS).contains(&number).then(|| number - 1)
}

/// Unknown or damaged lines are skipped, so one bad line costs only itself. List lines before any `[Hunter N]`
/// heading are a file from before the slots had their own lists (r149 and earlier): every slot gets that list.
pub fn parse(text: &str) -> (Settings, [List; SLOTS]) {
    let mut settings = Settings::DEFAULT;
    let mut slots: [Read; SLOTS] = Default::default();
    let mut older = Read::default();
    let mut slot = None;
    let mut headed = false;
    for line in text.lines() {
        if let Some(heading) = hunter_heading(line) {
            slot = Some(heading);
            headed = true;
            continue;
        }
        let Some((key, value)) = line.split_once(" = ") else {
            continue;
        };
        let list = match slot {
            Some(slot) => &mut slots[slot],
            None => &mut older,
        };
        if list.line(key, value) {
            continue;
        }
        if key == "notify" && (value == "on" || value == "off") {
            settings.popup = value == "on";
        } else if key == "show" && (value == "on" || value == "off") {
            settings.welcome = value == "on";
        } else if key == "jingle" && (value == "on" || value == "off") {
            settings.jingle = value == "on";
        } else if key == "stick" && (value == "left" || value == "right") {
            settings.left_stick = value == "left";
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
    if !headed {
        slots = [older.clone(), older.clone(), older];
    }
    (settings, slots.map(Read::finish))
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

/// Ok(None) means no file yet. A file that is not text gives defaults.
/// The settings, each slot's list, and whether the file had every line `format` writes (`complete`).
pub type Loaded = (Settings, [List; SLOTS], bool);
/// Every setting `format` writes has a line here, and every slot its heading: an older file lacks the newer
/// settings (`[Welcome] show`) or the slots' headings, and the caller rewrites it so the player sees them.
pub fn complete(text: &str) -> bool {
    let setting = |key: &&str| text.lines().any(|l| l.strip_prefix(*key).is_some_and(|rest| rest.starts_with(" = ")));
    let headed = (0..SLOTS).all(|slot| text.lines().any(|l| hunter_heading(l) == Some(slot)));
    NAMES.iter().chain(&["notify", "show", "jingle", "stick"]).all(setting) && headed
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
            let (settings, lists) = parse(text);
            Some((settings, lists, complete(text)))
        }
        Err(_) => None,
    })
}
/// Write, read back, compare, commit. The caller keeps its session state on failure.
pub fn save(files: &mut impl Files, text: &str) -> Result<(), &'static str> {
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
