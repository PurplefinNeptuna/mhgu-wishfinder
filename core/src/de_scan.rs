//! MHGU Definitive Edition's quest table, read from its loaded module (`subsdk1`) without knowing its version.
//!
//! The mod compiles `allocations.toml` into C arrays (`module/port.h`, generated `port_monsters.c`). Their addresses
//! and entry sizes change with every release, so each array is found by what it holds:
//!
//! - `port_monsters`: each entry starts with a pointer to its name, then its monster ID. A package
//!   `mhgu_de/<name>.bin` holds the same name and ID (header +0x1c), so a word pointing at `<name>\0` followed by
//!   that ID is an entry. The hits share one stride, the entry size (200 bytes in 3.x, 208 in 4.0.0, 160 in
//!   6.1.0). The table is the array that holds the most hits (`array`), so a stray hit a whole number of strides
//!   away is left out. The entry size picks its field offsets (`Layout`).
//! - `port_stages`: a name pointer, the GU stage and the area folder, whose `arc/stage/m<folder>d` files exist. Text
//!   pointers elsewhere can read as such records, any distance apart (6.1.0-pre.4 has several). So each gap between
//!   two records is tried as the entry size, and the longest array wins.
//! - `port_quest_maps`: the longest run of records whose quest files exist.
//! - `port_tours`: the longest run of records whose fields fit, holding a quest file. A quest 6.1.0 drops keeps its
//!   record but ships no file, so it adds no quest.
//! - `quest.c`'s `s_guest_adds` {u16 quest, u16 monster ID, u8 slot, u8 weight, ..}: a guest the quest file
//!   leaves out, put in an empty intruder slot as its stand-in. Found by its quest and the entry's ID.
//! - `frenzy.c`'s tables (`de_frenzy`). Its rows also give `main.c`'s upgrades, which the compiler folds into
//!   code: a row naming an installed entry in a quest that is neither its own nor a guest's is an upgrade of the
//!   same em in that slot (4.0.0: three Apex). A row is needed to spawn as an Apex, so every Apex upgrade has one.
//!
//! Fields of an entry grew at its end from 3.0.0 to 4.0.0. 6.1.0 drops `quest_slots[12]` after `quests`, so every
//! field after it sits 48 bytes earlier. The table follows the mod's own rules (`module/main.c` `standin_swap`,
//! `module/port.c` `port_quest_stage`).
//! Any check that fails gives None, and the builder keeps `definitive_edition::QUESTS`.
use alloc::{collections::{BTreeMap, BTreeSet}, format, vec::Vec};

use crate::de_frenzy::{Frenzy, plausible};
use crate::intruders::Pool;
use crate::quest_build::{ENEMY_DIR, Romfs};

/// `port_monster` offsets that every release shares: name pointer, em_id, standin_id, quests[12].
const EM: usize = 4;
const STANDIN: usize = 10;
const QUESTS: usize = 20;
const SLOTS: usize = 12;

/// `port_monster` offsets after `quests`: owner, stage, standin_alt, its mask, guest_in[12], and stage_mask (from
/// 4.0.0, present when the entry is long enough to hold it). `min` is the smallest entry of that layout.
struct Layout {
    owner: usize,
    stage: usize,
    alt: usize,
    alt_mask: usize,
    guest: usize,
    stage_mask: usize,
    min: usize,
}

/// 3.0.0 to 6.0.1: `quest_slots[12]` follows `quests`.
const WITH_SLOTS: Layout =
    Layout { owner: 120, stage: 124, alt: 146, alt_mask: 148, guest: 152, stage_mask: 200, min: 200 };
/// 6.1.0 and later: no `quest_slots`, so its entries are shorter than any `WITH_SLOTS` entry.
const NO_SLOTS: Layout =
    Layout { owner: 72, stage: 76, alt: 98, alt_mask: 100, guest: 104, stage_mask: 152, min: 156 };

/// The layout of `step`-byte entries; None for a size neither layout has.
fn layout(step: usize) -> Option<&'static Layout> {
    if step % 4 != 0 {
        return None;
    }
    if step >= WITH_SLOTS.min {
        Some(&WITH_SLOTS)
    } else if step >= NO_SLOTS.min {
        Some(&NO_SLOTS)
    } else {
        None
    }
}
/// The base game's last stage folder (`arc/stage/m00d` to `m27d` in the 1.4.0 RomFS). A map package's stage is one of
/// them, and its own folder comes after them, since its files ship at new paths (`module/stage_alias.c`); `m%02d`
/// gives the folder two digits.
const BASE_STAGES: u8 = 27;

