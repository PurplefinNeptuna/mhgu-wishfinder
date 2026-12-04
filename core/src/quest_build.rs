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
use crate::quest_record::{self, Facts, Lists};
use crate::quests::{MAGIC, SECRET_GATHERING, VERSION};
use alloc::{
    collections::{BTreeMap, BTreeSet},
    format,
    string::String,
    vec,
    vec::Vec,
};

mod cache;
mod files;
mod masks;
pub use cache::*;
pub use files::*;
pub use masks::*;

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
/// Material origin bits. Carve table slots (readers `main+0xaba9c`, `0xac0ec`, `0xabe08`) and bui codes
/// (writer `main+0x3a6f54`); a break of part n (1..5) is `BREAK << (n - 1)`.
pub const BODY: u16 = 1;
pub const TAIL: u16 = 2;
pub const SEVERED: u16 = 4;
pub const DROP: u16 = 8;
pub const SHED: u16 = 16;
pub const CAPTURE: u16 = 32;
pub const BREAK: u16 = 64;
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

/// The quest's own monster carve tables by rank digit, from `em*.arc` / `ems*.arc`: item -> origin bits.
type Carves = BTreeMap<u8, Masks>;
/// Capture and part break items by `bui_s` digit, then by `mEmType`: item -> origin bits.
type Breaks = BTreeMap<u8, BTreeMap<u16, Masks>>;
/// A map's pop lists by the entry name's last `_` part: items and item -> area mask.
type Gathering = Vec<(Vec<u8>, BTreeSet<u16>, Masks)>;

pub struct Builder {
    files: Vec<String>,
    next: usize,
    fish: Option<Vec<Fish>>,
    breaks: Option<Breaks>,
    /// `DE_DIR` file names to read, and per monster its packages' `BUI` chunks by tag byte.
    de_files: Vec<String>,
    de: BTreeMap<u16, BTreeMap<u8, Masks>>,
    /// A copy of the module Definitive Edition's code runs from and its base, until the first step scans it.
    de_image: Option<(u32, Vec<u8>)>,
    /// Its quest table as `de_scan` read it; None keeps `definitive_edition::QUESTS`.
    pub de_scanned: Option<crate::de_scan::Scanned>,
    carves: BTreeMap<String, Carves>,
    gathering: BTreeMap<u8, Gathering>,
    spots: BTreeMap<u8, BTreeSet<u8>>,
    records: BTreeMap<u32, (Lists, Facts)>,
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

    /// The table bytes (layout in `quests`): records sorted by quest ID, each list sorted, then the gathering
    /// areas of every map a quest gathers on, the fishing areas, and each quest monster's material origins.
    pub fn finish(&mut self, fs: &mut impl Romfs) -> Result<Vec<u8>, Error> {
        let mut index = Vec::new();
        let mut body = Vec::new();
        let base = 24 + self.records.len() * 8;
        let mut monsters = BTreeSet::new();
        let mut gather_maps = BTreeSet::new();
        for (quest, (lists, f)) in &self.records {
            index.extend_from_slice(&quest.to_le_bytes());
            index.extend_from_slice(&((base + body.len()) as u32).to_le_bytes());
            quest_record::write(&mut body, lists, f);
            monsters.extend(f.monsters.iter().copied().filter(|&m| m != 0));
            monsters.extend(f.small.iter().copied());
            gather_maps.insert(f.gather_map);
        }
        let mut sections = Vec::from(SECRET_AREA);
        let mut gathering: Vec<((u8, u8), Masks)> = Vec::new();
        for map in gather_maps {
            for (name, _, masks) in self.gather_tables(fs, map)? {
                if let Some(&(level, _)) = GATHER_FILE.iter().find(|(_, n)| *n == name.as_slice()) {
                    gathering.push(((map, level), masks.clone()));
                }
            }
        }
        gathering.sort_by_key(|(k, _)| *k);
        let tables = |out: &mut Vec<u8>, list: &[((u8, u8), Masks)]| {
            out.extend_from_slice(&(list.len() as u32).to_le_bytes());
            for ((a, b), masks) in list {
                out.extend_from_slice(&[*a, *b]);
                pairs(out, masks);
            }
        };
        tables(&mut sections, &gathering);
        let fish_at = base + body.len() + sections.len();
        let mut fishing: BTreeMap<(u8, u8), Masks> = BTreeMap::new();
        for f in self.fish.iter().flatten() {
            for (i, rate) in f.rates.iter().enumerate() {
                // Masks are u16; a row naming area 16 or later (none in 1.4.0, at most 13) is left out.
                if *rate != 0 && f.area < 16 {
                    *fishing.entry((f.map, f.level)).or_default().entry(FISH_ITEMS[i]).or_default() |= 1 << f.area;
                }
            }
        }
        tables(&mut sections, &fishing.into_iter().collect::<Vec<_>>());
        let origin_at = base + body.len() + sections.len();
        let mut origins: Vec<((u16, u8), Masks)> = Vec::new();
        for monster in monsters {
            for (rank, items) in self.origins(fs, monster)? {
                if !items.is_empty() {
                    origins.push(((monster, rank), items));
                }
            }
        }
        sections.extend_from_slice(&(origins.len() as u32).to_le_bytes());
        for ((monster, rank), items) in &origins {
            sections.extend_from_slice(&monster.to_le_bytes());
            sections.push(*rank);
            pairs(&mut sections, items);
        }
        let mut out = Vec::from(&MAGIC[..]);
        for word in [VERSION, self.records.len() as u32, (base + body.len()) as u32, fish_at as u32, origin_at as u32] {
            out.extend_from_slice(&word.to_le_bytes());
        }
        out.extend_from_slice(&index);
        out.extend_from_slice(&body);
        out.extend_from_slice(&sections);
        Ok(out)
    }

