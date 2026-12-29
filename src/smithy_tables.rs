//! The Smithy's tables as the game has loaded them, for `weapon_build`. Runs only from
//! `forge_onUpdate`, on the game's main thread, never from a hook.
//!
//! `main+0x152960(_, file ID)` is how the Smithy window (`uUIBlackSmith`, filled at `0x6f0870`)
//! gets each table: it looks the ID's (path hash, type) up in the file table at `0x15a0ce0` and
//! asks the resource manager (`sResource` vtable `0x1795948` slot 0x38, `0xbcba9c`) for a resource
//! already loaded. That never loads: it returns the resource with one reference added (`+0x48`),
//! or 0. Each reference taken here is given back through `0x887660`, `sResource::release` by
//! slot 0x3c, as the window's destructor `0x6f02fc` does. File IDs, matched by `~crc32` of each
//! table's path in `arc/facility/blacksmith.arc` and `loc/arc/resident.arc`:
//! `table\weaponCreateW..` 0xf4a4.., `armorCreateA00..04` 0xf4b2.., `weaponProcessW..` 0xf4b8..,
//! `armorProcessA00` 0xf4c6, `weaponNNBaseData` 0xdde4.., each weapon run in `weapon_build::TABLES` order.
//! The Smithy tables are loaded with each town area; the BaseData stay resident.
//!
//! Every table class shares the game's generated loader: record count at `+0x64`, the records at
//! `[+0x6c]`, contiguous, as the getters `0x192530` (items, 56 bytes) and `0x4c0090` (armor, 48)
//! index them. Field offsets are the DTI's (`cWeaponCreateData`, `cWeaponProcessData`,
//! `cArmorCreateData`, `cWeaponNNBaseData`).
use crate::memory;
use alloc::{vec, vec::Vec};
use core::sync::atomic::Ordering;
use wishfinder_core::{
    material_types::Costs,
    store::{KIND_CRAFT, KIND_UPGRADE},
    weapon_build::{ARMOR_TYPES, ArmorCreate, Create, Process, TABLES, Weapons},
};

const FILE_RESOURCE: u32 = 0x152960;
const RELEASE: u32 = 0x887660;
const WEAPON_CREATE: u32 = 0xf4a4;
const ARMOR_CREATE: u32 = 0xf4b2;
const WEAPON_PROCESS: u32 = 0xf4b8;
const ARMOR_PROCESS: u32 = 0xf4c6;
const WEAPON_BASE: u32 = 0xdde4;
const RECORD_COUNT: u32 = 0x64;
const RECORDS: u32 = 0x6c;
/// Far past any table (the largest, weapon process 10's, holds under 2,000 rows).
const MAX_RECORDS: u32 = 16384;
const CREATE_SIZE: usize = 44;
const PROCESS_SIZE: usize = 36;
const ARMOR_SIZE: usize = 48;
const ARMOR_PROCESS_SIZE: usize = 44;
const BASE_SIZE: usize = 40;

fn base() -> u32 {
    memory::BASE.load(Ordering::Relaxed)
}

/// A reference taken through `FILE_RESOURCE`, given back on drop.
struct Held(u32);
impl Drop for Held {
    fn drop(&mut self) {
        let release: unsafe extern "C" fn(u32) = unsafe { core::mem::transmute((base() + RELEASE) as usize) };
        // SAFETY: self.0 came from FILE_RESOURCE with one reference added, released exactly once.
        unsafe { release(self.0) }
    }
}

/// One loaded table's records copied out, or None while it is not loaded.
fn records(file: u32, size: usize) -> Option<Vec<u8>> {
    let find: unsafe extern "C" fn(u32, u32) -> u32 =
        unsafe { core::mem::transmute((base() + FILE_RESOURCE) as usize) };
    // SAFETY: the game's own lookup by file ID; it only finds and never loads.
    let resource = unsafe { find(0, file) };
    if resource == 0 {
        return None;
    }
    let held = Held(resource);
    let count = memory::word(held.0 + RECORD_COUNT)?;
    let array = memory::word(held.0 + RECORDS)?;
    if count == 0 || count > MAX_RECORDS || array == 0 {
        return None;
    }
    let mut out = vec![0u8; count as usize * size];
    memory::copy(array, &mut out).then_some(out)
}

