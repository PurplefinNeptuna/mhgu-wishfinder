//! Line wrapping for the welcome window's text, which mixes Latin and CJK scripts.
use alloc::vec::Vec;

/// Chinese and Japanese break between characters; Korean puts spaces between words, so Hangul does not.
fn cjk(c: char) -> bool {
    c as u32 >= 0x2e80 && !matches!(c, '\u{3130}'..='\u{318f}' | '\u{ac00}'..='\u{d7af}')
}
/// Closing punctuation never starts a line.
fn closing(c: char) -> bool {
    "，。、：；！？）」』".contains(c)
}
/// Greedy wrapping at spaces, and between CJK characters except before closing punctuation. `measure`
/// gives a piece's width; each piece is measured once, not the whole line again. A piece wider than
/// `width` gets a line of its own. Lines keep no trailing space.
pub fn wrap<'a>(text: &'a str, width: f32, measure: impl Fn(&str) -> f32) -> Vec<&'a str> {
    let mut pieces = Vec::new();
    let mut start = 0;
    let mut previous: Option<char> = None;
    for (i, c) in text.char_indices() {
        let breaks = match previous {
            Some(' ') => c != ' ',
            Some(p) => (cjk(c) || cjk(p)) && !closing(c) && c != ' ',
            None => false,
        };
        if breaks && i > start {
            pieces.push(&text[start..i]);
            start = i;
        }
        previous = Some(c);
    }
    pieces.push(&text[start..]);
    let mut lines = Vec::new();
    let (mut line_start, mut line_width, mut offset) = (0usize, 0.0f32, 0usize);
    for piece in pieces {
        if offset > line_start && line_width + measure(piece.trim_end()) > width {
            lines.push(text[line_start..offset].trim_end());
            line_start = offset;
            line_width = 0.0;
        }
        line_width += measure(piece);
        offset += piece.len();
    }
    if line_start < text.len() {
        lines.push(text[line_start..].trim_end());
    }
    lines
}
