//! Execution order of timed runs.
use crate::rng::Rng;

/// Cap on `commands * runs`, so a huge `--runs` cannot allocate without bound.
pub const MAX_SLOTS: u64 = 1_000_000;
pub const DEFAULT_MAX_RUNS: u64 = 10_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Order {
    /// Even rounds forward, odd rounds reversed: linear drift cancels.
    Abba,
    /// Cyclic rotations paired with their reversals.
    Balanced,
    /// Every run of command 0, then command 1, and so on.
    Sequential,
    /// A Fisher-Yates shuffle per round.
    Random,
}

impl Order {
    pub fn label(self) -> &'static str {
        match self {
            Order::Abba => "ABBA",
            Order::Balanced => "balanced",
            Order::Sequential => "sequential",
            Order::Random => "random",
        }
    }
}

pub fn size_ok(cmds: u64, runs: u64) -> bool {
    cmds.checked_mul(runs).is_some_and(|n| n <= MAX_SLOTS)
}

/// Command indices for one round.
pub fn round_order(cmds: usize, round: u64, order: Order, rng: &mut Rng) -> Vec<usize> {
    let mut perm: Vec<usize> = (0..cmds).collect();
    match order {
        Order::Sequential => {}
        Order::Abba => {
            if round % 2 == 1 {
                perm.reverse();
            }
        }
        Order::Balanced => {
            perm.rotate_left(((round / 2) % cmds.max(1) as u64) as usize);
            if round % 2 == 1 {
                perm.reverse();
            }
        }
        Order::Random => {
            for i in (1..cmds).rev() {
                perm.swap(i, rng.below(i as u64 + 1) as usize);
            }
        }
    }
    perm
}

/// The full `(round, command)` schedule for a fixed number of runs.
pub fn build(cmds: usize, runs: u64, order: Order, seed: u64) -> Vec<(u64, usize)> {
    if !size_ok(cmds as u64, runs) {
        return vec![];
    }
    if order == Order::Sequential {
        return (0..cmds)
            .flat_map(|c| (0..runs).map(move |r| (r, c)))
            .collect();
    }
    let mut rng = Rng::seeded(seed);
    (0..runs)
        .flat_map(|r| {
            round_order(cmds, r, order, &mut rng)
                .into_iter()
                .map(move |c| (r, c))
        })
        .collect()
}

pub fn effective_max_runs(cmds: u64, min_runs: u64, max_runs: Option<u64>) -> u64 {
    max_runs
        .unwrap_or(min_runs.max(DEFAULT_MAX_RUNS))
        .min(MAX_SLOTS.checked_div(cmds).unwrap_or(0))
}

pub fn should_continue(done: u64, min: u64, max: u64, elapsed_ns: u64, budget_ns: u64) -> bool {
    done < min || (done < max && elapsed_ns < budget_ns)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmds(o: Order, n: usize, runs: u64) -> Vec<usize> {
        build(n, runs, o, 7).into_iter().map(|s| s.1).collect()
    }

    #[test]
    fn abba_and_sequential_orders() {
        assert_eq!(cmds(Order::Abba, 2, 4), [0, 1, 1, 0, 0, 1, 1, 0]);
        assert_eq!(cmds(Order::Sequential, 2, 3), [0, 0, 0, 1, 1, 1]);
    }

    #[test]
    fn balanced_visits_every_position_equally() {
        let got = cmds(Order::Balanced, 3, 6);
        assert_eq!(got, [0, 1, 2, 2, 1, 0, 1, 2, 0, 0, 2, 1, 2, 0, 1, 1, 0, 2]);
        for pos in 0..3 {
            for c in 0..3 {
                let n = got.iter().skip(pos).step_by(3).filter(|x| **x == c).count();
                assert_eq!(n, 2);
            }
        }
    }

    #[test]
    fn random_is_seeded_and_fair() {
        let a = build(4, 50, Order::Random, 9);
        assert_eq!(a, build(4, 50, Order::Random, 9));
        assert_ne!(a, build(4, 50, Order::Random, 10));
        for round in a.chunks(4) {
            let mut v: Vec<_> = round.iter().map(|s| s.1).collect();
            v.sort_unstable();
            assert_eq!(v, [0, 1, 2, 3]);
        }
    }

    #[test]
    fn oversized_or_overflowing_schedules_are_refused() {
        assert!(size_ok(1, MAX_SLOTS) && !size_ok(2, MAX_SLOTS) && !size_ok(3, u64::MAX));
        assert!(build(2, MAX_SLOTS, Order::Abba, 0).is_empty());
        assert_eq!(effective_max_runs(2, 10, None), 10_000);
        assert_eq!(effective_max_runs(200, 10, None), 5_000);
        assert_eq!(effective_max_runs(2, 20_000, None), 20_000);
    }

    #[test]
    fn round_loop_honours_floor_then_cap_then_budget() {
        assert!(should_continue(2, 3, 5, 100, 10));
        assert!(!should_continue(5, 3, 5, 0, 10));
        assert!(should_continue(4, 3, 5, 9, 10) && !should_continue(4, 3, 5, 10, 10));
    }
}
