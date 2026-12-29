//! Checked file adapter. Forge owns the counted save-data mount.
//! Stock ScopedMount panics on mount failure; Reader asserts on short reads,
//! Writer ignores partial writes, and neither exposes checked flush/commit.
//! Only these missing error paths use the verified ARM32 SDK ABI. Forge 1.5.1's `fs` module
//! also has no directory listing, offset read, free-space query or decompression, which the
//! quest table build needs, so those use the game's SDK too: `nn::fs` and
//! `nn::util::DecompressZlib`, all exported by its `sdk` module (`scripts/verify.py`).
use alloc::{format, string::String, vec, vec::Vec};
use core::ffi::{CStr, c_char};
use wishfinder_core::quest_build::Romfs;
use crate::save_lock::SaveLock;
use wishfinder_core::text::Files;
/// WishFinder's files live in their own folder, so the save folder's root holds only the game's and the folder.
const DIR: &CStr = c"savedata:/WishFinder";
const PATH: &[u8] = b"savedata:/WishFinder/wishfinder.ini\0";
/// Where r72 and earlier kept the files: the settings move on the first read, the old table goes when a new one
/// is saved.
const OLD_PATH: &CStr = c"savedata:/wishfinder.ini";
const OLD_CACHE_PATH: &CStr = c"savedata:/wishfinder_quests.bin";
pub const TABLE_BYTES_MAX: usize = 4 * 1024 * 1024;
/// A file WishFinder rebuilds when it is missing or stale, saved only while the save data keeps CACHE_HEADROOM free,
/// with its messages for `write_saved`'s failures.
pub struct Saved {
    path: &'static CStr,
    limit: usize,
    no_room: &'static str,
    open: &'static str,
    write: &'static str,
    commit: &'static str,
}
impl Saved {
    /// Same file: `Saved` values are consts, so their addresses need not match.
    pub fn is(&self, other: &Saved) -> bool {
        self.path == other.path
    }
}
/// The quest table built from the game's files (`quest_build::cache_bytes`).
pub const QUESTS: Saved = Saved {
    path: c"savedata:/WishFinder/wishfinder_quests.bin",
    limit: TABLE_BYTES_MAX + 64,
    no_room: "Not enough save data space to keep the quest table; it is rebuilt each start",
    open: "Could not open the quest table file for writing",
    write: "Could not write the quest table file",
    commit: "Could not commit the quest table file",
};
/// The welcome window's pictures and names (`imitation::cache_bytes`): the 147,456-byte atlas and under 4 KiB of names.
pub const WELCOME: Saved = Saved {
    path: c"savedata:/WishFinder/welcome.bin",
    limit: 256 * 1024,
    no_room: "Not enough save data space to keep the welcome pictures; they are read again next time",
    open: "Could not open the welcome pictures file for writing",
    write: "Could not write the welcome pictures file",
    commit: "Could not commit the welcome pictures file",
};
/// The game's own save file, read (never written) for its downloaded event quests.
const GAME_SAVE: &CStr = c"savedata:/system";
/// Room left after the cache, so the game's own save always fits.
const CACHE_HEADROOM: i64 = 1 << 20;
/// `nn::fs::DirectoryEntry` (nnheaders `fs_types.h`, libnx `FsDirectoryEntry`): name at 0
/// (0x301 bytes), type byte at 0x304 (1 = file), s64 size at 0x308.
const DIRECTORY_ENTRY: usize = 0x310;
const DIRECTORY_BATCH: usize = 32;
/// `OpenDirectoryMode_File`.
const FILES_ONLY: i32 = 2;
/// zlib 1.2.8's inflate state and 32 KiB window, from the work buffer by `0x41ee0`'s bump
/// allocator, which hands out NULL past its end, so a short buffer fails, never overruns.
pub const ZLIB_WORK: usize = 64 * 1024;
/// zlib 1.2.8's `z_stream` on ARM32: 14 words.
#[repr(C)]
struct ZStream {
    next_in: *const u8,
    avail_in: u32,
    total_in: u32,
    next_out: *mut u8,
    avail_out: u32,
    total_out: u32,
    msg: *const u8,
    state: *mut core::ffi::c_void,
    zalloc: Option<unsafe extern "C" fn(*mut core::ffi::c_void, u32, u32) -> *mut core::ffi::c_void>,
    zfree: Option<unsafe extern "C" fn(*mut core::ffi::c_void, *mut core::ffi::c_void)>,
    opaque: *mut core::ffi::c_void,
    data_type: i32,
    adler: u32,
    reserved: u32,
}
#[cfg(target_pointer_width = "32")]
const _: () = assert!(core::mem::size_of::<ZStream>() == 56);
/// zlib's state lives in Forge's heap, whatever allocator the SDK's zlib was built to default to.
unsafe extern "C" fn zlib_alloc(_: *mut core::ffi::c_void, items: u32, size: u32) -> *mut core::ffi::c_void {
    match (items as usize).checked_mul(size as usize) {
        Some(bytes) => unsafe { forge::sys::mem::malloc(bytes) },
        None => core::ptr::null_mut(),
    }
}
unsafe extern "C" fn zlib_free(_: *mut core::ffi::c_void, at: *mut core::ffi::c_void) {
    unsafe { forge::sys::mem::free(at) }
}
/// Pieces read and unpacked at a time by `inflate_each`.
const STREAM_PIECE: usize = 64 * 1024;
unsafe extern "C" {
    #[link_name = "_ZN2nn2fs13OpenDirectoryEPNS0_15DirectoryHandleEPKci"]
    fn open_directory(handle: *mut u32, path: *const c_char, mode: i32) -> u32;
    #[link_name = "_ZN2nn2fs13ReadDirectoryEPxPNS0_14DirectoryEntryENS0_15DirectoryHandleEx"]
    fn read_directory(count: *mut i64, entries: *mut u8, handle: u32, max: i64) -> u32;
    #[link_name = "_ZN2nn2fs14CloseDirectoryENS0_15DirectoryHandleE"]
    fn close_directory(handle: u32);
    #[link_name = "_ZN2nn2fs16GetFreeSpaceSizeEPxPKc"]
    fn free_space(out: *mut i64, path: *const c_char) -> u32;
    /// (out, out size, packed, packed size, work, work size): true when inflate reached the
    /// stream's end (sdk `0x42024`, worker `0x42054`, window bits 15). It reports no length.
    // The SDK's zlib 1.2.8 ("inflate 1.2.8" in its text), for entries too large to unpack whole.
    #[link_name = "nnutilZlib_inflateInit_"]
    fn inflate_init(stream: *mut ZStream, version: *const u8, size: i32) -> i32;
    #[link_name = "nnutilZlib_inflate"]
    fn inflate(stream: *mut ZStream, flush: i32) -> i32;
    #[link_name = "nnutilZlib_inflateEnd"]
    fn inflate_end(stream: *mut ZStream) -> i32;
    #[link_name = "_ZN2nn4util14DecompressZlibEPvjPKvjS1_j"]
    fn decompress_zlib(
        out: *mut u8, out_len: u32, packed: *const u8, packed_len: u32, work: *mut u8, work_len: u32,
    ) -> bool;
    #[link_name = "_ZN2nn2fs23ScopedAutoAbortDisablerC1Ev"]
    fn disable_abort(previous: *mut u32);
    #[link_name = "_ZN2nn2fs25SetCurrentThreadFsContextEPKNS0_9FsContextE"]
    fn restore_context(previous: u32);
    #[link_name = "_ZN2nn2fs14CommitSaveDataEPKc"]
    fn commit(path: *const c_char) -> u32;
    #[link_name = "_ZN2nn2fs8OpenFileEPNS0_10FileHandleEPKci"]
    fn open(handle: *mut u32, path: *const c_char, mode: i32) -> u32;
    #[link_name = "_ZN2nn2fs9CloseFileENS0_10FileHandleE"]
    fn close(handle: u32);
    #[link_name = "_ZN2nn2fs11GetFileSizeEPxNS0_10FileHandleE"]
    fn size(out: *mut i64, handle: u32) -> u32;
    #[link_name = "_ZN2nn2fs8ReadFileENS0_10FileHandleExPvj"]
    fn read(handle: u32, offset: i64, out: *mut u8, len: u32) -> u32;
    #[link_name = "_ZN2nn2fs9WriteFileENS0_10FileHandleExPKvjRKNS0_11WriteOptionE"]
    fn write(handle: u32, offset: i64, bytes: *const u8, len: u32, option: *const u32) -> u32;
    #[link_name = "_ZN2nn2fs9FlushFileENS0_10FileHandleE"]
    fn flush(handle: u32) -> u32;
    #[link_name = "_ZN2nn2fs11SetFileSizeENS0_10FileHandleEx"]
    fn resize(handle: u32, len: i64) -> u32;
    #[link_name = "_ZN2nn2fs10CreateFileEPKcx"]
    fn create(path: *const c_char, len: i64) -> u32;
    #[link_name = "_ZN2nn2fs15CreateDirectoryEPKc"]
    fn create_directory(path: *const c_char) -> u32;
    #[link_name = "_ZN2nn2fs10DeleteFileEPKc"]
    fn delete_file(path: *const c_char) -> u32;
}
/// Make WishFinder's folder. The result is not checked: the folder usually exists already, and a folder that
/// could not be made shows up as the file create that follows failing, which is reported.
/// SAFETY: the save data is mounted.
unsafe fn ensure_dir() {
    unsafe {
        create_directory(DIR.as_ptr());
    }
}
// FileHandle and FsContext pointers are one 32-bit ARM word, unlike generic
// ARM64 nnheaders. i64 offsets use AAPCS even-register/stack alignment.
struct Handle(u32);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            close(self.0);
        }
    }
}
pub struct Storage {
    previous: u32,
    /// The game's save lock, held from `Files::mount` to `Files::unmount`.
    lock: Option<SaveLock>,
}
impl Storage {
    pub fn new() -> Self {
        let mut previous = 0;
        // SAFETY: SDK writes the previous thread-local context into one word;
        // Drop restores it after all file handles and the counted mount close.
        unsafe {
            disable_abort(&mut previous);
        }
        Self { previous, lock: None }
    }
}
impl Drop for Storage {
    fn drop(&mut self) {
        unsafe {
            restore_context(self.previous);
        }
    }
}
/// Ok(false) means the file cannot be opened, so it is absent or not mounted yet.
fn read_file(path: *const c_char, limit: usize, out: &mut Vec<u8>) -> Result<bool, &'static str> {
    // SAFETY: the path is NUL terminated, the buffer is sized to the checked
    // length, and every successful open is owned by a closing Drop guard.
    unsafe {
        let mut handle = 0;
        if open(&mut handle, path, 1) != 0 {
            return Ok(false);
        }
        let handle = Handle(handle);
        let mut len = 0i64;
        if size(&mut len, handle.0) != 0 {
            return Err("Could not read the file size");
        }
        if len <= 0 || len > limit as i64 {
            return Err("File size is out of range");
        }
        out.resize(len as usize, 0);
        if read(handle.0, 0, out.as_mut_ptr(), len as u32) != 0 {
            return Err("Could not read the file");
        }
        Ok(true)
    }
}
/// WishFinder's text file for a language code (`lang::CODES`), from the plugin's folder in the RomFS. Ok(None) when
/// the file is absent; Err when it cannot be read, is too large or is not UTF-8.
pub fn read_lang(code: &str) -> Result<Option<String>, &'static str> {
    let _storage = Storage::new();
    let path = format!("app:/nativeNX/plugins/wishfinder/lang/lang_{code}.txt\0");
    let mut bytes = Vec::new();
    if !read_file(path.as_ptr().cast(), wishfinder_core::lang::MAX_FILE_BYTES, &mut bytes)? {
        return Ok(None);
    }
    String::from_utf8(bytes).map(Some).map_err(|_| "a text file is not UTF-8")
}
struct Directory(u32);
impl Drop for Directory {
    fn drop(&mut self) {
        unsafe { close_directory(self.0) }
    }
}
/// The files directly in `dir` (an `app:/` path), as (name, size). None when it cannot be listed.
pub fn list_files(dir: &str) -> Option<Vec<(String, u64)>> {
    let _storage = Storage::new();
    let path = format!("{dir}\0");
    // u64 words: the SDK stores each entry's s64 size at an 8-aligned offset.
    let mut buffer = vec![0u64; DIRECTORY_ENTRY / 8 * DIRECTORY_BATCH];
    let mut out = Vec::new();
    // SAFETY: the path is NUL terminated; the buffer holds DIRECTORY_BATCH entries and the SDK
    // writes at most the count it is given; the handle is closed by Directory's Drop.
    unsafe {
        let mut handle = 0;
        if open_directory(&mut handle, path.as_ptr().cast(), FILES_ONLY) != 0 {
            return None;
        }
        let handle = Directory(handle);
        loop {
            let mut count = 0i64;
            if read_directory(&mut count, buffer.as_mut_ptr().cast(), handle.0, DIRECTORY_BATCH as i64) != 0 {
                return None;
            }
            if count <= 0 {
                break;
            }
            let bytes = core::slice::from_raw_parts(buffer.as_ptr().cast::<u8>(), buffer.len() * 8);
            for entry in bytes.chunks_exact(DIRECTORY_ENTRY).take(count.min(DIRECTORY_BATCH as i64) as usize) {
                let name = entry[..0x301].split(|&b| b == 0).next().unwrap_or(&[]);
                let size = i64::from_le_bytes(entry[0x308..0x310].try_into().unwrap());
                if entry[0x304] == 1
                    && size >= 0
                    && let Ok(name) = core::str::from_utf8(name)
                {
                    out.push((String::from(name), size as u64));
                }
            }
            // Far past any game folder (1,857 quest files): a listing that never ends is refused.
            if out.len() > 65536 {
                return None;
            }
        }
    }
    Some(out)
}
/// The size of one `app:/` file, None when it cannot be opened.
pub fn file_size(path: &str) -> Option<u64> {
    let _storage = Storage::new();
    let path = format!("{path}\0");
    // SAFETY: NUL-terminated path; the handle is closed by Handle's Drop.
    unsafe {
        let mut handle = 0;
        if open(&mut handle, path.as_ptr().cast(), 1) != 0 {
            return None;
        }
        let handle = Handle(handle);
        let mut len = 0i64;
        (size(&mut len, handle.0) == 0 && len >= 0).then_some(len as u64)
    }
}
/// The game's files under `app:/nativeNX/`, for one build step. Keeps the last file open,
/// because each archive is read in a few pieces; Drop closes it and restores the FS context.
pub struct GameFiles<'a> {
    open: Option<(String, Handle, u64)>,
    work: &'a mut [u8],
    _storage: Storage,
}
impl<'a> GameFiles<'a> {
    pub fn new(work: &'a mut [u8]) -> Self {
        Self { open: None, work, _storage: Storage::new() }
    }
}
impl Drop for GameFiles<'_> {
    fn drop(&mut self) {
        // The handle closes before Storage restores the context.
        self.open = None;
    }
}
impl Romfs for GameFiles<'_> {
    fn read(&mut self, path: &str, offset: u32, out: &mut [u8]) -> bool {
        if self.open.as_ref().is_none_or(|(p, _, _)| p != path) {
            self.open = None;
            let full = format!("app:/nativeNX/{path}\0");
            // SAFETY: NUL-terminated path; the handle is owned by Handle's Drop.
            unsafe {
                let mut handle = 0;
                if open(&mut handle, full.as_ptr().cast(), 1) != 0 {
                    return false;
                }
                let handle = Handle(handle);
                let mut len = 0i64;
                if size(&mut len, handle.0) != 0 || len < 0 {
                    return false;
                }
                self.open = Some((String::from(path), handle, len as u64));
            }
        }
        let Some((_, handle, len)) = &self.open else { return false };
        if offset as u64 + out.len() as u64 > *len {
            return false;
        }
        // SAFETY: the buffer is valid for out.len() bytes and the range lies inside the file.
        out.is_empty() || unsafe { read(handle.0, offset as i64, out.as_mut_ptr(), out.len() as u32) == 0 }
    }
    /// Reads and unpacks `STREAM_PIECE` bytes at a time, so a large entry (an 8 MiB atlas) never sits in memory whole.
    fn inflate_each(
        &mut self, path: &str, offset: u32, packed: usize, unpacked: usize, sink: &mut dyn FnMut(usize, &[u8]) -> bool,
    ) -> bool {
        let mut input = vec![0u8; STREAM_PIECE];
        let mut out = vec![0u8; STREAM_PIECE];
        let mut stream = ZStream {
            next_in: core::ptr::null(),
            avail_in: 0,
            total_in: 0,
            next_out: core::ptr::null_mut(),
            avail_out: 0,
            total_out: 0,
            msg: core::ptr::null(),
            state: core::ptr::null_mut(),
            zalloc: Some(zlib_alloc),
            zfree: Some(zlib_free),
            opaque: core::ptr::null_mut(),
            data_type: 0,
            adler: 0,
            reserved: 0,
        };
        // SAFETY: the stream outlives every call below and inflate_end runs on every path after a good init.
        if unsafe { inflate_init(&mut stream, c"1.2.8".as_ptr().cast(), 56) } != 0 {
            return false;
        }
        let (mut read, mut produced, mut ok) = (0usize, 0usize, false);
        loop {
            if stream.avail_in == 0 && read < packed {
                let n = STREAM_PIECE.min(packed - read);
                if !self.read(path, offset + read as u32, &mut input[..n]) {
                    break;
                }
                stream.next_in = input.as_ptr();
                stream.avail_in = n as u32;
                read += n;
            }
            stream.next_out = out.as_mut_ptr();
            stream.avail_out = STREAM_PIECE as u32;
            // SAFETY: both buffers are valid for the lengths set in the stream.
            let result = unsafe { inflate(&mut stream, 0) };
            let got = STREAM_PIECE - stream.avail_out as usize;
            if got > 0 {
                if !sink(produced, &out[..got]) {
                    break;
                }
                produced += got;
            }
            // 1 is Z_STREAM_END; anything but 0 (Z_OK) is an error, and Z_OK with nothing left to read is a short
            // entry.
            if result == 1 {
                ok = produced == unpacked;
                break;
            }
            if result != 0 || (got == 0 && stream.avail_in == 0 && read >= packed) {
                break;
            }
        }
        // SAFETY: initialised above.
        unsafe { inflate_end(&mut stream) };
        ok
    }
    fn inflate(&mut self, packed: &[u8], out: &mut [u8]) -> bool {
        // SAFETY: every buffer is valid for the length passed; the SDK allocates only inside work.
        unsafe {
            decompress_zlib(
                out.as_mut_ptr(),
                out.len() as u32,
                packed.as_ptr(),
                packed.len() as u32,
                self.work.as_mut_ptr(),
                self.work.len() as u32,
            )
        }
    }
}
/// A saved file, if there is one. Ok(false): none, or the save data is not mounted.
pub fn read_saved(file: &Saved, out: &mut Vec<u8>) -> Result<bool, &'static str> {
    let _storage = Storage::new();
    if !forge::fs::savedata::mount() {
        return Ok(false);
    }
    let result = read_file(file.path.as_ptr(), file.limit, out);
    forge::fs::savedata::unmount();
    result
}
/// The downloaded event quests in the game's save file (`quests::event_slot`), read-only: the header's
/// shared section, then each slot's first twelve bytes. Err when the save is not mounted or the file
/// cannot be read; Ok with no quests when no slot matches.
pub fn read_event_quests(out: &mut Vec<u32>) -> Result<(), &'static str> {
    use wishfinder_core::quests::{EVENT_SECTION_WORD, EVENT_SLOT_BYTES, EVENT_SLOTS, EVENT_SLOTS_AT, event_slot};
    let _storage = Storage::new();
    if !forge::fs::savedata::mount() {
        return Err("save data not mounted");
    }
    // SAFETY: NUL-terminated path, buffers sized to each read, the handle closed by its guard
    // before the unmount below.
    let result = unsafe {
        (|| {
            let mut handle = 0;
            if open(&mut handle, GAME_SAVE.as_ptr(), 1) != 0 {
                return Err("could not open the game's save file");
            }
            let handle = Handle(handle);
            let mut len = 0i64;
            let mut header = [0u8; 0x40];
            if size(&mut len, handle.0) != 0 || read(handle.0, 0, header.as_mut_ptr(), 0x40) != 0 {
                return Err("could not read the game's save file");
            }
            let word = &header[EVENT_SECTION_WORD..EVENT_SECTION_WORD + 4];
            let section = u32::from_le_bytes(word.try_into().unwrap()) as i64;
            let first = section + EVENT_SLOTS_AT as i64;
            if first + EVENT_SLOTS as i64 * EVENT_SLOT_BYTES as i64 > len {
                return Err("the game's save file is not the known layout");
            }
            for slot in 0..EVENT_SLOTS as i64 {
                let mut head = [0u8; 12];
                if read(handle.0, first + slot * EVENT_SLOT_BYTES as i64, head.as_mut_ptr(), 12) != 0 {
                    return Err("could not read the game's save file");
                }
                out.extend(event_slot(&head));
            }
            Ok(())
        })()
    };
    forge::fs::savedata::unmount();
    result
}
/// `write_saved` found the game saving (or no save lock yet): keep the bytes and try again later.
pub const SAVE_BUSY: &str = "The game is saving";
/// Save a rebuilt file in WishFinder's folder, only while the save data keeps CACHE_HEADROOM free.
pub fn write_saved(file: &Saved, bytes: &[u8]) -> Result<(), &'static str> {
    let _storage = Storage::new();
    // Declared before the mount, so it drops after the unmount below (and its commit) has run.
    let _lock = SaveLock::take().ok_or(SAVE_BUSY)?;
    if !forge::fs::savedata::mount() {
        return Err("Could not mount the save data");
    }
    let result = unsafe { write_saved_mounted(file, bytes) };
    forge::fs::savedata::unmount();
    result
}
/// Whether the save data holds `bytes` more and still keeps CACHE_HEADROOM free. The save data is mounted.
fn room_for(bytes: i64) -> Result<bool, &'static str> {
    let mut free = 0i64;
    // SAFETY: a NUL-terminated path and one i64 to write.
    if unsafe { free_space(&mut free, c"savedata:/".as_ptr()) } != 0 {
        return Err("Could not read the save data's free space");
    }
    Ok(free >= bytes + CACHE_HEADROOM)
}
/// Makes the file when it is missing and replaces its contents. The handle closes before it returns.
/// SAFETY: a NUL-terminated path, the save data is mounted and no other handle to the file is open.
unsafe fn write_file(
    path: *const c_char, bytes: &[u8], open_error: &'static str, write_error: &'static str,
) -> Result<(), &'static str> {
    unsafe {
        let mut handle = 0;
        if open(&mut handle, path, 2) != 0
            && (create(path, bytes.len() as i64) != 0 || open(&mut handle, path, 2) != 0)
        {
            return Err(open_error);
        }
        let handle = Handle(handle);
        const FLUSH: u32 = 1;
        if resize(handle.0, bytes.len() as i64) != 0
            || write(handle.0, 0, bytes.as_ptr(), bytes.len() as u32, &FLUSH) != 0
            || flush(handle.0) != 0
        {
            return Err(write_error);
        }
        Ok(())
    }
}
/// SAFETY: the save data is mounted and no other handle to the file is open.
unsafe fn write_saved_mounted(file: &Saved, bytes: &[u8]) -> Result<(), &'static str> {
    unsafe {
        if !room_for(bytes.len() as i64)? {
            return Err(file.no_room);
        }
        ensure_dir();
        write_file(file.path.as_ptr(), bytes, file.open, file.write)?;
        // r72's root table goes with the first commit here; absent after that, so the result is not checked.
        delete_file(OLD_CACHE_PATH.as_ptr());
        if commit(c"savedata".as_ptr()) != 0 {
            return Err(file.commit);
        }
        Ok(())
    }
}
impl Files for Storage {
    /// A game save in progress reads as storage not available yet, which the settings retry.
    fn mount(&mut self) -> bool {
        let Some(lock) = SaveLock::take() else { return false };
        if !forge::fs::savedata::mount() {
            return false;
        }
        self.lock = Some(lock);
        true
    }
    fn unmount(&mut self) {
        forge::fs::savedata::unmount();
        self.lock = None;
    }
    fn read(&mut self, out: &mut Vec<u8>) -> Result<bool, &'static str> {
        out.clear();
        if read_file(PATH.as_ptr().cast(), u32::MAX as usize, out)? {
            // Root copies beside the folder (a host's save sync brings them back) go at the session's first read,
            // which is the load, so a save's read-back never commits early.
            if !ROOT_CHECKED.swap(true, core::sync::atomic::Ordering::Relaxed) && unsafe { remove_root_files() } {
                if self.commit() {
                    log::info!("WishFinder removed its old files from the save folder's root");
                } else {
                    log::error!("WishFinder: could not remove its old files from the save folder's root");
                }
            }
            return Ok(true);
        }
        if !read_file(OLD_PATH.as_ptr(), u32::MAX as usize, out)? {
            return Ok(false);
        }
        // An r72-or-earlier file at the root: copy it into the folder, where `write` also deletes it, in one commit.
        // On failure the old file stays and is read again next start, so the settings still load.
        let moved = self.write(out).is_ok() && self.commit();
        if moved {
            log::info!("WishFinder moved wishfinder.ini into the WishFinder folder");
        } else {
            log::error!("WishFinder: could not move wishfinder.ini into the WishFinder folder; using the old one");
        }
        Ok(true)
    }
    fn write(&mut self, text: &[u8]) -> Result<(), &'static str> {
        unsafe {
            ensure_dir();
            write_settings(text)?;
            // Every save, not only the move: a host that copies a save back without deleting brings the root files
            // back. Absent almost always.
            remove_root_files();
            Ok(())
        }
    }
    fn commit(&mut self) -> bool {
        unsafe { commit(c"savedata".as_ptr()) == 0 }
    }
}
/// Whether the read ran once this session, so root copies are looked for once.
static ROOT_CHECKED: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
/// Delete r72's root `wishfinder.ini` and `wishfinder_quests.bin`; true when either was there. A delete that finds
/// nothing fails, which is the usual case and not an error.
/// SAFETY: the save data is mounted and neither file is open.
unsafe fn remove_root_files() -> bool {
    unsafe {
        let ini = delete_file(OLD_PATH.as_ptr()) == 0;
        let table = delete_file(OLD_CACHE_PATH.as_ptr()) == 0;
        ini || table
    }
}
/// A list up to this size saves whatever is free, so a nearly full save never stops a normal list.
const SMALL_SETTINGS: usize = 64 * 1024;
/// SAFETY: the save data is mounted, WishFinder's folder exists and no other handle to the file is open.
unsafe fn write_settings(text: &[u8]) -> Result<(), &'static str> {
    if text.len() > SMALL_SETTINGS && !room_for(text.len() as i64)? {
        return Err("Not enough save data space for the wishlist");
    }
    let path = PATH.as_ptr().cast();
    unsafe { write_file(path, text, "Could not open wishfinder.ini for writing", "Could not write wishfinder.ini") }
}