fn u16_at(r: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([r[at], r[at + 1]])
}
/// Four `mItem` u16 at `items` and four `mNum` u8 at `counts`.
fn items(r: &[u8], items: usize, counts: usize) -> [(u16, u8); 4] {
    core::array::from_fn(|k| (u16_at(r, items + k * 2), r[counts + k]))
}

/// mCategory, a recipe's material type, and mRank after it, the points it needs.
fn cost(r: &[u8], at: usize) -> (u16, u16) {
    (u16_at(r, at), u16_at(r, at + 2))
}

/// Every table the step table needs and the material types the recipes ask for, or None while any of them is not
/// loaded.
pub fn read() -> Option<([Weapons; 14], [Vec<ArmorCreate>; ARMOR_TYPES], Costs)> {
    let mut costs = Costs::default();
    let mut weapons: [Weapons; 14] = Default::default();
    for (i, w) in weapons.iter_mut().enumerate() {
        let category = TABLES[i] as u16 + 7;
        let i = i as u32;
        let create = records(WEAPON_CREATE + i, CREATE_SIZE)?;
        for r in create.chunks_exact(CREATE_SIZE) {
            costs.add(KIND_CRAFT, category, u16_at(r, 6), u16_at(r, 4), cost(r, 26));
        }
        w.create = create
            .chunks_exact(CREATE_SIZE)
            .map(|r| Create { level: u16_at(r, 4), number: u16_at(r, 6), items: items(r, 10, 18) })
            .collect();
        let process = records(WEAPON_PROCESS + i, PROCESS_SIZE)?;
        for r in process.chunks_exact(PROCESS_SIZE) {
            costs.add(KIND_UPGRADE, category, u16_at(r, 4), u16_at(r, 6), cost(r, 20));
        }
        w.process = process
            .chunks_exact(PROCESS_SIZE)
            .map(|r| Process { number: u16_at(r, 4), level: u16_at(r, 6), items: items(r, 8, 16) })
            .collect();
        // mDeriveLv[0..5] then mDeriveID[0..5]: +28/+33, and +26/+31 for tables 04 and 06
        // (cLongWeaponBase), the 5th and 6th in TABLES order.
        let derive = if matches!(i, 4 | 5) { 26 } else { 28 };
        w.derive = records(WEAPON_BASE + i, BASE_SIZE)?
            .chunks_exact(BASE_SIZE)
            .map(|r| core::array::from_fn(|k| (r[derive + k], r[derive + 5 + k])))
            .collect();
    }
    let mut armor: [Vec<ArmorCreate>; ARMOR_TYPES] = Default::default();
    for (p, list) in armor.iter_mut().enumerate() {
        let create = records(ARMOR_CREATE + p as u32, ARMOR_SIZE)?;
        for r in create.chunks_exact(ARMOR_SIZE) {
            for k in 0..4 {
                costs.add(KIND_CRAFT, p as u16 + 1, u16_at(r, 4 + k * 2), 1, cost(r, 30));
            }
        }
        *list = create
            .chunks_exact(ARMOR_SIZE)
            .map(|r| ArmorCreate { numbers: core::array::from_fn(|k| u16_at(r, 4 + k * 2)), items: items(r, 14, 22) })
            .collect();
    }
    for r in records(ARMOR_PROCESS, ARMOR_PROCESS_SIZE)?.chunks_exact(ARMOR_PROCESS_SIZE) {
        for k in 0..4 {
            costs.add(KIND_UPGRADE, 0, u16_at(r, 4 + k * 2), u16_at(r, 12), cost(r, 26));
        }
    }
    costs.sort();
    Some((weapons, armor, costs))
}

/// How many records the loaded tables hold, so a build waits until two reads agree.
pub fn size(weapons: &[Weapons; 14], armor: &[Vec<ArmorCreate>; ARMOR_TYPES]) -> usize {
    weapons.iter().map(|w| w.create.len() + w.process.len() + w.derive.len()).sum::<usize>()
        + armor.iter().map(Vec::len).sum::<usize>()
}
