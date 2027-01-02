//! Exported C API, version 9; the contract is in `wishfinder_core::api` and `API.md`. Callers may be
//! on any thread or inside a hook: nothing here locks or touches files. A sync is copied into a
//! queue that `forge_onUpdate` applies; a search reads the published atomics; the node, step and
//! ownership reads copy values out on the spot.
use crate::{memory, native};
use core::sync::atomic::Ordering;
use wishfinder_core::{
    api::{
        Api, ApiEntry, Batch, CLIENT_EXPORT, Request, SOUND_ACCEPT, SOUND_CANCEL, SOUND_DENY, SmithyNode, VERSION,
        Weapon, to_entry, valid_owner, weapon_category,
    },
    store::{KIND_CRAFT, KIND_UPGRADE, NAME_BYTES, OWN, key},
    weapon_path,
};

#[unsafe(no_mangle)]
pub extern "C" fn wishfinder_api_version() -> u32 {
    VERSION
}

/// The table handed to each plugin's `wishfinder_on_register`.
static API: Api = Api {
    version: VERSION,
    add: wishfinder_add,
    remove: wishfinder_remove,
    sync: wishfinder_sync,
    search: wishfinder_search,
    smithy_node: wishfinder_smithy_node,
    weapon_owned: wishfinder_weapon_owned,
    weapon_step: wishfinder_weapon_step,
    weapon_parent: wishfinder_weapon_parent,
    smithy_sound: wishfinder_smithy_sound,
    target: wishfinder_target,
    protected: wishfinder_protected,
    smithy_entry: wishfinder_smithy_entry,
    armor_piece: wishfinder_armor_piece,
    reserved: 0,
    weapon_parent_full: wishfinder_weapon_parent_full,
};

/// Calls `wishfinder_on_register(&API)` in every loaded NRO that exports it and returns how many
/// were called. For WishFinder's first update: every plugin is loaded and has run its
/// `forge_onInit` by then, in any load order.
pub fn call_plugins() -> u32 {
    let mut called = 0;
    memory::code_mappings(|base| {
        let Some(entry) = wishfinder_core::nro::nro_symbol(&mut memory::Process, base, CLIENT_EXPORT) else {
            return;
        };
        // An ARM function inside mapped code; anything else is not called.
        if entry & 3 != 0 || !memory::executable(entry, 4) {
            return;
        }
        // SAFETY: the plugin exports this name for this call, with this C signature (`API.md`).
        let register = unsafe { core::mem::transmute::<usize, extern "C" fn(*const Api)>(entry as usize) };
        register(&API);
        called += 1;
    });
    called
}

/// # Safety
/// `entries` points at `count` readable `WishFinderEntry` records, or `count` is 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wishfinder_sync(owner: u32, entries: *const ApiEntry, count: u32) -> bool {
    let count = count as usize;
    let address = entries as u32;
    // The caller is another plugin: check the range before reading any of it.
    if !valid_owner(owner)
        || (count > 0
            && (address & 3 != 0
                || count.checked_mul(size_of::<ApiEntry>()).is_none_or(|bytes| !memory::readable(address, bytes))))
    {
        return false;
    }
    let item_max = native::item_max() as u16;
    // SAFETY: the whole range was checked readable and aligned above.
    let read = |i| to_entry(owner, &unsafe { core::ptr::read_volatile(entries.add(i)) }, item_max);
    native::SYNC.push(Batch { owner, entries: (0..count).map(read).collect() });
    true
}

/// # Safety
/// `entry` points at one readable `WishFinderEntry`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wishfinder_add(entry: *const ApiEntry) -> bool {
    let address = entry as u32;
    if address & 3 != 0 || !memory::readable(address, size_of::<ApiEntry>()) {
        return false;
    }
    // SAFETY: the record was checked readable and aligned above.
    let api = unsafe { core::ptr::read_volatile(entry) };
    native::REQUESTS.push(Request::Add(to_entry(OWN, &api, native::item_max() as u16)));
    true
}

/// Adds `entry` to the player's list when it is not there yet, and marks it as a chain target: while
/// it is listed, every step on the way to it refuses removal by the player, and removing it takes
/// those steps with it. The steps are worked out from the weapon step table, so this is for weapon steps.
/// # Safety
/// `entry` points at one readable `WishFinderEntry`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wishfinder_target(entry: *const ApiEntry) -> bool {
    let address = entry as u32;
    if address & 3 != 0 || !memory::readable(address, size_of::<ApiEntry>()) {
        return false;
    }
    // SAFETY: the record was checked readable and aligned above.
    let api = unsafe { core::ptr::read_volatile(entry) };
    native::REQUESTS.push(Request::Target(to_entry(OWN, &api, native::item_max() as u16)));
    true
}

