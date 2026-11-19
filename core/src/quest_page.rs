//! The text of WishFinder's quest pages (the quest counter's and the quest board's detail panel, and the
//! start menu's Quest Info):
//! one line per material, `name owned/needed - source`, a page at a time, joined by the game's `\r\n`
//! and NUL-terminated for its text setter. No allocation: the hooks build it into a fixed buffer.

/// Lines on one detail panel page, in page 2's Main Monsters label (instance 0x19) with the rows below it
/// hidden. Eleven fit above the panel's edge at that label's line spacing (seen in play on Eden and MHGU
/// Recomp).
pub const COUNTER_LINES: usize = 11;
/// Lines on one Quest Info page, in the client name text (`Anm_page03` part 6) with the summary hidden.
/// shortcut: estimated from a 1080p screenshot of the game's own page (about 33 px a line from y 320 to
/// the frame near y 715); set it from the first run of WishFinder's page.
pub const INFO_LINES: usize = 11;
/// WishFinder's pages for a list of `lines` materials at `per` a page: at least one, for the empty or
/// still-reading line.
pub fn pages(lines: usize, per: usize) -> usize {
    lines.div_ceil(per).max(1)
}
/// The materials page `page` shows at `per` a page, as a range of the list.
pub fn page_range(lines: usize, page: usize, per: usize) -> core::ops::Range<usize> {
    let start = (page * per).min(lines);
    start..(start + per).min(lines)
}

/// A NUL-terminated byte string being filled. Text past the end is dropped at a whole UTF-8 character,
/// so the game never reads a cut character, and the last byte always stays NUL.
pub struct Writer<'a> {
    out: &'a mut [u8],
    len: usize,
}
impl<'a> Writer<'a> {
    pub fn new(out: &'a mut [u8]) -> Self {
        if let Some(first) = out.first_mut() {
            *first = 0;
        }
        Self { out, len: 0 }
    }
    pub fn len(&self) -> usize {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    pub fn push(&mut self, bytes: &[u8]) {
        let room = self.out.len().saturating_sub(self.len + 1);
        let mut take = bytes.len().min(room);
        // Back off to a character start: UTF-8 continuation bytes are 0b10xx_xxxx.
        while take < bytes.len() && take > 0 && bytes[take] & 0xc0 == 0x80 {
            take -= 1;
        }
        self.out[self.len..self.len + take].copy_from_slice(&bytes[..take]);
        self.len += take;
        if let Some(end) = self.out.get_mut(self.len) {
            *end = 0;
        }
    }
    pub fn number(&mut self, mut n: u32) {
        let mut digits = [0u8; 10];
        let mut at = digits.len();
        loop {
            at -= 1;
            digits[at] = b'0' + (n % 10) as u8;
            n /= 10;
            if n == 0 {
                break;
            }
        }
        self.push(&digits[at..]);
    }
}

/// One material line: the name up to its NUL, `owned/needed`, then the source label with `{n}` as the
/// reward's percent.
pub fn line(out: &mut Writer, name: &[u8], owned: u32, needed: u32, label: &str, percent: u8) {
    if !out.is_empty() {
        out.push(b"\r\n");
    }
    out.push(name.split(|&b| b == 0).next().unwrap_or(&[]));
    out.push(b" ");
    out.number(owned);
    out.push(b"/");
    out.number(needed);
    out.push(b" - ");
    match label.split_once("{n}") {
        Some((before, after)) => {
            out.push(before.as_bytes());
            out.number(percent as u32);
            out.push(after.as_bytes());
        }
        None => out.push(label.as_bytes()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(buffer: &[u8]) -> &str {
        core::str::from_utf8(buffer.split(|&b| b == 0).next().unwrap()).unwrap()
    }
    #[test]
    fn lines_join_with_the_games_line_break_and_fill_the_percent() {
        let mut buffer = [0xffu8; 128];
        let mut out = Writer::new(&mut buffer);
        line(&mut out, b"Rajang Hardhorn\0junk", 0, 2, "Reward ({n}%)", 12);
        line(&mut out, b"Firecell Stone", 2, 5, "Gathering", 0);
        assert_eq!(text(&buffer), "Rajang Hardhorn 0/2 - Reward (12%)\r\nFirecell Stone 2/5 - Gathering");
    }
    #[test]
    fn a_full_buffer_keeps_whole_characters_and_its_nul() {
        let mut buffer = [0xffu8; 12];
        let mut out = Writer::new(&mut buffer);
        line(&mut out, "願望清單".as_bytes(), 1, 2, "x", 0);
        // 11 bytes of room: three 3-byte characters, the space and one digit; the fourth character never starts.
        assert_eq!(out.len(), 11);
        assert_eq!(text(&buffer), "願望清 1");
        assert_eq!(buffer[11], 0);
        let mut none = [0u8; 0];
        Writer::new(&mut none).push(b"ok");
    }
    #[test]
    fn pages_split_the_list_and_never_drop_below_one() {
        assert_eq!([0, 1, 11, 12, 22, 23].map(|n| pages(n, 11)), [1, 1, 1, 2, 2, 3]);
        assert_eq!(page_range(12, 0, 11), 0..11);
        assert_eq!(page_range(12, 1, 11), 11..12);
        assert_eq!(page_range(12, 2, 11), 12..12, "a page past the list is empty");
        assert_eq!(page_range(0, 0, 11), 0..0);
        assert_eq!(page_range(9, 1, 4), 4..8);
    }
}