    /// Every rank's item -> origin bits of one quest monster: its carve file and its bui records.
    fn origins(&mut self, fs: &mut impl Romfs, monster: u16) -> Result<BTreeMap<u8, Masks>, Error> {
        let name = if monster >> 8 == 0x10 {
            format!("ems{:03}_00", monster & 0xff)
        } else {
            format!("em{:03}_{:02}", monster & 0xff, monster >> 8)
        };
        self.carve(fs, &name, 0)?;
        let mut out: BTreeMap<u8, Masks> = BTreeMap::new();
        for (rank, items) in &self.carves[&name] {
            merge(out.entry(*rank).or_default(), items);
        }
        let ranks: Vec<u8> = self.breaks.iter().flatten().map(|(rank, _)| *rank).collect();
        for rank in ranks {
            if let Some(items) = self.breaks_table(monster, rank) {
                merge(out.entry(rank).or_default(), &items.clone());
            }
        }
        Ok(out)
    }

    /// A quest monster's captures and breaks at mHagiLv `level`. A Definitive Edition package answers first, as its
    /// hook on `main+0x3a3874` does (subsdk1 +0x72bc): the chunk `BUI<level>` (a space past 9), else `BUI `; then
    /// the game's `bui_s<level>` record of the monster's `mEmType`.
    fn breaks_table(&self, monster: u16, level: u8) -> Option<&Masks> {
        if let Some(chunks) = self.de.get(&monster) {
            let tag = if level < 10 { b'0' + level } else { b' ' };
            if let Some(items) = chunks.get(&tag).or_else(|| chunks.get(&b' ')) {
                return Some(items);
            }
        }
        self.breaks.as_ref()?.get(&level)?.get(&monster)
    }

