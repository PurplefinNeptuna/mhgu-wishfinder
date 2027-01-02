//! The words of the quest pages (`quest_page`), and how a monster gives a list.
use crate::{
    part_names::{Expansion, parts},
    ways::*,
};

/// One of the pages' words, as an index into `WORDS`. The parts come last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Word {
    Percent,
    From,
    Intruder,
    Monster,
    Reward,
    Gathering,
    Fishing,
    FishingBait,
    Area,
    Areas,
    Camp,
    Secret,
    Carve,
    Sever,
    Capture,
    Frenzy,
    Dropped,
    Shed,
    Break,
    BreakPart,
    Back,
    Blowholes,
    Body,
    Braces,
    Chest,
    Claws,
    Crest,
    Ears,
    Fangs,
    Feelers,
    FrontLegs,
    Gills,
    Head,
    HindLegs,
    Horn,
    Hump,
    Jaw,
    Legs,
    Mane,
    Shell,
    Shoulders,
    Spikes,
    Stomach,
    Tail,
    TopFin,
    Trunk,
    Wingarms,
    Wings,
}
/// Each word's language file key and its English, in `Word` order.
pub const WORDS: [(&str, &str); Word::Wings as usize + 1] = [
    ("quest.percent", "{way} ({n}%)"),
    ("quest.from", "{name}: {way}"),
    ("quest.intruder", "{name} (Intruder {n}%)"),
    ("quest.monster", "Monster"),
    ("quest.reward", "Reward"),
    ("quest.gathering", "Gathering"),
    ("quest.fishing", "Fishing"),
    ("quest.fishing_bait", "Fishing with {bait}"),
    ("quest.area", "Area {n}"),
    ("quest.areas", "Areas {n}"),
    ("quest.camp", "Camp"),
    ("quest.secret", "Secret area"),
    ("quest.carve", "carve"),
    ("quest.sever", "sever Tail"),
    ("quest.capture", "capture"),
    ("quest.frenzy", "frenzy"),
    ("quest.dropped", "shiny drop"),
    ("quest.shed", "shed"),
    ("quest.break", "break"),
    ("quest.break_part", "break {part}"),
    ("part.back", "Back"),
    ("part.blowholes", "Blowholes"),
    ("part.body", "Body"),
    ("part.braces", "Braces"),
    ("part.chest", "Chest"),
    ("part.claws", "Claws"),
    ("part.crest", "Crest"),
    ("part.ears", "Ears"),
    ("part.fangs", "Fangs"),
    ("part.feelers", "Feelers"),
    ("part.front_legs", "Front Legs"),
    ("part.gills", "Gills"),
    ("part.head", "Head"),
    ("part.hind_legs", "Hind Legs"),
    ("part.horn", "Horn"),
    ("part.hump", "Hump"),
    ("part.jaw", "Jaw"),
    ("part.legs", "Legs"),
    ("part.mane", "Mane"),
    ("part.shell", "Shell"),
    ("part.shoulders", "Shoulders"),
    ("part.spikes", "Spikes"),
    ("part.stomach", "Stomach"),
    ("part.tail", "Tail"),
    ("part.top_fin", "Top Fin"),
    ("part.trunk", "Trunk"),
    ("part.wingarms", "Wingarms"),
    ("part.wings", "Wings"),
];
/// One language's words, in `Word` order.
pub struct Words<'a>(pub [&'a str; WORDS.len()]);
impl Words<'static> {
    pub const ENGLISH: Self = {
        let mut out = [""; WORDS.len()];
        let mut i = 0;
        while i < out.len() {
            out[i] = WORDS[i].1;
            i += 1;
        }
        Self(out)
    };
}
impl<'a> Words<'a> {
    pub fn get(&self, word: Word) -> &'a str {
        self.0[word as usize]
    }
}

/// How a monster's list is won: the verb, and for a break the part, `Word::Break` when it is not known.
pub fn how(expansion: Expansion, monster: u16, tag: u16) -> (Word, Word) {
    let verb = match tag {
        TAIL => Word::Sever,
        CAPTURE => Word::Capture,
        FRENZY => Word::Frenzy,
        // The part these three lose besides the tail: Barroth's head, Crystalbeard Uragaan's jaw and Bloodbath
        // Diablos's horn.
        SEVERED => {
            let part = match monster & 0xff {
                0x2c => Word::Head,
                0x2d => Word::Jaw,
                7 => Word::Horn,
                _ => Word::Break,
            };
            return (Word::Break, part);
        }
        tag if tag > BREAK => {
            let part = parts(expansion, monster).get((tag - BREAK - 1) as usize).copied();
            return (Word::Break, part.unwrap_or(Word::Break));
        }
        tag if tag >= SHED => Word::Shed,
        tag if tag >= DROP => Word::Dropped,
        _ => Word::Carve,
    };
    (verb, Word::Break)
}
