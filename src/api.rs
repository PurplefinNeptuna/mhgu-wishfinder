//! Exported C API, version 1; the contract is in `wishlist_core::api`. Callers may be on
//! any thread or inside a hook: nothing here locks or touches files. A sync is copied
//! into a mailbox that `forge_onUpdate` applies; a search reads the published atomics.
use crate::{memory, native};
use core::sync::atomic::Ordering;
use wishlist_core::{
    api::{ApiEntry, Batch, Request, VERSION, to_entry, valid_owner},
    store::{Entry, MAX_EXTERNAL, Material, OWN},
};

#[unsafe(no_mangle)]
pub extern "C" fn wishlist_api_version() -> u32 {
    VERSION
}

/// # Safety
/// `entries` points at `count` readable `WishlistEntry` records, or `count` is 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wishlist_sync(owner: u32, entries: *const ApiEntry, count: u32) -> bool {
    let count = count as usize;
    let address = entries as u32;
    // The caller is another plugin: check the range before reading any of it.
    if !valid_owner(owner)
        || count > MAX_EXTERNAL
        || (count > 0 && (address & 3 != 0 || !memory::readable(address, count * size_of::<ApiEntry>())))
    {
        return false;
    }
    let blank = Entry { key: 0, owner, materials: [Material::default(); 4], name: [0; 48] };
    let mut batch = Batch { owner, count, entries: [blank; MAX_EXTERNAL] };
    for (i, slot) in batch.entries[..count].iter_mut().enumerate() {
        // SAFETY: the whole range was checked readable and aligned above.
        let api = unsafe { core::ptr::read_volatile(entries.add(i)) };
        *slot = to_entry(owner, &api);
    }
    native::SYNC.push(batch)
}

/// # Safety
/// `entry` points at one readable `WishlistEntry`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wishlist_add(entry: *const ApiEntry) -> bool {
    let address = entry as u32;
    if address & 3 != 0 || !memory::readable(address, size_of::<ApiEntry>()) {
        return false;
    }
    // SAFETY: the record was checked readable and aligned above.
    let api = unsafe { core::ptr::read_volatile(entry) };
    native::REQUESTS.push(Request::Add(to_entry(OWN, &api)))
}

#[unsafe(no_mangle)]
pub extern "C" fn wishlist_remove(key: u32) -> bool {
    native::REQUESTS.push(Request::Remove(key))
}

#[unsafe(no_mangle)]
pub extern "C" fn wishlist_search(owner: u32, key: u32) -> bool {
    if owner == OWN {
        let count = (native::KEY_COUNT.load(Ordering::Acquire) as usize).min(native::KEYS.len());
        return native::KEYS[..count].iter().any(|k| k.load(Ordering::Relaxed) == key);
    }
    let count = (native::EXT_COUNT.load(Ordering::Acquire) as usize).min(MAX_EXTERNAL);
    native::EXT_KEYS[..count]
        .iter()
        .zip(&native::EXT_OWNERS)
        .any(|(k, o)| k.load(Ordering::Relaxed) == key && o.load(Ordering::Relaxed) == owner)
}