    /// None: unreadable (skipped). Some(None): not a quest (no quest data or no link entry).
    #[allow(clippy::type_complexity)]
    fn quest(&mut self, fs: &mut impl Romfs, path: &str) -> Result<Option<Option<(u32, Lists, Facts)>>, Error> {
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
            s.add_guests(m.quest, &mut m.monsters, &mut m.intruder);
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
        let mut lists: Lists = Default::default();
        for (slot, (&monster, &intruder)) in m.monsters.iter().zip(&m.intruder).enumerate() {
            if monster == 0 {
                continue;
            }
            let name = format!("em{:03}_{:02}", monster & 0xff, monster >> 8);
            let mut items = self.carve(fs, &name, m.hagi)?;
            if let Some(more) = self.breaks_table(monster, m.hagi) {
                items.extend(more.keys());
            }
            if let Some(s) = &self.de_scanned {
                items.extend(s.frenzy.crystals(m.quest, slot, monster, m.hagi));
            }
            lists[if intruder { 4 } else { 2 }].extend(items);
        }
        let mut small = Vec::new();
        for e in found.iter().filter(|e| e.kind == TYPE_ESL) {
            let d = &e.data;
            for k in 0..14 {
                let Some(offset) = u32_at(d, 8 + k * 4).map(|o| o as usize) else { return Ok(None) };
                if offset == 0 || d.get(offset..offset + 4) != Some(b"ESD\0") {
                    continue;
                }
                let Some(count) = u16_at(d, offset + 8) else { return Ok(None) };
                for i in 0..count as usize {
                    let Some(member) = u16_at(d, offset + 10 + i * 36) else { return Ok(None) };
                    if member >> 8 == 0x10 {
                        let name = format!("ems{:03}_00", member & 0xff);
                        let items = self.carve(fs, &name, m.hagi)?;
                        lists[3].extend(items);
                        if !small.contains(&member) {
                            small.push(member);
                        }
                    }
                }
            }
        }
        lists[5] = self.gather(fs, gather_map, m.pick)?;
        let secret = SECRET_AREA[(m.map % 100 % 28) as usize];
        if gather_map == quest_record::data_stage(m.map) && secret != 255 {
            // main+0x3ad988: only a random start can begin in the secret area, and nothing else enters it.
            let masks = self.gather_masks(fs, gather_map, m.pick)?;
            let only: BTreeSet<u16> =
                lists[5].iter().copied().filter(|i| masks.get(i) == Some(&(1 << secret))).collect();
            lists[5].retain(|i| !only.contains(i));
            if m.start == RANDOM_START {
                lists[SECRET_GATHERING] = only;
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
        small.sort();
        let facts = Facts {
            map: m.map,
            gather_map,
            hagi: m.hagi,
            pick: m.pick,
            fish: m.fish,
            start: m.start,
            monsters: m.monsters,
            intruder: m.intruder,
            small,
            rewards,
        };
        Ok(Some(Some((m.quest, lists, facts))))
    }

    fn carve(&mut self, fs: &mut impl Romfs, name: &str, level: u8) -> Result<BTreeSet<u16>, Error> {
        if !self.carves.contains_key(name) {
            let mut tables = Carves::new();
            match entries(fs, &format!("{ENEMY_DIR}/{name}.arc"), &[TYPE_HAGI])? {
                Read::Absent => {}
                Read::Malformed => self.skipped += 1,
                Read::Entries(found) => {
                    for e in found {
                        let Some(at) = e.name.windows(6).rposition(|w| w == b"hagi_s") else { continue };
                        let Some(digit) = e.name.get(at + 6).filter(|c| c.is_ascii_digit()) else {
                            self.skipped += 1;
                            continue;
                        };
                        tables.insert(digit - b'0', hagi_origins(&e.data));
                    }
                }
            }
            self.carves.insert(String::from(name), tables);
        }
        Ok(self.carves[name].get(&level).map(|t| t.keys().copied().collect()).unwrap_or_default())
    }

    /// `RESULT_LIST`'s `bui_s<N>` tables: by N, each `mEmType` to the items of its first record, as the
    /// lookup `main+0x3a3874` finds it (the file by the quest's `mHagiLv`, the record by `mEmType`).
    fn bui_tables(&mut self, fs: &mut impl Romfs) -> Result<Breaks, Error> {
        let mut tables = Breaks::new();
        match entries(fs, RESULT_LIST, &[TYPE_BUI])? {
            Read::Absent => {}
            Read::Malformed => self.skipped += 1,
            Read::Entries(found) => {
                for e in found {
                    let Some(at) = e.name.windows(5).rposition(|w| w == b"bui_s") else { continue };
                    let Some(digit) = e.name.get(at + 5).filter(|c| c.is_ascii_digit()) else {
                        self.skipped += 1;
                        continue;
                    };
                    let count = u32_at(&e.data, 4).unwrap_or(0) as usize;
                    let mut records: BTreeMap<u16, Masks> = BTreeMap::new();
                    for i in 0..count {
                        let Some(r) = e.data.get(8 + i * BUI_RECORD..8 + (i + 1) * BUI_RECORD) else { break };
                        let em = u16_at(r, 0).unwrap_or(0);
                        records.entry(em).or_insert_with(|| bui_record(r));
                    }
                    tables.insert(digit - b'0', records);
                }
            }
        }
        Ok(tables)
    }

    /// Areas of `m<folder>`'s area info that hold a fishing spot.
    fn fishing_spots(&mut self, fs: &mut impl Romfs, folder: u8) -> Result<BTreeSet<u8>, Error> {
        if !self.spots.contains_key(&folder) {
            let mut areas = BTreeSet::new();
            if let Read::Entries(found) = entries(fs, &format!("{MAP_DIR}/m{folder:02}.arc"), &[TYPE_SIS])? {
                for e in found {
                    let last = e.name.rsplit(|&b| b == b'\\').next().unwrap_or(&e.name);
                    // The area number: the first `a` followed by two digits (`m24a03d-info`).
                    let Some(area) =
                        last.windows(3).find(|w| w[0] == b'a' && w[1].is_ascii_digit() && w[2].is_ascii_digit())
                    else {
                        continue;
                    };
                    let count = u32_at(&e.data, 0x18).unwrap_or(0) as usize;
                    if (0..count)
                        .any(|i| u16_at(&e.data, 0x1c + i * 28 + 16).is_some_and(|k| FISHING_SPOTS.contains(&k)))
                    {
                        areas.insert((area[1] - b'0') * 10 + (area[2] - b'0'));
                    }
                }
            }
            self.spots.insert(folder, areas);
        }
        Ok(self.spots[&folder].clone())
    }

    /// Every pop list of `m<map>`: its items and item -> area mask. The areas come from the pop set
    /// `main+0x31a404` loads for that level: `mNNd_easy` for easy, `mNNd_tuto` for tuto, `mNNd` for the rest.
    fn gather_tables(&mut self, fs: &mut impl Romfs, map: u8) -> Result<&Gathering, Error> {
        if !self.gathering.contains_key(&map) {
            let mut tables = Gathering::new();
            match entries(fs, &format!("{MAP_DIR}/m{map:02}.arc"), &[TYPE_IPL, TYPE_SET])? {
                Read::Absent => {}
                Read::Malformed => self.skipped += 1,
                Read::Entries(found) => {
                    // Later entries of one name replace earlier ones, as a dict does.
                    let mut sets: Vec<(&[u8], &[u8])> = Vec::new();
                    for e in found.iter().filter(|e| e.kind == TYPE_SET) {
                        let last = e.name.rsplit(|&b| b == b'\\').next().unwrap_or(&e.name);
                        match sets.iter_mut().find(|(k, _)| *k == last) {
                            Some(slot) => slot.1 = &e.data,
                            None => sets.push((last, &e.data)),
                        }
                    }
                    for e in found.iter().filter(|e| e.kind == TYPE_IPL) {
                        let key = e.name.rsplit(|&b| b == b'_').next().unwrap_or(&e.name).to_vec();
                        let Some(points) = pop_points(&e.data) else {
                            self.skipped += 1;
                            continue;
                        };
                        let items: BTreeSet<u16> = points.iter().flatten().flatten().copied().collect();
                        // The set beside the list, by the list's own name: an alias map keeps the stage's names
                        // (Definitive Edition's m30 holds `stage\m24d\m24d`).
                        let last = e.name.rsplit(|&b| b == b'\\').next().unwrap_or(&e.name);
                        let base = match last.iter().rposition(|&b| b == b'_') {
                            Some(at) => &last[..at],
                            None => last,
                        };
                        let mut wanted = base.to_vec();
                        if key == b"easy" || key == b"tuto" {
                            wanted.push(b'_');
                            wanted.extend_from_slice(&key);
                        }
                        let mut masks = Masks::new();
                        if let Some((_, set)) = sets.iter().find(|(k, _)| *k == wanted.as_slice()) {
                            let Some(areas) = pop_areas(set) else {
                                self.skipped += 1;
                                continue;
                            };
                            for (area, placed) in areas.iter().enumerate() {
                                for (which, indices) in placed.iter().enumerate() {
                                    for &i in indices {
                                        for &item in points[which].get(i as usize).into_iter().flatten() {
                                            *masks.entry(item).or_default() |= 1 << area;
                                        }
                                    }
                                }
                            }
                        }
                        // A dict keeps the last entry of one key in the place of the first.
                        match tables.iter_mut().find(|(k, _, _)| *k == key) {
                            Some(slot) => (slot.1, slot.2) = (items, masks),
                            None => tables.push((key, items, masks)),
                        }
                    }
                }
            }
            self.gathering.insert(map, tables);
        }
        Ok(&self.gathering[&map])
    }

    fn gather_level(
        &mut self,
        fs: &mut impl Romfs,
        map: u8,
        pick: u8,
    ) -> Result<Option<(BTreeSet<u16>, Masks)>, Error> {
        let Some(&(_, file)) = GATHER_FILE.iter().find(|(level, _)| *level == pick) else { return Ok(None) };
        Ok(self
            .gather_tables(fs, map)?
            .iter()
            .find(|(k, _, _)| k.as_slice() == file)
            .map(|(_, i, m)| (i.clone(), m.clone())))
    }

    fn gather(&mut self, fs: &mut impl Romfs, map: u8, pick: u8) -> Result<BTreeSet<u16>, Error> {
        Ok(self.gather_level(fs, map, pick)?.map(|(items, _)| items).unwrap_or_default())
    }

    fn gather_masks(&mut self, fs: &mut impl Romfs, map: u8, pick: u8) -> Result<Masks, Error> {
        Ok(self.gather_level(fs, map, pick)?.map(|(_, masks)| masks).unwrap_or_default())
    }
}
