//! Y on the smithy's Wishlist page: a Yes/No in the help window to take the row's entry off the list, worded for
//! the whole upgrade chain when the entry is in one (`Row::chained`: a step a chain target needs, or a target with a
//! listed step). Yes queues the removal for `forge_onUpdate` (`Request::Remove`, or `Request::RemoveChain`, which
//! withdraws the chain's target and with it every step no one else needs), and the page refills when the list
//! changes. The chain's Yes/No starts on No.
use super::*;

/// The Yes/No sub-state (+5), beside the page's 1 confirm and 2 scraps.
pub(super) const PAGE_REMOVE: u8 = 3;
pub(super) const Y: u32 = 0x8000;
/// The entry the open Yes/No removes and whether it asks for its chain.
static REMOVING: AtomicU32 = AtomicU32::new(0);
static REMOVING_CHAIN: AtomicBool = AtomicBool::new(false);

/// WishFinder's own question as a Yes/No in the help window: CommonMsg (group 0, file 1) message 14 is `%s`, so the
/// text is its one argument, `0x65e5bc(0x14, 0, 1, 14, choice +0x43, 1, text)`, as the list's priced confirm passes
/// its price. The second argument is the message group (`0x55bac0(manager, group, file, message)`): the smithy's
/// own messages are group 1, where file 1 message 14 reads "HR 3+".
fn ask(this: u32) {
    let show: unsafe extern "C" fn(u32, u32, u32, u32, u32, u32, u32) =
        unsafe { core::mem::transmute((base() + 0x65e5bc) as usize) };
    let text = words().remove_ask[REMOVING_CHAIN.load(Ordering::Relaxed) as usize];
    let choice = byte(this + 0x43).unwrap_or(0) as u32;
    unsafe { show(0x14, 0, 1, 14, choice, 1, text.as_ptr() as u32) };
}

/// Y on a row with an entry opens the Yes/No; an empty row plays the deny tone.
pub(super) fn remove_open(this: u32) {
    let row = byte(this + TOP_CURSOR + 0xd).unwrap_or(0) as u32;
    let Some(i) = page_entry(this, row) else {
        sound(SOUND_DENY);
        return;
    };
    let key = key_at(i);
    let chain = chained(key);
    REMOVING.store(key, Ordering::Relaxed);
    REMOVING_CHAIN.store(chain, Ordering::Relaxed);
    if write_byte(this + 0x43, chain as u8) && write_byte(this + 5, PAGE_REMOVE) {
        ask(this);
        sound(SOUND_ACCEPT);
    }
}

/// The Yes/No, read as the page's other dialogs (`0x54fd94`: 1 Yes, 2 back, a moved choice redraws).
pub(super) fn remove_step(this: u32, pressed: u32) {
    let before = byte(this + 0x43);
    let choose: unsafe extern "C" fn(u32, u32, u32, u32, u32) -> u32 =
        unsafe { core::mem::transmute((base() + 0x54fd94) as usize) };
    match unsafe { choose(this + 0x43, pressed, 0x80, 0x20, 0) } {
        1 => {
            let key = REMOVING.load(Ordering::Relaxed);
            let request = if REMOVING_CHAIN.load(Ordering::Relaxed) {
                wishfinder_core::api::Request::RemoveChain(key)
            } else {
                wishfinder_core::api::Request::Remove(key)
            };
            if key != 0 {
                REQUESTS.push(request);
            }
            sound(if key != 0 { SOUND_ACCEPT } else { SOUND_DENY });
            page_dialog_close(this);
        }
        2 => {
            sound(SOUND_CANCEL);
            page_dialog_close(this);
        }
        _ if byte(this + 0x43) != before => ask(this),
        _ => {}
    }
}
