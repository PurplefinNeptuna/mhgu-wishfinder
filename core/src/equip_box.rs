//! How many hunter records `sEquipBox` holds. MHGU Definitive Edition 4.0.2 and later grows it in place on PC and
//! emulators: at start it rewrites the size the boot allocates, a `movw`/`movt` pair at main+0x3d9270 and
//! main+0x3d9278, from 0x3fbf4 to 0x73828. The records stay 44 bytes each from +0x1c and run to 4000. On every
//! character load the mod clears records 2000 to 3999 and refills them only from its own save, which it reads only
//! where it allows 4000 this session. So reading all 4000 counts no gear that is not there.

/// Records in the game's own box.
pub const GAME_RECORDS: u32 = 2000;
/// Records in Definitive Edition's grown box.
pub const DE_RECORDS: u32 = 4000;
/// The `movw` of the boot's `sEquipBox` size, main-relative.
pub const SIZE_MOVW: u32 = 0x3d9270;
/// The `movt` of the same size, main-relative.
pub const SIZE_MOVT: u32 = 0x3d9278;
/// `sEquipBox`'s size in Definitive Edition's layout.
const DE_SIZE: u32 = 0x73828;
/// ARM A1 `movw` and `movt` (bits 20..27); bits 16..19 and 0..11 hold the 16-bit immediate.
const MOVW: u32 = 0x0300_0000;
const MOVT: u32 = 0x0340_0000;

fn imm16(word: u32, opcode: u32) -> Option<u32> {
    (word & 0x0ff0_0000 == opcode).then_some((word >> 4 & 0xf000) | (word & 0xfff))
}

/// The records to read, from the words at `SIZE_MOVW` and `SIZE_MOVT`: `DE_RECORDS` when they build
/// Definitive Edition's size, otherwise `GAME_RECORDS`.
pub fn records(movw: u32, movt: u32) -> u32 {
    let size = imm16(movw, MOVW).zip(imm16(movt, MOVT)).map(|(low, high)| high << 16 | low);
    if size == Some(DE_SIZE) { DE_RECORDS } else { GAME_RECORDS }
}
