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

    /// Every pop list of `m<map>`: its items and item -> area mask. The areas come from the pop set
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

    pub(super) fn gather_level(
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

    pub(super) fn gather(&mut self, fs: &mut impl Romfs, map: u8, pick: u8) -> Result<BTreeSet<u16>, Error> {
        Ok(self.gather_level(fs, map, pick)?.map(|(items, _)| items).unwrap_or_default())
    }

    pub(super) fn gather_masks(&mut self, fs: &mut impl Romfs, map: u8, pick: u8) -> Result<Masks, Error> {
        Ok(self.gather_level(fs, map, pick)?.map(|(_, masks)| masks).unwrap_or_default())
    }
}
