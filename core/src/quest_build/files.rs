//! The game's files as the quest table reads them: ARC entries, quest MIBs and the fishing table.
use super::*;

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
    /// The archive of a quest a plugin makes while the game runs, which no file holds.
    fn quest_archive(&mut self, _quest: u32) -> Option<Vec<u8>> {
        None
    }
}

/// An archive held in memory, whatever the path; `fs` unpacks its entries.
pub(super) struct Held<'a, F>(pub(super) &'a [u8], pub(super) &'a mut F);
impl<F: Romfs> Romfs for Held<'_, F> {
    fn read(&mut self, _path: &str, offset: u32, out: &mut [u8]) -> bool {
        let at = offset as usize;
        let Some(bytes) = at.checked_add(out.len()).and_then(|end| self.0.get(at..end)) else { return false };
        out.copy_from_slice(bytes);
        true
    }
    fn inflate(&mut self, packed: &[u8], out: &mut [u8]) -> bool {
        self.1.inflate(packed, out)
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

pub(super) struct Entry {
    pub(super) name: Vec<u8>,
    pub(super) kind: u32,
    pub(super) data: Vec<u8>,
}

pub(super) enum Read {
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
pub(super) fn until_nul(bytes: &[u8]) -> &[u8] {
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

/// Whether the file goes on to the end of these bytes. Asked before making room for a large entry, so a damaged size
/// cannot use up the memory.
pub(super) fn held(fs: &mut impl Romfs, path: &str, offset: u32, size: usize) -> bool {
    const LARGE: usize = 1 << 20;
    let last = (size as u32).checked_sub(1).and_then(|last| offset.checked_add(last));
    size <= LARGE || last.is_some_and(|last| fs.read(path, last, &mut [0]))
}

/// The most bytes one packed byte can stand for (deflate).
const MOST_PACKED: usize = 1032;
/// One record's bytes, unpacked. Ok(None) when it lies past the file or claims more than its bytes can unpack to.
pub fn arc_unpack(fs: &mut impl Romfs, path: &str, record: &ArcRecord) -> Result<Option<Vec<u8>>, Error> {
    if record.unpacked / MOST_PACKED > record.size || !held(fs, path, record.offset, record.size) {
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
pub(super) fn entries(fs: &mut impl Romfs, path: &str, wanted: &[u32]) -> Result<Read, Error> {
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

pub(super) struct Mib {
    pub(super) quest: u32,
    pub(super) map: u8,
    pub(super) hagi: u8,
    pub(super) pick: u8,
    pub(super) fish: u8,
    pub(super) start: u8,
    pub(super) monsters: [u16; 5],
    pub(super) intruders: Pool,
    pub(super) levels: [u8; 5],
}

/// The quest file's fixed head; offsets as `generate_quests.py` `mib` reads them.
pub(super) fn mib(d: &[u8]) -> Option<Mib> {
    let quest = u32_at(d, 12)?;
    let map = *d.get(20)?;
    let (hagi, pick, fish) = (*d.get(46)?, *d.get(47)?, *d.get(48)?);
    // mStartType, runtime +17 (main+0x3ad988 reads it).
    let start = *d.get(21)?;
    let mut monsters = [0u16; 5];
    let mut levels = [0u8; 5];
    for (k, m) in monsters.iter_mut().enumerate() {
        *m = u16_at(d, 100 + 13 * k)?;
        // mEmSubType, which picks a Deviant's lists modulo 3 (main+0x5c970).
        levels[k] = *d.get(102 + 13 * k)? % 3;
    }
    // Zako tables, EmSet, BossRush and Appear records end at 165 + 39; then mStrayRand,
    // mStrayStartTime, mStrayStartRand, mStrayLimit_3..5 and mStrayRand_3..5.
    let stray = d.get(204..213)?;
    let intruders = Pool {
        roll: stray[0],
        weights: [0, 0, stray[6], stray[7], stray[8]],
        limits: [0, 0, stray[3], stray[4], stray[5]],
    };
    Some(Mib { quest, map, hagi, pick, fish, start, monsters, intruders, levels })
}

/// `loc/arc/quest.arc`'s fishing table: f32, u32 count, count 24-byte rows {u8 map, u8 area, u8 bait, u8 level, 20
/// rates}; a rate above 0 gives fish item `FISH_ITEMS[index]`.
pub(super) fn fish_table(fs: &mut impl Romfs) -> Result<Fishing, Error> {
    let Read::Entries(found) = entries(fs, QUEST_LIST, &[TYPE_FISH])? else { return Err(Error::QuestList) };
    let fish = found.first().ok_or(Error::QuestList)?;
    let d = &fish.data;
    let count = u32_at(d, 4).ok_or(Error::QuestList)? as usize;
    if d.len() != 8 + count * 24 {
        return Err(Error::QuestList);
    }
    let mut out = Fishing::new();
    for r in d[8..].chunks_exact(24) {
        add_fish(&mut out, r[0], r[1], r[2], r[3], drops(FISH_ITEMS.into_iter().zip(r[4..].iter().copied())));
    }
    Ok(out)
}

/// Files one bait's `list` at a spot. Left out: a bait past the hunter's, which is the Prowler skill Goldenfish
/// Catcher's (4).
pub(super) fn add_fish(out: &mut Fishing, map: u8, area: u8, bait: u8, level: u8, list: Drops) {
    if bait < BAITS && !list.is_empty() {
        out.entry((map, fish_key(level, bait))).or_default().push((area_bit(area as usize), list));
    }
}
