//! The text of WishFinder's quest pages (the quest counter's and the quest board's detail panel, and the start
//! menu's Quest Info): each material on its own line, then one line per way the quest gives it, a page at a time.
use crate::{
    letters,
    pack::{Block, order},
    part_names::Expansion,
    quest_words::*,
    quests::*,
    ways::{Areas, Way, bait_item},
    wrap::wrap,
};
use alloc::{
    format,
    string::{String, ToString},
    vec::Vec,
};

/// Where a page is drawn: its lines, and a line's width in pixels. Neither text wraps or clips on its own.
#[derive(Clone, Copy)]
pub struct Screen {
    pub lines: usize,
    pub width: f32,
}
/// The detail panel: page 2's Main Monsters label (instance 0x19) with the rows below it hidden. Eleven lines fit
/// above the panel's edge at that label's line spacing (seen in play on Eden and MHGU Recomp).
pub const COUNTER: Screen = Screen { lines: 11, width: 510.0 };
/// Quest Info: the client name text (`Anm_page03` part 6) with the summary hidden. Eleven left room for one more
/// above the window's frame (seen in play on WishFinder's page).
pub const INFO: Screen = Screen { lines: 12, width: 410.0 };
/// The game's line break.
const BREAK: &str = "\r\n";

/// A material the list is short of.
pub struct Material {
    pub name: String,
    pub owned: u32,
    pub needed: u32,
}

/// The size both screens draw the pages' text at.
const TEXT_SIZE: f32 = 22.0;
/// `text` as lines of `screen`, each after `indent` spaces and a wrapped rest two further in.
fn push_lines(out: &mut Vec<String>, text: &str, indent: usize, screen: Screen) {
    let korean = text.chars().any(|c| matches!(c, '\u{ac00}'..='\u{d7a3}'));
    let measure = |text: &str| letters::width(text, TEXT_SIZE, korean);
    let room = |indent: usize| screen.width - indent as f32 * measure(" ");
    let Some(first) = wrap(text, room(indent), measure).into_iter().next() else { return };
    out.push(format!("{:indent$}{first}", ""));
    let rest = text[first.len()..].trim_start();
    if !rest.is_empty() {
        let indent = indent + 2;
        out.extend(wrap(rest, room(indent), measure).iter().map(|line| format!("{:indent$}{line}", "")));
    }
}
/// The areas of `mask`, bit 0 the camp: "Camp, Areas 2, 5".
fn areas(mask: Areas, words: &Words) -> String {
    let numbers: Vec<String> = (1..Areas::BITS).filter(|a| mask & 1 << a != 0).map(|a| a.to_string()).collect();
    let mut out = Vec::new();
    if mask & 1 != 0 {
        out.push(words.get(Word::Camp).to_string());
    }
    if !numbers.is_empty() {
        let word = if numbers.len() == 1 { Word::Area } else { Word::Areas };
        out.push(words.get(word).replace("{n}", &numbers.join(", ")));
    }
    out.join(", ")
}
/// One way as a line: "Reward (12%)", "Rajang: break Head (68%)", "Gathering (35%): Areas 2, 5",
/// "Fishing with Burst Bait (33%): Area 3" or "Kelbi: carve (40%) - Areas 2, 3". `item` names an item.
fn way_text(
    expansion: Expansion,
    way: &Way,
    words: &Words,
    item: &impl Fn(u16) -> String,
    monster: &impl Fn(u16) -> Option<String>,
) -> String {
    let source = way.source as usize;
    let from = |name: &str, way: &str| words.get(Word::From).replace("{name}", name).replace("{way}", way);
    let percent =
        |text: &str| words.get(Word::Percent).replace("{n}", &way.percent.to_string()).replace("{way}", text);
    let place = match source {
        SECRET_GATHERING => words.get(Word::Secret).to_string(),
        _ => areas(way.areas, words),
    };
    if way.monster == 0 {
        let text = match source {
            FISHING if way.how != 0 => {
                percent(&words.get(Word::FishingBait).replace("{bait}", &item(bait_item(way.how))))
            }
            GUARANTEED | REWARD => percent(words.get(Word::Reward)),
            FISHING => percent(words.get(Word::Fishing)),
            _ => percent(words.get(Word::Gathering)),
        };
        return if place.is_empty() { text } else { from(&text, &place) };
    }
    let name = monster(way.monster).unwrap_or_else(|| words.get(Word::Monster).to_string());
    let name = match way.chance {
        0 => name,
        chance => words.get(Word::Intruder).replace("{n}", &chance.to_string()).replace("{name}", &name),
    };
    let how = match how(expansion, way.monster, way.how) {
        (verb, Word::Break) => words.get(verb).to_string(),
        (_, part) => words.get(Word::BreakPart).replace("{part}", words.get(part)),
    };
    let text = percent(&from(&name, &how));
    if place.is_empty() { text } else { format!("{text} - {place}") }
}