/// The swaps and area of each quest, in `definitive_edition::QUESTS`'s shape, and what the scan found.
#[derive(Debug, Default, PartialEq)]
pub struct Scanned {
    pub quests: BTreeMap<u32, (Vec<(u16, u16)>, Option<(u8, u8)>)>,
    pub monsters: usize,
    pub maps: usize,
    pub tours: usize,
    pub quest_maps: usize,
    /// By quest: (boss slot from 0, the stand-in it gets, its weight in the intruder pool).
    pub guest_adds: BTreeMap<u32, Vec<(usize, u16, u8)>>,
    /// By quest: (the upgraded ID, its row's slot: 0 every slot, else boss slot + 1).
    pub upgrades: BTreeMap<u32, Vec<(u16, u8)>>,
    pub frenzy: Frenzy,
    /// Added intruders whose record names two slots, by quest and monster ID: left out, and logged.
    pub skipped_guests: Vec<(u32, u16)>,
}

struct Entry {
    em: u16,
    standin: u16,
    quests: [u32; SLOTS],
    owner: i32,
    stage: u8,
    alt: u16,
    alt_mask: u16,
    guests: [u32; SLOTS],
    stage_mask: Option<u16>,
}

struct Image<'a> {
    bytes: &'a [u8],
    base: u32,
}

impl Image<'_> {
    fn u8(&self, at: usize) -> Option<u8> {
        self.bytes.get(at).copied()
    }
    fn u16(&self, at: usize) -> Option<u16> {
        Some(u16::from_le_bytes(self.bytes.get(at..at + 2)?.try_into().ok()?))
    }
    fn u32(&self, at: usize) -> Option<u32> {
        Some(u32::from_le_bytes(self.bytes.get(at..at + 4)?.try_into().ok()?))
    }
    /// The name a pointer at `at` names: a whole C string of printable ASCII inside the image, as a package file's
    /// stem is.
    fn name(&self, at: usize) -> Option<&[u8]> {
        let start = self.u32(at)?.wrapping_sub(self.base) as usize;
        if start > 0 && *self.bytes.get(start - 1)? != 0 {
            return None;
        }
        let tail = self.bytes.get(start..)?;
        let len = tail.iter().position(|&b| !b.is_ascii_graphic())?;
        (len > 0 && tail[len] == 0).then_some(&tail[..len])
    }
    fn words<const N: usize>(&self, at: usize) -> Option<[u32; N]> {
        let mut out = [0; N];
        for (i, w) in out.iter_mut().enumerate() {
            *w = self.u32(at + 4 * i)?;
        }
        Some(out)
    }
}

/// The common stride of sorted hit offsets, when there are two or more and every gap is a multiple of the smallest.
fn stride(hits: &[usize]) -> Option<usize> {
    let gaps: Vec<usize> = hits.windows(2).map(|w| w[1] - w[0]).collect();
    let step = *gaps.iter().min()?;
    (step > 0 && gaps.iter().all(|g| g % step == 0)).then_some(step)
}

/// The arrays of `step`-byte entries that hold `hits`, as (first, last, hits inside). Each hit is walked back and
/// forward by `step` while `like` holds, and hits inside one walk share an array. A stray hit gets one of its own.
fn runs(hits: &[usize], step: usize, like: impl Fn(usize) -> bool) -> Vec<(usize, usize, usize)> {
    let mut runs: Vec<(usize, usize, usize)> = Vec::new();
    for &hit in hits {
        if let Some(run) = runs.iter_mut().find(|run| hit <= run.1 && (hit - run.0) % step == 0) {
            run.2 += 1;
            continue;
        }
        let mut first = hit;
        while first >= step && like(first - step) {
            first -= step;
        }
        let mut last = hit;
        while like(last + step) {
            last += step;
        }
        runs.push((first, last, 1));
    }
    runs
}

/// The array that holds the most `hits`: its first offset and length. None when two hold equally many.
fn array(hits: &[usize], step: usize, like: impl Fn(usize) -> bool) -> Option<(usize, usize)> {
    let runs = runs(hits, step, like);
    let most = runs.iter().map(|run| run.2).max()?;
    let mut best = runs.iter().filter(|run| run.2 == most);
    let (first, last, _) = *best.next()?;
    best.next().is_none().then_some((first, (last - first) / step + 1))
}

