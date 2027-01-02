//! The part each of a monster's breaks is: one list for the game and one for each expansion mod. Two mods can give one
//! number to different monsters, so only the installed mod's list is read, before the game's.
use crate::quest_words::Word;

pub mod definitive_edition;
pub mod game;
pub mod umhguex;

/// The expansion mod the game runs with.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(u8)]
pub enum Expansion {
    None,
    DefinitiveEdition,
    Umhguex,
}
impl Expansion {
    pub fn from_u8(value: u8) -> Self {
        [Self::None, Self::DefinitiveEdition, Self::Umhguex].get(value as usize).copied().unwrap_or(Self::None)
    }
}

/// The parts a monster's breaks 1 to 5 are, `Word::Break` for one not known. A variant breaks the parts of its base
/// monster (checked for both expansions too), except Chaotic Gore Magala.
pub fn parts(expansion: Expansion, monster: u16) -> &'static [Word] {
    // Small monsters.
    if monster >= 0x1000 {
        return &[];
    }
    let added = match expansion {
        Expansion::None => None,
        Expansion::DefinitiveEdition => definitive_edition::parts(monster),
        Expansion::Umhguex => umhguex::parts(monster),
    };
    added.or_else(|| game::parts(monster)).unwrap_or(&[])
}
