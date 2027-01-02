//! The words of the quest pages (`quest_page`), and the part each break number of a monster stands for.
use crate::ways::*;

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

/// The parts a monster's breaks 1 to 5 are, `Word::Break` for one not known. A variant breaks the parts of its base
/// monster (checked for Definitive Edition's too), except Chaotic Gore Magala. Sources: the game's break subquest
/// texts, Kiranico's and MHGenDatabase's break names, Definitive Edition's notes for its
/// own monsters, and hitboxes on the models for umhguex's, Valstrax's back and Ahtal-Neset's chest and back.
fn parts(monster: u16) -> &'static [Word] {
    use Word::*;
    if monster >= 0x1000 {
        return &[];
    }
    match monster & 0xff {
        1 | 2 => &[Head, Wings, Back],
        3 => &[Head, Body],
        4 => &[Back, Chest],
        5 => &[Head, Back, Stomach, Wings],
        7 => &[Horn, Back],
        8 | 14 | 15 | 16 | 34 | 43 | 61 | 0x5d => &[Head],
        9 => &[Crest],
        10 => &[Wings, Head, TopFin],
        11 | 76 => &[Horn],
        12 => &[Head, Head, Back, Shoulders, Shoulders],
        13 => &[Head, Head, Wings, Chest],
        17 => &[Back, Head, Tail],
        18 => &[Head, Head, Wings, Back],
        19 => &[Shell, Claws],
        20 => &[Shell, Shell, Shell, Claws],
        21 => &[Crest, Claws],
        22 => &[Fangs, Tail],
        23 => &[Horn, Tail],
        24 | 27 => &[Head, Wings],
        25 => &[Horn, Wings],
        32 => &[Head, Claws],
        33 => &[Head, Back, Stomach, Claws],
        36 => &[Head, TopFin],
        37 => &[Wings, Head, Tail],
        38 => &[Jaw, Chest, Back, Claws],
        42 => &[Head, Spikes],
        44 => &[FrontLegs],
        45 => &[Jaw, Tail, Back],
        46 => &[Head, FrontLegs, Chest, Back],
        47 => &[Head, Mane],
        49 => &[Head, Legs, Chest, Back],
        50 | 77 => &[Horn, Wings, Legs],
        55 => &[Horn, Hump],
        56 => &[FrontLegs, Gills],
        57 => &[Head, Back, FrontLegs],
        58 => &[Head, Claws, Claws, Back],
        60 => &[FrontLegs, Head],
        62 => &[Back],
        63 => &[Head, FrontLegs],
        65 => &[Ears, Claws, Tail],
        66 => &[Jaw, HindLegs, Back],
        67 => &[Head, TopFin, FrontLegs, Tail],
        68 => &[Head, HindLegs, Back, Tail],
        69 => &[Head, Claws, Legs, Tail],
        70 => &[Claws, Spikes, Body],
        71 if monster >> 8 == 5 => &[Head, Wings, Wingarms, Wingarms],
        71 => &[Feelers, Head, Wingarms, Wings],
        72 => &[Horn, Wingarms, Wings],
        79 => &[Head, Wings, Tail],
        80 => &[Head, Back, FrontLegs, Tail],
        81 => &[Crest, Back, Wings],
        82 => &[Head, Claws, Claws, Tail, TopFin],
        83 => &[Head, Trunk, Legs],
        84 => &[Blowholes, Blowholes, Back, Shell, Head],
        85 => &[Head, Tail],
        86 => &[Head, Back, Wings, FrontLegs],
        87 => &[Chest, FrontLegs, FrontLegs, Back, Back],
        88 => &[Head, Back, Claws, Stomach],
        0x59 => &[Head, Wings, Back, Break, Chest],
        0x5a => &[Head, Chest, Back, Claws],
        0x5b => &[Tail, Tail],
        0x5c => &[Horn, Back, Blowholes, Braces],
        // umhguex's Qurupeco, Gigginox, Great Jaggi, Great Baggi, Great Wroggi, Rukodiora, Kuarusepusu, Bogabadorumu
        // and Great Apypos.
        40 => &[Head, Wings],
        41 => &[Body, Tail, Head],
        53 | 54 | 59 | 0xac => &[Head],
        0xa8 => &[Head, Wings, Wings],
        0xaa => &[Head, Tail, Back, FrontLegs, HindLegs],
        0xab => &[Head, Break, Back, FrontLegs],
        _ => &[],
    }
}
/// How a monster's list is won: the verb, and for a break the part, `Word::Break` when it is not known.
pub fn how(monster: u16, tag: u16) -> (Word, Word) {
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
            let part = parts(monster).get((tag - BREAK - 1) as usize).copied();
            return (Word::Break, part.unwrap_or(Word::Break));
        }
        tag if tag >= SHED => Word::Shed,
        tag if tag >= DROP => Word::Dropped,
        _ => Word::Carve,
    };
    (verb, Word::Break)
}
