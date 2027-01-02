//! Where the smithy's window keeps the entries of its craft and decoration lists: six bytes each, {u16 record, u8
//! piece, u8 status, u16 level}. The game has them at +0xcc; umhguex moves them to +0x3400 for a longer list and
//! rewrites the offset in the game's own code, so that code says where they are.

/// The `add r0, r4, #offset` of the list builder `0x6f9438`, main-relative.
pub const OFFSET_ADD: u32 = 0x6f9454;
/// ARM A1 `add r0, r4, #imm`; bits 0..11 hold the rotated immediate.
const ADD_R0_R4: u32 = 0xe284_0000;

/// The entries' offset in the window from the word at `OFFSET_ADD`, or None when it is another instruction.
pub fn entries(word: u32) -> Option<u32> {
    (word & 0xffff_f000 == ADD_R0_R4).then(|| (word & 0xff).rotate_right((word >> 8 & 0xf) * 2))
}
