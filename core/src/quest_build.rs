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

/// The game's files, read-only.
pub trait Romfs {
    /// Fill all of `out` from `path` at `offset`. False when the file is absent or shorter.
    fn read(&mut self, path: &str, offset: u32, out: &mut [u8]) -> bool;
    /// Unpack one zlib stream into exactly `out`. False on any other outcome.
    fn inflate(&mut self, packed: &[u8], out: &mut [u8]) -> bool;
    /// Unpack the `packed` bytes at `offset` of `path`, `unpacked` bytes in all, handing each piece to `sink` with
    /// its offset in the unpacked data; `sink` returning false stops it. For an entry too large to hold whole.
    /// The default holds it whole, which host tools can afford; the game's reader streams.
    fn inflate_each(
        &mut self,
        path: &str,
        offset: u32,
        packed: usize,
        unpacked: usize,
        sink: &mut dyn FnMut(usize, &[u8]) -> bool,
    ) -> bool {
        let mut input = alloc::vec![0u8; packed];
        let mut out = alloc::vec![0u8; unpacked];
        self.read(path, offset, &mut input) && self.inflate(&input, &mut out) && sink(0, &out)
    }
}

/// Why a build stopped. The table stays unbuilt; nothing partial is published.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// `loc/arc/quest.arc` or its fishing table is absent or not the known layout.
    QuestList,
    /// A zlib stream did not unpack to its recorded size.
    Inflate,
}

impl Error {
    pub const fn message(self) -> &'static str {
        match self {
            Error::QuestList => "the game's quest list file has no readable fishing table",
            Error::Inflate => "a game file did not unpack",
        }
    }
}

/// `q*.arc`, as the generator's `glob('q*.arc')` picks quest files.
pub fn quest_file(name: &str) -> bool {
    name.len() >= 5 && name.starts_with('q') && name.ends_with(".arc")
}

struct Entry {
    name: Vec<u8>,
    kind: u32,
    data: Vec<u8>,
}

enum Read {
    Absent,
    /// Not an ARC 17 file, or an entry past the file: the generator stops on these.
    Malformed,
    Entries(Vec<Entry>),
}

pub fn u16_at(d: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(at..at + 2)?.try_into().ok()?))
}
pub fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}
fn until_nul(bytes: &[u8]) -> &[u8] {
    bytes.split(|&b| b == 0).next().unwrap_or(&[])
}

/// One ARC table record: its name, type, and where its zlib stream lies.
pub struct ArcRecord {
    pub name: Vec<u8>,
    pub kind: u32,
    pub(crate) size: usize,
    pub(crate) unpacked: usize,
    pub(crate) offset: u32,
}

pub enum ArcTable {
    Absent,
    /// Not an ARC 17 file, or a table past the file.
    Malformed,
    Records(Vec<ArcRecord>),
}

/// The ARC table alone, so a large archive costs only its 80 bytes per entry.
pub fn arc_table(fs: &mut impl Romfs, path: &str) -> ArcTable {
    let mut head = [0u8; 12];
    if !fs.read(path, 0, &mut head) {
        return ArcTable::Absent;
    }
    if &head[..4] != b"ARC\0" || u16_at(&head, 4) != Some(17) {
        return ArcTable::Malformed;
    }
    let count = u16_at(&head, 6).unwrap_or(0) as usize;
    let mut table = vec![0u8; count * ENTRY];
    if !fs.read(path, 12, &mut table) {
        return ArcTable::Malformed;
    }
    ArcTable::Records(
        table
            .chunks_exact(ENTRY)
            .map(|r| ArcRecord {
                name: until_nul(&r[..64]).to_vec(),
                kind: u32_at(r, 64).unwrap_or(0),
                size: u32_at(r, 68).unwrap_or(0) as usize,
                unpacked: (u32_at(r, 72).unwrap_or(0) & 0x1fff_ffff) as usize,
                offset: u32_at(r, 76).unwrap_or(0),
            })
            .collect(),
    )
}

