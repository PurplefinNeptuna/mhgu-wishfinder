//! Material types: what a recipe asks for as points of a type, such as Ore, in place of a material.
//!
//! A type is written as `TYPE | number` wherever a list holds item IDs, with its points as the count. Item IDs stay
//! below it, so the two never meet, and types sort after items. Type numbers count from 1.
use crate::store::{Entry, KIND_UPGRADE, Material, Need, key};
use alloc::{collections::BTreeMap, vec::Vec};

pub const TYPE: u16 = 0x8000;
/// The type a list's ID names, None for an item.
pub const fn type_of(id: u16) -> Option<u16> {
    if id & TYPE != 0 { Some(id & !TYPE) } else { None }
}

/// One `cItemCategoryTypeBase`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TypeData {
    /// Its index in the type name table.
    pub text: u32,
    pub icon: u8,
    pub color: u8,
    /// 0 low, 1 high, 2 G.
    pub level: u8,
}
/// `cItemCategoryTypeBase` and `cItemBase` as the game loads them.
pub const TYPE_BYTES: usize = 12;
pub const ITEM_BYTES: usize = 56;

/// The types and the materials that count toward each, from the game's loaded tables.
#[derive(Default)]
pub struct Types {
    data: Vec<TypeData>,
    /// Per type, each material and the points one piece gives.
    fitting: Vec<Vec<(u16, u8)>>,
}
impl Types {
    pub const EMPTY: Self = Self { data: Vec::new(), fitting: Vec::new() };
    pub fn read(types: &[u8], items: &[u8]) -> Self {
        let data: Vec<TypeData> = types
            .chunks_exact(TYPE_BYTES)
            .map(|r| TypeData {
                text: u32::from_le_bytes([r[4], r[5], r[6], r[7]]),
                icon: r[8],
                color: r[9],
                level: r[10],
            })
            .collect();
        let mut fitting: Vec<Vec<(u16, u8)>> = data.iter().map(|_| Vec::new()).collect();
        for (item, r) in items.chunks_exact(ITEM_BYTES).take(TYPE as usize).enumerate().filter(|(_, r)| r[36] != 0) {
            for slot in r[38..54].chunks_exact(2) {
                let number = u16::from_le_bytes([slot[0], slot[1]]) as usize;
                if number != 0
                    && let Some(list) = fitting.get_mut(number)
                    && list.last().is_none_or(|last| last.0 != item as u16)
                {
                    list.push((item as u16, r[36]));
                }
            }
        }
        Self { data, fitting }
    }
    pub fn get(&self, number: u16) -> Option<TypeData> {
        self.data.get(number as usize).copied()
    }
    pub fn fitting(&self, number: u16) -> &[(u16, u8)] {
        self.fitting.get(number as usize).map_or(&[], Vec::as_slice)
    }
    /// What the player owns toward each of `needs` (`Store::needs`, sorted by ID): pieces of an item, points of a
    /// type. Each piece counts once toward the types: an item's own need takes its pieces first, as the game's picker
    /// does, and the rest give points to a type still short.
    pub fn owned(&self, needs: &[Need], have: impl Fn(u16) -> u32) -> Vec<u32> {
        let mut owned: Vec<u32> =
            needs.iter().map(|need| if type_of(need.item).is_some() { 0 } else { have(need.item) }).collect();
        // Each material that fits a needed type: its value and the needs it fits.
        let mut pieces: BTreeMap<u16, (u32, Vec<usize>)> = BTreeMap::new();
        for (i, need) in needs.iter().enumerate() {
            for &(item, value) in type_of(need.item).map_or(&[][..], |number| self.fitting(number)) {
                pieces.entry(item).or_insert((value as u32, Vec::new())).1.push(i);
            }
        }
        // shortcut: materials that fit one type go first, the rest in list order. Lists where three or more types share
        // materials can read a few points low; a matching search would fix that.
        let mut pieces: Vec<_> = pieces.into_iter().collect();
        pieces.sort_by_key(|(_, (_, fits))| fits.len());
        for (item, (value, fits)) in pieces {
            let direct = needs.binary_search_by_key(&item, |need| need.item).map_or(0, |i| needs[i].count);
            let mut free = have(item).saturating_sub(direct);
            for &i in &fits {
                let used = needs[i].count.saturating_sub(owned[i]).div_ceil(value).min(free);
                owned[i] += used * value;
                free -= used;
            }
            owned[fits[0]] += free * value;
        }
        owned
    }
}

/// The type each smithy recipe asks for, by WishFinder key. All armor kinds share one upgrade table, so an armor
/// upgrade is kept under category 0.
#[derive(Default)]
pub struct Costs(Vec<(u32, Material)>);
impl Costs {
    /// `level` counts from 1, as the tables do.
    pub fn add(&mut self, kind: u8, category: u16, number: u16, level: u16, cost: (u16, u16)) {
        let (number_of_type, points) = cost;
        if number != 0 && level != 0 && points != 0 && number_of_type != 0 && number_of_type & TYPE == 0 {
            // The smithy's row keeps the points in a byte.
            let cost = Material { item: TYPE | number_of_type, count: points as u8 };
            self.0.push((key(kind, category, number, (level - 1) as u8), cost));
        }
    }
    pub fn sort(&mut self) {
        self.0.sort_by_key(|&(key, _)| key);
        self.0.dedup_by_key(|&mut (key, _)| key);
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn get(&self, key: u32) -> Option<Material> {
        let key = match key >> 16 & 0xff {
            // No equipment: a key another mod made up.
            0 => return None,
            1..=5 if key >> 30 == KIND_UPGRADE as u32 => key & !0xff_0000,
            _ => key,
        };
        self.0.binary_search_by_key(&key, |&(key, _)| key).ok().map(|i| self.0[i].1)
    }
    /// Gives each entry without a type its recipe's: a posted WishFinder saved none, and other mods send none.
    pub fn fill(&self, entries: &mut [Entry]) {
        for entry in entries.iter_mut().filter(|entry| entry.mtype.item == 0) {
            entry.mtype = self.get(entry.key).unwrap_or_default();
        }
    }
}
