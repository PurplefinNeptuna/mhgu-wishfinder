//! Gather-sound diagnostic (`work/wishfinder/SOUND_PLAN.md`, Phases 2 and 2b). While the main hunter
//! is a quest hunter, the hooks queue each motion sound event its own sound sequence runs (the MSS
//! executor `0x4d74f8`), each call to the sound system's request functions (`call_hooks::SITES`)
//! and each add to its pouch (`0x19b7fc`) with the add's caller, numbered in one order. The update
//! keeps events and calls in a ring and logs those from `AROUND` updates before an add to `AROUND`
//! after it, so a gather's window is logged and walking about is not. Layouts: the
//! mhgu-understanding sounds reference. Test scaffolding for the gather sound swap.
use super::*;
use alloc::vec::Vec;

/// Updates logged on each side of a pouch add (30 updates a second).
const AROUND: u32 = 90;
/// Events and calls kept between updates for the window before an add.
const RING: usize = 128;
/// Updates between two counts of the events left out.
const SUMMARY_UPDATES: u32 = 300;
/// The executor's own call of the sequence play `0x4f0be8` is logged as its event instead.
const EXECUTOR: core::ops::Range<u32> = 0x4d74f8..0x4d83e0;
/// `call_hooks::SITES` index of the sequence play.
const SEQUENCE_PLAY: usize = 8;
/// The pickup jingle `0x4eef00`: every call in a quest is logged, window or not, so the log shows
/// whether its hook runs at all.
const PICKUP_JINGLE: u32 = 0x4eef00;
/// The realtime jingle request `0x4ef090(sound, n)`, logged the same way (after any swap).
const REALTIME_JINGLE: u32 = 0x4ef090;
/// `call_hooks::SITES` index of the sound update `0x4eb540(sound)`, which takes the queued requests.
const SOUND_UPDATE: usize = 10;
/// `sSoundControl`'s request slots: 64 of 36 bytes at +0xec (+0 used, +2 kind, +0x10 id, +0x14 word,
/// +0x20 bank; `0x4eeb78`, `0x4eef00`), and its realtime slots: 64 of 16 bytes at +0x9ec (+0 used, +4 a
/// resource, +8 a word, +0xc reset to -2; cleared at `0x4eb5fc`, walked at `0x4eb874`).
const REQUESTS: u32 = 0xec;
const REALTIME: u32 = 0x9ec;
/// The bank pointers the slots name, from +0xc0 (`mpResSeSys`) to +0xe4; a slot's bank is logged as
/// its offset here.
const BANKS: u32 = 0xc0;
/// Request kind 2 is a jingle (`0x4eef00`, `0x4eede8` and the update's own write all store 2):
/// logged whenever it comes in a quest, like the pickup jingle's calls.
const JINGLE_KIND: u8 = 2;

#[derive(Clone, Copy, Default)]
struct Event {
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

#[derive(Clone, Copy, Default)]
struct Call {
    /// The function called (main-relative) and its return address (main-relative).
    site: u32,
    caller: u32,
    /// r0-r3, then the caller's first three stack words.
    args: [u32; 7],
}

/// A request slot that turned used or changed, seen at the start of the sound update.
#[derive(Clone, Copy, Default)]
struct Slot {
    realtime: bool,
    index: u8,
    kind: u8,
    /// The slot's bank as its `sSoundControl` offset (from `BANKS`), else the raw pointer.
    bank: u32,
    id: u32,
    word: u32,
}

#[derive(Clone, Copy)]
enum What {
    Event(Event),
    Call(Call),
    Slot(Slot),
}

#[derive(Clone, Copy)]
struct Record {
    order: u32,
    update: u32,
    what: What,
}
const EMPTY: Record = Record { order: 0, update: 0, what: What::Call(Call { site: 0, caller: 0, args: [0; 7] }) };

/// The main hunter while it is a quest hunter, else 0: set each update, read by the hooks.
static QUEST_HUNTER: AtomicU32 = AtomicU32::new(0);
static ORDER: AtomicU32 = AtomicU32::new(0);
static DROPPED: AtomicU32 = AtomicU32::new(0);
/// Sound events run for another owner (other hunters, monsters) since the last summary.
static OTHER_OWNERS: AtomicU32 = AtomicU32::new(0);
static RECORDS: Mailbox<Record, 128> = Mailbox::new();
/// Order, update, item, amount, the list's owned and needed counts before the add, and the caller.
static ADDS: Mailbox<[u32; 7], 8> = Mailbox::new();

fn queue(what: What) {
    let record = Record { order: ORDER.fetch_add(1, Ordering::Relaxed), update: UPDATES.load(Ordering::Relaxed), what };
    if !RECORDS.push(record) {
        DROPPED.fetch_add(1, Ordering::Relaxed);
    }
}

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
    queue(What::Event(out));
}

/// Before a `call_hooks::SITES` function runs: `saved` is r0-r3, r4, the return address, then
/// three of the caller's stack words.
pub fn sound_call(index: usize, saved: &[u32; 9]) {
    if QUEST_HUNTER.load(Ordering::Relaxed) == 0 {
        return;
    }
    let caller = saved[5].wrapping_sub(base());
    if index == 0 {
        return pouch_add(saved[0], saved[1], saved[2], caller);
    }
    if index == SOUND_UPDATE {
        return slots(saved[0]);
    }
    if index == SEQUENCE_PLAY && EXECUTOR.contains(&caller) {
        return;
    }
    let site = crate::call_hooks::SITES[index];
    queue(What::Call(Call { site, caller, args: [saved[0], saved[1], saved[2], saved[3], saved[6], saved[7], saved[8]] }));
}

/// Each slot's last seen content (0 for free): only the sound update's hook touches it.
static SEEN: [AtomicU32; 128] = [const { AtomicU32::new(0) }; 128];

