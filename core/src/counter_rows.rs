//! The quest counter's rank page as the player sees it: what each row stands for.
//!
//! The game's builder `0x783074` fills five slots, kind at counter+0x11ad and enabled at +0x11a8, and
//! sets the category cursor to its row count (counter+0x135a). A mod can draw its own rows over those
//! slots, in any order, so a row is told by the label it shows and not by its position.

/// Slot kinds (`0x7838c0` switches on them). `KIND_NONE` is an unused slot.
pub const KIND_NONE: u8 = 6;
/// Special Permit, the row that opens the Deviants.
pub const KIND_PERMIT: u8 = 3;
/// Definitive Edition's Apex Deviant quest IDs are 2,000,000 plus the ID of the Special Permit quest
/// each one comes from (its `notes/apex-deviants.md`, "Quest IDs").
pub const APEX_QUEST_BASE: u32 = 2_000_000;

/// A label's characters as one number, spaces left out: the GUI keeps no string, only a glyph list,
/// and may leave a space without a glyph.
#[derive(Clone, Copy)]
pub struct Label(u32);
impl Label {
    pub const fn new() -> Self {
        Self(0)
    }
    pub fn push(&mut self, code: u32) {
        if code > 0x20 && code != 0x3000 {
            let state = if self.0 == 0 { 0x811c_9dc5 } else { self.0 };
            self.0 = ((state ^ code).wrapping_mul(0x0100_0193)).max(1);
        }
    }
    /// 0 for a label with no characters.
    pub const fn value(self) -> u32 {
        self.0
    }
}
impl Default for Label {
    fn default() -> Self {
        Self::new()
    }
}
/// The label of a game text: UTF-8, with its `<...>` tags left out as the game's parser does.
pub fn label_of(text: &[u8]) -> u32 {
    let mut label = Label::new();
    let mut tag = false;
    for c in core::str::from_utf8(text).unwrap_or("").chars() {
        match c {
            '<' => tag = true,
            '>' if tag => tag = false,
            _ if !tag => label.push(c as u32),
            _ => {}
        }
    }
    label.value()
}

/// What a rank row opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RankRow {
    /// No row there, or its label could not be read.
    Empty,
    /// One of the game's own kinds. `open` is false for a row the game shows locked.
    Game { kind: u8, open: bool },
    /// A row a mod added, by its label.
    Added(u32),
}

/// The rows from the top. `labels` are the shown ones (0 unreadable), `game` the game's own label per
/// kind, `shown` the cursor's row count. When the count matches the slots, a row whose label is not the
/// game's keeps its slot's kind, unless another row shows that kind: a mod only renamed it.
pub fn rank_rows(labels: [u32; 8], game: [u32; 6], kinds: [u8; 5], enabled: [u8; 5], shown: u8) -> [RankRow; 8] {
    let filled = kinds.iter().take_while(|&&k| k != KIND_NONE).count();
    let known = labels.map(|label| game.iter().position(|&g| g != 0 && g == label).map(|k| k as u8));
    core::array::from_fn(|i| {
        if i >= shown as usize {
            return RankRow::Empty;
        }
        let slot = kinds[..filled].get(i).copied();
        let slot = slot.filter(|&k| shown as usize == filled && !known.contains(&Some(k)));
        match known[i].or(slot) {
            Some(kind) => {
                let open = kinds.iter().position(|&k| k == kind).is_none_or(|slot| enabled[slot] != 0);
                RankRow::Game { kind, open }
            }
            None if labels[i] == 0 => RankRow::Empty,
            None => RankRow::Added(labels[i]),
        }
    })
}
