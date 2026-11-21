//! Gather-sound diagnostic (`work/wishfinder/SOUND_PLAN.md`, Phase 2). While the main hunter is a
//! quest hunter, the two hooks queue each motion sound event its own sound sequence runs (the MSS
//! executor `0x4d74f8`) and each add to its pouch (`0x19b7fc`), numbered in one order. The update
//! keeps the events in a ring and logs those from `AROUND` updates before an add to `AROUND` after
//! it, so a gather's window is logged and walking about is not. Layouts: the mhgu-understanding
//! sounds reference, "Motion sound sequences (MSS)". Test scaffolding for the gather sound swap.
use super::*;
use alloc::vec::Vec;

/// Updates logged on each side of a pouch add (30 updates a second).
const AROUND: u32 = 90;
/// Events kept between updates for the window before an add.
const RING: usize = 128;
/// Updates between two counts of the events left out.
const SUMMARY_UPDATES: u32 = 300;

#[derive(Clone, Copy, Default)]
struct Event {
    order: u32,
    update: u32,
    /// The channel's motion, bank * 1000 + index (sequence +0x10 + channel * 4).
    motion: u32,
    /// The running key's frame (u16 at the key the channel holds, sequence +0x130 + channel * 4).
    frame: u32,
    channel: u8,
    /// The channel's resource slot (sequence +0x30 + channel * 4) and that file's type byte (+0xb).
    slot: u8,
    file_type: u8,
    /// Opcode, kind, condition count, flags.
    head: [u8; 4],
    /// The 16 bytes from the arguments (event + 4 + count * 4).
    args: [u8; 16],
}

/// The main hunter while it is a quest hunter, else 0: set each update, read by the hooks.
static QUEST_HUNTER: AtomicU32 = AtomicU32::new(0);
static ORDER: AtomicU32 = AtomicU32::new(0);
static DROPPED: AtomicU32 = AtomicU32::new(0);
/// Sound events run for another owner (other hunters, monsters) since the last summary.
static OTHER_OWNERS: AtomicU32 = AtomicU32::new(0);
static EVENTS: Mailbox<Event, 48> = Mailbox::new();
/// Order, update, item, amount, and the list's owned and needed counts before the add.
static ADDS: Mailbox<[u32; 6], 8> = Mailbox::new();

/// Before the MSS executor `0x4d74f8(channel, sequence, event)` runs `event`.
pub fn sound_event(channel: u32, sequence: u32, event: u32) {
    let hunter = QUEST_HUNTER.load(Ordering::Relaxed);
    if hunter == 0 || sequence == 0 || event == 0 || channel >= 8 {
        return;
    }
    // SAFETY: the game's own pointers for this call; the executor reads the event's kind byte
    // first and the sequence's owner (+0x164) before any sound command, so both are mapped.
    let (kind, owner) = unsafe {
        (core::ptr::read_volatile((event + 1) as *const u8), core::ptr::read_volatile((sequence + 0x164) as *const u32))
    };
    if kind != 1 {
        return;
    }
    if owner != hunter {
        OTHER_OWNERS.fetch_add(1, Ordering::Relaxed);
        return;
    }
    let lane = sequence + channel * 4;
    let mut out = Event {
        update: UPDATES.load(Ordering::Relaxed),
        motion: memory::word(lane + 0x10).unwrap_or(u32::MAX),
        frame: memory::word(lane + 0x130).filter(|&k| k != 0).and_then(memory::half).map_or(u32::MAX, u32::from),
        channel: channel as u8,
        ..Event::default()
    };
    let slot = memory::word(lane + 0x30).unwrap_or(u32::MAX);
    out.slot = slot.min(255) as u8;
    if slot < 5 {
        let data = memory::word(sequence + 0x150 + slot * 4).and_then(|r| memory::word(r + 0x64));
        out.file_type = data.and_then(|d| byte(d + 0xb)).unwrap_or(0xff);
    }
    if !memory::copy(event, &mut out.head) {
        return;
    }
    let _ = memory::copy(event + 4 + out.head[2] as u32 * 4, &mut out.args);
    out.order = ORDER.fetch_add(1, Ordering::Relaxed);
    if !EVENTS.push(out) {
        DROPPED.fetch_add(1, Ordering::Relaxed);
    }
}

