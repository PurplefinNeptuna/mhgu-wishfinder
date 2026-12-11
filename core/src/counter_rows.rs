//! The quest counter's rank page as the player sees it: which category each row stands for.
//!
//! The game's builder `0x783074` fills five slots, kind at counter+0x11ad and enabled at +0x11a8,
//! and sets the category cursor to its row count; the cursor setter `0x54edec` keeps that count in
//! the byte at cursor+0xe, counter+0x135a. MHGU Definitive Edition 5.0.0 with its Apex Deviants
//! package adds a sixth row before Special Permit and raises that count by one (its
//! `module/apex_tab.c`). Without that package, and without the mod, the rows are the slots.

/// Slot kinds the rank page shows (`0x7838c0` switches on them).
pub const KIND_PERMIT: u8 = 3;
/// An unused slot.
pub const KIND_NONE: u8 = 6;
/// WishFinder's own label for Definitive Edition's Apex Deviants row. The game uses 0..6.
pub const LABEL_APEX: u8 = 0x80;
/// Definitive Edition's Apex Deviant quest IDs are 2,000,000 plus the ID of the Special Permit quest
/// each one comes from (its `notes/apex-deviants.md`, "Quest IDs").
pub const APEX_QUEST_BASE: u32 = 2_000_000;

/// The rows from the top, as `(label, enabled)`; rows past the last are `(KIND_NONE, 0)`.
/// `shown` is the cursor's row count. The Apex row reads enabled: its quests' own availability
/// decides whether it gets a mark.
pub fn rank_rows(kinds: [u8; 5], enabled: [u8; 5], shown: u8) -> [(u8, u8); 8] {
    let mut rows = [(KIND_NONE, 0); 8];
    let filled = kinds.iter().take_while(|&&k| k != KIND_NONE).count();
    let permit = kinds[..filled].iter().position(|&k| k == KIND_PERMIT);
    let apex = permit.filter(|_| shown as usize == filled + 1);
    let mut slot = 0;
    for (i, row) in rows.iter_mut().enumerate().take(filled + apex.is_some() as usize) {
        if apex == Some(i) {
            *row = (LABEL_APEX, 1);
            continue;
        }
        *row = (kinds[slot], enabled[slot]);
        slot += 1;
    }
    rows
}