/// One record's bytes, unpacked. Ok(None) when it lies past the file or is implausibly large.
pub fn arc_unpack(fs: &mut impl Romfs, path: &str, record: &ArcRecord) -> Result<Option<Vec<u8>>, Error> {
    if record.size > ENTRY_MAX || record.unpacked > ENTRY_MAX {
        return Ok(None);
    }
    let mut packed = vec![0u8; record.size];
    if !fs.read(path, record.offset, &mut packed) {
        return Ok(None);
    }
    let mut data = vec![0u8; record.unpacked];
    if !fs.inflate(&packed, &mut data) {
        return Err(Error::Inflate);
    }
    Ok(Some(data))
}

/// The ARC table and only the wanted entries, so a large archive stays cheap.
fn entries(fs: &mut impl Romfs, path: &str, wanted: &[u32]) -> Result<Read, Error> {
    let records = match arc_table(fs, path) {
        ArcTable::Absent => return Ok(Read::Absent),
        ArcTable::Malformed => return Ok(Read::Malformed),
        ArcTable::Records(records) => records,
    };
    let mut out = Vec::new();
    for record in records.into_iter().filter(|r| wanted.contains(&r.kind)) {
        let Some(data) = arc_unpack(fs, path, &record)? else { return Ok(Read::Malformed) };
        out.push(Entry { name: record.name, kind: record.kind, data });
    }
    Ok(Read::Entries(out))
}

struct Mib {
    quest: u32,
    map: u8,
    hagi: u8,
    pick: u8,
    fish: u8,
    start: u8,
    monsters: [u16; 5],
    intruder: [bool; 5],
}

/// The quest file's fixed head; offsets as `generate_quests.py` `mib` reads them.
fn mib(d: &[u8]) -> Option<Mib> {
    let quest = u32_at(d, 12)?;
    let map = *d.get(20)?;
    let (hagi, pick, fish) = (*d.get(46)?, *d.get(47)?, *d.get(48)?);
    // mStartType, runtime +17 (main+0x3ad988 reads it).
    let start = *d.get(21)?;
    let mut monsters = [0u16; 5];
    for (k, m) in monsters.iter_mut().enumerate() {
        *m = u16_at(d, 100 + 13 * k)?;
    }
    // Zako tables, EmSet, BossRush and Appear records end at 165 + 39; then mStrayRand,
    // mStrayStartTime, mStrayStartRand, mStrayLimit_3..5 and mStrayRand_3..5.
    let stray = d.get(204..213)?;
    let mut intruder = [false; 5];
    for k in 0..3 {
        // Slots 3..5 form a pool main+0x3ab588 weights by mStrayRand_3..5; main+0x3aca9c lets an
        // intruder come when rand % 100 < mStrayRand. A pool of one at 100 and 100 always comes.
        let (rand, chance) = (stray[0], stray[6 + k]);
        intruder[2 + k] = rand > 0 && chance > 0 && !(rand == 100 && chance == 100);
    }
    Some(Mib { quest, map, hagi, pick, fish, start, monsters, intruder })
}

