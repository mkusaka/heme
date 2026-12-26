//! SplitMix64.

pub const SPLITMIX_GAMMA: u64 = 0x9e37_79b9_7f4a_7c15;

/// Turn a 64-bit state word into a well-mixed output.
#[inline]
pub fn splitmix_mix(z: u64) -> u64 {
    let z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

#[derive(Clone, Debug)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn seeded(seed: u64) -> Self {
        Self { state: seed }
    }
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(SPLITMIX_GAMMA);
        splitmix_mix(self.state)
    }
    /// A number in `0..n`, each equally likely.
    #[cfg(test)]
    pub fn below(&mut self, n: u64) -> u64 {
        let skip = (u64::MAX - n + 1) % n;
        loop {
            let x = self.next_u64();
            if x >= skip {
                return x % n;
            }
        }
    }
}
