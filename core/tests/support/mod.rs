//! Builders the tests share: a list entry and a quest table.
#![allow(dead_code)]
use wishfinder_core::quests::*;
use wishfinder_core::store::*;

/// A table whose records hold only their item lists.
pub fn sample(records: &[(u32, [&[u16]; SOURCES])]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&(records.len() as u32).to_le_bytes());
    let mut offset = HEADER + records.len() * PAIR;
    // Every list, and the empty count of limited items.
    let size = |lists: &[&[u16]; SOURCES]| 2 + lists.iter().map(|l| 2 + l.len() * 2).sum::<usize>();
    let end = offset + records.iter().map(|(_, lists)| size(lists)).sum::<usize>();
    for _ in 0..3 {
        out.extend_from_slice(&(end as u32).to_le_bytes());
    }
    let mut body = Vec::new();
    for (id, lists) in records {
        out.extend_from_slice(&id.to_le_bytes());
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        for (source, list) in lists.iter().enumerate() {
            body.extend_from_slice(&(list.len() as u16).to_le_bytes());
            for item in *list {
                body.extend_from_slice(&item.to_le_bytes());
            }
            if source == LARGE_CHANCE {
                body.extend_from_slice(&[0; 2]);
            }
        }
        offset += size(lists);
    }
    out.extend(body);
    out
}

pub fn entry(key: u32, materials: &[(u16, u8)], name: &str) -> Entry {
    let mut out = [Material::default(); 4];
    for (slot, &(item, count)) in out.iter_mut().zip(materials) {
        *slot = Material { item, count };
    }
    Entry { key, owner: OWN, materials: out, mtype: Material::default(), name: name_from(name.as_bytes()), glaive: 0 }
}
