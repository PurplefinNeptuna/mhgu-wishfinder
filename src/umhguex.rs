//! The expansion mod umhguex beside WishFinder: its quests, rewards and weapon types (`wishfinder_core::umhguex`).
//!
//! Its quests are in no file. It hooks the resource manager's create (vtable slot 0x30) and, for a quest's path,
//! builds the archive in memory and hands the manager a stream of it through slot 0x34, `0xbca65c`. WishFinder asks
//! for each archive the same way and copies the stream there, so the game never loads it.
use crate::memory::{self, BASE};
use alloc::{format, string::String, vec, vec::Vec};
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering};
use wishfinder_core::umhguex::{Added, read};

const FILE: &str = "app:/nativeNX/plugins/mhgu_loader.nro";

/// Set once its tables have been read.
static LOADED: AtomicBool = AtomicBool::new(false);
/// Whether `wl_resource_stream` is installed; without it no quest archive can be had.
pub static STREAM_HOOKED: AtomicBool = AtomicBool::new(false);

pub fn installed() -> bool {
    forge::fs::file_exists(FILE)
}
pub fn loaded() -> bool {
    LOADED.load(Ordering::Relaxed)
}
/// What it adds, or None without it. Its tables are filled before the first update.
pub fn added() -> Option<Added> {
    let mut found = None;
    memory::code_mappings(|base| {
        if found.is_none() {
            found = read(&mut memory::Process, base);
        }
    });
    LOADED.store(found.is_some(), Ordering::Relaxed);
    if let Some(added) = &mut found
        && !STREAM_HOOKED.load(Ordering::Relaxed)
    {
        added.quests.clear();
    }
    found
}

/// The resource manager, its create slot, and the class object of `rArchive`, whose name is the word at +4.
const RESOURCE_CELL: u32 = 0x2126a64;
const CREATE_SLOT: u32 = 0x30;
const RELEASE: u32 = 0xbc8414;
const ARCHIVE_DTI: u32 = 0x2124df0;

/// The archive WishFinder is asking for. The hook knows it by its path's address, which umhguex passes on.
struct Request {
    path: String,
    bytes: Vec<u8>,
}
static REQUEST: AtomicPtr<Request> = AtomicPtr::new(core::ptr::null_mut());

/// The bytes of one of its quest archives. Only from `forge_onUpdate`.
pub fn quest_archive(quest: u32) -> Option<Vec<u8>> {
    let base = BASE.load(Ordering::Relaxed);
    let name = memory::word(base + ARCHIVE_DTI + 4)?;
    let mut text = [0; 9];
    if !memory::copy(name, &mut text) || &text != b"rArchive\0" {
        return None;
    }
    let manager = memory::word(base + RESOURCE_CELL).filter(|&manager| manager != 0)?;
    let create = memory::word(memory::word(manager)?.checked_add(CREATE_SLOT)?)?;
    if !memory::executable(create, 4) {
        return None;
    }
    let mut request = Request { path: format!("loc\\arc\\quest\\q{quest:07}\0"), bytes: Vec::new() };
    let path = request.path.as_ptr() as u32;
    REQUEST.store(&mut request, Ordering::Release);
    // SAFETY: the manager's own create(this, class, path, mode) with a path and request that outlive the call.
    let archive = unsafe {
        let create: unsafe extern "C" fn(u32, u32, u32, u32) -> u32 = core::mem::transmute(create as usize);
        create(manager, base + ARCHIVE_DTI, path, 1)
    };
    REQUEST.store(core::ptr::null_mut(), Ordering::Release);
    if archive != 0 {
        // The game holds this archive already and gave it without a stream: give the reference back.
        // SAFETY: create's result, released once.
        unsafe {
            let release: unsafe extern "C" fn(u32, u32) = core::mem::transmute((base + RELEASE) as usize);
            release(manager, archive);
        }
    }
    (!request.bytes.is_empty()).then_some(request.bytes)
}

/// Copies the stream {vtable, u32 data, u32, u32 size} of the archive being asked for.
fn take(stream: u32, path: u32) -> bool {
    // SAFETY: set only while `quest_archive` waits in the call that leads here, on the same thread. Another thread's
    // path has another address, and the address is all that is compared before the match.
    let Some(request) = (unsafe { REQUEST.load(Ordering::Acquire).as_mut() }) else { return false };
    if path != request.path.as_ptr() as u32 {
        return false;
    }
    if let (Some(data), Some(size)) = (memory::word(stream + 4), memory::word(stream + 12))
        && memory::readable(data, size as usize)
    {
        request.bytes = vec![0; size as usize];
        memory::copy(data, &mut request.bytes);
    }
    true
}

#[unsafe(no_mangle)]
pub static wl_resource_stream_original: AtomicU32 = AtomicU32::new(0);
/// `0xbca65c`, `sResource`'s create from a stream. For WishFinder's own request nothing is created, and umhguex frees
/// the archive as it does after any failed create.
/// # Safety
/// Called by the game with its own arguments.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wl_resource_stream(this: u32, stream: u32, class: u32, path: u32, mode: u32) -> u32 {
    if take(stream, path) {
        return 0;
    }
    let original = wl_resource_stream_original.load(Ordering::Acquire);
    if original == 0 {
        return 0;
    }
    // SAFETY: the trampoline of the same function, with the same five arguments.
    let call: unsafe extern "C" fn(u32, u32, u32, u32, u32) -> u32 =
        unsafe { core::mem::transmute(original as usize) };
    unsafe { call(this, stream, class, path, mode) }
}
