//! The monsters MHGU Definitive Edition adds, from its own notes. Its other monsters are variants of the game's.
use crate::quest_words::Word::{self, *};

pub fn parts(monster: u16) -> Option<&'static [Word]> {
    Some(match monster & 0xff {
        // Gogmazios.
        0x59 => &[Head, Wings, Back, Break, Chest],
        // Dalamadur and Shah Dalamadur.
        0x5a => &[Head, Chest, Back, Claws],
        // Their tail halves.
        0x5b => &[Tail, Tail],
        // Dah'ren Mohran.
        0x5c => &[Horn, Back, Blowholes, Braces],
        // Great Jaggi.
        0x5d => &[Head],
        _ => return None,
    })
}
