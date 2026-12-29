//! The chance each of a quest's large monsters comes as an intruder, for a player's hunter rank.

/// The hunter rank each `mStrayLimit_3..5` value asks for (`main+0x162a73c`).
pub const RANKS: [u16; 16] = [0, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 35, 513];

/// A quest's intruder roll. The game first rolls `rand % 100 < roll` (mStrayRand, `main+0x3aca9c`). Then it picks one
/// slot by weight (mStrayRand_3..5, `main+0x3ab588`). A slot whose limit is above the hunter rank is out of that
/// pick, and the others share the whole of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pool {
    pub roll: u8,
    /// By large monster slot; the game rolls only the last three.
    pub weights: [u8; 5],
    /// Per slot, an index into `RANKS`.
    pub limits: [u8; 5],
}

impl Pool {
    /// From the table's 11 bytes: the roll, the weights, the limits.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let (roll, rest) = bytes.split_first()?;
        Some(Self { roll: *roll, weights: rest.get(..5)?.try_into().ok()?, limits: rest.get(5..10)?.try_into().ok()? })
    }
    /// Definitive Edition's `port_guest_add`: `slot` gets `weight` and no limit, and the roll rises so the others keep
    /// their chance.
    pub fn add(&mut self, slot: usize, weight: u8) {
        let all: u32 = self.weights.iter().map(|&w| w as u32).sum();
        if all != 0 {
            self.roll = ((self.roll as u32 * (all + weight as u32) * 2 + all) / (all * 2)) as u8;
            self.weights[slot] = weight;
            self.limits[slot] = 0;
        }
    }
    fn open(&self, slot: usize, rank: u16) -> bool {
        self.weights[slot] != 0 && RANKS.get(self.limits[slot] as usize).is_some_and(|&least| rank >= least)
    }
    /// The percent `slot` comes at `rank`, rounded, at least 1. None: the rank is too low.
    pub fn chance(&self, slot: usize, rank: u16) -> Option<u8> {
        let all: u32 = (0..5).filter(|&s| self.open(s, rank)).map(|s| self.weights[s] as u32).sum();
        self.open(slot, rank)
            .then(|| ((self.roll as u32 * self.weights[slot] as u32 * 2 + all) / (all * 2)).clamp(1, 100) as u8)
    }
    /// Whether `slot` is an intruder. One that comes every time, past every limit, is an ordinary monster.
    pub fn intruder(&self, slot: usize) -> bool {
        self.roll != 0 && self.chance(slot, u16::MAX).is_some_and(|chance| chance < 100)
    }
}
