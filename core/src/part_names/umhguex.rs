//! The monsters umhguex adds, from their break records, the hitboxes on their models, and quest and item texts. Its
//! other monsters are variants of the game's.
use crate::quest_words::Word::{self, *};

pub fn parts(monster: u16) -> Option<&'static [Word]> {
    Some(match monster & 0xff {
        // Qurupeco.
        0x28 => &[Head, Wings],
        // Gigginox.
        0x29 => &[Body, Tail, Head],
        // Great Jaggi, Great Baggi, Great Wroggi and Great Apypos.
        0x35 | 0x36 | 0x3b | 0xac => &[Head],
        // Rukodiora. The wings break in two stages.
        0xa8 => &[Head, Wings, Wings],
        // Kuarusepusu.
        0xaa => &[Head, Tail, Back, FrontLegs, HindLegs],
        // Bogabadorumu, which has no break 2.
        0xab => &[Head, Break, Back, FrontLegs],
        _ => return None,
    })
}
