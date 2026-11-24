//! The rare pickup jingle: picking up a material the list still needs plays `item_gets02` in place of the usual
//! `item_gets`. The hunter's get-item `0x2e04d4(player, item, ...)` adds the item through player slot 0x364 (which
//! reaches the pouch add `0x19b7fc`) and then, in the same call, asks for a realtime jingle through
//! `0x4ef090(sound, n)`: n 2 for a plain pickup, the `rt_jNN` number (02 `item_gets`, 03 `item_gets02`). The sound
//! update loads that jingle into `sSoundControl` +0xd0 and plays its request 1. So the pouch-add stub notes whether
//! the add just made was wishlisted, and the jingle stub turns a 2 that follows it into a 3.
use super::*;

/// The plain pickup jingle and the rare one, as `0x4ef090` numbers them.
const ITEM_GETS: u32 = 2;
const ITEM_GETS02: u32 = 3;

/// The setting (`Settings::jingle`): on unless the player turns it off.
pub static JINGLE: AtomicBool = AtomicBool::new(true);
/// The item of the last pouch add if the list still needed it before the add, else 0. Set by every add to the main
/// hunter's pouch, taken by the next jingle request, cleared each update.
static WISHLISTED: AtomicU32 = AtomicU32::new(0);
/// Each swap's item, for the update's log line.
static SWAPPED: Mailbox<u32, 8> = Mailbox::new();

/// Before `0x19b7fc` adds `amount` of `item` to `pouch`.
pub fn pickup_add(pouch: u32, item: u32, amount: u32) {
    if cell(POUCH_CELL) != Some(pouch) {
        return;
    }
    let item = item & 0xffff;
    let (owned, needed) = quest_page::need(item as u16);
    let listed = (amount as i32) > 0 && needed != 0 && owned < needed;
    if listed {
        // The count before the add, read here because an add the pouch refuses (full) changes nothing.
        let _ = PICKED.push((item as u16, super::owned(item as u16)));
    }
    WISHLISTED.store(if listed { item } else { 0 }, Ordering::Relaxed);
}

/// Before `0x4ef090(sound, n)` stores the realtime jingle request: the jingle number to store.
pub fn pickup_jingle(n: u32) -> u32 {
    let item = WISHLISTED.swap(0, Ordering::Relaxed);
    if n != ITEM_GETS || item == 0 || !JINGLE.load(Ordering::Acquire) {
        return n;
    }
    let _ = SWAPPED.push(item);
    ITEM_GETS02
}

/// From `forge_onUpdate`: a note no jingle followed in its own call is dropped, and each swap is logged.
pub fn pickup_update() {
    WISHLISTED.store(0, Ordering::Relaxed);
    while let Some(item) = SWAPPED.pop() {
        log::info!("WishFinder pickup: item {item} is on the wishlist; rare jingle (item_gets02) in place of item_gets");
    }
}
