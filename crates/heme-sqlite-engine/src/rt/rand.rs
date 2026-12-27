//! SplitMix64 (`std.rand`).
pub use heme_rt::rand::{SPLITMIX_GAMMA, splitmix_mix};

#[derive(Clone, Debug)]
pub struct Rng(heme_rt::Rng);

impl Rng {
    pub fn seeded(seed: u64) -> Self {
        Self(heme_rt::Rng { state: seed })
    }
    pub fn next_u64(&mut self) -> u64 {
        self.0.next()
    }
    /// A number in `0..n`, each equally likely.
    #[cfg(test)]
    pub fn below(&mut self, n: u64) -> u64 {
        self.0.below(n)
    }
}