/// True when `key` is on the player's list and a chain target still needs it, so the player's
/// removal of it is refused. Read from the list as WishFinder's last update published it.
#[unsafe(no_mangle)]
pub extern "C" fn wishfinder_protected(key: u32) -> bool {
    native::protected(key)
}

/// The player's removal: refused for a step a chain target needs, and a target takes its chain.
#[unsafe(no_mangle)]
pub extern "C" fn wishfinder_remove(key: u32) -> bool {
    native::REQUESTS.push(Request::Remove(key));
    true
}

#[unsafe(no_mangle)]
pub extern "C" fn wishfinder_search(owner: u32, key: u32) -> bool {
    if owner == OWN { native::listed(key) } else { native::synced(owner, key) }
}

/// # Safety
/// `node` points at one writable, 4-aligned `WishFinderSmithyNode`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wishfinder_smithy_node(node: *mut SmithyNode) -> bool {
    let address = node as u32;
    // False when the Smithy is closed or its weapon list last changed too long ago to act on.
    if address & 3 != 0 || !memory::writable(address, size_of::<SmithyNode>()) || !native::node_fresh() {
        return false;
    }
    let filled = SmithyNode {
        state: native::NODE_STATE.load(Ordering::Relaxed),
        category: native::NODE_CATEGORY.load(Ordering::Relaxed) as u16,
        number: native::NODE_NUMBER.load(Ordering::Relaxed) as u16,
        reserved: [0; 2],
        frame: native::NODE_FRAME.load(Ordering::Relaxed) as u16,
        reserved_tail: [0; 4],
    };
    // SAFETY: the record was checked writable and aligned above; the caller owns it.
    unsafe { core::ptr::write_volatile(node, filled) };
    true
}

/// The armor piece under the Smithy's forge-list cursor, keyed and priced as the game's own row has
/// it, which is the key the forge's finish reports. False when the node is stale, the row is not an
/// armor piece, or the row does not name the window's own number.
/// # Safety
/// `entry` points at one writable, 4-aligned `WishFinderEntry`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wishfinder_smithy_entry(entry: *mut ApiEntry) -> bool {
    let address = entry as u32;
    let key = native::NODE_KEY.load(Ordering::Relaxed);
    if address & 3 != 0 || !memory::writable(address, size_of::<ApiEntry>()) || !native::node_fresh() || key == 0 {
        return false;
    }
    let mut filled = ApiEntry { key, items: [0; 4], counts: [0; 4], name: [0; NAME_BYTES] };
    for (i, slot) in native::NODE_ITEMS.iter().enumerate() {
        let pair = slot.load(Ordering::Relaxed);
        (filled.items[i], filled.counts[i]) = ((pair >> 8) as u16, pair as u8);
    }
    let (category, number, level) = (((key >> 16) & 0xff) as u16, key as u16, ((key >> 24) & 0x3f) as u8);
    filled.name = native::equipment_name(category, number, level).unwrap_or([0; NAME_BYTES]);
    // SAFETY: the record was checked writable and aligned above; the caller owns it.
    unsafe { core::ptr::write_volatile(entry, filled) };
    true
}

/// Fills `entry` with the craft of armor piece `number` of armor type `category` (1..5), from the
/// shipped table: keyed as the forge's finish reports it (kind 0, row level 0), its four materials and
/// its name. False when the table carries no such piece or is not loaded.
/// # Safety
/// `entry` points at one writable, 4-aligned `WishFinderEntry`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wishfinder_armor_piece(category: u32, number: u16, entry: *mut ApiEntry) -> bool {
    let address = entry as u32;
    if address & 3 != 0
        || !memory::writable(address, size_of::<ApiEntry>())
        || !(1..=5).contains(&category)
        || number == 0
    {
        return false;
    }
    let table = native::WEAPON_TABLE.load(Ordering::Acquire);
    if table.is_null() {
        return false;
    }
    // SAFETY: published by `settings::update` from bytes leaked for the whole process.
    let Some(step) = (unsafe { &*table }).step(weapon_path::ARMOR_CLASS + category as u16, number, 1) else {
        return false;
    };
    let filled = ApiEntry {
        key: key(KIND_CRAFT, category as u16, number, 0),
        items: step.items,
        counts: step.counts,
        name: native::equipment_name(category as u16, number, 0).unwrap_or([0; NAME_BYTES]),
    };
    // SAFETY: the record was checked writable and aligned above; the caller owns it.
    unsafe { core::ptr::write_volatile(entry, filled) };
    true
}

/// The highest level of that weapon the player owns, `0` for none or an unreadable box.
#[unsafe(no_mangle)]
pub extern "C" fn wishfinder_weapon_owned(category: u32, number: u16) -> u8 {
    if !weapon_category(category) {
        return 0;
    }
    native::weapon_owned(category, number)
}

