//! What a quest's monsters give: carve files, capture and break records, Definitive Edition's packages.
use super::*;

impl Builder {
    /// Every list `monster` gives in a quest of rank `rank` at Deviant level `level`, tagged how (`ways`). Its carve
    /// file is read by the first quest that names it.
    pub(super) fn monster_lists(&mut self, fs: &mut impl Romfs, key: Key) -> Result<Vec<(u16, Drops)>, Error> {
        let (monster, rank, level) = key;
        let name = if monster >> 8 == 0x10 {
            format!("ems{:03}_00", monster & 0xff)
        } else {
            format!("em{:03}_{:02}", monster & 0xff, monster >> 8)
        };
        let carves = self.carve(fs, &name)?.get(&rank).cloned().unwrap_or_default();
        let ways = carves.into_iter().filter_map(|(slot, list)| Some((slot_way(monster, level, slot)?, list)));
        let mut out: Vec<_> = ways.collect();
        let breaks = self.breaks_table(monster, rank).into_iter().flatten();
        out.extend(breaks.filter_map(|(code, l)| Some((code_way(monster, rank, level, *code)?, l.clone()))));
        Ok(out)
    }

    /// A quest monster's captures and breaks at mHagiLv `level`. A Definitive Edition package answers first, as its
    /// hook on `main+0x3a3874` does (subsdk1 +0x72bc): the chunk `BUI<level>` (a space past 9), else `BUI `; then
    /// the game's `bui_s<level>` record of the monster's `mEmType`.
    pub(super) fn breaks_table(&self, monster: u16, level: u8) -> Option<&Lists> {
        if let Some(chunks) = self.de.get(&monster) {
            let tag = if level < 10 { b'0' + level } else { b' ' };
            if let Some(items) = chunks.get(&tag).or_else(|| chunks.get(&b' ')) {
                return Some(items);
            }
        }
        self.breaks.as_ref()?.get(&level)?.get(&monster)
    }

    /// The carve lists of `name`'s file by rank.
    pub(super) fn carve(&mut self, fs: &mut impl Romfs, name: &str) -> Result<&Carves, Error> {
        if !self.carves.contains_key(name) {
            let mut tables = Carves::new();
            let file = format!("{name}.arc");
            let dir = if self.added_enemies.contains(&file) { umhguex::ENEMY_DIR } else { ENEMY_DIR };
            match entries(fs, &format!("{dir}/{file}"), &[TYPE_HAGI])? {
                Read::Absent => {}
                Read::Malformed => self.skipped += 1,
                Read::Entries(found) => {
                    for e in found {
                        let Some(at) = e.name.windows(6).rposition(|w| w == b"hagi_s") else { continue };
                        let Some(digit) = e.name.get(at + 6).filter(|c| c.is_ascii_digit()) else {
                            self.skipped += 1;
                            continue;
                        };
                        tables.insert(digit - b'0', hagi_lists(&e.data));
                    }
                }
            }
            self.carves.insert(String::from(name), tables);
        }
        Ok(&self.carves[name])
    }

    /// `RESULT_LIST`'s `bui_s<N>` tables: by N, each `mEmType` to the lists of its first record, as the
    /// lookup `main+0x3a3874` finds it (the file by the quest's `mHagiLv`, the record by `mEmType`).
    pub(super) fn bui_tables(&mut self, fs: &mut impl Romfs) -> Result<Breaks, Error> {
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
                    let mut records: BTreeMap<u16, Lists> = BTreeMap::new();
                    for i in 0..count {
                        let Some(r) = e.data.get(8 + i * BUI_RECORD..8 + (i + 1) * BUI_RECORD) else { break };
                        let em = u16_at(r, 0).unwrap_or(0);
                        records.entry(em).or_insert_with(|| bui_lists(r));
                    }
                    tables.insert(digit - b'0', records);
                }
            }
        }
        Ok(tables)
    }
}
