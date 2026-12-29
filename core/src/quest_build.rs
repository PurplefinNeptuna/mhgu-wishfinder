//! Build the quest table (`quests::Table` bytes) from the game's own files, as
//! `scripts/generate_quests.py` does from a dump: the same files, the same rules and the same
//! bytes. The plugin runs it over `app:/` (the RomFS with every mod's layer) at the first start
//! and whenever the fingerprint of the files it reads changes; the result is saved beside the
//! save (`cache_bytes`).
//!
//! Paths are relative to `nativeNX/`. An ARC 17 file is a 12-byte header (`ARC\0`, u16 version,
//! u16 count) and `count` 80-byte entries {64-byte name, u32 type, u32 packed size, u32 flags,
//! u32 offset}; every entry read here is one zlib stream whose unpacked size is
//! `flags & 0x1fff_ffff` (all 14,154 of them in 1.4.0 plus MHGU Definitive Edition 2.0.0).
use crate::quest_record::{self, Facts, Lists as Items};
use crate::intruders::Pool;
use crate::quests::{LARGE_CHANCE, LARGE_MONSTER, MAGIC, SECRET_GATHERING, VERSION};
use crate::ways::*;
use alloc::{
    collections::{BTreeMap, BTreeSet},
    format,
    string::String,
    vec,
    vec::Vec,
};

mod cache;
mod files;
mod maps;
mod lists;
mod monsters;
pub use cache::*;
pub use files::*;
pub use lists::*;

pub const TYPE_MIB: u32 = 0x1bbf_d18e;
pub const TYPE_LINK: u32 = 0x00e0_bb1c;
pub const TYPE_REM: u32 = 0x5b3c_302d;
const TYPE_ESL: u32 = 0x32ca_92f8;
pub const TYPE_HAGI: u32 = 0x33a8_4e14;
pub const TYPE_IPL: u32 = 0x25fd_693f;
pub const TYPE_FISH: u32 = 0x3e0e_02fc;
/// `rBui`: capture and part break rewards, `quest\bui\bui_s0..4`, one 462-byte record per monster variant.
pub const TYPE_BUI: u32 = 0x0ab5_4515;
pub const BUI_RECORD: usize = 462;
/// `rItemPopSet`: which areas place each point of a map's pop lists (`pop_areas`).
pub const TYPE_SET: u32 = 0x5277_6ab1;
/// Each map index's secret area (255: none): the start table `main+0x1753b60`'s column-1 entry, for the maps
/// in `main`'s mask `0x14079fa` (`main+0x3ad988`).
pub const SECRET_AREA: [u8; 28] = [
    255, 8, 255, 9, 3, 11, 7, 10, 11, 255, 255, 10, 9, 5, 1, 255, 255, 255, 255, 255, 255, 255, 11, 255, 7, 255, 255,
    255,
];
/// `mStartType` 1: a random start, the only way into a secret area (`main+0x3ad988`).
const RANDOM_START: u8 = 1;
/// mPickLv to the pop list name's last `_` part (file IDs `0xd5b7 + map * 10 + level`, checked by hash).
const GATHER_FILE: [(u8, &[u8]); 8] =
    [(0, b"easy"), (1, b"low"), (2, b"high"), (3, b"tuto"), (4, b"clct1"), (5, b"clct2"), (6, b"clct3"), (9, b"g")];
/// `rStageAreaInfo`: per area, typed points; kinds 10 and 11 are fishing spots (24 of the fish table's 25
/// map-area pairs hold one, no other area does). Points from +0x1c, 28 bytes each, the kind at +16.
pub const TYPE_SIS: u32 = 0x0653_75d5;
const FISHING_SPOTS: [u16; 2] = [10, 11];
/// questLink slot names, in file order: 15 slots of 20 bytes after an 8-byte header, the name at +4.
const LINK: [&str; 15] =
    ["b1", "b2", "b3", "b4", "b5", "z1", "z2", "z3", "rem1", "rem2", "add1", "add2", "sub", "supp", "plus"];
/// Item for each fishing table rate index: main+0x162a7b0's 20 u16s (Wanchovy at 5, Goldenfish to Premium Sashimi
/// at 14..18), matched to Kiranico's per-area rates for six fish.
const FISH_ITEMS: [u16; 20] =
    [362, 363, 364, 365, 366, 375, 367, 368, 369, 370, 371, 372, 373, 374, 2064, 2065, 2066, 2067, 2068, 382];
