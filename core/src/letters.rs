//! How wide the game's text font draws each letter, so WishFinder can wrap text the game does not.
//! The advances are byte 12 of the 20-byte records in `GUI/02_common/font/font_festa.gfd`, one file in all seven
//! languages of 1.4.0. `core/tests/letters.rs` reads that file again and compares.

/// The font's own size: the advances are pixels at it.
const FONT_SIZE: f32 = 24.0;
/// U+0020 to U+007E.
const ASCII: [u8; 95] = [
    6, 7, 8, 17, 12, 19, 15, 6, 8, 8, 11, 15, 7, 10, 8, 10, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 6, 7, 14, 13,
    14, 12, 19, 16, 13, 16, 15, 10, 10, 18, 14, 5, 10, 13, 9, 18, 14, 18, 11, 18, 11, 12, 12, 14, 15, 18, 14, 14,
    13, 7, 10, 7, 14, 14, 6, 12, 12, 11, 12, 13, 8, 12, 11, 5, 6, 11, 5, 16, 11, 13, 12, 12, 8, 10, 8, 11, 12, 17,
    12, 13, 10, 10, 5, 10, 16,
];
/// U+00A0 to U+017F; 24 where the font has no such letter.
const LATIN: [u8; 224] = [
    24, 5, 24, 24, 13, 14, 5, 10, 9, 17, 11, 24, 24, 8, 17, 24, 9, 13, 8, 8, 8, 24, 11, 24, 24, 6, 11, 24, 18, 18,
    18, 10, 16, 16, 16, 16, 16, 16, 17, 16, 10, 10, 10, 10, 5, 5, 6, 8, 16, 14, 16, 16, 16, 16, 16, 14, 17, 14, 14,
    14, 14, 14, 11, 13, 12, 12, 12, 12, 12, 12, 18, 11, 13, 13, 13, 13, 6, 6, 7, 8, 12, 11, 13, 13, 13, 13, 13, 14,
    14, 11, 11, 11, 11, 12, 12, 12, 16, 12, 16, 12, 16, 14, 14, 11, 24, 24, 14, 11, 14, 11, 13, 11, 24, 24, 10, 13,
    24, 24, 24, 24, 10, 13, 10, 13, 24, 24, 18, 12, 18, 13, 18, 13, 24, 24, 17, 14, 24, 24, 9, 7, 24, 24, 8, 7, 5,
    4, 14, 9, 24, 24, 13, 10, 24, 9, 5, 9, 6, 9, 6, 24, 24, 11, 9, 14, 11, 14, 11, 14, 11, 24, 24, 24, 16, 13, 24,
    24, 16, 13, 18, 18, 11, 7, 24, 24, 11, 7, 12, 10, 24, 24, 12, 10, 12, 10, 24, 24, 12, 8, 24, 24, 24, 24, 14, 11,
    24, 24, 14, 11, 14, 11, 14, 11, 24, 24, 24, 24, 14, 13, 10, 13, 10, 13, 10, 24,
];

/// `c`'s advance at the font's own size, 24 (the widest) for a letter outside the tables.
pub fn advance(c: char) -> u8 {
    match c as u32 {
        c @ 0x20..=0x7e => ASCII[c as usize - 0x20],
        c @ 0xa0..=0x17f => LATIN[c as usize - 0xa0],
        // ‘ and ’
        0x2018 | 0x2019 => 8,
        0x4e00..=0x9fff => 21,
        // MHGU-Korean 1.0.5's font.
        0xac00..=0xd7a3 => 20,
        _ => FONT_SIZE as u8,
    }
}
/// The width of `text` drawn at `size`. Lines seen in play come out 3% narrower than this. `korean` is for text the
/// Korean patch's own font draws: its digits are 14 wide.
pub fn width(text: &str, size: f32, korean: bool) -> f32 {
    let letter = |c: char| if korean && c.is_ascii_digit() { 14 } else { advance(c) };
    text.chars().map(|c| letter(c) as f32).sum::<f32>() * size / FONT_SIZE
}