/// Before `0x19b7fc` adds `amount` of `item` to `pouch`.
pub fn pouch_add(pouch: u32, item: u32, amount: u32) {
    if QUEST_HUNTER.load(Ordering::Relaxed) == 0 || cell(POUCH_CELL) != Some(pouch) {
        return;
    }
    let item = item & 0xffff;
    let (owned, needed) = need(item as u16);
    let order = ORDER.fetch_add(1, Ordering::Relaxed);
    if !ADDS.push([order, UPDATES.load(Ordering::Relaxed), item, amount, owned, needed]) {
        DROPPED.fetch_add(1, Ordering::Relaxed);
    }
}

/// The update's state: only `forge_onUpdate` touches it.
struct Window {
    ring: [Event; RING],
    next: usize,
    /// Log events up to this update (after the last add).
    until: u32,
    hunter: u32,
    summary_at: u32,
}
static mut WINDOW: Window = Window { ring: [Event { order: 0, update: 0, motion: 0, frame: 0, channel: 0, slot: 0, file_type: 0, head: [0; 4], args: [0; 16] }; RING], next: 0, until: 0, hunter: 0, summary_at: 0 };

fn log_event(e: &Event) {
    let [op, _, count, flags] = e.head;
    log::info!(
        "WishFinder sound: #{} update {} channel {} motion {} ({}:{}) frame {} slot {} type {} op 0x{op:02x} conditions {count} flags {flags} args {:02x?}",
        e.order, e.update, e.channel, e.motion, e.motion / 1000, e.motion % 1000, e.frame, e.slot, e.file_type, e.args
    );
}

/// From `forge_onUpdate`: publish the quest hunter, then log what the hooks queued.
pub fn sound_log_update() {
    let now = UPDATES.load(Ordering::Relaxed);
    let hunter = if hunter_kind() == Some(QUEST_ADD_ITEM) { main_player().unwrap_or(0) } else { 0 };
    QUEST_HUNTER.store(hunter, Ordering::Relaxed);
    // SAFETY: only this function, on the update thread, touches the window.
    let w = unsafe { &mut *(&raw mut WINDOW) };
    if hunter != w.hunter {
        log::info!("WishFinder sound: quest hunter {hunter:#x} (was {:#x})", w.hunter);
        w.hunter = hunter;
        w.summary_at = now;
    }
    let mut adds: Vec<[u32; 6]> = Vec::new();
    while let Some(add) = ADDS.pop() {
        adds.push(add);
    }
    adds.sort_unstable_by_key(|a| a[0]);
    let mut events: Vec<Event> = Vec::new();
    while let Some(e) = EVENTS.pop() {
        events.push(e);
    }
    events.sort_unstable_by_key(|e| e.order);
    if !adds.is_empty() {
        // The window before the first add: the kept events not yet logged, oldest first.
        let first = adds[0][1];
        let mut kept: Vec<Event> = w.ring.iter().copied().filter(|e| e.update != 0 && e.update + AROUND >= first && e.update > w.until).collect();
        kept.sort_unstable_by_key(|e| e.order);
        kept.iter().for_each(log_event);
        w.ring = [Event::default(); RING];
        w.until = now + AROUND;
    }
    // This update's events and adds in their order.
    let mut a = adds.iter().peekable();
    for e in &events {
        while let Some(add) = a.next_if(|add| add[0] < e.order) {
            log_add(add);
        }
        if now <= w.until {
            log_event(e);
        } else {
            w.ring[w.next] = *e;
            w.next = (w.next + 1) % RING;
        }
    }
    a.for_each(log_add);
    if hunter != 0 && now.wrapping_sub(w.summary_at) >= SUMMARY_UPDATES {
        w.summary_at = now;
        let others = OTHER_OWNERS.swap(0, Ordering::Relaxed);
        let dropped = DROPPED.swap(0, Ordering::Relaxed);
        log::info!("WishFinder sound: last {SUMMARY_UPDATES} updates: {others} events of other owners, {dropped} dropped");
    }
}

fn log_add(add: &[u32; 6]) {
    let [order, update, item, amount, owned, needed] = *add;
    let listed = needed != 0 && owned < needed;
    log::info!("WishFinder add: #{order} update {update} item {item} amount {} owned {owned} needed {needed} wishlisted {listed}", amount as i32);
}