/// The largest entry read is the fishing table, 15,008 bytes; anything far past that is not ours.
const ENTRY_MAX: usize = 1 << 20;
pub const ENTRY: usize = 80;

pub const QUEST_DIR: &str = "loc/arc/quest";
pub const ENEMY_DIR: &str = "arc/enemy";
pub const MAP_DIR: &str = "loc/arc/stage/map_com";
pub const QUEST_LIST: &str = "loc/arc/quest.arc";
pub const RESULT_LIST: &str = "loc/arc/result.arc";
/// MHGU Definitive Edition's monster packages (`MH4P`), present only with it installed.
pub const DE_DIR: &str = "mhgu_de";

/// A carve file's lists by slot, or a break record's by code.
pub type Lists = Vec<(u8, Drops)>;
/// A monster's carve lists by rank digit, from `em*.arc` / `ems*.arc`.
type Carves = BTreeMap<u8, Lists>;
/// Capture and part break lists by `bui_s` digit, then by `mEmType`.
type Breaks = BTreeMap<u8, BTreeMap<u16, Lists>>;
/// A map's pop lists by the entry name's last `_` part: each point's area bits and items.
type Gathering = Vec<(Vec<u8>, Vec<(u16, Drops)>)>;
/// One monster's lists: its ID, the quest's rank and its Deviant level.
type Key = (u16, u8, u8);

pub struct Builder {
    files: Vec<String>,
    next: usize,
    fish: Option<Vec<Fish>>,
    breaks: Option<Breaks>,
    /// `DE_DIR` file names to read, and per monster its packages' `BUI` chunks by tag byte.
    de_files: Vec<String>,
    de: BTreeMap<u16, BTreeMap<u8, Lists>>,
    /// A copy of the module Definitive Edition's code runs from and its base, until the first step scans it.
    de_image: Option<(u32, Vec<u8>)>,
    /// Its quest table as `de_scan` read it; None keeps `definitive_edition::QUESTS`.
    pub de_scanned: Option<crate::de_scan::Scanned>,
    carves: BTreeMap<String, Carves>,
    gathering: BTreeMap<u8, Gathering>,
    spots: BTreeMap<u8, BTreeSet<u8>>,
    records: BTreeMap<u32, (Items, Facts)>,
    /// Every monster's lists the quests read so far need, and how many areas each map read has.
    monsters: BTreeMap<Key, Vec<(u16, Drops)>>,
    areas: BTreeMap<u8, usize>,
    /// Files the generator would stop on: a quest, monster or map file it cannot read.
    pub skipped: u32,
}

impl Builder {
    /// `names` are the file names in `QUEST_DIR`; only `q*.arc` are read, in byte order.
    pub fn new(names: impl IntoIterator<Item = String>) -> Self {
        let mut files: Vec<String> = names.into_iter().filter(|n| quest_file(n)).collect();
        files.sort();
        files.dedup();
        Self {
            files,
            next: 0,
            fish: None,
            breaks: None,
            de_files: Vec::new(),
            de: BTreeMap::new(),
            de_image: None,
            de_scanned: None,
            carves: BTreeMap::new(),
            gathering: BTreeMap::new(),
            spots: BTreeMap::new(),
            records: BTreeMap::new(),
            monsters: BTreeMap::new(),
            areas: BTreeMap::new(),
            skipped: 0,
        }
    }

    /// The file names in `DE_DIR`; only `.bin` files are read, in byte order, the first package of a monster kept.
    pub fn with_de_packages(mut self, names: impl IntoIterator<Item = String>) -> Self {
        self.de_files = names.into_iter().filter(|n| n.ends_with(".bin")).collect();
        self.de_files.sort();
        self.de_files.dedup();
        self
    }

    /// The module Definitive Edition's code runs from, copied, and the address it is mapped at.
    pub fn with_de_image(mut self, base: u32, bytes: Vec<u8>) -> Self {
        self.de_image = Some((base, bytes));
        self
    }

