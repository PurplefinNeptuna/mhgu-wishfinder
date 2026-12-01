//! Tests for `wishfinder_core::purple_lib`.
use wishfinder_core::purple_lib::*;
#[test]
fn a_legend_line_loses_its_bracket() {
    assert_eq!(short_name("Large monster (break, carve, capture)"), "Large monster");
    assert_eq!(short_name("大型怪物（破坏、剥取、捕获）"), "大型怪物");
    assert_eq!(short_name("Fishing"), "Fishing");
}
#[test]
fn help_breaks_at_spaces_or_anywhere_in_chinese() {
    let text = "Opens the welcome window the first time you arrive after loading a save.";
    assert_eq!(
        help_lines(text, HELP_COLUMNS),
        "Opens the welcome window the first time you\r\narrive after loading a save."
    );
    assert_eq!(
        help_lines("读取存档后第一次抵达时打开欢迎窗口。", 10),
        "读取存档后\r\n第一次抵达\r\n时打开欢迎\r\n窗口。"
    );
    assert_eq!(help_lines("a\nb", HELP_COLUMNS), "a\r\nb");
    for line in help_lines(
        "Nach dem Laden des Spielstands und nach jeder Quest zeigt ein Fenster, was du jetzt schmieden kannst.",
        HELP_COLUMNS,
    )
    .split("\r\n")
    {
        assert!(
            !line.is_empty() && line.chars().count() <= HELP_COLUMNS && !line.starts_with(' ') && !line.ends_with(' '),
            "{line:?}"
        );
    }
}