/// The longest run of `size`-byte records from any 4-aligned offset where `ok` holds for each; None when two runs
/// share the longest length. `useful` must hold for at least one record of the run.
pub(crate) fn longest_run(
    len: usize,
    size: usize,
    ok: impl Fn(usize) -> bool,
    useful: impl Fn(usize) -> bool,
) -> Vec<usize> {
    let (mut best, mut tied) = (Vec::new(), false);
    for start in (0..len.saturating_sub(size)).step_by(4) {
        if !ok(start) || (start >= size && ok(start - size)) {
            continue;
        }
        let run: Vec<usize> = (0..).map(|i| start + i * size).take_while(|&at| ok(at)).collect();
        if !run.iter().any(|&at| useful(at)) {
            continue;
        }
        if run.len() > best.len() {
            (best, tied) = (run, false);
        } else if run.len() == best.len() {
            tied = true;
        }
    }
    if tied { Vec::new() } else { best }
}

fn exists(fs: &mut impl Romfs, path: &str) -> bool {
    fs.read(path, 0, &mut [0; 4])
}

/// Scan `bytes`, a copy of a module mapped at `base`, for the mod's table. `packages` are each package file's stem
/// and its monster ID; `quests` are the quest IDs with a quest file.
pub fn scan(
    bytes: &[u8],
    base: u32,
    packages: &[(Vec<u8>, u16)],
    quests: &[u32],
    fs: &mut impl Romfs,
) -> Option<Scanned> {
    let img = Image { bytes, base };
    let by_em: BTreeMap<u16, &[u8]> = packages.iter().map(|(name, em)| (*em, name.as_slice())).collect();
    let mut hits = Vec::new();
    for at in (0..bytes.len().saturating_sub(8)).step_by(4) {
        if let Some(name) = by_em.get(&img.u16(at + EM)?)
            && img.name(at) == Some(name)
        {
            hits.push(at);
        }
    }
    let step = stride(&hits)?;
    let lay = layout(step)?;
    let has_stage_mask = step >= lay.stage_mask + 2;
    let entry_like = |at: usize| {
        img.name(at).is_some()
            && img.u16(at + EM).is_some_and(plausible)
            && img.u32(at + lay.owner).is_some_and(|o| (o as i32) >= -1)
            && img.u8(at + lay.stage).is_some()
    };
    let (first, count) = array(&hits, step, entry_like)?;
    let entries: Vec<Entry> = (0..count)
        .map(|i| {
            let at = first + i * step;
            Some(Entry {
                em: img.u16(at + EM)?,
                standin: img.u16(at + STANDIN)?,
                quests: img.words(at + QUESTS)?,
                owner: img.u32(at + lay.owner)? as i32,
                stage: img.u8(at + lay.stage)?,
                alt: img.u16(at + lay.alt)?,
                alt_mask: img.u16(at + lay.alt_mask)?,
                guests: img.words(at + lay.guest)?,
                stage_mask: if has_stage_mask { Some(img.u16(at + lay.stage_mask)?) } else { None },
            })
        })
        .collect::<Option<_>>()?;
    if entries.iter().any(|e| e.owner >= count as i32) {
        return None;
    }
    let maps = stages(&img, &entries, fs)?;
    let mut installed = Vec::with_capacity(entries.len());
    for e in &entries {
        let enemy = exists(fs, &format!("{ENEMY_DIR}/em{:03}_{:02}.arc", e.em & 0xff, e.em >> 8));
        installed.push(enemy && (e.stage == 0 || maps.get(e.stage as usize - 1).is_some_and(|m| m.2)));
    }
    let owned: Vec<u32> = entries.iter().flat_map(|e| e.quests).filter(|&q| q != 0).collect();
    let has_file = |q: u32| quests.binary_search(&q).is_ok();
    let n_maps = maps.len();
    let n_entries = entries.len();
    // port_tours: {u32 quest, u8 stage, i8 after, u8 tour (4.0.0; 0 before), u8 0}.
    let tour_ok = |at: usize| {
        img.u32(at).is_some_and(|q| q != 0 && !owned.contains(&q))
            && img.u8(at + 4).is_some_and(|s| (s as usize) <= n_maps)
            && img.u8(at + 5).is_some_and(|a| (a as usize) < n_entries)
            && img.u8(at + 6).is_some_and(|t| t <= 1)
            && img.u8(at + 7) == Some(0)
    };
    // A dropped quest (6.1.0) keeps its record but ships no file, so only a useful record needs one.
    let tour_useful = |at: usize| img.u32(at).is_some_and(has_file) && img.u8(at + 4).is_some_and(|s| s != 0);
    let tours = longest_run(bytes.len(), 8, tour_ok, tour_useful);
    // port_quest_maps: {u32 quest, u8 stage, 3 bytes of padding}.
    let map_ok = |at: usize| {
        img.u32(at).is_some_and(|q| owned.contains(&q) && has_file(q))
            && img.u8(at + 4).is_some_and(|s| s != 0 && (s as usize) <= n_maps)
            && img.bytes.get(at + 5..at + 8) == Some(&[0, 0, 0][..])
    };
    // It came with stage_mask (4.0.0); before that a table of u16 pairs can pass for one record.
    let quest_maps = if has_stage_mask { longest_run(bytes.len(), 8, map_ok, |_| true) } else { Vec::new() };
    let (guest_adds, skipped_guests) = guest_adds(&img, &entries, &installed);
    let mut out = Scanned {
        guest_adds,
        skipped_guests,
        frenzy: Frenzy::scan(bytes, quests),
        monsters: entries.len(),
        maps: maps.len(),
        tours: tours.len(),
        quest_maps: quest_maps.len(),
        ..Default::default()
    };
    let quest_map: BTreeMap<u32, u8> =
        quest_maps.iter().filter_map(|&at| Some((img.u32(at)?, img.u8(at + 4)?))).collect();
    let alias = |s: u8| (s != 0).then(|| maps.get(s as usize - 1).map(|m| (m.0, m.1))).flatten();
    let owner_of = |i: usize| if entries[i].owner >= 0 { entries[i].owner as usize } else { i };
    for (o, owner) in entries.iter().enumerate() {
        if owner_of(o) != o || !installed[o] {
            continue;
        }
        for (k, &q) in owner.quests.iter().enumerate().filter(|(_, q)| **q != 0) {
            let mut swaps = Vec::new();
            for (m, e) in entries.iter().enumerate() {
                let stand = if owner_of(m) == o {
                    if e.alt != 0 && e.alt_mask >> k & 1 == 1 { e.alt } else { e.standin }
                } else if e.guests.contains(&q) && installed[m] {
                    e.standin
                } else {
                    0
                };
                if stand != 0 {
                    swaps.push((stand, e.em));
                }
            }
            let stage = match (quest_map.get(&q), owner.stage_mask) {
                (Some(&s), _) => s,
                (None, Some(mask)) if mask >> k & 1 == 0 => 0,
                _ => owner.stage,
            };
            let area = alias(stage);
            if !swaps.is_empty() || area.is_some() {
                out.quests.entry(q).or_insert((swaps, area));
            }
        }
    }
    for &at in &tours {
        let (Some(q), Some(area)) = (img.u32(at), img.u8(at + 4).and_then(alias)) else { continue };
        if !has_file(q) {
            continue;
        }
        out.quests.entry(q).or_insert((Vec::new(), Some(area)));
    }
    for (&q, rows) in &out.frenzy.rows {
        for row in rows {
            let Some(m) = entries.iter().position(|e| e.em == row.monster) else { continue };
            let met = entries[owner_of(m)].quests.contains(&q) || entries[m].guests.contains(&q);
            if installed[m] && !met {
                out.upgrades.entry(q).or_default().push((row.monster, row.slot));
            }
        }
    }
    Some(out)
}

