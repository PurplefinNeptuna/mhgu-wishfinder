//! What a quest's map gives: gathering points, their areas and the fishing spots.
use super::*;

impl Builder {
    /// Areas of `m<folder>`'s area info that hold a fishing spot.
    pub(super) fn fishing_spots(&mut self, fs: &mut impl Romfs, folder: u8) -> Result<BTreeSet<u8>, Error> {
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

    /// Gives an area folder Definitive Edition adds its fishing: its own lists (`de_fish`), or the lists of the stage
    /// it stands for at the areas where the folder has a fishing spot.
    pub(super) fn folder_fishing(&mut self, fs: &mut impl Romfs, stage: u8, folder: u8) -> Result<(), Error> {
        let spots = self.fishing_spots(fs, folder)?;
        let Some(fishing) = self.fishing.as_mut().filter(|f| f.keys().all(|key| key.0 != folder)) else {
            return Ok(());
        };
        let here = |areas: &Areas| spots.contains(&(areas.trailing_zeros() as u8));
        let lists = fishing.iter().filter(|(key, _)| key.0 == stage).map(|(key, lists)| {
            ((folder, key.1), lists.iter().filter(|(areas, _)| here(areas)).cloned().collect::<Vec<_>>())
        });
        let lists: Vec<_> = lists.filter(|(_, lists)| !lists.is_empty()).collect();
        fishing.extend(lists);
        Ok(())
    }

    /// Every pop list of `m<map>`: each point's areas and items. The areas come from the pop set
    /// `main+0x31a404` loads for that level: `mNNd_easy` for easy, `mNNd_tuto` for tuto, `mNNd` for the rest.
    pub(super) fn gather_tables(&mut self, fs: &mut impl Romfs, map: u8) -> Result<&Gathering, Error> {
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
                        let mut placed_at = [vec![0; points[0].len()], vec![0; points[1].len()]];
                        if let Some((_, set)) = sets.iter().find(|(k, _)| *k == wanted.as_slice()) {
                            let Some(areas) = pop_areas(set) else {
                                self.skipped += 1;
                                continue;
                            };
                            self.areas.insert(map, areas.len());
                            for (area, placed) in areas.iter().enumerate() {
                                for (which, indices) in placed.iter().enumerate() {
                                    for &i in indices {
                                        if let Some(mask) = placed_at[which].get_mut(i as usize) {
                                            *mask |= area_bit(area);
                                        }
                                    }
                                }
                            }
                        }
                        // A dict keeps the last entry of one key in the place of the first.
                        let lists = placed_at.into_iter().flatten().zip(points.into_iter().flatten());
                        let lists = lists.filter(|(_, list)| !list.is_empty()).collect();
                        match tables.iter_mut().find(|(k, _)| *k == key) {
                            Some(slot) => slot.1 = lists,
                            None => tables.push((key, lists)),
                        }
                    }
                }
            }
            self.gathering.insert(map, tables);
        }
        Ok(&self.gathering[&map])
    }

    /// Item to its areas for the gathering of `map` at mPickLv `pick`; 0 when no area places it.
    pub(super) fn gather(&mut self, fs: &mut impl Romfs, map: u8, pick: u8) -> Result<BTreeMap<u16, Areas>, Error> {
        let Some(&(_, file)) = GATHER_FILE.iter().find(|(level, _)| *level == pick) else { return Ok(BTreeMap::new()) };
        let mut out = BTreeMap::new();
        for (areas, list) in self.gather_tables(fs, map)?.iter().filter(|(k, _)| k == file).flat_map(|(_, l)| l) {
            for (item, _) in list {
                *out.entry(*item).or_default() |= areas;
            }
        }
        Ok(out)
    }
}
