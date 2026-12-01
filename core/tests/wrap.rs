//! Tests for `wishfinder_core::wrap`.
use wishfinder_core::wrap::wrap;
// One unit per character.
fn chars(s: &str) -> f32 {
    s.chars().count() as f32
}
#[test]
fn latin_breaks_at_spaces() {
    assert_eq!(
        wrap("Put the gear you want on a wishlist.", 12.0, chars),
        ["Put the gear", "you want on", "a wishlist."]
    );
    assert_eq!(wrap("short", 12.0, chars), ["short"]);
    assert_eq!(wrap("averyveryverylongword fits", 10.0, chars), ["averyveryverylongword", "fits"]);
}
#[test]
fn cjk_breaks_between_characters_but_not_before_closing_punctuation() {
    assert_eq!(wrap("把想要的裝備加入願望清單。", 6.0, chars), ["把想要的裝備", "加入願望清", "單。"]);
    assert_eq!(wrap("按 R 查看素材", 4.0, chars), ["按 R", "查看素材"]);
}
#[test]
fn korean_breaks_only_at_spaces() {
    assert_eq!(wrap("원하는 장비를 찜 목록에 추가하세요.", 8.0, chars), ["원하는 장비를", "찜 목록에", "추가하세요."]);
}
#[test]
fn no_line_ends_with_a_space_or_is_empty() {
    for width in 1..30 {
        for line in wrap("Click it again to take the item off.  Once you craft it, 它會自動移除。", width as f32, chars)
        {
            assert!(!line.is_empty() && !line.ends_with(' '));
        }
    }
}
