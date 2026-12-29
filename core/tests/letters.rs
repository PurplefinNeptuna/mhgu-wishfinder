//! `wishfinder_core::letters` against the game's own font file.
use wishfinder_core::letters::*;

fn word(font: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(font[at..at + 4].try_into().unwrap())
}
#[test]
fn the_advances_are_the_game_fonts() {
    let romfs = std::env::var("WISHFINDER_ROMFS").expect("WISHFINDER_ROMFS not set: run ./build.sh test");
    for language in ["eng", "fre", "ger", "ita", "spa", "chS", "chT"] {
        let font =
            std::fs::read(format!("{romfs}/nativeNX/{language}/GUI/02_common/font/font_festa.gfd")).unwrap();
        // The glyph count is at +0x1c. The font's name and its NUL follow the name's length at +0x44.
        let records = &font[0x48 + word(&font, 0x44) as usize + 1..];
        assert_eq!(records.len(), word(&font, 0x1c) as usize * 20);
        let mut known = 0;
        for record in records.chunks(20) {
            let Some(c) = char::from_u32(word(record, 0)) else { continue };
            let real = word(record, 12) & 0xfff;
            assert!(advance(c) as u32 >= real, "{language}: {c:?} is {real} wide");
            if matches!(c as u32, 0x20..=0x7e | 0xa0..=0x17f | 0x4e00..=0x9fff) {
                assert_eq!(advance(c) as u32, real, "{language}: {c:?}");
                known += 1;
            }
        }
        assert!(known > 21000, "{language}: {known}");
    }
}
#[test]
fn a_line_seen_in_play_is_a_little_narrower_than_its_width() {
    // 494 pixels of a 1080p screenshot, whose layout is 720 high.
    let seen = 494.0 / 1.5;
    let width = width("Diablos (Intruder 18%): capture (20%)", 22.0, false);
    assert!(seen <= width && width < seen * 1.04, "{width}");
}