/// `s_guest_adds` of the installed guests: each record's quest and ID, then a boss slot of 2 to 4 and a weight
/// (`quest.c`). Also
/// each guest whose records name more than one slot.
type GuestAdds = (BTreeMap<u32, Vec<(usize, u16, u8)>>, Vec<(u32, u16)>);
fn guest_adds(img: &Image, entries: &[Entry], installed: &[bool]) -> GuestAdds {
    let mut out: BTreeMap<u32, Vec<(usize, u16, u8)>> = BTreeMap::new();
    let mut skipped = Vec::new();
    for (e, _) in entries.iter().zip(installed).filter(|(e, on)| **on && e.standin != 0) {
        for &q in e.guests.iter().filter(|&&q| q != 0 && q <= 0xffff) {
            let mut needle = [0; 4];
            needle[..2].copy_from_slice(&(q as u16).to_le_bytes());
            needle[2..].copy_from_slice(&e.em.to_le_bytes());
            let record = |at: usize| Some((img.u8(at + 4).filter(|s| (2..=4).contains(s))? as usize, img.u8(at + 5)?));
            let chunks = img.bytes.chunks_exact(4).enumerate();
            let found = chunks.filter(|(_, c)| *c == needle);
            let mut slots: Vec<(usize, u8)> = found.filter_map(|(i, _)| record(4 * i)).collect();
            slots.dedup();
            // Most guests are in their quest's file and have no record; one found at two slots is left out.
            if let [(slot, weight)] = slots[..] {
                out.entry(q).or_default().push((slot, e.standin, weight));
            } else if slots.len() > 1 {
                skipped.push((q, e.em));
            }
        }
    }
    (out, skipped)
}

