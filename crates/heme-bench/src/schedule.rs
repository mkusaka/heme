//! `apps/bbench/schedule.blood`.
use crate::*;

/// Maximum total timed slots (`num_cmds * runs`) allocated for one schedule, preventing `u64`
/// multiplication overflow and unbounded allocation on huge `--runs` / `--min-runs` values.
pub(crate) const MAX_SCHEDULE_SLOTS: u64 = 1_000_000;

/// Whether `num_cmds * runs` fits within [[MAX_SCHEDULE_SLOTS]] without overflowing `u64`.
pub(crate) fn schedule_size_ok(num_cmds: u64, runs: u64) -> bool {
num_cmds == 0 || runs == 0 || (runs <= MAX_SCHEDULE_SLOTS && num_cmds <= MAX_SCHEDULE_SLOTS / runs)
}

/// Fills `perm` (length `num_cmds`) with command indices for a single dynamic `round` so
/// `--min-time` benchmarks keep equal sample counts per command without pre-allocating a full schedule.
pub(crate) fn fill_round_order(num_cmds: u64, round: u64, order: Order, perm: &mut Vec<u64>, rng: &mut Rng) {
match order {
Order::Abba => {
if (round & 1) == 0 {
for c in 0..num_cmds {
perm[c as usize] = c;
}
} else {
for step in 0..num_cmds {
perm[step as usize] = num_cmds - 1 - step;
}
}
},
Order::Balanced => {
if num_cmds == 0 {
return;
}
let rot: u64 = (round / 2) % num_cmds;
if (round & 1) == 0 {
for step in 0..num_cmds {
perm[step as usize] = (rot + step) % num_cmds;
}
} else {
for step in 0..num_cmds {
perm[step as usize] = (rot + num_cmds - 1 - step) % num_cmds;
}
}
},
Order::Sequential => {
for c in 0..num_cmds {
perm[c as usize] = c;
}
},
Order::Random => {
for c in 0..num_cmds {
perm[c as usize] = c;
}
if num_cmds > 1 {
for step in 0..(num_cmds - 1) {
let i: u64 = num_cmds - 1 - step;
let j: u64 = rng.below(i + 1);
let tmp: u64 = perm[i as usize];
perm[i as usize] = perm[j as usize];
perm[j as usize] = tmp;
}
}
},
}
}

/// Builds the full timed execution schedule (`num_cmds * runs` slots), returning empty on zero or
/// an overflowing/oversized product.
pub(crate) fn build_schedule(num_cmds: u64, runs: u64, order: Order, seed: u64) -> Vec<ScheduleSlot> {
if num_cmds == 0 || runs == 0 || !schedule_size_ok(num_cmds, runs) {
return Vec::new();
}
let total: u64 = num_cmds * runs;
let mut out: Vec<ScheduleSlot> = Vec::with_capacity(total as usize);
match order {
Order::Abba => {
for &slot in rt::perf::stats::build_abba_schedule(num_cmds, runs).iter() {
out.push(ScheduleSlot { round: slot.round, cmd_index: slot.index });
}
},
Order::Sequential => {
for c in 0..num_cmds {
for r in 0..runs {
out.push(ScheduleSlot { round: r, cmd_index: c });
}
}
},
Order::Balanced | Order::Random => {
let mut rng: Rng = rt::rand::seeded(seed);
let mut perm: Vec<u64> = Vec::with_capacity(num_cmds as usize);
for c in 0..num_cmds {
perm.push(c);
}
for r in 0..runs {
fill_round_order(num_cmds, r, order, &mut perm, &mut rng);
for c in 0..num_cmds {
out.push(ScheduleSlot { round: r, cmd_index: perm[c as usize] });
}
}
},
}
out
}