/// Before the sound update `0x4eb540(sound)` takes this frame's requests: queue each slot that turned
/// used or changed since the last update, whoever queued it.
fn slots(sound: u32) {
    let mut requests = [0u8; 64 * 36];
    let mut realtime = [0u8; 64 * 16];
    let mut banks = [0u8; 0x28];
    if sound == 0
        || !memory::copy(sound + REQUESTS, &mut requests)
        || !memory::copy(sound + REALTIME, &mut realtime)
        || !memory::copy(sound + BANKS, &mut banks)
    {
        return;
    }
    let word = |b: &[u8], at: usize| u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
    let bank = |pointer: u32| {
        (0..banks.len() as u32 / 4).find(|&i| pointer != 0 && word(&banks, i as usize * 4) == pointer).map_or(pointer, |i| BANKS + i * 4)
    };
    for i in 0..64 {
        let s = &requests[i * 36..i * 36 + 36];
        let r = &realtime[i * 16..i * 16 + 16];
        let found = [
            (s[0] != 0).then(|| Slot { realtime: false, index: i as u8, kind: s[2], bank: bank(word(s, 0x20)), id: word(s, 0x10), word: word(s, 0x14) }),
            (r[0] != 0).then(|| Slot { realtime: true, index: i as u8, kind: 0, bank: bank(word(r, 4)), id: word(r, 0xc), word: word(r, 8) }),
        ];
        for (table, slot) in found.into_iter().enumerate() {
            // shortcut: a 32-bit mix of the fields, so an equal request in the same slot on the next frame reads as unchanged.
            let key = slot.map_or(0, |s| 0x8000_0000 | (s.kind as u32) << 24 ^ s.bank.rotate_left(16) ^ s.id ^ s.word.rotate_left(8));
            if SEEN[table * 64 + i].swap(key, Ordering::Relaxed) != key {
                if let Some(s) = slot {
                    queue(What::Slot(s));
                }
            }
        }
    }
}

/// Before `0x19b7fc` adds `amount` of `item` to `pouch`, called from main+`caller`.
fn pouch_add(pouch: u32, item: u32, amount: u32, caller: u32) {
    if cell(POUCH_CELL) != Some(pouch) {
        return;
    }
    let item = item & 0xffff;
    let (owned, needed) = need(item as u16);
    let order = ORDER.fetch_add(1, Ordering::Relaxed);
    if !ADDS.push([order, UPDATES.load(Ordering::Relaxed), item, amount, owned, needed, caller]) {
        DROPPED.fetch_add(1, Ordering::Relaxed);
    }
}

/// The update's state: only `forge_onUpdate` touches it.
struct Window {
    ring: [Record; RING],
    next: usize,
    /// Log records up to this update (after the last add).
    until: u32,
    hunter: u32,
    summary_at: u32,
}
static mut WINDOW: Window = Window { ring: [EMPTY; RING], next: 0, until: 0, hunter: 0, summary_at: 0 };

fn log_record(r: &Record) {
    match &r.what {
        What::Event(e) => {
            let [op, _, count, flags] = e.head;
            log::info!(
                "WishFinder sound: #{} update {} channel {} motion {} ({}:{}) frame {} slot {} type {} op 0x{op:02x} conditions {count} flags {flags} args {:02x?}",
                r.order, r.update, e.channel, e.motion, e.motion / 1000, e.motion % 1000, e.frame, e.slot, e.file_type, e.args
            );
        }
        What::Call(c) => log::info!(
            "WishFinder call: #{} update {} function {:#x} caller main+{:#x} args {:x?}",
            r.order, r.update, c.site, c.caller, c.args
        ),
        What::Slot(s) => log::info!(
            "WishFinder slot: #{} update {} {} {} kind {} bank {:#x} id {:#x} word {:#x}",
            r.order, r.update, if s.realtime { "realtime" } else { "request" }, s.index, s.kind, s.bank, s.id, s.word
        ),
    }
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
    let mut adds: Vec<[u32; 7]> = Vec::new();
    while let Some(add) = ADDS.pop() {
        adds.push(add);
    }
    adds.sort_unstable_by_key(|a| a[0]);
    let mut records: Vec<Record> = Vec::new();
    while let Some(r) = RECORDS.pop() {
        records.push(r);
    }
    records.sort_unstable_by_key(|r| r.order);
    if !adds.is_empty() {
        // The window before the first add: the kept records not yet logged, oldest first.
        let first = adds[0][1];
        let mut kept: Vec<Record> = w.ring.iter().copied().filter(|r| r.update != 0 && r.update + AROUND >= first && r.update > w.until).collect();
        kept.sort_unstable_by_key(|r| r.order);
        kept.iter().for_each(log_record);
        w.ring = [EMPTY; RING];
        w.until = now + AROUND;
    }
    // This update's records and adds in their order.
    let mut a = adds.iter().peekable();
    for r in &records {
        while let Some(add) = a.next_if(|add| add[0] < r.order) {
            log_add(add);
        }
        let always = match r.what {
            What::Call(c) => c.site == PICKUP_JINGLE || c.site == REALTIME_JINGLE,
            What::Slot(s) => !s.realtime && s.kind == JINGLE_KIND,
            What::Event(_) => false,
        };
        if now <= w.until || always {
            log_record(r);
        } else {
            w.ring[w.next] = *r;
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

fn log_add(add: &[u32; 7]) {
    let [order, update, item, amount, owned, needed, caller] = *add;
    let listed = needed != 0 && owned < needed;
    log::info!(
        "WishFinder add: #{order} update {update} item {item} amount {} owned {owned} needed {needed} wishlisted {listed} caller main+{caller:#x}",
        amount as i32
    );
}
