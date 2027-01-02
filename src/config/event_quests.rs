//! The downloaded event quests, read from the game's own save file.
use super::*;

/// The game's own save file, read (never written) for its downloaded event quests.
const GAME_SAVE: &CStr = c"savedata:/system";
/// umhguex gives the game this file in its place, with the event quests where `system` has them.
const UMHGUEX_SAVE: &CStr = c"savedata:/mhgu-loader";
const UMHGUEX_FILE: &str = "app:/nativeNX/plugins/mhgu_loader.nro";
/// The downloaded event quests in the game's save file (`quests::event_slot`), read-only: the header's
/// shared section, then each slot's first twelve bytes. Err when the save is not mounted or the file
/// cannot be read; Ok with no quests when no slot matches.
pub fn read_event_quests(out: &mut Vec<u32>) -> Result<(), &'static str> {
    use wishfinder_core::quests::{EVENT_SECTION_WORD, EVENT_SLOT_BYTES, EVENT_SLOTS, EVENT_SLOTS_AT, event_slot};
    let save = if forge::fs::file_exists(UMHGUEX_FILE) { UMHGUEX_SAVE } else { GAME_SAVE };
    let _storage = Storage::new();
    if !forge::fs::savedata::mount() {
        return Err("save data not mounted");
    }
    // SAFETY: NUL-terminated path, buffers sized to each read, the handle closed by its guard
    // before the unmount below.
    let result = unsafe {
        (|| {
            let mut handle = 0;
            if open(&mut handle, save.as_ptr(), 1) != 0 {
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