/// A material's lines: its name, then each way's own, which stay together.
struct Entry {
    head: Vec<String>,
    ways: Vec<Vec<String>>,
    /// The first monster that gives it, whose materials stay next to each other.
    monster: Option<u16>,
}
impl Entry {
    /// Puts the lines on the last page of `pages` when all fit there, else on new ones. Past a page's length, each page
    /// it takes starts with its name.
    fn write<'a>(&'a self, pages: &mut Vec<Vec<&'a str>>, lines: usize) {
        let all = self.head.len() + self.ways.iter().map(Vec::len).sum::<usize>();
        let head = || self.head.iter().map(String::as_str);
        if pages.last().is_none_or(|page| page.len() + all > lines) {
            pages.push(Vec::new());
        }
        let mut page = pages.pop().unwrap_or_default();
        page.extend(head());
        for way in &self.ways {
            if page.len() + way.len() > lines {
                pages.push(core::mem::replace(&mut page, head().collect()));
            }
            page.extend(way.iter().map(String::as_str));
        }
        pages.push(page);
    }
    fn rows(&self, lines: usize) -> usize {
        let mut pages = Vec::new();
        self.write(&mut pages, lines);
        (pages.len() - 1) * lines + pages.last().map_or(0, Vec::len)
    }
}

/// The pages of `ways` (`Table::ways`: a need's ways together) on `screen`, none for no ways. A material's lines stay
/// on one page when they fit on one. The materials of one monster are next to each other, in the order that takes the
/// fewest pages (`pack::order`). Equal lines show once, so the left and right of a part are one.
pub fn pages(
    expansion: Expansion,
    ways: &[Way],
    screen: Screen,
    words: &Words,
    material: impl Fn(u16) -> Material,
    monster: impl Fn(u16) -> Option<String>,
) -> Vec<String> {
    let mut entries = Vec::new();
    for ways in ways.chunk_by(|a, b| a.need == b.need) {
        let Material { name, owned, needed } = material(ways[0].need);
        let mut head = Vec::new();
        push_lines(&mut head, &format!("{name} {owned}/{needed}"), 0, screen);
        let mut texts: Vec<String> = Vec::new();
        for way in ways {
            let text = way_text(expansion, way, words, &|item| material(item).name, &monster);
            if !texts.contains(&text) {
                texts.push(text);
            }
        }
        let lines = |text: &String| {
            let mut lines = Vec::new();
            push_lines(&mut lines, text, 2, screen);
            lines
        };
        let monster = ways.iter().map(|w| w.monster).find(|&m| m != 0);
        entries.push(Entry { head, ways: texts.iter().map(lines).collect(), monster });
    }
    let blocks: Vec<Block> =
        entries.iter().map(|e| Block { rows: e.rows(screen.lines), group: e.monster }).collect();
    let mut pages = Vec::new();
    for i in order(&blocks, screen.lines) {
        entries[i].write(&mut pages, screen.lines);
    }
    pages.iter().map(|page| page.join(BREAK)).collect()
}
/// A page that only says one thing, such as that the quest gives nothing on the list.
pub fn note(text: &str, screen: Screen) -> Vec<String> {
    let mut lines = Vec::new();
    push_lines(&mut lines, text, 0, screen);
    alloc::vec![lines.join(BREAK)]
}

/// `parts` joined into `out` with a NUL for the game's text setter. Text past the end is dropped at a whole
/// character, so the game never reads a cut one.
pub fn fill(out: &mut [u8], parts: &[&str]) {
    let mut len = 0;
    for part in parts {
        let room = out.len().saturating_sub(len + 1);
        let take = part.floor_char_boundary(room);
        out[len..len + take].copy_from_slice(&part.as_bytes()[..take]);
        len += take;
    }
    if let Some(end) = out.get_mut(len) {
        *end = 0;
    }
}
