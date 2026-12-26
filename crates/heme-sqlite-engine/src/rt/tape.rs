//! The recorded choice stream behind the property tests (`std.Tape`).

use super::rand::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// Draws past the record come from the seeded stream.
    Explore,
    /// Draws past the record answer 0, the simplest choice.
    Strict,
}

/// Every choice a run made, so a failing run can be replayed.
#[derive(Debug)]
pub struct Tape {
    draws: Vec<u64>,
    at: usize,
    rng: Rng,
    mode: Mode,
    shown: Vec<String>,
}

impl Tape {
    fn new(draws: &[u64], seed: u64, mode: Mode) -> Self {
        Self {
            draws: draws.to_vec(),
            at: 0,
            rng: Rng::seeded(seed),
            mode,
            shown: Vec::new(),
        }
    }
    pub fn fresh(seed: u64) -> Self {
        Self::new(&[], seed, Mode::Explore)
    }
    pub fn replaying(draws: &[u64]) -> Self {
        Self::new(draws, 0, Mode::Explore)
    }
    pub fn replaying_strict(draws: &[u64]) -> Self {
        Self::new(draws, 0, Mode::Strict)
    }

    /// One choice among `0..n`. A recorded draw past its width reads as 0.
    pub fn pick(&mut self, n: u64) -> u64 {
        assert!(n >= 1);
        let v = match self.draws.get(self.at) {
            Some(&old) => {
                if old < n {
                    old
                } else {
                    0
                }
            }
            None => {
                let x = if self.mode == Mode::Strict {
                    0
                } else {
                    self.rng.below(n)
                };
                self.draws.push(x);
                x
            }
        };
        self.at += 1;
        v
    }

    /// One choice among every `u64`.
    pub fn pick_any(&mut self) -> u64 {
        let v = match self.draws.get(self.at) {
            Some(&old) => old,
            None => {
                let x = if self.mode == Mode::Strict {
                    0
                } else {
                    self.rng.next_u64()
                };
                self.draws.push(x);
                x
            }
        };
        self.at += 1;
        v
    }

    /// A choice in `lo..=hi`.
    pub fn uint_span(&mut self, lo: u64, hi: u64) -> u64 {
        assert!(lo <= hi && hi - lo < u64::MAX);
        lo + self.pick(hi - lo + 1)
    }

    pub fn bool(&mut self) -> bool {
        self.pick(2) == 1
    }

    /// Name a value for the failure message.
    pub fn show(&mut self, name: &str, value: impl std::fmt::Debug) {
        self.shown.push(format!("{name}={value:?}"));
    }
}

/// Run `trial` on `trials` seeded tapes. Blood also shrinks a failing tape;
/// this prints the tape it failed on.
pub fn property(name: &str, seed: u64, trials: u64, mut trial: impl FnMut(&mut Tape) -> bool) {
    let mut run = |mut t: Tape| {
        let ok = trial(&mut t);
        let from = t.shown.len().saturating_sub(20);
        assert!(
            ok,
            "{name}: draws {:?}, last shown {:?}",
            t.draws,
            &t.shown[from..]
        );
    };
    for k in 0..trials {
        run(Tape::fresh(seed.wrapping_add(k)));
    }
}
