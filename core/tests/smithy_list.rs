use wishfinder_core::smithy_list::entries;

#[test]
fn the_offset_is_the_one_in_the_game_code() {
    // 1.4.0's word, then the one umhguex beta 0.0.4 writes.
    assert_eq!(entries(0xe284_00cc), Some(0xcc));
    assert_eq!(entries(0xe284_0b0d), Some(0x3400));
}

#[test]
fn another_instruction_gives_none() {
    // A Forge hook's branch, another register, and an unreadable word.
    assert_eq!(entries(0xe51f_f004), None);
    assert_eq!(entries(0xe285_00cc), None);
    assert_eq!(entries(0), None);
}
