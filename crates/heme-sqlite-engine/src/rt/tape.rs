//! The recorded choice stream behind the property tests (`std.Tape`).

use super::rand::{Rng, SPLITMIX_GAMMA, splitmix_mix};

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

/// The seed of trial `k`, as `derive_trial_seed` in Blood's `pkg/verify/pbt.blood` makes it.
fn trial_seed(seed: u64, k: u64) -> u64 {
    let step = k.wrapping_add(1).wrapping_mul(SPLITMIX_GAMMA);
    splitmix_mix(splitmix_mix(seed).wrapping_add(step))
}

/// The seed that a run starts from: 0 stands for the FNV-1a hash of its name.
fn campaign_seed(name: &str, seed: u64) -> u64 {
    if seed != 0 {
        return seed;
    }
    let fnv1a = |h: u64, b: u8| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
    name.bytes().fold(0xcbf2_9ce4_8422_2325, fnv1a).max(1)
}

/// Run `trial` on the tapes that Blood's `verify.property` draws for `trials` attempts. Blood also
/// shrinks a failing tape; this prints the tape it failed on.
pub fn property(name: &str, seed: u64, trials: u64, mut trial: impl FnMut(&mut Tape) -> bool) {
    assert!(trials > 0, "{name}: no trials, so nothing was tried");
    let seed = campaign_seed(name, seed);
    for k in 0..trials {
        let mut t = Tape::fresh(trial_seed(seed, k));
        let ok = trial(&mut t);
        let from = t.shown.len().saturating_sub(20);
        assert!(
            ok,
            "{name}: trial {k} of seed {seed}: draws {:?}, last shown {:?}",
            t.draws,
            &t.shown[from..]
        );
    }
}

/// The values come from a Blood program that calls the same functions of its `std`: the seed of a
/// run, the trial, the seed of the trial, and what a fresh tape gives for `pick(1000)` and then
/// `uint_span(5, 90)`.
#[test]
fn property_draws_what_blood_draws() {
    let want = [
        (5, 0, 7_687_626_429_108_956_431, 704, 86),
        (5, 1, 9_893_497_053_500_765_580, 547, 63),
        (5, 2, 14_449_662_404_081_437_896, 355, 40),
        (
            1_311_768_467_463_790_321,
            0,
            16_431_377_225_426_611_534,
            874,
            16,
        ),
        (
            1_311_768_467_463_790_321,
            1,
            3_943_967_015_477_376_802,
            80,
            14,
        ),
        (
            1_311_768_467_463_790_321,
            2,
            15_030_693_473_877_699_472,
            576,
            47,
        ),
    ];
    for (seed, k, derived, ..) in want {
        assert_eq!(trial_seed(seed, k), derived);
    }
    for run in want.chunks(3) {
        let mut drawn = Vec::new();
        property("drawn", run[0].0, 3, |t| {
            drawn.push((t.pick(1000), t.uint_span(5, 90)));
            true
        });
        let expected: Vec<(u64, u64)> = run.iter().map(|w| (w.3, w.4)).collect();
        assert_eq!(drawn, expected);
    }
    assert_eq!(campaign_seed("property", 0), 6_402_547_591_711_310_984);
    assert_eq!(campaign_seed("property", 7), 7);
}
