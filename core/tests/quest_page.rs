//! Tests for `wishfinder_core::quest_page`.
use wishfinder_core::quest_page::*;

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