    /// Whether a Definitive Edition package was read, after the first step.
    pub fn has_de(&self) -> bool {
        !self.de.is_empty()
    }

    pub fn total(&self) -> usize {
        self.files.len()
    }

    pub fn done(&self) -> usize {
        self.next
    }

    /// Read up to `budget` quest files. Ok(true) once every file is read.
    pub fn step(&mut self, fs: &mut impl Romfs, budget: usize) -> Result<bool, Error> {
        if self.fish.is_none() {
            self.fish = Some(fish_table(fs)?);
        }
        if self.breaks.is_none() {
            let breaks = self.bui_tables(fs)?;
            self.breaks = Some(breaks);
            let mut packages = Vec::new();
            for name in core::mem::take(&mut self.de_files) {
                match de_package(fs, &format!("{DE_DIR}/{name}")) {
                    Some((monster, chunks)) => {
                        self.de.entry(monster).or_insert(chunks);
                        packages.push((name.trim_end_matches(".bin").as_bytes().to_vec(), monster));
                    }
                    None => self.skipped += 1,
                }
            }
            if let Some((base, bytes)) = self.de_image.take() {
                let quests: Vec<u32> = self.files.iter().filter_map(|n| n.get(1..8)?.parse().ok()).collect();
                self.de_scanned = crate::de_scan::scan(&bytes, base, &packages, &quests, fs);
            }
        }
        for _ in 0..budget {
            let Some(name) = self.files.get(self.next).cloned() else { break };
            self.next += 1;
            let path = format!("{QUEST_DIR}/{name}");
            match self.quest(fs, &path)? {
                Some(Some((quest, lists, facts))) => {
                    self.records.insert(quest, (lists, facts));
                }
                Some(None) => {}
                None => self.skipped += 1,
            }
        }
        Ok(self.next >= self.files.len())
    }

    /// The table bytes (layout in `quests`): records sorted by quest ID, each list sorted, then the gathering points
    /// of every map a quest gathers on, the fishing table, and the lists of every monster the quests name.
    pub fn finish(&mut self, fs: &mut impl Romfs) -> Result<Vec<u8>, Error> {
        let mut index = Vec::new();
        let mut body = Vec::new();
        let base = 24 + self.records.len() * 8;
        let mut gather_maps = BTreeSet::new();
        for (quest, (lists, f)) in &self.records {
            index.extend_from_slice(&quest.to_le_bytes());
            index.extend_from_slice(&((base + body.len()) as u32).to_le_bytes());
            quest_record::write(&mut body, lists, f);
            gather_maps.insert(f.gather_map);
        }
        let mut gathering: BTreeMap<(u8, u8), Vec<(u16, Drops)>> = BTreeMap::new();
        for map in gather_maps {
            for (name, points) in self.gather_tables(fs, map)? {
                if let Some(&(level, _)) = GATHER_FILE.iter().find(|(_, n)| *n == name.as_slice()) {
                    gathering.insert((map, level), points.clone());
                }
            }
        }
        let mut fishing: BTreeMap<(u8, u8), Vec<(u16, Drops)>> = BTreeMap::new();
        // Masks are u16; a row naming area 16 or later (none in 1.4.0, at most 13) is left out.
        for f in self.fish.iter().flatten().filter(|f| f.area < 16) {
            let list = drops(FISH_ITEMS.into_iter().zip(f.rates));
            if !list.is_empty() {
                fishing.entry((f.map, f.level)).or_default().push((1 << f.area, list));
            }
        }
        let tables = |out: &mut Vec<u8>, tables: &BTreeMap<(u8, u8), Vec<(u16, Drops)>>| {
            out.extend_from_slice(&(tables.len() as u32).to_le_bytes());
            for ((map, level), lists) in tables {
                out.extend_from_slice(&[*map, *level]);
                out.extend_from_slice(&(lists.len() as u16).to_le_bytes());
                lists.iter().for_each(|(areas, list)| write_list(out, *areas, list));
            }
        };
        let mut sections = Vec::from(SECRET_AREA);
        tables(&mut sections, &gathering);
        let fish_at = base + body.len() + sections.len();
        tables(&mut sections, &fishing);
        let monsters_at = base + body.len() + sections.len();
        let monsters = self.monsters.iter().filter(|(_, lists)| !lists.is_empty());
        sections.extend_from_slice(&(monsters.clone().count() as u32).to_le_bytes());
        for ((monster, rank, level), lists) in monsters {
            sections.extend_from_slice(&monster.to_le_bytes());
            // At most 21 carve slots, 18 codes or one crystal group.
            sections.extend_from_slice(&[*rank, *level, lists.len() as u8]);
            lists.iter().for_each(|(how, list)| write_list(&mut sections, *how, list));
        }
        let mut out = Vec::from(&MAGIC[..]);
        let gather_at = base + body.len();
        for word in [VERSION, self.records.len() as u32, gather_at as u32, fish_at as u32, monsters_at as u32] {
            out.extend_from_slice(&word.to_le_bytes());
        }
        out.extend_from_slice(&index);
        out.extend_from_slice(&body);
        out.extend_from_slice(&sections);
        Ok(out)
    }

