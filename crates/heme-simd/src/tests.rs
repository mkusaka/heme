//! Every operation against plain loops, whatever registers this build uses.
use crate::raw::{Raw, shift};
use crate::*;

/// Blood's own tests, for the types that are here.
mod std_simd;

/// The registers of this build against [`scalar`], which the other builds are compared with too.
/// So all builds agree.
mod registers;

/// Pseudo-random numbers.
struct Tape(u64);

impl Tape {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut x = self.0;
        x = (x ^ x >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ x >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^ x >> 31
    }
    fn pick(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    /// A byte that is at an edge half of the time.
    fn byte(&mut self) -> u8 {
        const EDGES: [u8; 12] = [0, 1, 9, 10, 15, 16, 65, 90, 127, 128, 254, 255];
        if self.next() & 1 == 0 {
            EDGES[self.pick(EDGES.len())]
        } else {
            self.next() as u8
        }
    }
    fn bytes<const N: usize>(&mut self) -> [u8; N] {
        std::array::from_fn(|_| self.byte())
    }
}

/// Runs a test with the eight seeds that `blood test` uses.
fn seeded(test: impl Fn(Tape)) {
    (0..8).for_each(|seed| test(Tape(seed)));
}