/// # Safety
/// `entry` points at one writable, 4-aligned `WishFinderEntry`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wishfinder_weapon_step(category: u32, number: u16, level: u8, entry: *mut ApiEntry) -> bool {
    let address = entry as u32;
    if address & 3 != 0
        || !memory::writable(address, size_of::<ApiEntry>())
        || !weapon_category(category)
        || number == 0
        || level == 0
    {
        return false;
    }
    let table = native::WEAPON_TABLE.load(Ordering::Acquire);
    if table.is_null() {
        return false;
    }
    // SAFETY: published by `settings::update` from bytes leaked for the whole process.
    let Some(step) = (unsafe { &*table }).step(category as u16 - 7, number, level as u16) else {
        return false;
    };
    // `level` counts from 1 like the tables; a key and the name call take the game's row byte, which
    // counts from 0. Kind is what prices the step: a create row makes it a craft the Forge screen
    // reports, a process row makes it the upgrade the Upgrade Equipment screen reports, and
    // `native::finished` clears both for either report. A level with both answers the forge, the
    // shortest way to it.
    let row_level = level - 1;
    let name = native::equipment_name(category as u16, number, row_level).unwrap_or([0; NAME_BYTES]);
    let filled = ApiEntry {
        key: key(if step.crafted { KIND_CRAFT } else { KIND_UPGRADE }, category as u16, number, row_level),
        items: step.items,
        counts: step.counts,
        name,
    };
    // SAFETY: the record was checked writable and aligned above; the caller owns it.
    unsafe { core::ptr::write_volatile(entry, filled) };
    true
}

/// The weapon that level comes out of, its type and level counted as the API counts them. None when the Forge list
/// makes that level (the shortest route needs no parent, even where the table keeps the derive beside the forge),
/// when no table row names the level, or when the table is not loaded.
fn parent(category: u32, number: u16, level: u8) -> Option<Weapon> {
    if !weapon_category(category) || number == 0 || level == 0 {
        return None;
    }
    let table = native::WEAPON_TABLE.load(Ordering::Acquire);
    if table.is_null() {
        return None;
    }
    // SAFETY: published by `settings::update` from bytes leaked for the whole process.
    let table = unsafe { &*table };
    let (weapon_table, level) = (category as u16 - 7, level as u16);
    if table.forged(weapon_table, number, level) {
        return None;
    }
    let (table, number, level) = table.parent(weapon_table, number, level)?;
    Some(Weapon { category: u16::from(table) + 7, number, level: level as u8, reserved: [0; 3] })
}

/// The weapon a level-1 step of `category`/`number` derives from, in the same shape the Smithy
/// reports a weapon: `out` becomes `(parent category) << 16 | (parent number) << 8 | level`, which
/// hands straight back to `wishfinder_weapon_step`. False when `parent` has none, and for a parent
/// number above 255, which does not fit: `wishfinder_weapon_parent_full` answers those.
/// # Safety
/// `out` points at one writable, 4-aligned `uint32_t`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wishfinder_weapon_parent(category: u32, number: u16, level: u8, out: *mut u32) -> bool {
    let address = out as u32;
    if address & 3 != 0 || !memory::writable(address, 4) {
        return false;
    }
    let Some(from) = parent(category, number, level).filter(|from| from.number <= 255) else { return false };
    let packed = u32::from(from.category) << 16 | u32::from(from.number) << 8 | u32::from(from.level);
    // SAFETY: the word was checked writable and aligned above; the caller owns it.
    unsafe { core::ptr::write_volatile(out, packed) };
    true
}

/// The same parent as a record, for a weapon of any number.
/// # Safety
/// `out` points at one writable, 4-aligned `WishFinderWeapon`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wishfinder_weapon_parent_full(
    category: u32,
    number: u16,
    level: u8,
    out: *mut Weapon,
) -> bool {
    let address = out as u32;
    if address & 3 != 0 || !memory::writable(address, size_of::<Weapon>()) {
        return false;
    }
    let Some(from) = parent(category, number, level) else { return false };
    // SAFETY: the record was checked writable and aligned above; the caller owns it.
    unsafe { core::ptr::write_volatile(out, from) };
    true
}

/// Plays the Smithy's own tone for an API result. False for an unknown kind.
#[unsafe(no_mangle)]
pub extern "C" fn wishfinder_smithy_sound(kind: u8) -> bool {
    let code = match kind {
        SOUND_ACCEPT => 1,
        SOUND_CANCEL => 2,
        SOUND_DENY => 3,
        _ => return false,
    };
    native::sound(code);
    true
}