    /// The items of one monster's lists, which are kept for `finish`.
    fn monster_items(&mut self, fs: &mut impl Romfs, key: Key) -> Result<impl Iterator<Item = u16> + '_, Error> {
        if !self.monsters.contains_key(&key) {
            let lists = self.monster_lists(fs, key)?;
            self.monsters.insert(key, lists);
        }
        Ok(self.monsters[&key].iter().flat_map(|(_, list)| list).map(|(item, _)| *item))
    }

    /// None: unreadable (skipped). Some(None): not a quest (no quest data or no link entry).
    #[allow(clippy::type_complexity)]
    fn quest(&mut self, fs: &mut impl Romfs, path: &str) -> Result<Option<Option<(u32, Items, Facts)>>, Error> {
        let found = match entries(fs, path, &[TYPE_MIB, TYPE_LINK, TYPE_REM, TYPE_ESL])? {
            Read::Entries(found) => found,
            Read::Absent | Read::Malformed => return Ok(None),
        };
        let (Some(data), Some(link)) =
            (found.iter().find(|e| e.kind == TYPE_MIB), found.iter().find(|e| e.kind == TYPE_LINK))
        else {
            return Ok(Some(None));
        };
        let Some(mut m) = mib(&data.data) else { return Ok(None) };
        let (mut gather_map, mut fish_areas) = (quest_record::data_stage(m.map), None);
        if let Some(s) = &self.de_scanned {
            s.add_guests(m.quest, &mut m.monsters, &mut m.intruders);
        }
        let entry = match &self.de_scanned {
            Some(s) => s.quests.get(&m.quest).cloned(),
            None => crate::definitive_edition::quest(m.quest).map(|(swaps, alias)| (swaps.to_vec(), alias)),
        };
        if let Some((swaps, alias)) = entry
            && swaps.iter().all(|(stand, _)| m.monsters.contains(stand))
        {
            // The mod swaps each stand-in boss for its monster at spawn, and on the alias stage loads its area.
            for monster in m.monsters.iter_mut() {
                if let Some(&(_, real)) = swaps.iter().find(|(stand, _)| stand == monster) {
                    *monster = real;
                }
            }
            if let Some((stage, folder)) = alias
                && stage == m.map
                && fs.read(&format!("{MAP_DIR}/m{folder:02}.arc"), 0, &mut [0; 4])
            {
                gather_map = folder;
                fish_areas = Some(self.fishing_spots(fs, folder)?);
            }
        }
        if let Some(s) = &self.de_scanned {
            s.upgrade(m.quest, &mut m.monsters);
        }
        let mut names: BTreeMap<&str, &[u8]> = BTreeMap::new();
        for (i, slot) in LINK.iter().enumerate() {
            let at = 8 + i * 20 + 4;
            let Some(name) = link.data.get(at..at + 16) else { return Ok(None) };
            names.insert(slot, until_nul(name));
        }
        // Later entries of one name replace earlier ones, as a dict does.
        let mut rems: BTreeMap<&[u8], &[u8]> = BTreeMap::new();
        for e in found.iter().filter(|e| e.kind == TYPE_REM) {
            let base = e.name.rsplit(|&b| b == b'\\').next().unwrap_or(&e.name);
            rems.insert(base, &e.data);
        }
        let Some(rewards) = quest_record::rewards(&rems, &names) else { return Ok(None) };
        let mut lists: Items = Default::default();
        let mut frenzy = [false; 5];
        let mut limited: BTreeMap<u16, u8> = BTreeMap::new();
        for (slot, &monster) in m.monsters.iter().enumerate() {
            if monster == 0 {
                continue;
            }
            let level = if deviant(monster) { m.levels[slot] } else { 0 };
            let mut items: Vec<u16> = self.monster_items(fs, (monster, m.hagi, level))?.collect();
            let scanned = self.de_scanned.as_ref();
            let crystals = scanned.map_or(&[][..], |s| s.frenzy.crystals(m.quest, slot, monster, m.hagi));
            if !crystals.is_empty() {
                frenzy[slot] = true;
                items.extend(crystals.iter().map(|(item, _)| item));
                self.monsters.insert((monster, m.hagi, CRYSTAL_LEVEL), vec![(FRENZY, crystals.to_vec())]);
            }
            if m.intruders.intruder(slot) {
                let limit = m.intruders.limits[slot];
                for &item in &items {
                    limited.entry(item).and_modify(|least| *least = limit.min(*least)).or_insert(limit);
                }
                lists[LARGE_CHANCE].extend(items);
            } else {
                lists[LARGE_MONSTER].extend(items);
            }
        }
        limited.retain(|_, limit| *limit != 0);
        let gathered = self.gather(fs, gather_map, m.pick)?;
        // A few arena quests' sets name areas their map does not have, where nothing spawns.
        let on_map = self.areas.get(&gather_map).map_or(u16::MAX, |&n| ((1u32 << n) - 1) as u16);
        let mut small: BTreeMap<u16, u16> = BTreeMap::new();
        for e in found.iter().filter(|e| e.kind == TYPE_ESL) {
            let d = &e.data;
            for k in 0..14 {
                let Some(offset) = u32_at(d, 8 + k * 4).map(|o| o as usize) else { return Ok(None) };
                if offset == 0 || d.get(offset..offset + 4) != Some(b"ESD\0") {
                    continue;
                }
                let Some(count) = u16_at(d, offset + 8) else { return Ok(None) };
                for i in 0..count as usize {
                    let at = offset + 10 + i * 36;
                    let (Some(member), Some(&area)) = (u16_at(d, at), d.get(at + 5)) else { return Ok(None) };
                    if member >> 8 == 0x10 {
                        *small.entry(member).or_default() |= 1u16.checked_shl(area as u32).unwrap_or(0) & on_map;
                    }
                }
            }
        }
        for &member in small.keys() {
            lists[3].extend(self.monster_items(fs, (member, m.hagi, 0))?);
        }
        let mut open = u16::MAX;
        let secret = SECRET_AREA[(m.map % 100 % 28) as usize];
        if gather_map == quest_record::data_stage(m.map) && secret != 255 {
            open &= !(1 << secret);
        }
        for (item, areas) in gathered {
            // main+0x3ad988: only a random start can begin in the secret area, and nothing else enters it.
            if areas == 0 || areas & open != 0 {
                lists[5].insert(item);
            } else if m.start == RANDOM_START {
                lists[SECRET_GATHERING].insert(item);
            }
        }
        lists[6] = self
            .fish
            .iter()
            .flatten()
            .filter(|f| {
                f.map == quest_record::data_stage(m.map)
                    && f.level == m.fish
                    && fish_areas.as_ref().is_none_or(|a: &BTreeSet<u8>| a.contains(&f.area))
            })
            .flat_map(|Fish { rates, .. }| {
                rates.iter().enumerate().filter(|(_, v)| **v != 0).map(|(i, _)| FISH_ITEMS[i])
            })
            .collect();
        let facts = Facts {
            map: m.map,
            gather_map,
            hagi: m.hagi,
            pick: m.pick,
            fish: m.fish,
            start: m.start,
            monsters: m.monsters,
            intruders: m.intruders,
            limited,
            levels: m.levels,
            frenzy,
            gather_areas: open,
            fish_areas: fish_areas.map_or(u16::MAX, |areas| areas.iter().fold(0, |mask, a| mask | 1u16 << a)),
            small,
            rewards,
        };
        Ok(Some(Some((m.quest, lists, facts))))
    }
}
