//! Repeatable random choices.

/// How many seeds every seeded test runs with; as many as `blood test` takes.
pub const SEEDS: u64 = 8;

pub struct Tape(u64);

impl Tape {
    pub fn new(seed: u64) -> Tape {
        Tape(seed)
    }

    /// A number below `n`.
    pub fn pick(&mut self, n: usize) -> usize {
        // SplitMix64
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % n as u64) as usize
    }

    pub fn choose<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.pick(items.len())]
    }

    pub fn flip(&mut self) -> bool {
        self.pick(2) == 1
    }

    /// A number from `low` to `high`, more often one of these two than any other.
    pub fn span(&mut self, low: i64, high: i64) -> i64 {
        if self.pick(8) == 7 {
            return self.choose(&[low, high]);
        }
        low + self.pick((high - low) as usize + 1) as i64
    }
}
