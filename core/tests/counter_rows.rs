use wishfinder_core::counter_rows::*;

/// The game's own labels, kinds 0 to 5: the English texts of the counter.
const TEXTS: [&str; 6] = ["Low Rank", "High Rank", "G Rank", "Special Permit", "Training", "Hunt of the Day"];
/// The Hub with G Rank open: Low, High, G, Special Permit, Hunt of the Day.
const HUB: [u8; 5] = [0, 1, 2, 3, 5];

fn game() -> [u32; 6] {
    TEXTS.map(|t| label_of(t.as_bytes()))
}
fn rows(shown: &[&str], kinds: [u8; 5], enabled: [u8; 5]) -> [RankRow; 8] {
    let labels = core::array::from_fn(|i| shown.get(i).map_or(0, |t| label_of(t.as_bytes())));
    rank_rows(labels, game(), kinds, enabled, shown.len() as u8)
}
fn open(kind: u8) -> RankRow {
    RankRow::Game { kind, open: true }
}
fn added(text: &str) -> RankRow {
    RankRow::Added(label_of(text.as_bytes()))
}

#[test]
fn the_games_own_page() {
    let rows = rows(&["Low Rank", "High Rank", "G Rank", "Special Permit", "Hunt of the Day"], HUB, [1, 1, 1, 0, 1]);
    assert_eq!(rows[..5], [open(0), open(1), open(2), RankRow::Game { kind: 3, open: false }, open(5)]);
    assert_eq!(rows[5..], [RankRow::Empty; 3]);
}

#[test]
fn an_added_row_is_told_apart_first_in_the_middle_and_last() {
    let own = ["Low Rank", "High Rank", "G Rank", "Special Permit", "Hunt of the Day"];
    for at in [0, 3, 5] {
        let mut shown = own.to_vec();
        shown.insert(at, "Apex Deviants");
        let mut want: Vec<_> = HUB.iter().map(|&k| open(k)).collect();
        want.insert(at, added("Apex Deviants"));
        assert_eq!(rows(&shown, HUB, [1; 5])[..6], want, "{at}");
    }
}

#[test]
fn two_added_rows_keep_their_own_labels() {
    let rows = rows(&["Arena+", "Low Rank", "High Rank", "Apex Deviants"], [0, 1, 6, 6, 6], [1; 5]);
    assert_eq!(rows[..4], [added("Arena+"), open(0), open(1), added("Apex Deviants")]);
}

#[test]
fn moved_rows_follow_their_labels_and_their_own_lock() {
    let rows = rows(&["Special Permit", "Low Rank", "High Rank", "Hunt of the Day", "G Rank"], HUB, [1, 1, 0, 1, 1]);
    assert_eq!(rows[..5], [open(3), open(0), open(1), open(5), RankRow::Game { kind: 2, open: false }]);
}

#[test]
fn a_renamed_row_keeps_its_slot_only_when_no_row_was_added() {
    let renamed = ["Beginner", "High Rank", "G Rank", "Special Permit", "Hunt of the Day"];
    assert_eq!(rows(&renamed, HUB, [1; 5])[0], open(0));
    // Low Rank sits below, so the first row is no renamed Low Rank.
    assert_eq!(rows(&["Beginner", "Low Rank"], [0, 1, 6, 6, 6], [1; 5])[..2], [added("Beginner"), open(0)]);
}

#[test]
fn an_unread_label_gives_the_slot_or_nothing() {
    let labels = [0; 8];
    assert_eq!(rank_rows(labels, game(), HUB, [1; 5], 5)[..5], HUB.map(open));
    assert_eq!(rank_rows(labels, game(), HUB, [1; 5], 6), [RankRow::Empty; 8]);
}

#[test]
fn a_label_ignores_spaces_and_tags() {
    assert_eq!(label_of(b"<COL FF0000>Low Rank</COL>"), label_of(b"LowRank"));
    assert_eq!(label_of("別名\u{3000}特別許可".as_bytes()), label_of("別名特別許可".as_bytes()));
    assert_ne!(label_of(b"Low Rank"), label_of(b"High Rank"));
    assert_eq!(label_of(b"  "), 0);
}

#[test]
fn apex_quests_count_from_their_permit_quests() {
    assert_eq!(APEX_QUEST_BASE + 40_112, 2_040_112);
}