/// Item -> area mask, or item -> origin bits.
type Masks = BTreeMap<u16, u16>;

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
            for name in core::mem::take(&mut self.de_files) {
                match de_package(fs, &format!("{DE_DIR}/{name}")) {
                    Some((monster, chunks)) => {
                        self.de.entry(monster).or_insert(chunks);
                    }
                    None => self.skipped += 1,
                }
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
        if let Some((swaps, alias)) = crate::definitive_edition::quest(m.quest)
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
        for (&monster, &intruder) in m.monsters.iter().zip(&m.intruder) {
            if monster == 0 {
                continue;
            }
            let name = format!("em{:03}_{:02}", monster & 0xff, monster >> 8);
            let mut items = self.carve(fs, &name, m.hagi)?;
            if let Some(more) = self.breaks_table(monster, m.hagi) {
                items.extend(more.keys());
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

/// One MH4P package's monster and `BUI` chunks by tag byte (`BUI0`..`BUI9`, `BUI `): magic, u16, u16 chunk count,
/// name, u32 monster at 0x1c, then {char[4] tag, u32 offset, u32 size} chunks from 0x20. None: not a package.
fn de_package(fs: &mut impl Romfs, path: &str) -> Option<(u16, BTreeMap<u8, Masks>)> {
    let mut head = [0u8; 0x20];
    if !fs.read(path, 0, &mut head) || &head[..4] != b"MH4P" {
        return None;
    }
    let count = u16_at(&head, 6)? as usize;
    let monster = u16::try_from(u32_at(&head, 0x1c)?).ok()?;
    let mut table = vec![0u8; count * 12];
    if !fs.read(path, 0x20, &mut table) {
        return None;
    }
    let mut chunks = BTreeMap::new();
    for c in table.chunks_exact(12) {
        let (offset, size) = (u32_at(c, 4)?, u32_at(c, 8)? as usize);
        if &c[..3] != b"BUI" || size > ENTRY_MAX || chunks.contains_key(&c[3]) {
            continue;
        }
        let mut data = vec![0u8; size];
        if fs.read(path, offset, &mut data)
            && let Some(record) = de_bui_chunk(monster, &data)
        {
            chunks.insert(c[3], bui_record(&record));
        }
    }
    Some((monster, chunks))
}

/// One MH4P `BUI` chunk as the game's 462-byte rBui record, as DE's lookup builds it: u32 sections (at most 18),
/// u32 records (at most 106), u8 codes[n], u8 counts[n], padding to 4 bytes, then the records; anything else is
/// refused.
fn de_bui_chunk(monster: u16, c: &[u8]) -> Option<Vec<u8>> {
    let (sections, records) = (u32_at(c, 0)? as usize, u32_at(c, 4)? as usize);
    if sections > 18 || records > 106 {
        return None;
    }
    let head = 8 + ((2 * sections + 3) & !3);
    let data = c.get(head..head + records * 4)?;
    let mut r = vec![0u8; BUI_RECORD];
    r[..2].copy_from_slice(&monster.to_le_bytes());
    for j in 0..sections {
        r[2 + j * 2] = *c.get(8 + j)?;
        r[3 + j * 2] = *c.get(8 + sections + j)?;
    }
    r[38..38 + data.len()].copy_from_slice(data);
    Some(r)
}

fn merge(into: &mut Masks, from: &Masks) {
    for (item, bits) in from {
        *into.entry(*item).or_default() |= bits;
    }
}

/// u16 count, then {u16 item, u16 value} sorted by item.
fn pairs(out: &mut Vec<u8>, masks: &Masks) {
    out.extend_from_slice(&(masks.len() as u16).to_le_bytes());
    for (item, value) in masks {
        out.extend_from_slice(&item.to_le_bytes());
        out.extend_from_slice(&value.to_le_bytes());
    }
}

/// Carve table slot -> origin: 1..3 body, 4..6 tail, 7..9 another severed part (carve point types 0..2 plus the
/// Hyper shift, `main+0xaba9c`), 10..15 dropped (`main+0xac0ec`), 16..21 shed in the fight (`main+0xabe08`).
const fn slot_origin(slot: usize) -> u16 {
    match slot {
        1..=3 => BODY,
        4..=6 => TAIL,
        7..=9 => SEVERED,
        10..=15 => DROP,
        16..=21 => SHED,
        _ => 0,
    }
}

/// Item -> origin bits of one `hagi_sN`: each slot of `mIndexTable` (+4, 22 bytes) starts a list in the 80
/// entries at +26 that runs to rate 255.
fn hagi_origins(d: &[u8]) -> Masks {
    let mut items = Masks::new();
    for slot in 0..22 {
        let (Some(&start), bit) = (d.get(4 + slot), slot_origin(slot)) else { break };
        if start == 255 || bit == 0 {
            continue;
        }
        for k in start as usize..80 {
            let (Some(&rate), Some(item)) = (d.get(26 + k * 4), u16_at(d, 26 + k * 4 + 2)) else { break };
            if rate == 255 {
                break;
            }
            if rate != 0 && item != 0 {
                *items.entry(item).or_default() |= bit;
            }
        }
    }
    items
}

/// A pop list's two point lists (each point's item set): {u32 offset, u32 count} tables at 0x24 and 0x24 + size of
/// the first, each point's draws {u8 rate, u8, u16 item} ending at rate 255.
fn pop_points(d: &[u8]) -> Option<[Vec<BTreeSet<u16>>; 2]> {
    let (c1, s1, c2) = (u32_at(d, 0x10)? as usize, u32_at(d, 0x14)? as usize, u32_at(d, 0x1c)? as usize);
    let mut out: [Vec<BTreeSet<u16>>; 2] = Default::default();
    for (n, (base, count)) in [(0x24usize, c1), (0x24usize.checked_add(s1)?, c2)].into_iter().enumerate() {
        for i in 0..count {
            let (o, c) = (u32_at(d, base + i * 8)? as usize, u32_at(d, base + i * 8 + 4)? as usize);
            let mut items = BTreeSet::new();
            for e in 0..c {
                let at = base.checked_add(o)?.checked_add(e * 4)?;
                let rate = *d.get(at)?;
                let item = u16_at(d, at + 2)?;
                if rate == 255 {
                    break;
                }
                if item != 0 {
                    items.insert(item);
                }
            }
            out[n].push(items);
        }
    }
    Some(out)
}

/// `rItemPopSet`: per area, the first list's points (section 1, byte 0 of each 36-byte record) and the second list's
/// points with weight above 0 (section 3, 6-byte entries {weight, point, ...}), as `main+0x31a5a0` and `main+0x31ad2c`
/// read them. Head 0x34 bytes (area count at 8); sections at 0x34, 0x34 + word 7 and 0x34 + word 10.
fn pop_areas(d: &[u8]) -> Option<Vec<[BTreeSet<u8>; 2]>> {
    let areas = u32_at(d, 8)? as usize;
    let s3 = 0x34 + u32_at(d, 40)? as usize;
    let mut out = Vec::new();
    for a in 0..areas.min(16) {
        let (o, c) = (u32_at(d, 0x34 + a * 8)? as usize, u32_at(d, 0x34 + a * 8 + 4)? as usize);
        let mut first = BTreeSet::new();
        for i in 0..c {
            first.insert(*d.get(0x34 + o + i * 36)?);
        }
        let (o3, c3) = (u32_at(d, s3 + a * 8)? as usize, u32_at(d, s3 + a * 8 + 4)? as usize);
        let mut second = BTreeSet::new();
        for i in 0..c3 {
            let (off, m) = (u32_at(d, s3 + o3 + i * 8)? as usize, u32_at(d, s3 + o3 + i * 8 + 4)? as usize);
            for k in 0..m {
                if *d.get(s3 + off + k * 6)? != 0 {
                    second.insert(*d.get(s3 + off + k * 6 + 1)?);
                }
            }
        }
        out.push([first, second]);
    }
    Some(out)
}

/// One `rBui` record's item -> origin bits: u16 `mEmType`, 18 pairs {u8 code, u8 count}, 106 {u8 rate, u8 num,
/// u16 item}. Code 10..12 is capture, 20..62 a break of part code / 10 - 1, the Hyper value added on top (writer
/// `main+0x3a6f54`). A section starts after every earlier pair's count + 1 and rolls until rate 255, as the lookup
/// `main+0x354484` and the roll in `main+0x3828e8` read it; only the first pair of a code is reached.
pub fn bui_record(r: &[u8]) -> Masks {
    let mut items = Masks::new();
    let mut seen = BTreeSet::new();
    let mut position = 0usize;
    for j in 0..18 {
        let (code, count) = (r[2 + j * 2], r[3 + j * 2] as usize);
        if code != 0 && position < 106 && seen.insert(code) {
            let bit = if code < 20 { CAPTURE } else { BREAK << (code / 10 - 2).min(4) };
            for k in position..106 {
                let at = 38 + k * 4;
                let (rate, item) = (r[at], u16::from_le_bytes([r[at + 2], r[at + 3]]));
                if rate == 255 {
                    break;
                }
                if rate != 0 && item != 0 {
                    *items.entry(item).or_default() |= bit;
                }
            }
        }
        position += count + 1;
        if position >= 106 {
            break;
        }
    }
    items
}

/// One fishing table row: the map and area it fishes in, its level and 20 rates.
struct Fish {
    map: u8,
    area: u8,
    level: u8,
    rates: [u8; 20],
}

/// `loc/arc/quest.arc`'s fishing table: f32, u32 count, count 24-byte rows {u8 map, u8 area, u8 kind,
/// u8 level, 20 rates}; a rate above 0 gives fish item `FISH_ITEMS[index]`.
fn fish_table(fs: &mut impl Romfs) -> Result<Vec<Fish>, Error> {
    let Read::Entries(found) = entries(fs, QUEST_LIST, &[TYPE_FISH])? else { return Err(Error::QuestList) };
    let fish = found.first().ok_or(Error::QuestList)?;
    let d = &fish.data;
    let count = u32_at(d, 4).ok_or(Error::QuestList)? as usize;
    if d.len() != 8 + count * 24 {
        return Err(Error::QuestList);
    }
    Ok(d[8..]
        .chunks_exact(24)
        .map(|r| Fish { map: r[0], area: r[1], level: r[3], rates: r[4..24].try_into().unwrap() })
        .collect())
}

/// FNV-1a 64 over what decides the table: the builder's format and each listed file's
/// directory, name and size, in a fixed order whatever order the listing came in.
pub struct Fingerprint(u64);

impl Default for Fingerprint {
    fn default() -> Self {
        let mut f = Fingerprint(0xcbf2_9ce4_8422_2325);
        f.bytes(MAGIC);
        f.bytes(&VERSION.to_le_bytes());
        f.bytes(&CACHE_VERSION.to_le_bytes());
        f
    }
}

impl Fingerprint {
    pub fn bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 ^= b as u64;
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    /// One directory's files as (name, size); sorted here.
    pub fn directory(&mut self, dir: &str, files: &mut [(String, u64)]) {
        files.sort();
        self.bytes(dir.as_bytes());
        self.bytes(&(files.len() as u64).to_le_bytes());
        for (name, size) in files.iter() {
            self.bytes(name.as_bytes());
            self.bytes(&[0]);
            self.bytes(&size.to_le_bytes());
        }
    }
    pub fn file(&mut self, path: &str, size: u64) {
        self.bytes(path.as_bytes());
        self.bytes(&[0]);
        self.bytes(&size.to_le_bytes());
    }
    pub fn value(&self) -> u64 {
        self.0
    }
}

/// The saved table: `WLQC`, u32 version, u64 fingerprint, u32 table length, then the table. The version is part of the
/// fingerprint and names the build rules, so a table saved under other rules is built again: 2 the Definitive Edition
/// stand-ins and areas (`definitive_edition`), 3 captures and part breaks (`RESULT_LIST`), 4 the version 3 table
/// (secret
/// areas, origins), 5 `FISH_ITEMS`, 6 reward percents, 7 and 9 Definitive Edition 3.0.0 and 3.1.0, 8 `data_stage`.
pub const CACHE_MAGIC: &[u8; 4] = b"WLQC";
pub const CACHE_VERSION: u32 = 9;
const CACHE_HEAD: usize = 20;

pub fn cache_bytes(fingerprint: u64, table: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(CACHE_HEAD + table.len());
    out.extend_from_slice(CACHE_MAGIC);
    out.extend_from_slice(&CACHE_VERSION.to_le_bytes());
    out.extend_from_slice(&fingerprint.to_le_bytes());
    out.extend_from_slice(&(table.len() as u32).to_le_bytes());
    out.extend_from_slice(table);
    out
}

/// The table inside a saved file, only for this fingerprint and with its whole length present.
pub fn cache_table(bytes: &[u8], fingerprint: u64) -> Option<&[u8]> {
    if bytes.get(..4)? != CACHE_MAGIC || u32_at(bytes, 4)? != CACHE_VERSION {
        return None;
    }
    let saved = u64::from_le_bytes(bytes.get(8..16)?.try_into().ok()?);
    let len = u32_at(bytes, 16)? as usize;
    (saved == fingerprint && bytes.len() == CACHE_HEAD + len).then(|| &bytes[CACHE_HEAD..])
}