impl Scanned {
    /// The guests `quest`'s file leaves out, as `port_guest_add` puts them: an empty slot of a quest with intruders.
    pub fn add_guests(&self, quest: u32, monsters: &mut [u16; 5], pool: &mut Pool) {
        for &(slot, standin, weight) in self.guest_adds.get(&quest).into_iter().flatten() {
            if monsters[slot] == 0 && pool.weights.iter().any(|&w| w != 0) {
                monsters[slot] = standin;
                pool.add(slot, weight);
            }
        }
    }

    /// `quest`'s monsters of an upgraded em, once its swaps are done, as `main.c` `upgrade` turns them.
    pub fn upgrade(&self, quest: u32, monsters: &mut [u16; 5]) {
        for &(id, slot) in self.upgrades.get(&quest).into_iter().flatten() {
            if monsters.contains(&id) {
                continue;
            }
            for (k, m) in monsters.iter_mut().enumerate() {
                if *m != 0 && *m & 0xff == id & 0xff && (slot == 0 || slot as usize == k + 1) {
                    *m = id;
                }
            }
        }
    }
}

/// The longest array of `likes` that holds a hit, as (first, step, length), with each gap between two `likes` tried
/// as its step. At equal lengths the smaller step wins, since twice the real step finds half the array again. None
/// when two arrays of one step share the longest length.
fn longest_array(likes: &[usize], hits: &[usize], like: impl Fn(usize) -> bool) -> Option<(usize, usize, usize)> {
    let steps: BTreeSet<usize> = likes.windows(2).map(|w| w[1] - w[0]).filter(|&gap| gap >= 8).collect();
    let (mut most, mut found) = (1, None);
    for step in steps {
        for (first, last, count) in runs(likes, step, &like) {
            if !hits.iter().any(|&hit| (first..=last).contains(&hit) && (hit - first) % step == 0) {
                continue;
            }
            if count > most {
                (most, found) = (count, Some((first, step, count)));
            } else if count == most && found.is_some_and(|(_, s, _)| s == step) {
                found = None;
            }
        }
    }
    found
}

/// `port_stages` as (GU stage, area folder, its stage file exists), in index order. Empty when no entry names one.
fn stages(img: &Image, entries: &[Entry], fs: &mut impl Romfs) -> Option<Vec<(u8, u8, bool)>> {
    let needed = entries.iter().map(|e| e.stage).max().unwrap_or(0) as usize;
    let like = |at: usize| {
        img.name(at).is_some()
            && img.u8(at + 4).is_some_and(|s| (1..=BASE_STAGES).contains(&s))
            && img.u8(at + 5).is_some_and(|f| (BASE_STAGES + 1..=99).contains(&f))
    };
    let mut folder_ok = BTreeMap::new();
    // Every offset that reads as a record, and those whose map is installed.
    let (mut likes, mut hits) = (Vec::new(), Vec::new());
    for at in (0..img.bytes.len().saturating_sub(8)).step_by(4) {
        if !like(at) {
            continue;
        }
        likes.push(at);
        let folder = img.u8(at + 5)?;
        let path = format!("arc/stage/m{folder:02}d/m{folder:02}d.arc");
        if *folder_ok.entry(folder).or_insert_with(|| exists(fs, &path)) {
            hits.push(at);
        }
    }
    let (first, step, count) = match hits[..] {
        [] => return (needed == 0).then(Vec::new),
        [only] if needed <= 1 => (only, 0, 1),
        _ => longest_array(&likes, &hits, like)?,
    };
    if needed > count {
        return None;
    }
    let map = |i: usize| {
        let at = first + i * step;
        let (stage, folder) = (img.u8(at + 4).unwrap_or(0), img.u8(at + 5).unwrap_or(0));
        (stage, folder, folder_ok.get(&folder).copied().unwrap_or(false))
    };
    Some((0..count).map(map).collect())
}
