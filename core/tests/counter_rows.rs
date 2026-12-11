use wishfinder_core::counter_rows::*;

const NONE: u8 = KIND_NONE;

/// The Hub with G Rank open: Low, High, G, Special Permit, Hunt of the Day.
const HUB: [u8; 5] = [0, 1, 2, 3, 5];

#[test]
fn without_the_apex_row_the_rows_are_the_slots() {
    let rows = rank_rows(HUB, [1, 1, 1, 0, 1], 5);
    assert_eq!(&rows[..5], &[(0, 1), (1, 1), (2, 1), (3, 0), (5, 1)]);
    assert!(rows[5..].iter().all(|&r| r == (NONE, 0)));
}

#[test]
fn the_apex_row_goes_before_special_permit_and_moves_the_rest_down() {
    let rows = rank_rows(HUB, [1, 1, 1, 1, 0], 6);
    assert_eq!(&rows[..6], &[(0, 1), (1, 1), (2, 1), (LABEL_APEX, 1), (3, 1), (5, 0)]);
    assert_eq!(rows[6], (NONE, 0));
}

#[test]
fn before_g_rank_the_apex_row_follows_high_rank() {
    let rows = rank_rows([0, 1, 3, 5, NONE], [1, 1, 1, 1, 0], 5);
    assert_eq!(&rows[..5], &[(0, 1), (1, 1), (LABEL_APEX, 1), (3, 1), (5, 1)]);
}

#[test]
fn a_village_counter_has_no_permit_row_so_nothing_moves() {
    let village = [0, 1, 4, NONE, NONE];
    let rows = rank_rows(village, [1, 1, 1, 0, 0], 4);
    assert_eq!(&rows[..4], &[(0, 1), (1, 1), (4, 1), (NONE, 0)]);
}

#[test]
fn a_row_count_other_than_one_more_keeps_the_game_layout() {
    for shown in [0, 4, 5, 7, 255] {
        let rows = rank_rows(HUB, [1; 5], shown);
        assert_eq!(&rows[..5], &[(0, 1), (1, 1), (2, 1), (3, 1), (5, 1)], "{shown}");
    }
}

#[test]
fn apex_quests_count_from_their_permit_quests() {
    assert_eq!(APEX_QUEST_BASE + 40_112, 2_040_112);
    assert_eq!(APEX_QUEST_BASE + 41_816, 2_041_816);
}
