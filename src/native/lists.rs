//! The lists `forge_onUpdate` publishes for the hooks, the panel and other plugins' calls: the player's entries, the
//! materials each needs, the entries plugins sync, and the material totals. Each grows with its list.
use super::*;
use alloc::vec::Vec;
use wishfinder_core::{
    published::Published,
    store::{Need, Place, Store},
};

/// One of the player's entries, in list order. `repr(C)`: the native test reads it.
#[repr(C)]
#[derive(Default)]
pub struct Row {
    pub key: AtomicU32,
    /// `Entry::glaive`: equipment-box slot plus 1, 0 none.
    pub glaive: AtomicU32,
    /// `Entry::name`, 48 bytes as little-endian words. The game's equipment names are unavailable in a quest: their
    /// message table, cell `0x1856b1c`, is 0 there, and the name getters (armor `0xd02c4`) read it.
    pub name: [AtomicU32; 12],
    /// Its four materials, `item << 8 | count`.
    pub items: [AtomicU32; 4],
    /// Its `store::Place::totals` in `TOTALS`: the first index and the length.
    pub totals: [AtomicU32; 2],
    /// A step a chain target needs, so the player cannot remove it.
    pub protected: AtomicBool,
    /// In a chain: a step a target needs, or a target with a listed step. Its removal is the whole chain's.
    pub chained: AtomicBool,
    /// A listed step of its chain has to be made first.
    pub waits: AtomicBool,
}
#[derive(Default)]
pub struct NeedRow {
    pub item: AtomicU32,
    pub count: AtomicU32,
    /// Pouch plus box, from the refresh; `OWNED_UNKNOWN` until then.
    pub owned: AtomicU32,
}
#[derive(Default)]
pub struct SyncedRow {
    pub key: AtomicU32,
    pub owner: AtomicU32,
}
pub const OWNED_UNKNOWN: u32 = u32::MAX;

pub static ENTRIES: Published<Row> = Published::new();
/// Every row's totals, one row after another, as {item, count}.
pub static TOTALS: Published<[AtomicU32; 2]> = Published::new();
pub static SYNCED: Published<SyncedRow> = Published::new();
pub static NEEDS: Published<NeedRow> = Published::new();

pub fn entries() -> &'static [Row] {
    ENTRIES.get()
}
/// Entry `i`'s key, 0 past the list's end.
pub(super) fn key_at(i: usize) -> u32 {
    entries().get(i).map_or(0, |row| row.key.load(Ordering::Relaxed))
}
/// Entry `i`'s four materials, `item << 8 | count`, zeros past the list's end.
pub(super) fn items_at(i: usize) -> [u32; 4] {
    entries().get(i).map_or([0; 4], |row| core::array::from_fn(|slot| row.items[slot].load(Ordering::Relaxed)))
}
fn row(key: u32) -> Option<&'static Row> {
    entries().iter().find(|row| row.key.load(Ordering::Relaxed) == key)
}
pub fn listed(key: u32) -> bool {
    row(key).is_some()
}
pub fn protected(key: u32) -> bool {
    row(key).is_some_and(|row| row.protected.load(Ordering::Relaxed))
}
/// Whether a listed entry is in a chain: its removal is the whole chain's.
pub(super) fn chained(key: u32) -> bool {
    row(key).is_some_and(|row| row.chained.load(Ordering::Relaxed))
}
/// Whether a plugin's synced list holds `key`.
pub fn synced(owner: u32, key: u32) -> bool {
    let held = |row: &SyncedRow| row.key.load(Ordering::Relaxed) == key && row.owner.load(Ordering::Relaxed) == owner;
    SYNCED.get().iter().any(held)
}

/// Whether a row can be made now: pouch plus box covers its materials together with those of every
/// listed step its chain has to make first (a chain's later step is made after its earlier ones).
pub(super) fn craftable(row: &Row) -> bool {
    craftable_with(row, owned)
}
/// `craftable` with `have` giving each material's count in place of `owned`.
pub(super) fn craftable_with(row: &Row, have: impl Fn(u16) -> u32) -> bool {
    let [at, len] = [0, 1].map(|i| row.totals[i].load(Ordering::Relaxed) as usize);
    TOTALS.get().get(at..at + len).is_some_and(|totals| {
        totals.iter().all(|[item, count]| have(item.load(Ordering::Relaxed) as u16) >= count.load(Ordering::Relaxed))
    })
}
/// Whether the smithy can make it now: no listed step of its chain comes first, and its own materials are covered.
/// Hunter's Notes' `craftable` also counts a chain's earlier steps as makeable along with it; the smithy's page does
/// not, since only the first step has a row the game builds.
pub(super) fn makeable_now(row: &Row) -> bool {
    !row.waits.load(Ordering::Relaxed) && craftable(row)
}

/// The lists one change publishes. All are hidden first, and the rows come last because they index the totals.
pub fn publish(store: &Store, places: &[Place], needs: &[Need]) {
    ENTRIES.hide();
    TOTALS.hide();
    SYNCED.hide();
    NEEDS.hide();
    let put = |slot: &AtomicU32, value: u32| slot.store(value, Ordering::Relaxed);
    let totals: Vec<&Need> = places.iter().flat_map(|place| &place.totals).collect();
    TOTALS.fill(totals.len(), |i, [item, count]| {
        put(item, totals[i].item as u32);
        put(count, totals[i].count);
    });
    NEEDS.fill(needs.len(), |i, row| {
        put(&row.item, needs[i].item as u32);
        put(&row.count, needs[i].count);
        put(&row.owned, OWNED_UNKNOWN);
    });
    let synced: Vec<&Entry> = store.entries.iter().filter(|e| e.owner != OWN).collect();
    SYNCED.fill(synced.len(), |i, row| {
        put(&row.key, synced[i].key);
        put(&row.owner, synced[i].owner);
    });
    let own: Vec<&Entry> = store.own().collect();
    let mut at = 0;
    ENTRIES.fill(own.len(), |i, row| {
        let (entry, place) = (own[i], &places[i]);
        put(&row.key, entry.key);
        put(&row.glaive, entry.glaive as u32);
        for (out, bytes) in row.name.iter().zip(entry.name.chunks(4)) {
            put(out, u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]));
        }
        for (out, m) in row.items.iter().zip(&entry.materials) {
            put(out, (m.item as u32) << 8 | m.count as u32);
        }
        put(&row.totals[0], at);
        put(&row.totals[1], place.totals.len() as u32);
        at += place.totals.len() as u32;
        row.protected.store(place.needed_by.is_some(), Ordering::Relaxed);
        row.chained.store(place.chained, Ordering::Relaxed);
        row.waits.store(place.waits, Ordering::Relaxed);
    });
    GENERATION.fetch_add(1, Ordering::AcqRel);
}
