//! `apps/bgrep/parallel_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_alt_perf::*;
#[allow(unused_imports)]
use crate::tests_binary::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_compression::*;
#[allow(unused_imports)]
use crate::tests_count_simd::*;
#[allow(unused_imports)]
use crate::tests_fragments::*;
#[allow(unused_imports)]
use crate::tests_glob_not::*;
#[allow(unused_imports)]
use crate::tests_l1_bgrep_fast::*;
#[allow(unused_imports)]
use crate::tests_matching::*;
#[allow(unused_imports)]
use crate::tests_output::*;
#[allow(unused_imports)]
use crate::tests_test_helpers::*;
#[allow(unused_imports)]
use crate::tests_types::*;
#[allow(unused_imports)]
use crate::tests_walk::*;
#[allow(unused_imports)]
use crate::tests_expanded_parallel::*;

/// Exhaustive `pkg/verify` formal proof of `bgrep`'s parallel walk + FD permit gate + bounded
/// reorder frontier + wake protocol (`apps/bgrep/walk/par.blood`,
/// `apps/bgrep/walk/reorder_sink.blood`, `apps/bgrep/walk/unsorted.blood`):
/// - Unfolded BFS safety + deadlock freedom (`Spec.explore` with `deadlock: true`)
/// - Unfolded LTL liveness under weak fairness (`Spec.liveness`)
/// - Symmetry-folded equivalence (`Spec.fold().try_explore`)
/// - Imperative SUT refinement conformance (`Spec.refine`) driving real production
///   `WalkState` transitions (`new_dir_slot`, `publish_dir_plan`, `pop_work_item`,
///   `finish_batch_chunk_state`, `claim_flush_and_wakes`, `finish_flush_step_state`)
/// - Statechart proof (`verify.Spec.render_statechart`)
/// - 6 fail-first protocol mutants (`verify.all_break`), including the 2 live pre-overhaul
///   bugs (`SortNoneDropWalkErrors` and `SortNoneUnboundedPipe`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WorkerPhase {
Idle,
ParkedReorder,
ParkedHoldFd,
WaitFd { unit: u8, reserved: u8 },
ExecUnit { unit: u8, reserved: u8 },
Flushing(u8),
Exited,
}
rt::shown_piece!(WorkerPhase);
impl std::fmt::Display for WorkerPhase {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
WorkerPhase::Idle => f.write_str("WorkerPhase.Idle"),
WorkerPhase::ParkedReorder => f.write_str("WorkerPhase.ParkedReorder"),
WorkerPhase::ParkedHoldFd => f.write_str("WorkerPhase.ParkedHoldFd"),
WorkerPhase::WaitFd { unit: v0, reserved: v1 } => write!(f, "WorkerPhase.WaitFd {{ unit: {}, reserved: {} }}", v0, v1),
WorkerPhase::ExecUnit { unit: v0, reserved: v1 } => write!(f, "WorkerPhase.ExecUnit {{ unit: {}, reserved: {} }}", v0, v1),
WorkerPhase::Flushing(v0) => write!(f, "WorkerPhase.Flushing {{ chunk_cost: {} }}", v0),
WorkerPhase::Exited => f.write_str("WorkerPhase.Exited"),
}
}
}
impl rt::Hash for WorkerPhase {
fn hash(&self) -> u64 {
match self {
WorkerPhase::Idle => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
WorkerPhase::ParkedReorder => (0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3),
WorkerPhase::ParkedHoldFd => (0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3),
WorkerPhase::WaitFd { unit: v0, reserved: v1 } => (((0xcbf2_9ce4_8422_2325u64 ^ 3).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v0)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v1)).wrapping_mul(0x0000_0100_0000_01b3),
WorkerPhase::ExecUnit { unit: v0, reserved: v1 } => (((0xcbf2_9ce4_8422_2325u64 ^ 4).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v0)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v1)).wrapping_mul(0x0000_0100_0000_01b3),
WorkerPhase::Flushing(v0) => ((0xcbf2_9ce4_8422_2325u64 ^ 5).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v0)).wrapping_mul(0x0000_0100_0000_01b3),
WorkerPhase::Exited => (0xcbf2_9ce4_8422_2325u64 ^ 6).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}

/// 5-unit canonical walk tree over `W = 2` workers and `FD_PERMITS = 1` (`< W`):
/// - Unit 0: `Dir(1, has_err = true)` (frontier step 0; publishes Unit 1 + walk error)
/// - Units 1..4: 4 sub-batch-split `Files` units (each `cost = 1`, total cost = `4 > HARD_CAP + 1 = 3`)
/// Initial LIFO stack (bottom -> top): `[0, 4, 3, 2]` (frontier Unit 0 buried below 3 sibling batches),
/// `SOFT_CAP = 2`, `HARD_CAP = 2`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ParState {
pub w0: WorkerPhase,
pub w1: WorkerPhase,
pub sort_paths: bool,
pub fd_avail: u8,
pub fd_in_flight: u8,
pub fd_waiters: u8,
pub fd_wake_tokens: u8,
pub stack_bits: u16,
pub stack_len: u8,
pub dir1_listed: bool,
pub dir1_err_pending: bool,
pub batch_ready_mask: u8,
pub frontier_step: u8,
pub buffered_cost: u8,
pub in_flight_reserved: u8,
pub coalesce_cost: u8,
pub coalesce_errs: u8,
pub flushing: bool,
pub pending_units: u8,
pub parked_waiters: u8,
pub wake_tokens: u8,
pub wake_closed: bool,
pub had_error: bool,
pub emitted_count: u8,
pub order_violated: bool,
pub epipe: bool,
}
rt::shown_piece!(ParState);
impl std::fmt::Display for ParState {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "ParState {{ w0: {}, w1: {}, sort_paths: {}, fd_avail: {}, fd_in_flight: {}, fd_waiters: {}, fd_wake_tokens: {}, stack_bits: {}, stack_len: {}, dir1_listed: {}, dir1_err_pending: {}, batch_ready_mask: {}, frontier_step: {}, buffered_cost: {}, in_flight_reserved: {}, coalesce_cost: {}, coalesce_errs: {}, flushing: {}, pending_units: {}, parked_waiters: {}, wake_tokens: {}, wake_closed: {}, had_error: {}, emitted_count: {}, order_violated: {}, epipe: {} }}", self.w0, self.w1, self.sort_paths, self.fd_avail, self.fd_in_flight, self.fd_waiters, self.fd_wake_tokens, self.stack_bits, self.stack_len, self.dir1_listed, self.dir1_err_pending, self.batch_ready_mask, self.frontier_step, self.buffered_cost, self.in_flight_reserved, self.coalesce_cost, self.coalesce_errs, self.flushing, self.pending_units, self.parked_waiters, self.wake_tokens, self.wake_closed, self.had_error, self.emitted_count, self.order_violated, self.epipe)
}
}
impl rt::Hash for ParState {
fn hash(&self) -> u64 {
((((((((((((((((((((((((((0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.w0)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.w1)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.sort_paths)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.fd_avail)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.fd_in_flight)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.fd_waiters)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.fd_wake_tokens)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.stack_bits)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.stack_len)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.dir1_listed)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.dir1_err_pending)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.batch_ready_mask)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.frontier_step)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.buffered_cost)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.in_flight_reserved)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.coalesce_cost)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.coalesce_errs)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.flushing)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.pending_units)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.parked_waiters)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.wake_tokens)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.wake_closed)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.had_error)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.emitted_count)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.order_violated)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.epipe)).wrapping_mul(0x0000_0100_0000_01b3)
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ParAct {
WorkerPop(u8),
WorkerRecvWake(u8),
WorkerAcquireFd(u8),
WorkerExecComplete(u8),
WorkerFlushStep(u8),
WorkerFlushEpipe(u8),
IdleDone,
}
rt::shown_piece!(ParAct);
impl std::fmt::Display for ParAct {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
ParAct::WorkerPop(v0) => write!(f, "ParAct.WorkerPop {{ w: {} }}", v0),
ParAct::WorkerRecvWake(v0) => write!(f, "ParAct.WorkerRecvWake {{ w: {} }}", v0),
ParAct::WorkerAcquireFd(v0) => write!(f, "ParAct.WorkerAcquireFd {{ w: {} }}", v0),
ParAct::WorkerExecComplete(v0) => write!(f, "ParAct.WorkerExecComplete {{ w: {} }}", v0),
ParAct::WorkerFlushStep(v0) => write!(f, "ParAct.WorkerFlushStep {{ w: {} }}", v0),
ParAct::WorkerFlushEpipe(v0) => write!(f, "ParAct.WorkerFlushEpipe {{ w: {} }}", v0),
ParAct::IdleDone => f.write_str("ParAct.IdleDone"),
}
}
}
impl rt::Hash for ParAct {
fn hash(&self) -> u64 {
match self {
ParAct::WorkerPop(v0) => ((0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v0)).wrapping_mul(0x0000_0100_0000_01b3),
ParAct::WorkerRecvWake(v0) => ((0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v0)).wrapping_mul(0x0000_0100_0000_01b3),
ParAct::WorkerAcquireFd(v0) => ((0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v0)).wrapping_mul(0x0000_0100_0000_01b3),
ParAct::WorkerExecComplete(v0) => ((0xcbf2_9ce4_8422_2325u64 ^ 3).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v0)).wrapping_mul(0x0000_0100_0000_01b3),
ParAct::WorkerFlushStep(v0) => ((0xcbf2_9ce4_8422_2325u64 ^ 4).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v0)).wrapping_mul(0x0000_0100_0000_01b3),
ParAct::WorkerFlushEpipe(v0) => ((0xcbf2_9ce4_8422_2325u64 ^ 5).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v0)).wrapping_mul(0x0000_0100_0000_01b3),
ParAct::IdleDone => (0xcbf2_9ce4_8422_2325u64 ^ 6).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParFault {
None,
FlushBytesZero,
SortNoneDropWalkErrors,
SortNoneUnboundedPipe,
GateExactFrontierOnHardCap,
HoldFdAcrossReorderWait,
DropWakeTokenOnSteal,
EpipeForgetWakeClose,
}

#[derive(Clone, Copy, Debug)]
pub struct BgrepParSpec {
pub sort_mode: Option<bool>,
pub fault: ParFault,
pub allow_epipe: bool,
}

pub(crate) const SPEC_SOFT_CAP: u8 = 2;

pub(crate) const SPEC_HARD_CAP: u8 = 2;

pub(crate) const SPEC_FLUSH_BYTES: u8 = 1;

pub(crate) const SPEC_MAX_COALESCE: u8 = 2;

#[inline]
pub(crate) fn unit_cost(u: u8) -> u8 {
if u >= 1 && u <= 4 {
1
} else {
0
}
}

#[inline]
pub(crate) fn stack_get(bits: u16, idx: u8) -> u8 {
((bits >> (idx * 3) as u16) & 7) as u8 - 1
}

#[inline]
pub(crate) fn stack_push(bits: u16, len: u8, u: u8) -> (u16, u8) {
let shift: u16 = (len * 3) as u16;
let next_bits: u16 = (bits & !(7u16 << shift)) | (((u + 1) as u16 & 7) << shift);
(next_bits, len + 1)
}

pub(crate) fn stack_swap_pop(bits: u16, len: u8, idx: u8) -> (u16, u8, u8) {
let picked: u8 = stack_get(bits, idx);
let last_idx: u8 = len - 1;
let top_u: u8 = stack_get(bits, last_idx);
let top_mask: u16 = !(7u16 << (last_idx * 3) as u16);
let mut next_bits: u16 = bits & top_mask;
if idx < last_idx {
let idx_shift: u16 = (idx * 3) as u16;
next_bits = (next_bits & !(7u16 << idx_shift)) | (((top_u + 1) as u16 & 7) << idx_shift);
}
(next_bits, last_idx, picked)
}

#[inline]
pub(crate) fn get_worker(s: ParState, w: u8) -> WorkerPhase {
if w == 0 {
s.w0
} else {
s.w1
}
}

#[inline]
pub(crate) fn set_worker(s: ParState, w: u8, ph: WorkerPhase) -> ParState {
if w == 0 {
ParState { w0: ph, ..s }
} else {
ParState { w1: ph, ..s }
}
}

#[inline]
pub(crate) fn active_flush_cost(s: ParState) -> u8 {
let c0: u8 = match s.w0 {
WorkerPhase::Flushing(chunk_cost) => chunk_cost,
_ => 0,
};
let c1: u8 = match s.w1 {
WorkerPhase::Flushing(chunk_cost) => chunk_cost,
_ => 0,
};
c0 + c1
}

#[inline]
pub(crate) fn live_spec_cost(s: ParState) -> u8 {
s.buffered_cost + s.coalesce_cost + active_flush_cost(s)
}

#[inline]
pub(crate) fn is_exact_frontier_unit(s: ParState, u: u8) -> bool {
s.frontier_step <= 4 && u == s.frontier_step
}

pub(crate) fn spec_find_admissible(s: ParState, fault: ParFault) -> Option<(u8, bool)> {
if s.stack_len == 0 {
return None;
}
let live: u8 = live_spec_cost(s);
if !s.sort_paths {
if !matches!(fault, ParFault::SortNoneUnboundedPipe) {
if (s.flushing || live > 0 || s.in_flight_reserved > 0) && live + s.in_flight_reserved >= SPEC_HARD_CAP {
return None;
}
}
return Some((s.stack_len - 1, false));
}
if live + s.in_flight_reserved < SPEC_SOFT_CAP {
let top_idx: u8 = s.stack_len - 1;
let top_u: u8 = stack_get(s.stack_bits, top_idx);
return Some((top_idx, is_exact_frontier_unit(s, top_u)));
}
if s.flushing && live >= SPEC_HARD_CAP {
return None;
}
if matches!(fault, ParFault::GateExactFrontierOnHardCap) && live >= SPEC_HARD_CAP {
return None;
}
let mut i: u8 = s.stack_len;
while i > 0 {
i -= 1;
let u: u8 = stack_get(s.stack_bits, i);
if is_exact_frontier_unit(s, u) {
return Some((i, true));
}
}
if live + s.in_flight_reserved < SPEC_HARD_CAP {
// Near-frontier subtree steal when live + reserved < HARD_CAP.
return Some((s.stack_len - 1, false));
}
None
}

pub(crate) fn spec_drain_frontier(in_s: ParState, fault: ParFault) -> ParState {
if !in_s.sort_paths {
return in_s;
}
let mut s: ParState = in_s;
let max_coal: u8 = if matches!(fault, ParFault::FlushBytesZero) {
0
} else {
SPEC_MAX_COALESCE
};
loop {
if s.frontier_step == 0 {
if !s.dir1_listed {
break;
}
if s.dir1_err_pending {
s.dir1_err_pending = false;
s.had_error = true;
s.coalesce_errs += 1;
}
s.frontier_step = 1;
continue;
}
if s.frontier_step >= 1 && s.frontier_step <= 4 {
let u: u8 = s.frontier_step;
let bit: u8 = (1u8 << u);
if (s.batch_ready_mask & bit) == 0 {
break;
}
if s.coalesce_cost >= max_coal {
break;
}
let c: u8 = unit_cost(u);
s.batch_ready_mask = s.batch_ready_mask & !bit;
if s.buffered_cost >= c {
s.buffered_cost -= c;
} else {
s.buffered_cost = 0;
}
s.coalesce_cost += c;
if s.emitted_count + 1 != u {
s.order_violated = true;
}
s.emitted_count += 1;
s.frontier_step += 1;
continue;
}
break;
}
s
}

pub(crate) fn spec_claim_flush_and_wakes(in_s: ParState, worker: u8, fault: ParFault) -> ParState {
if in_s.epipe {
let mut cs: ParState = in_s;
cs.stack_bits = 0;
cs.stack_len = 0;
cs.pending_units = 0;
if !matches!(fault, ParFault::EpipeForgetWakeClose) {
cs.wake_closed = true;
}
return set_worker(cs, worker, WorkerPhase::Idle);
}
let mut s: ParState = spec_drain_frontier(in_s, fault);
let mut next_ph: WorkerPhase = WorkerPhase::Idle;
let can_flush: bool = !s.flushing && (s.coalesce_errs > 0 || (s.coalesce_cost > 0 && (s.pending_units == 0 || s.coalesce_cost >= SPEC_FLUSH_BYTES || live_spec_cost(s) >= SPEC_SOFT_CAP)));
if can_flush {
s.flushing = true;
let took_cost: u8 = s.coalesce_cost;
s.coalesce_cost = 0;
s.coalesce_errs = 0;
next_ph = WorkerPhase::Flushing(took_cost);
}
if s.pending_units == 0 && !s.flushing && s.coalesce_cost == 0 && s.coalesce_errs == 0 {
s.wake_closed = true;
} else if !s.wake_closed && s.parked_waiters > 0 {
if matches!(spec_find_admissible(s, fault), Some(_)) {
s.parked_waiters -= 1;
if !matches!(fault, ParFault::DropWakeTokenOnSteal) {
s.wake_tokens += 1;
}
}
}
set_worker(s, worker, next_ph)
}

pub(crate) fn make_init_state(sort_paths: bool) -> ParState {
// Initial LIFO stack bottom->top: [0, 4, 3, 2] (frontier Unit 0 buried below sibling batches 2..4).
let (ba, la) = stack_push(0, 0, 0);
let (b0, l0) = stack_push(ba, la, 4);
let (b1, l1) = stack_push(b0, l0, 3);
let (b2, l2) = stack_push(b1, l1, 2);
ParState { w0: WorkerPhase::Idle, w1: WorkerPhase::Idle, sort_paths, fd_avail: 1, fd_in_flight: 0, fd_waiters: 0, fd_wake_tokens: 0, stack_bits: b2, stack_len: l2, dir1_listed: false, dir1_err_pending: false, batch_ready_mask: 0, frontier_step: 0, buffered_cost: 0, in_flight_reserved: 0, coalesce_cost: 0, coalesce_errs: 0, flushing: false, pending_units: 4, parked_waiters: 0, wake_tokens: 0, wake_closed: false, had_error: false, emitted_count: 0, order_violated: false, epipe: false }
}

pub(crate) fn is_terminated_cleanly(s: ParState) -> bool {
matches!(s.w0, WorkerPhase::Exited) && matches!(s.w1, WorkerPhase::Exited) && !s.flushing && s.fd_in_flight == 0
}

impl crate::verify::Symmetric<ParState> for BgrepParSpec {
fn canonical(&self, s: ParState) -> ParState {
if s.w1 < s.w0 {
ParState { w0: s.w1, w1: s.w0, ..s }
} else {
s
}
}
}

impl crate::verify::Model<ParState, ParAct> for BgrepParSpec {
fn init(&self, out: &mut Vec<ParState>) {
match self.sort_mode {
Some(sp) => out.push(make_init_state(sp)),
None => {
out.push(make_init_state(true));
out.push(make_init_state(false));
},
}
}
fn actions(&self, s: ParState, out: &mut Vec<ParAct>) {
if is_terminated_cleanly(s) {
out.push(ParAct::IdleDone);
return;
}
for w in 0u8..2 {
match get_worker(s, w) {
WorkerPhase::Idle => out.push(ParAct::WorkerPop(w)),
WorkerPhase::ParkedReorder | WorkerPhase::ParkedHoldFd => {
if s.wake_closed || s.wake_tokens > 0 {
out.push(ParAct::WorkerRecvWake(w));
}
},
WorkerPhase::WaitFd { .. } => {
if s.fd_avail > 0 && (s.fd_waiters == 0 || s.fd_wake_tokens > 0) {
out.push(ParAct::WorkerAcquireFd(w));
}
},
WorkerPhase::ExecUnit { .. } => out.push(ParAct::WorkerExecComplete(w)),
WorkerPhase::Flushing(..) => {
out.push(ParAct::WorkerFlushStep(w));
if self.allow_epipe && !s.epipe {
out.push(ParAct::WorkerFlushEpipe(w));
}
},
WorkerPhase::Exited => {},
}
}
}
fn step(&self, s: ParState, a: ParAct) -> Option<ParState> {
match a {
ParAct::IdleDone => if is_terminated_cleanly(s) {
Some(s)
} else {
None
},
ParAct::WorkerPop(w) => {
if !matches!(get_worker(s, w), WorkerPhase::Idle) {
return None;
}
if s.epipe {
let mut es: ParState = s;
es.stack_bits = 0;
es.stack_len = 0;
es.pending_units = 0;
if !matches!(self.fault, ParFault::EpipeForgetWakeClose) {
es.wake_closed = true;
}
return Some(set_worker(es, w, WorkerPhase::Exited));
}
if s.pending_units == 0 {
let mut done_s: ParState = spec_drain_frontier(s, self.fault);
if !done_s.flushing && (done_s.coalesce_cost > 0 || done_s.coalesce_errs > 0) {
done_s.flushing = true;
let chunk: u8 = done_s.coalesce_cost;
done_s.coalesce_cost = 0;
done_s.coalesce_errs = 0;
return Some(set_worker(done_s, w, WorkerPhase::Flushing(chunk)));
}
if !done_s.flushing {
done_s.wake_closed = true;
return Some(set_worker(done_s, w, WorkerPhase::Exited));
}
done_s.parked_waiters += 1;
return Some(set_worker(done_s, w, WorkerPhase::ParkedReorder));
}
if matches!(self.fault, ParFault::HoldFdAcrossReorderWait) && matches!(spec_find_admissible(s, self.fault), None) {
if s.fd_avail > 0 {
// Buggy lock-order inversion: acquires FD permit before parking on reorder gate!
let mut inv: ParState = s;
inv.fd_avail -= 1;
inv.fd_in_flight += 1;
inv.parked_waiters += 1;
return Some(set_worker(inv, w, WorkerPhase::ParkedHoldFd));
}
}
match spec_find_admissible(s, self.fault) {
Some((idx, is_exact)) => {
let (nb, nl, u) = stack_swap_pop(s.stack_bits, s.stack_len, idx);
let resv: u8 = if u == 0 || is_exact {
0
} else {
1
};
let mut ns: ParState = ParState { stack_bits: nb, stack_len: nl, in_flight_reserved: s.in_flight_reserved + resv, ..s };
if ns.fd_avail > 0 && ns.fd_wake_tokens == 0 {
ns.fd_avail -= 1;
ns.fd_in_flight += 1;
Some(set_worker(ns, w, WorkerPhase::ExecUnit { unit: u, reserved: resv }))
} else {
ns.fd_waiters += 1;
Some(set_worker(ns, w, WorkerPhase::WaitFd { unit: u, reserved: resv }))
}
},
None => {
let mut ws: ParState = s;
ws.parked_waiters += 1;
Some(set_worker(ws, w, WorkerPhase::ParkedReorder))
},
}
},
ParAct::WorkerRecvWake(w) => {
let ph: WorkerPhase = get_worker(s, w);
if !(matches!(ph, WorkerPhase::ParkedReorder) || matches!(ph, WorkerPhase::ParkedHoldFd)) {
return None;
}
let held_fd: bool = matches!(ph, WorkerPhase::ParkedHoldFd);
if s.wake_closed {
let mut cs: ParState = s;
if held_fd {
cs.fd_avail += 1;
cs.fd_in_flight -= 1;
}
return Some(set_worker(cs, w, WorkerPhase::Exited));
}
if s.wake_tokens == 0 {
return None;
}
let mut ws: ParState = s;
ws.wake_tokens -= 1;
if held_fd {
ws.fd_avail += 1;
ws.fd_in_flight -= 1;
if ws.fd_waiters > 0 {
ws.fd_waiters -= 1;
ws.fd_wake_tokens += 1;
}
}
Some(set_worker(ws, w, WorkerPhase::Idle))
},
ParAct::WorkerAcquireFd(w) => {
let WorkerPhase::WaitFd { unit, reserved } = get_worker(s, w) else {
return None;
};
if s.fd_avail == 0 {
return None;
}
let mut ns: ParState = s;
if ns.fd_wake_tokens > 0 {
ns.fd_wake_tokens -= 1;
} else if ns.fd_waiters > 0 {
ns.fd_waiters -= 1;
} else {
return None;
}
ns.fd_avail -= 1;
ns.fd_in_flight += 1;
Some(set_worker(ns, w, WorkerPhase::ExecUnit { unit, reserved }))
},
ParAct::WorkerExecComplete(w) => {
let WorkerPhase::ExecUnit { unit, reserved } = get_worker(s, w) else {
return None;
};
let mut ns: ParState = s;
// Release FD permit BEFORE taking walk_mutex!
ns.fd_avail += 1;
ns.fd_in_flight -= 1;
if ns.fd_waiters > 0 {
ns.fd_waiters -= 1;
ns.fd_wake_tokens += 1;
}
if ns.in_flight_reserved >= reserved {
ns.in_flight_reserved -= reserved;
} else {
ns.in_flight_reserved = 0;
}
if ns.epipe {
ns.stack_bits = 0;
ns.stack_len = 0;
ns.pending_units = 0;
return Some(spec_claim_flush_and_wakes(ns, w, self.fault));
}
if unit == 0 {
// Publish Dir(1): adds Unit 1, consumes Unit 0, records walk_error on Dir(1).
let (nb, nl) = stack_push(ns.stack_bits, ns.stack_len, 1);
ns.stack_bits = nb;
ns.stack_len = nl;
ns.dir1_listed = true;
if ns.sort_paths {
ns.dir1_err_pending = true;
} else if !matches!(self.fault, ParFault::SortNoneDropWalkErrors) {
ns.had_error = true;
ns.coalesce_errs += 1;
} else {
ns.dir1_err_pending = true;
}
} else {
if ns.pending_units > 0 {
ns.pending_units -= 1;
}
let c: u8 = unit_cost(unit);
if ns.sort_paths {
ns.batch_ready_mask = ns.batch_ready_mask | (1u8 << unit);
ns.buffered_cost += c;
} else {
ns.coalesce_cost += c;
ns.emitted_count += 1;
}
}
Some(spec_claim_flush_and_wakes(ns, w, self.fault))
},
ParAct::WorkerFlushStep(w) => {
if !matches!(get_worker(s, w), WorkerPhase::Flushing(_)) {
return None;
}
let mut ns: ParState = s;
ns.flushing = false;
Some(spec_claim_flush_and_wakes(ns, w, self.fault))
},
ParAct::WorkerFlushEpipe(w) => {
if !self.allow_epipe || s.epipe || !matches!(get_worker(s, w), WorkerPhase::Flushing(_)) {
return None;
}
// Models `run_flush_lease` hitting EPIPE: clears work_stack, zeroes pending_units,
// marks epipe, cancels scope token, and closes wake_ch immediately.
let mut ns: ParState = s;
ns.epipe = true;
ns.flushing = false;
ns.stack_bits = 0;
ns.stack_len = 0;
ns.pending_units = 0;
if !matches!(self.fault, ParFault::EpipeForgetWakeClose) {
ns.wake_closed = true;
}
Some(set_worker(ns, w, WorkerPhase::Idle))
},
}
}
fn check(&self, s: ParState, broken: &mut Vec<crate::verify::FailureId>) {
let fd_holders: u8 = (if matches!(s.w0, WorkerPhase::ExecUnit { .. }) || matches!(s.w0, WorkerPhase::ParkedHoldFd) {
1
} else {
0
}) + (if matches!(s.w1, WorkerPhase::ExecUnit { .. }) || matches!(s.w1, WorkerPhase::ParkedHoldFd) {
1
} else {
0
});
if s.fd_avail + s.fd_in_flight != 1 || s.fd_in_flight != fd_holders {
broken.push(crate::verify::FailureId::invariant("fd", crate::verify::FailureKind::Custom(Str::lit("conservation"))));
}
let fd_waiting: u8 = (if matches!(s.w0, WorkerPhase::WaitFd { .. }) {
1
} else {
0
}) + (if matches!(s.w1, WorkerPhase::WaitFd { .. }) {
1
} else {
0
});
if fd_waiting != s.fd_waiters + s.fd_wake_tokens {
broken.push(crate::verify::FailureId::invariant("fd", crate::verify::FailureKind::Custom(Str::lit("no_lost_wake"))));
}
if !s.wake_closed {
let parked: u8 = (if matches!(s.w0, WorkerPhase::ParkedReorder) || matches!(s.w0, WorkerPhase::ParkedHoldFd) {
1
} else {
0
}) + (if matches!(s.w1, WorkerPhase::ParkedReorder) || matches!(s.w1, WorkerPhase::ParkedHoldFd) {
1
} else {
0
});
if parked != s.parked_waiters + s.wake_tokens {
broken.push(crate::verify::FailureId::invariant("wake", crate::verify::FailureKind::Custom(Str::lit("no_lost_wake"))));
}
}
if s.order_violated {
broken.push(crate::verify::FailureId::invariant("reorder", crate::verify::FailureKind::Custom(Str::lit("exact_dfs_order"))));
}
if live_spec_cost(s) > SPEC_HARD_CAP + 1 {
broken.push(crate::verify::FailureId::invariant("reorder", crate::verify::FailureKind::Custom(Str::lit("hard_memory_bound"))));
}
if matches!(s.w0, WorkerPhase::Exited) && matches!(s.w1, WorkerPhase::Exited) {
if !s.epipe && (s.dir1_err_pending || s.coalesce_errs != 0 || !s.had_error || s.emitted_count != 4) {
broken.push(crate::verify::FailureId::invariant("errors", crate::verify::FailureKind::Custom(Str::lit("exit_code_2"))));
}
}
}
}

impl crate::verify::Named<ParAct> for BgrepParSpec {
fn action_name(&self, a: ParAct) -> Str {
match a {
ParAct::WorkerPop(w) => rt::text(&[&"w", &w, &"_pop"]),
ParAct::WorkerRecvWake(w) => rt::text(&[&"w", &w, &"_recv_wake"]),
ParAct::WorkerAcquireFd(w) => rt::text(&[&"w", &w, &"_acquire_fd"]),
ParAct::WorkerExecComplete(w) => rt::text(&[&"w", &w, &"_complete"]),
ParAct::WorkerFlushStep(w) => rt::text(&[&"w", &w, &"_flush"]),
ParAct::WorkerFlushEpipe(w) => rt::text(&[&"w", &w, &"_flush_epipe"]),
ParAct::IdleDone => Str::lit("terminated"),
}
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ParPred {
TerminatedCleanly,
AnyParkedReorder,
ReorderProgress,
AnyWaitFd,
FdProgress,
}
impl rt::Hash for ParPred {
fn hash(&self) -> u64 {
match self {
ParPred::TerminatedCleanly => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
ParPred::AnyParkedReorder => (0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3),
ParPred::ReorderProgress => (0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3),
ParPred::AnyWaitFd => (0xcbf2_9ce4_8422_2325u64 ^ 3).wrapping_mul(0x0000_0100_0000_01b3),
ParPred::FdProgress => (0xcbf2_9ce4_8422_2325u64 ^ 4).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ParLaw {
WorkerStep,
FdStep,
FlushStep,
}
impl rt::Hash for ParLaw {
fn hash(&self) -> u64 {
match self {
ParLaw::WorkerStep => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
ParLaw::FdStep => (0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3),
ParLaw::FlushStep => (0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}

impl crate::verify::Temporal<ParState, ParAct, ParPred, ParLaw> for BgrepParSpec {
fn holds(&self, p: ParPred, s: ParState) -> bool {
match p {
ParPred::TerminatedCleanly => is_terminated_cleanly(s),
ParPred::AnyParkedReorder => matches!(s.w0, WorkerPhase::ParkedReorder) || matches!(s.w1, WorkerPhase::ParkedReorder),
ParPred::ReorderProgress => !(matches!(s.w0, WorkerPhase::ParkedReorder) || matches!(s.w1, WorkerPhase::ParkedReorder)) || s.wake_tokens > 0 || s.wake_closed,
ParPred::AnyWaitFd => matches!(s.w0, WorkerPhase::WaitFd { .. }) || matches!(s.w1, WorkerPhase::WaitFd { .. }),
ParPred::FdProgress => !(matches!(s.w0, WorkerPhase::WaitFd { .. }) || matches!(s.w1, WorkerPhase::WaitFd { .. })) || s.fd_avail > 0,
}
}
fn law(&self, a: ParAct) -> Option<ParLaw> {
match a {
ParAct::WorkerPop(..) | ParAct::WorkerRecvWake(..) | ParAct::WorkerExecComplete(..) => Some(ParLaw::WorkerStep),
ParAct::WorkerAcquireFd(..) => Some(ParLaw::FdStep),
ParAct::WorkerFlushStep(..) | ParAct::WorkerFlushEpipe(..) => Some(ParLaw::FlushStep),
ParAct::IdleDone => None,
}
}
fn law_bit(&self, law: ParLaw) -> u8 {
match law {
ParLaw::WorkerStep => 0,
ParLaw::FdStep => 1,
ParLaw::FlushStep => 2,
}
}
fn properties(&self, props: &mut Vec<crate::verify::Property<ParPred>>, fair: &mut Vec<crate::verify::Fairness<ParLaw>>) {
props.push(crate::verify::Property::EventuallyAlways(ParPred::TerminatedCleanly));
props.push(crate::verify::Property::LeadsTo { trigger: ParPred::AnyParkedReorder, response: ParPred::ReorderProgress });
props.push(crate::verify::Property::LeadsTo { trigger: ParPred::AnyWaitFd, response: ParPred::FdProgress });
fair.push(crate::verify::Fairness::Weak(ParLaw::WorkerStep));
fair.push(crate::verify::Fairness::Weak(ParLaw::FdStep));
fair.push(crate::verify::Fairness::Weak(ParLaw::FlushStep));
}
}

// ---------------------------------------------------------------------------
// Genuine `Spec.refine` SUT driving REAL production `WalkState`
// (`apps/bgrep/walk/reorder_sink.blood`: `new_dir_slot`, `publish_dir_plan`,
// `pop_work_item`, `finish_batch_chunk_state`, `claim_flush_and_wakes`,
// `finish_flush_step_state`) with zero calls to `verify.Model.step`!
// ---------------------------------------------------------------------------
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SinkWorkerObs {
Idle,
Parked,
Exec { unit: u8, reserved: u8 },
Flushing { chunk_bytes: u8, chunk_errs: u8, chunk_seq: u16 },
Exited,
}
rt::shown_piece!(SinkWorkerObs);
impl std::fmt::Display for SinkWorkerObs {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
SinkWorkerObs::Idle => f.write_str("SinkWorkerObs.Idle"),
SinkWorkerObs::Parked => f.write_str("SinkWorkerObs.Parked"),
SinkWorkerObs::Exec { unit: v0, reserved: v1 } => write!(f, "SinkWorkerObs.Exec {{ unit: {}, reserved: {} }}", v0, v1),
SinkWorkerObs::Flushing { chunk_bytes: v0, chunk_errs: v1, chunk_seq: v2 } => write!(f, "SinkWorkerObs.Flushing {{ chunk_bytes: {}, chunk_errs: {}, chunk_seq: {} }}", v0, v1, v2),
SinkWorkerObs::Exited => f.write_str("SinkWorkerObs.Exited"),
}
}
}
impl rt::Hash for SinkWorkerObs {
fn hash(&self) -> u64 {
match self {
SinkWorkerObs::Idle => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
SinkWorkerObs::Parked => (0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3),
SinkWorkerObs::Exec { unit: v0, reserved: v1 } => (((0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v0)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v1)).wrapping_mul(0x0000_0100_0000_01b3),
SinkWorkerObs::Flushing { chunk_bytes: v0, chunk_errs: v1, chunk_seq: v2 } => ((((0xcbf2_9ce4_8422_2325u64 ^ 3).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v0)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v1)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v2)).wrapping_mul(0x0000_0100_0000_01b3),
SinkWorkerObs::Exited => (0xcbf2_9ce4_8422_2325u64 ^ 4).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}

/// Abstract specification state of `apps/bgrep/walk/reorder_sink.blood` over the 5-unit tree:
/// Root `Dir(0)` has `[SubDir(Dir(1)), Batch(2 -> '2'), Batch(3 -> '3'), Batch(4 -> '4')]`;
/// `Dir(1)` publishes walk error `"bgrep: d1: Permission denied"` + `[Batch(1 -> '1')]`,
/// with `soft_cap = 2`, `hard_cap = 2`, `flush_bytes = 1`, `unit_reserve = 1` over `W = 2` workers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ReorderSpecState {
pub w0: SinkWorkerObs,
pub w1: SinkWorkerObs,
pub heap_mask: u8,
pub dir1_listed: bool,
pub dir1_err_pending: bool,
pub ready_mask: u8,
pub frontier_pos: u8,
pub buffered_bytes: u8,
pub in_flight_reserved: u8,
pub coalesce_bytes: u8,
pub coalesce_seq: u16,
pub coalesce_errs: u8,
pub active_flush_bytes: u8,
pub flushing: bool,
pub pending_units: u8,
pub parked_waiters: u8,
pub wake_tokens: u8,
pub wake_closed: bool,
pub had_error: bool,
pub flushed_seq: u16,
pub flushed_len: u8,
pub flushed_errs: u8,
}
rt::shown_piece!(ReorderSpecState);
impl std::fmt::Display for ReorderSpecState {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "ReorderSpecState {{ w0: {}, w1: {}, heap_mask: {}, dir1_listed: {}, dir1_err_pending: {}, ready_mask: {}, frontier_pos: {}, buffered_bytes: {}, in_flight_reserved: {}, coalesce_bytes: {}, coalesce_seq: {}, coalesce_errs: {}, active_flush_bytes: {}, flushing: {}, pending_units: {}, parked_waiters: {}, wake_tokens: {}, wake_closed: {}, had_error: {}, flushed_seq: {}, flushed_len: {}, flushed_errs: {} }}", self.w0, self.w1, self.heap_mask, self.dir1_listed, self.dir1_err_pending, self.ready_mask, self.frontier_pos, self.buffered_bytes, self.in_flight_reserved, self.coalesce_bytes, self.coalesce_seq, self.coalesce_errs, self.active_flush_bytes, self.flushing, self.pending_units, self.parked_waiters, self.wake_tokens, self.wake_closed, self.had_error, self.flushed_seq, self.flushed_len, self.flushed_errs)
}
}
impl rt::Hash for ReorderSpecState {
fn hash(&self) -> u64 {
((((((((((((((((((((((0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.w0)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.w1)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.heap_mask)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.dir1_listed)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.dir1_err_pending)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.ready_mask)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.frontier_pos)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.buffered_bytes)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.in_flight_reserved)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.coalesce_bytes)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.coalesce_seq)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.coalesce_errs)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.active_flush_bytes)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.flushing)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.pending_units)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.parked_waiters)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.wake_tokens)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.wake_closed)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.had_error)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.flushed_seq)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.flushed_len)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.flushed_errs)).wrapping_mul(0x0000_0100_0000_01b3)
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReorderAct {
Pop(u8),
RecvWake(u8),
Complete(u8),
Flush(u8),
IdleDone,
}
rt::shown_piece!(ReorderAct);
impl std::fmt::Display for ReorderAct {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
ReorderAct::Pop(v0) => write!(f, "ReorderAct.Pop {{ w: {} }}", v0),
ReorderAct::RecvWake(v0) => write!(f, "ReorderAct.RecvWake {{ w: {} }}", v0),
ReorderAct::Complete(v0) => write!(f, "ReorderAct.Complete {{ w: {} }}", v0),
ReorderAct::Flush(v0) => write!(f, "ReorderAct.Flush {{ w: {} }}", v0),
ReorderAct::IdleDone => f.write_str("ReorderAct.IdleDone"),
}
}
}
impl rt::Hash for ReorderAct {
fn hash(&self) -> u64 {
match self {
ReorderAct::Pop(v0) => ((0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v0)).wrapping_mul(0x0000_0100_0000_01b3),
ReorderAct::RecvWake(v0) => ((0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v0)).wrapping_mul(0x0000_0100_0000_01b3),
ReorderAct::Complete(v0) => ((0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v0)).wrapping_mul(0x0000_0100_0000_01b3),
ReorderAct::Flush(v0) => ((0xcbf2_9ce4_8422_2325u64 ^ 3).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v0)).wrapping_mul(0x0000_0100_0000_01b3),
ReorderAct::IdleDone => (0xcbf2_9ce4_8422_2325u64 ^ 4).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}

#[derive(Clone, Copy, Debug)]
pub struct ReorderSinkSpec {
}

#[inline]
pub(crate) fn seq_append_digit(seq: u16, len: u8, digit: u8) -> (u16, u8) {
let shift: u16 = (len as u16) * 3;
(seq | ((digit as u16 & 7) << shift), len + 1)
}

#[inline]
pub(crate) fn seq_concat(dst_seq: u16, dst_len: u8, src_seq: u16, src_len: u8) -> (u16, u8) {
let mut seq: u16 = dst_seq;
let mut len: u8 = dst_len;
for i in 0u8..src_len {
let d: u8 = ((src_seq >> (i as u16 * 3)) & 7) as u8;
let (ns, nl) = seq_append_digit(seq, len, d);
seq = ns;
len = nl;
}
(seq, len)
}

#[inline]
pub(crate) fn sink_get_w(s: ReorderSpecState, w: u8) -> SinkWorkerObs {
if w == 0 {
s.w0
} else {
s.w1
}
}

#[inline]
pub(crate) fn sink_set_w(s: ReorderSpecState, w: u8, ph: SinkWorkerObs) -> ReorderSpecState {
if w == 0 {
ReorderSpecState { w0: ph, ..s }
} else {
ReorderSpecState { w1: ph, ..s }
}
}

#[inline]
pub(crate) fn sink_live_bytes(s: ReorderSpecState) -> u8 {
s.buffered_bytes + s.coalesce_bytes + s.active_flush_bytes
}

#[inline]
pub(crate) fn sink_is_exact_unit(s: ReorderSpecState, u: u8) -> bool {
s.frontier_pos <= 4 && u == s.frontier_pos
}

/// Min-heap admissibility matching `find_admissible_index` in
/// `apps/bgrep/walk/reorder_sink.blood`.
pub(crate) fn sink_spec_admissible(s: ReorderSpecState) -> Option<(u8, bool)> {
if s.heap_mask == 0 {
return None;
}
let mut min_u: u8 = 255;
for u in 0u8..5 {
if (s.heap_mask & (1u8 << u)) != 0 {
min_u = u;
break;
}
}
if min_u == 255 {
return None;
}
let live: u8 = sink_live_bytes(s);
if live + s.in_flight_reserved < SPEC_SOFT_CAP {
return Some((min_u, sink_is_exact_unit(s, min_u)));
}
if s.flushing && live >= SPEC_HARD_CAP {
return None;
}
if sink_is_exact_unit(s, min_u) {
return Some((min_u, true));
}
for u in 0u8..5 {
if (s.heap_mask & (1u8 << u)) != 0 && sink_is_exact_unit(s, u) {
return Some((u, true));
}
}
if live + s.in_flight_reserved < SPEC_HARD_CAP {
// Every remaining unit in Dir(0)/Dir(1) is at or after the active frontier step (`is_under_frontier`).
return Some((min_u, false));
}
None
}

pub(crate) fn sink_spec_drain(in_s: ReorderSpecState) -> ReorderSpecState {
let mut s: ReorderSpecState = in_s;
loop {
if s.frontier_pos == 0 {
if !s.dir1_listed {
break;
}
if s.dir1_err_pending {
s.dir1_err_pending = false;
s.had_error = true;
s.coalesce_errs += 1;
}
s.frontier_pos = 1;
continue;
}
if s.frontier_pos >= 1 && s.frontier_pos <= 4 {
let u: u8 = s.frontier_pos;
let bit: u8 = 1u8 << u;
if (s.ready_mask & bit) == 0 {
break;
}
if s.coalesce_bytes >= SPEC_MAX_COALESCE {
break;
}
s.ready_mask = s.ready_mask & !bit;
if s.buffered_bytes >= 1 {
s.buffered_bytes -= 1;
} else {
s.buffered_bytes = 0;
}
let (ns, nl) = seq_append_digit(s.coalesce_seq, s.coalesce_bytes, u);
s.coalesce_seq = ns;
s.coalesce_bytes = nl;
s.frontier_pos += 1;
continue;
}
break;
}
s
}

pub(crate) fn sink_spec_claim(in_s: ReorderSpecState, w: u8) -> ReorderSpecState {
let mut s: ReorderSpecState = sink_spec_drain(in_s);
let mut next_ph: SinkWorkerObs = SinkWorkerObs::Idle;
if !s.flushing && (s.coalesce_errs > 0 || s.coalesce_bytes > 0) {
s.flushing = true;
let cb: u8 = s.coalesce_bytes;
let ce: u8 = s.coalesce_errs;
let cs: u16 = s.coalesce_seq;
s.active_flush_bytes = cb;
s.coalesce_bytes = 0;
s.coalesce_seq = 0;
s.coalesce_errs = 0;
next_ph = SinkWorkerObs::Flushing { chunk_bytes: cb, chunk_errs: ce, chunk_seq: cs };
}
if s.pending_units == 0 {
s.wake_closed = true;
} else if !s.wake_closed && s.parked_waiters > 0 {
if matches!(sink_spec_admissible(s), Some(_)) {
s.parked_waiters -= 1;
s.wake_tokens += 1;
}
}
sink_set_w(s, w, next_ph)
}

pub(crate) fn sink_spec_init() -> ReorderSpecState {
// Root published with Unit 0 (Dir 1) and Units 2, 3, 4 (mask = 0b11101 = 29).
ReorderSpecState { w0: SinkWorkerObs::Idle, w1: SinkWorkerObs::Idle, heap_mask: 29, dir1_listed: false, dir1_err_pending: false, ready_mask: 0, frontier_pos: 0, buffered_bytes: 0, in_flight_reserved: 0, coalesce_bytes: 0, coalesce_seq: 0, coalesce_errs: 0, active_flush_bytes: 0, flushing: false, pending_units: 4, parked_waiters: 0, wake_tokens: 0, wake_closed: false, had_error: false, flushed_seq: 0, flushed_len: 0, flushed_errs: 0 }
}

pub(crate) fn sink_spec_terminated(s: ReorderSpecState) -> bool {
matches!(s.w0, SinkWorkerObs::Exited) && matches!(s.w1, SinkWorkerObs::Exited) && !s.flushing
}

impl crate::verify::Model<ReorderSpecState, ReorderAct> for ReorderSinkSpec {
fn init(&self, out: &mut Vec<ReorderSpecState>) {
out.push(sink_spec_init());
}
fn actions(&self, s: ReorderSpecState, out: &mut Vec<ReorderAct>) {
if sink_spec_terminated(s) {
out.push(ReorderAct::IdleDone);
return;
}
for w in 0u8..2 {
match sink_get_w(s, w) {
SinkWorkerObs::Idle => out.push(ReorderAct::Pop(w)),
SinkWorkerObs::Parked => {
if s.wake_closed || s.wake_tokens > 0 {
out.push(ReorderAct::RecvWake(w));
}
},
SinkWorkerObs::Exec { .. } => out.push(ReorderAct::Complete(w)),
SinkWorkerObs::Flushing { .. } => out.push(ReorderAct::Flush(w)),
SinkWorkerObs::Exited => {},
}
}
}
fn step(&self, s: ReorderSpecState, a: ReorderAct) -> Option<ReorderSpecState> {
match a {
ReorderAct::IdleDone => if sink_spec_terminated(s) {
Some(s)
} else {
None
},
ReorderAct::Pop(w) => {
if !matches!(sink_get_w(s, w), SinkWorkerObs::Idle) {
return None;
}
if s.pending_units == 0 {
return Some(sink_set_w(s, w, SinkWorkerObs::Exited));
}
match sink_spec_admissible(s) {
Some((u, is_exact)) => {
let resv: u8 = if u == 0 || is_exact {
0
} else {
1
};
let ns: ReorderSpecState = ReorderSpecState { heap_mask: s.heap_mask & !(1u8 << u), in_flight_reserved: s.in_flight_reserved + resv, ..s };
Some(sink_set_w(ns, w, SinkWorkerObs::Exec { unit: u, reserved: resv }))
},
None => {
let mut ws: ReorderSpecState = s;
ws.parked_waiters += 1;
Some(sink_set_w(ws, w, SinkWorkerObs::Parked))
},
}
},
ReorderAct::RecvWake(w) => {
if !matches!(sink_get_w(s, w), SinkWorkerObs::Parked) {
return None;
}
if s.wake_closed {
return Some(sink_set_w(s, w, SinkWorkerObs::Exited));
}
if s.wake_tokens == 0 {
return None;
}
let mut ws: ReorderSpecState = s;
ws.wake_tokens -= 1;
Some(sink_set_w(ws, w, SinkWorkerObs::Idle))
},
ReorderAct::Complete(w) => {
let SinkWorkerObs::Exec { unit, reserved } = sink_get_w(s, w) else {
return None;
};
let mut ns: ReorderSpecState = s;
ns.in_flight_reserved = if ns.in_flight_reserved >= reserved {
ns.in_flight_reserved - reserved
} else {
0
};
if unit == 0 {
ns.heap_mask = ns.heap_mask | (1u8 << 1u8);
ns.dir1_listed = true;
ns.dir1_err_pending = true;
} else {
if ns.pending_units > 0 {
ns.pending_units -= 1;
}
ns.ready_mask = ns.ready_mask | (1u8 << unit);
ns.buffered_bytes += 1;
}
Some(sink_spec_claim(ns, w))
},
ReorderAct::Flush(w) => {
let SinkWorkerObs::Flushing { chunk_bytes, chunk_errs, chunk_seq } = sink_get_w(s, w) else {
return None;
};
let mut ns: ReorderSpecState = s;
let (fs, fl) = seq_concat(ns.flushed_seq, ns.flushed_len, chunk_seq, chunk_bytes);
ns.flushed_seq = fs;
ns.flushed_len = fl;
ns.flushed_errs += chunk_errs;
ns.flushing = false;
ns.active_flush_bytes = 0;
Some(sink_spec_claim(ns, w))
},
}
}
fn check(&self, s: ReorderSpecState, broken: &mut Vec<crate::verify::FailureId>) {
let expected_1234: u16 = 1 | (2u16 << 3u16) | (3u16 << 6u16) | (4u16 << 9u16);
for i in 0u8..s.flushed_len {
let got_d: u8 = ((s.flushed_seq >> (i as u16 * 3)) & 7) as u8;
if got_d != i + 1 {
broken.push(crate::verify::FailureId::invariant("reorder_sink", crate::verify::FailureKind::Custom(Str::lit("exact_dfs_order"))));
}
}
if sink_live_bytes(s) > SPEC_HARD_CAP + 1 {
broken.push(crate::verify::FailureId::invariant("reorder_sink", crate::verify::FailureKind::Custom(Str::lit("hard_memory_bound"))));
}
if !s.wake_closed {
let parked: u8 = (if matches!(s.w0, SinkWorkerObs::Parked) {
1
} else {
0
}) + (if matches!(s.w1, SinkWorkerObs::Parked) {
1
} else {
0
});
if parked != s.parked_waiters + s.wake_tokens {
broken.push(crate::verify::FailureId::invariant("reorder_sink", crate::verify::FailureKind::Custom(Str::lit("no_lost_wake"))));
}
}
if sink_spec_terminated(s) {
if s.flushed_len != 4 || s.flushed_seq != expected_1234 || s.flushed_errs != 1 || !s.had_error || s.buffered_bytes != 0 || s.in_flight_reserved != 0 {
broken.push(crate::verify::FailureId::invariant("reorder_sink", crate::verify::FailureKind::Custom(Str::lit("complete_ordered_drain"))));
}
}
}
}

impl crate::verify::Named<ReorderAct> for ReorderSinkSpec {
fn action_name(&self, a: ReorderAct) -> Str {
match a {
ReorderAct::Pop(w) => rt::text(&[&"w", &w, &"_pop"]),
ReorderAct::RecvWake(w) => rt::text(&[&"w", &w, &"_recv_wake"]),
ReorderAct::Complete(w) => rt::text(&[&"w", &w, &"_complete"]),
ReorderAct::Flush(w) => rt::text(&[&"w", &w, &"_flush"]),
ReorderAct::IdleDone => Str::lit("terminated"),
}
}
}

/// Live worker lease held against the real `WalkState` inside `ReorderSinkSut`.
#[derive(Debug)]
pub enum RealWorkerSlot {
Idle,
Parked,
ExecDir { dir_id: u32, depth: u32 },
ExecFiles { dir_id: u32, batch_idx: u32, reserved: u64 },
Flushing { out_chunk: Bytes, err_chunk: Vec<Str> },
Exited,
}

#[derive(Debug, PartialEq, Eq)]
pub struct DirSlotSnap {
pub dir_rel: Str,
pub rel_off: u32,
pub parent_dir_id: u32,
pub parent_step_idx: u32,
pub dfs_lo: u64,
pub dfs_hi: u64,
pub listed: bool,
pub errors_emitted: bool,
pub walk_errors: Vec<Str>,
pub plan: Vec<PlanStep>,
pub batches: Vec<Option<Vec<u8>>>,
pub batch_done: Vec<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkItemSnap {
Dir { dir_id: u32, dfs_key: u64, depth: u32 },
Files { dir_id: u32, dfs_key: u64, step_idx: u32, batch_idx: u32, reserved: u64 },
}

#[derive(Debug, PartialEq, Eq)]
pub enum WorkerSlotSnap {
Idle,
Parked,
ExecDir { dir_id: u32, depth: u32 },
ExecFiles { dir_id: u32, batch_idx: u32, reserved: u64 },
Flushing { out_bytes: Vec<u8>, err_chunk: Vec<Str> },
Exited,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ReorderSnap {
pub dirs: Vec<DirSlotSnap>,
pub work_heap: Vec<WorkItemSnap>,
pub frontier: Vec<FrontierFrame>,
pub coalesce_out: Vec<u8>,
pub coalesce_err: Vec<Str>,
pub buffered_bytes: u64,
pub in_flight_reserved: u64,
pub active_flush_bytes: u64,
pub peak_buffered_bytes: u64,
pub pending_units: u64,
pub parked_waiters: u64,
pub flushing: bool,
pub printed_any: bool,
pub matched: bool,
pub had_error: bool,
pub flushes_done: u64,
pub w0: WorkerSlotSnap,
pub w1: WorkerSlotSnap,
pub wake_tokens: u8,
pub wake_closed: bool,
pub flushed_seq: u16,
pub flushed_len: u8,
pub flushed_errs: u8,
}

/// Genuine imperative SUT owning a real production `WalkState`
/// (`apps/bgrep/walk/reorder_sink.blood`),
/// stepping `new_dir_slot`, `publish_dir_plan`, `pop_work_item`, `finish_batch_chunk_state`,
/// `claim_flush_and_wakes`, and `finish_flush_step_state` directly with zero calls to `Model.step`.
#[derive(Debug)]
pub struct ReorderSinkSut {
pub ws: WalkState,
pub opts: Options,
pub cfg: WalkRunCfg,
pub w0: RealWorkerSlot,
pub w1: RealWorkerSlot,
pub wake_tokens: u8,
pub wake_closed: bool,
pub flushed_seq: u16,
pub flushed_len: u8,
pub flushed_errs: u8,
}

pub(crate) fn make_dummy_file_batch(order_pos: u32) -> FileBatch {
let mut names: Bytes = Bytes::with_capacity(3);
rt::push_byte(&mut names, b'f');
rt::push_byte(&mut names, 0);
FileBatch { names, spans: vec![heme_walk::RawDirItem { off: 0, len: 1, kind: FileKind::File, hidden: false, ino: 0, meta: heme_walk::BulkMeta { present: false, size: 0, disk: 0, mtime_ns: 0, mode: 0 } }], order_pos }
}

pub(crate) fn unit_for_work_item(item: &WorkItem) -> u8 {
match item {
WorkItem::Dir(_) => 0,
WorkItem::Files(ft) => if ft.dir_id == 1 {
1
} else {
(ft.batch_idx + 2) as u8
},
}
}

pub(crate) fn pack_bytes_seq(data: &[u8]) -> (u16, u8) {
let mut seq: u16 = 0;
let mut len: u8 = 0;
for i in 0..data.len() as u64 {
let b: u8 = data[i as usize];
let d: u8 = if b >= b'1' && b <= b'4' {
b - b'0'
} else {
7
};
let (ns, nl) = seq_append_digit(seq, len, d);
seq = ns;
len = nl;
}
(seq, len)
}

pub(crate) fn observe_worker_slot(slot: &RealWorkerSlot) -> SinkWorkerObs {
match slot {
RealWorkerSlot::Idle => SinkWorkerObs::Idle,
RealWorkerSlot::Parked => SinkWorkerObs::Parked,
RealWorkerSlot::ExecDir { .. } => SinkWorkerObs::Exec { unit: 0, reserved: 0 },
RealWorkerSlot::ExecFiles { dir_id, batch_idx, reserved } => {
let u: u8 = if *dir_id == 1 {
1
} else {
(*batch_idx + 2) as u8
};
SinkWorkerObs::Exec { unit: u, reserved: *reserved as u8 }
},
RealWorkerSlot::Flushing { out_chunk, err_chunk } => {
let (cs, cb) = pack_bytes_seq(out_chunk);
SinkWorkerObs::Flushing { chunk_bytes: cb, chunk_errs: err_chunk.len() as u64 as u8, chunk_seq: cs }
},
RealWorkerSlot::Exited => SinkWorkerObs::Exited,
}
}

impl ReorderSinkSut {
pub fn fresh() -> ReorderSinkSut {
let mut opts: Options = Options::new();
opts.sort_mode = SortMode::Path;
let cfg: WalkRunCfg = WalkRunCfg { color: false, sink_mode: SinkMode::Buffer, caps: ReorderCaps { soft_cap: SPEC_SOFT_CAP as u64, hard_cap: SPEC_HARD_CAP as u64, flush_bytes: SPEC_FLUSH_BYTES as u64 }, sub_batch_cap: 16, unit_reserve: 1, max_free_bufs: 4 };
let mut ws: WalkState = WalkState { dirs: vec![new_dir_slot(0, 0, 0, ROOT_DFS_HI)], dig_bank: heme_walk::DigBank::new(), work_heap: Vec::new(), frontier: vec![FrontierFrame { dir_id: 0, step_idx: 0 }], coalesce_out: Bytes::new(), spare_out: Bytes::new(), free_bufs: Vec::new(), coalesce_err: Vec::new(), buffered_bytes: 0, in_flight_reserved: 0, active_flush_bytes: 0, peak_buffered_bytes: 0, pending_units: 0, parked_waiters: 0, flushing: false, printed_any: false, totals: Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 }, matched: false, had_error: false, epipe: false, write_errno: 0, flushes_done: 0, heap_scan_queue: Vec::new() };
let subdirs: Vec<PendingChildDir> = vec![PendingChildDir { rel: path_bytes(b"d1"), path_cstr: heme_walk::new_cstr("root/d1"), rel_off: 5, order_pos: 0 }];
let batches: Vec<FileBatch> = vec![make_dummy_file_batch(1), make_dummy_file_batch(2), make_dummy_file_batch(3)];
publish_dir_plan(&mut ws, 0, 0, Bytes::new(), heme_walk::new_cstr("root"), 5, heme_walk::DirIgnore::root(false), Vec::new(), Vec::new(), subdirs, batches, 4, None, false, &opts, cfg.max_free_bufs);
ReorderSinkSut { ws, opts, cfg, w0: RealWorkerSlot::Idle, w1: RealWorkerSlot::Idle, wake_tokens: 0, wake_closed: false, flushed_seq: 0, flushed_len: 0, flushed_errs: 0 }
}
}

pub(crate) fn take_real_worker(sut: &mut ReorderSinkSut, w: u8) -> RealWorkerSlot {
if w == 0 {
let prev: RealWorkerSlot = std::mem::replace(&mut sut.w0, RealWorkerSlot::Idle);
sut.w0 = RealWorkerSlot::Idle;
prev
} else {
let prev: RealWorkerSlot = std::mem::replace(&mut sut.w1, RealWorkerSlot::Idle);
sut.w1 = RealWorkerSlot::Idle;
prev
}
}

pub(crate) fn put_real_worker(sut: &mut ReorderSinkSut, w: u8, slot: RealWorkerSlot) {
if w == 0 {
sut.w0 = slot;
} else {
sut.w1 = slot;
}
}

pub(crate) fn apply_real_lease(sut: &mut ReorderSinkSut, w: u8, lease: FlushLease) {
if lease.close_wake {
sut.wake_closed = true;
} else if lease.wake_n > 0 {
sut.wake_tokens += lease.wake_n as u8;
}
if lease.took {
put_real_worker(sut, w, RealWorkerSlot::Flushing { out_chunk: lease.out_chunk, err_chunk: lease.err_chunk });
} else {
put_real_worker(sut, w, RealWorkerSlot::Idle);
}
}

pub(crate) fn step_real_reorder_sut(sut: &mut ReorderSinkSut, a: ReorderAct) -> Result<(), crate::verify::Refused> {
match a {
ReorderAct::IdleDone => {
if !(matches!(sut.w0, RealWorkerSlot::Exited) && matches!(sut.w1, RealWorkerSlot::Exited) && !sut.ws.flushing) {
return Err(crate::verify::Refused {  });
};
Ok(())
},
ReorderAct::Pop(w) => {
let cur: RealWorkerSlot = take_real_worker(sut, w);
if !matches!(cur, RealWorkerSlot::Idle) {
put_real_worker(sut, w, cur);
return Err(crate::verify::Refused {  });
}
match { let cfg = sut.cfg; pop_work_item(&mut sut.ws, cfg, PopCfg { cancelled: false, quiet: false }) } {
PopOutcome::Done => { put_real_worker(sut, w, RealWorkerSlot::Exited); Ok(()) },
PopOutcome::Wait => { put_real_worker(sut, w, RealWorkerSlot::Parked); Ok(()) },
PopOutcome::Work { item, .. } => match item {
WorkItem::Dir(dt) => { put_real_worker(sut, w, RealWorkerSlot::ExecDir { dir_id: dt.dir_id, depth: dt.depth }); Ok(()) },
WorkItem::Files(ft) => { put_real_worker(sut, w, RealWorkerSlot::ExecFiles { dir_id: ft.dir_id, batch_idx: ft.batch_idx, reserved: ft.reserved }); Ok(()) },
},
}
},
ReorderAct::RecvWake(w) => {
let cur: RealWorkerSlot = take_real_worker(sut, w);
if !matches!(cur, RealWorkerSlot::Parked) {
put_real_worker(sut, w, cur);
return Err(crate::verify::Refused {  });
}
if sut.wake_closed {
put_real_worker(sut, w, RealWorkerSlot::Exited);
Ok(())
} else if sut.wake_tokens > 0 {
sut.wake_tokens -= 1;
put_real_worker(sut, w, RealWorkerSlot::Idle);
Ok(())
} else {
put_real_worker(sut, w, RealWorkerSlot::Parked);
Err(crate::verify::Refused {  })
}
},
ReorderAct::Complete(w) => {
let cur: RealWorkerSlot = take_real_worker(sut, w);
match cur {
RealWorkerSlot::ExecDir { dir_id, depth } => {
let b1: Vec<FileBatch> = vec![make_dummy_file_batch(0)];
let errs: Vec<Str> = vec![Str::lit("hgrep: root/d1: Permission denied")];
{ let dir_rel = path_bytes(b"d1"); let dir_cstr = heme_walk::new_cstr("root/d1"); let ig = heme_walk::DirIgnore::root(false); let dir_ancestors = Vec::new(); let subdirs = Vec::new(); let max_free = sut.cfg.max_free_bufs; publish_dir_plan(&mut sut.ws, dir_id, depth, dir_rel, dir_cstr, 5, ig, dir_ancestors, errs, subdirs, b1, 1, None, true, &sut.opts, max_free) };
let lease: FlushLease = { let cfg = sut.cfg; claim_flush_and_wakes(&mut sut.ws, &sut.opts, cfg) };
apply_real_lease(sut, w, lease);
Ok(())
},
RealWorkerSlot::ExecFiles { dir_id, batch_idx, reserved } => {
let u: u8 = if dir_id == 1 {
1
} else {
(batch_idx + 2) as u8
};
let mut payload: Bytes = Bytes::with_capacity(1);
rt::push_byte(&mut payload, b'0' + u);
let bres: BatchResult = BatchResult { out: payload, errs: Vec::new(), totals: Totals { searches: 1, matched_files: 1, bytes: 1, lines: 1, matches: 1, bytes_printed: 0, elapsed_ns: 0 }, matched: true, had_error: false, starts_with_sep: false, set_printed_any: true };
let lease: FlushLease = { let cfg = sut.cfg; finish_batch_chunk_state(&mut sut.ws, &sut.opts, cfg, dir_id, batch_idx, bres, true, reserved, None) };
apply_real_lease(sut, w, lease);
Ok(())
},
other => {
put_real_worker(sut, w, other);
Err(crate::verify::Refused {  })
},
}
},
ReorderAct::Flush(w) => {
let cur: RealWorkerSlot = take_real_worker(sut, w);
match cur {
RealWorkerSlot::Flushing { out_chunk, err_chunk } => {
let (cs, cb) = pack_bytes_seq(&out_chunk);
let (ns, nl) = seq_concat(sut.flushed_seq, sut.flushed_len, cs, cb);
sut.flushed_seq = ns;
sut.flushed_len = nl;
sut.flushed_errs += err_chunk.len() as u64 as u8;
let recycled: Bytes = Bytes::with_capacity(out_chunk.capacity());
let lease: FlushLease = { let cfg = sut.cfg; finish_flush_step_state(&mut sut.ws, &sut.opts, cfg, recycled) };
apply_real_lease(sut, w, lease);
Ok(())
},
other => {
put_real_worker(sut, w, other);
Err(crate::verify::Refused {  })
},
}
},
}
}

pub(crate) fn vec_from_bytes_view(v: &[u8]) -> Vec<u8> {
let mut out: Vec<u8> = Vec::with_capacity(v.len());
for i in 0..v.len() as u64 {
out.push(v[i as usize]);
}
out
}

pub(crate) fn bytes_from_vec(v: &[u8]) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(v.len());
if !v.is_empty() {
rt::push_bytes(&mut b, v);
}
b
}

pub(crate) fn save_worker_slot(slot: &RealWorkerSlot) -> WorkerSlotSnap {
match slot {
RealWorkerSlot::Idle => WorkerSlotSnap::Idle,
RealWorkerSlot::Parked => WorkerSlotSnap::Parked,
RealWorkerSlot::ExecDir { dir_id, depth } => WorkerSlotSnap::ExecDir { dir_id: *dir_id, depth: *depth },
RealWorkerSlot::ExecFiles { dir_id, batch_idx, reserved } => WorkerSlotSnap::ExecFiles { dir_id: *dir_id, batch_idx: *batch_idx, reserved: *reserved },
RealWorkerSlot::Flushing { out_chunk, err_chunk } => WorkerSlotSnap::Flushing { out_bytes: vec_from_bytes_view(out_chunk), err_chunk: rt::clone_vec(err_chunk) },
RealWorkerSlot::Exited => WorkerSlotSnap::Exited,
}
}

pub(crate) fn restore_worker_slot(snap: &WorkerSlotSnap) -> RealWorkerSlot {
match snap {
WorkerSlotSnap::Idle => RealWorkerSlot::Idle,
WorkerSlotSnap::Parked => RealWorkerSlot::Parked,
WorkerSlotSnap::ExecDir { dir_id, depth } => RealWorkerSlot::ExecDir { dir_id: *dir_id, depth: *depth },
WorkerSlotSnap::ExecFiles { dir_id, batch_idx, reserved } => RealWorkerSlot::ExecFiles { dir_id: *dir_id, batch_idx: *batch_idx, reserved: *reserved },
WorkerSlotSnap::Flushing { out_bytes, err_chunk } => RealWorkerSlot::Flushing { out_chunk: bytes_from_vec(out_bytes), err_chunk: rt::clone_vec(err_chunk) },
WorkerSlotSnap::Exited => RealWorkerSlot::Exited,
}
}

impl crate::verify::Snapshot<ReorderSnap> for ReorderSinkSut {
fn save(&self) -> ReorderSnap {
let mut dirs: Vec<DirSlotSnap> = Vec::with_capacity(self.ws.dirs.len());
for di in 0..self.ws.dirs.len() as u64 {
let mut bs: Vec<Option<Vec<u8>>> = Vec::with_capacity(self.ws.dirs[di as usize].batches.len());
for bi in 0..self.ws.dirs[di as usize].batches.len() as u64 {
match &self.ws.dirs[di as usize].batches[bi as usize] {
None => bs.push(None),
Some(br) => bs.push(Some(vec_from_bytes_view(&br.out))),
}
}
dirs.push(DirSlotSnap { dir_rel: path_lossy(&self.ws.dirs[di as usize].dir_rel), rel_off: self.ws.dirs[di as usize].rel_off, parent_dir_id: self.ws.dirs[di as usize].parent_dir_id, parent_step_idx: self.ws.dirs[di as usize].parent_step_idx, dfs_lo: self.ws.dirs[di as usize].dfs_lo, dfs_hi: self.ws.dirs[di as usize].dfs_hi, listed: self.ws.dirs[di as usize].listed, errors_emitted: self.ws.dirs[di as usize].errors_emitted, walk_errors: rt::clone_vec(&self.ws.dirs[di as usize].walk_errors), plan: rt::clone_vec(&self.ws.dirs[di as usize].plan), batches: bs, batch_done: rt::clone_vec(&self.ws.dirs[di as usize].batch_done) });
}
let mut wh: Vec<WorkItemSnap> = Vec::with_capacity(self.ws.work_heap.len());
for hi in 0..self.ws.work_heap.len() as u64 {
match &self.ws.work_heap[hi as usize] {
WorkItem::Dir(dt) => wh.push(WorkItemSnap::Dir { dir_id: dt.dir_id, dfs_key: dt.dfs_key, depth: dt.depth }),
WorkItem::Files(ft) => wh.push(WorkItemSnap::Files { dir_id: ft.dir_id, dfs_key: ft.dfs_key, step_idx: ft.step_idx, batch_idx: ft.batch_idx, reserved: ft.reserved }),
}
}
ReorderSnap { dirs, work_heap: wh, frontier: rt::clone_vec(&self.ws.frontier), coalesce_out: vec_from_bytes_view(&self.ws.coalesce_out), coalesce_err: rt::clone_vec(&self.ws.coalesce_err), buffered_bytes: self.ws.buffered_bytes, in_flight_reserved: self.ws.in_flight_reserved, active_flush_bytes: self.ws.active_flush_bytes, peak_buffered_bytes: self.ws.peak_buffered_bytes, pending_units: self.ws.pending_units, parked_waiters: self.ws.parked_waiters, flushing: self.ws.flushing, printed_any: self.ws.printed_any, matched: self.ws.matched, had_error: self.ws.had_error, flushes_done: self.ws.flushes_done, w0: save_worker_slot(&self.w0), w1: save_worker_slot(&self.w1), wake_tokens: self.wake_tokens, wake_closed: self.wake_closed, flushed_seq: self.flushed_seq, flushed_len: self.flushed_len, flushed_errs: self.flushed_errs }
}
fn restore(&mut self, snap: ReorderSnap) {
let mut dirs: Vec<DirSlot> = Vec::with_capacity(snap.dirs.len());
for di in 0..snap.dirs.len() as u64 {
let mut bs: Vec<Option<BatchResult>> = Vec::with_capacity(snap.dirs[di as usize].batches.len());
for bi in 0..snap.dirs[di as usize].batches.len() as u64 {
match &snap.dirs[di as usize].batches[bi as usize] {
None => bs.push(None),
Some(bv) => bs.push(Some(BatchResult { out: bytes_from_vec(bv), errs: Vec::new(), totals: Totals { searches: 1, matched_files: 1, bytes: bv.len() as u64, lines: 1, matches: 1, bytes_printed: 0, elapsed_ns: 0 }, matched: true, had_error: false, starts_with_sep: false, set_printed_any: true })),
}
}
let mut cstr_b: Bytes = Bytes::with_capacity(snap.dirs[di as usize].dir_rel.len() + 6);
rt::push_bytes(&mut cstr_b, "root".as_bytes());
if !snap.dirs[di as usize].dir_rel.is_empty() {
rt::push_byte(&mut cstr_b, b'/');
rt::push_bytes(&mut cstr_b, snap.dirs[di as usize].dir_rel.as_bytes());
}
dirs.push(DirSlot { dir_rel: path_bytes(snap.dirs[di as usize].dir_rel.as_bytes()), dir_cstr: make_cstr_bytes(&cstr_b), rel_off: snap.dirs[di as usize].rel_off, parent_dir_id: snap.dirs[di as usize].parent_dir_id, parent_step_idx: snap.dirs[di as usize].parent_step_idx, dfs_lo: snap.dirs[di as usize].dfs_lo, dfs_hi: snap.dirs[di as usize].dfs_hi, listed: snap.dirs[di as usize].listed, errors_emitted: snap.dirs[di as usize].errors_emitted, walk_errors: rt::clone_vec(&snap.dirs[di as usize].walk_errors), plan: rt::clone_vec(&snap.dirs[di as usize].plan), batches: bs, batch_done: rt::clone_vec(&snap.dirs[di as usize].batch_done) });
}
let mut wh: Vec<WorkItem> = Vec::with_capacity(snap.work_heap.len());
for hi in 0..snap.work_heap.len() as u64 {
match snap.work_heap[hi as usize] {
WorkItemSnap::Dir { dir_id, dfs_key, depth } => wh.push(WorkItem::Dir(DirTask { dir_id, dfs_key, depth, rel: path_bytes(b"d1"), path_cstr: heme_walk::new_cstr("root/d1"), rel_off: 5, dig_id: 0, ancestors: Vec::new(), inline_ok: false })),
WorkItemSnap::Files { dir_id, dfs_key, step_idx, batch_idx, reserved } => {
let fb: FileBatch = make_dummy_file_batch(step_idx);
wh.push(WorkItem::Files(FileTask { dir_id, dfs_key, step_idx, batch_idx, at: 0, names: fb.names, spans: fb.spans, reserved, deferred_huge: false }));
},
}
}
self.ws = WalkState { dirs, dig_bank: heme_walk::DigBank::new(), work_heap: wh, frontier: rt::clone_vec(&snap.frontier), coalesce_out: bytes_from_vec(&snap.coalesce_out), spare_out: Bytes::new(), free_bufs: Vec::new(), coalesce_err: rt::clone_vec(&snap.coalesce_err), buffered_bytes: snap.buffered_bytes, in_flight_reserved: snap.in_flight_reserved, active_flush_bytes: snap.active_flush_bytes, peak_buffered_bytes: snap.peak_buffered_bytes, pending_units: snap.pending_units, parked_waiters: snap.parked_waiters, flushing: snap.flushing, printed_any: snap.printed_any, matched: snap.matched, had_error: snap.had_error, flushes_done: snap.flushes_done, totals: Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 }, epipe: false, write_errno: 0, heap_scan_queue: Vec::new() };
self.w0 = restore_worker_slot(&snap.w0);
self.w1 = restore_worker_slot(&snap.w1);
self.wake_tokens = snap.wake_tokens;
self.wake_closed = snap.wake_closed;
self.flushed_seq = snap.flushed_seq;
self.flushed_len = snap.flushed_len;
self.flushed_errs = snap.flushed_errs;
}
}

impl crate::verify::Sut<ReorderSpecState, ReorderAct> for ReorderSinkSut {
fn reset(&mut self) {
*self = ReorderSinkSut::fresh();
}
fn observe(&self) -> ReorderSpecState {
let mut heap_mask: u8 = 0;
for i in 0..self.ws.work_heap.len() as u64 {
let u: u8 = unit_for_work_item(&self.ws.work_heap[i as usize]);
heap_mask = heap_mask | (1u8 << u);
}
let dir1_listed: bool = self.ws.dirs.len() > 1 && self.ws.dirs[1].listed;
let dir1_err_pending: bool = self.ws.dirs.len() > 1 && self.ws.dirs[1].listed && !self.ws.dirs[1].errors_emitted && !self.ws.dirs[1].walk_errors.is_empty();
let mut ready_mask: u8 = 0;
if self.ws.dirs.len() > 1 && !self.ws.dirs[1].batch_done.is_empty() && matches!(self.ws.dirs[1].batches[0], Some(_)) {
ready_mask = ready_mask | (1u8 << 1u8);
}
for bi in 0..self.ws.dirs[0].batches.len() as u64 {
if matches!(self.ws.dirs[0].batches[bi as usize], Some(_)) {
ready_mask = ready_mask | (1u8 << (bi + 2) as u8);
}
}
let frontier_pos: u8 = if self.ws.frontier.is_empty() {
5
} else {
let top: FrontierFrame = self.ws.frontier[self.ws.frontier.len() - 1];
if top.dir_id == 1 {
if !dir1_listed {
0
} else if top.step_idx == 0 {
1
} else {
2
}
} else if top.step_idx == 0 {
0
} else {
(top.step_idx + 1) as u8
}
};
let (c_seq, c_len) = pack_bytes_seq(&self.ws.coalesce_out);
ReorderSpecState { w0: observe_worker_slot(&self.w0), w1: observe_worker_slot(&self.w1), heap_mask, dir1_listed, dir1_err_pending, ready_mask, frontier_pos, buffered_bytes: self.ws.buffered_bytes as u8, in_flight_reserved: self.ws.in_flight_reserved as u8, coalesce_bytes: c_len, coalesce_seq: c_seq, coalesce_errs: self.ws.coalesce_err.len() as u64 as u8, active_flush_bytes: self.ws.active_flush_bytes as u8, flushing: self.ws.flushing, pending_units: self.ws.pending_units as u8, parked_waiters: self.ws.parked_waiters as u8, wake_tokens: self.wake_tokens, wake_closed: self.wake_closed, had_error: self.ws.had_error, flushed_seq: self.flushed_seq, flushed_len: self.flushed_len, flushed_errs: self.flushed_errs }
}
fn apply(&mut self, a: ReorderAct) -> Result<(), crate::verify::Refused> {
step_real_reorder_sut(self, a)
}
}

pub(crate) fn deadlock_all_opts(name: &str) -> crate::verify::ExploreOptions {
crate::verify::ExploreOptions { name: rt::owned(&name), deadlock: true, max_states: None, max_depth: None }
}

#[test]
fn bgrep_par_protocol_exhaustive_unfolded_bfs_safety_deadlock_freedom_ltl_liveness_genuine_walkstate_sut_refinement_and_sta() {
rt::testing::check(|| {
let par = crate::verify::spec::<BgrepParSpec, ParState, ParAct>(BgrepParSpec { sort_mode: None, fault: ParFault::None, allow_epipe: false });
let found = par.try_explore(&deadlock_all_opts("bgrep_par"));
assert!((match &found.verdict {
crate::verify::Proof::Proved(crate::verify::ProofStats::Graph { states, edges, depth, .. }) => *states >= 200 && *edges >= 400 && *depth >= 10,
_ => false,
}));
par.liveness(&found.space, &crate::verify::LivenessOptions { name: Str::lit("bgrep_par") });
let folded = par.fold().try_explore(&deadlock_all_opts("bgrep_par_folded"));
assert!((match &folded.verdict {
crate::verify::Proof::Proved(crate::verify::ProofStats::Graph { folded: n_fold, .. }) => *n_fold > 0,
_ => false,
}));
let sorted_spec: BgrepParSpec = BgrepParSpec { sort_mode: Some(true), fault: ParFault::None, allow_epipe: false };
let sorted_found = crate::verify::spec::<BgrepParSpec, ParState, ParAct>(sorted_spec).try_explore(&deadlock_all_opts("bgrep_par_sorted"));
assert!(matches!(sorted_found.verdict, crate::verify::Proof::Proved(_)));
// Genuine refinement proof against real production `WalkState`
// (`apps/bgrep/walk/reorder_sink.blood`).
let sink_spec: ReorderSinkSpec = ReorderSinkSpec {  };
let sink_found = crate::verify::spec::<ReorderSinkSpec, ReorderSpecState, ReorderAct>(sink_spec).try_explore(&deadlock_all_opts("bgrep_reorder_sink"));
assert!((match &sink_found.verdict {
crate::verify::Proof::Proved(crate::verify::ProofStats::Graph { states, edges, .. }) => *states >= 80 && *edges >= 150,
_ => false,
}));
let mut sut: ReorderSinkSut = ReorderSinkSut::fresh();
crate::verify::spec::<ReorderSinkSpec, ReorderSpecState, ReorderAct>(sink_spec).refine(&sink_found.space, &mut sut, &crate::verify::RefineOptions { name: Str::lit("bgrep_reorder_sink_sut"), max_stutter: 0, mode: crate::verify::SweepMode::FirstFailure }, |st| st);
let chart: Str = crate::verify::Spec::render_statechart(sorted_spec, "bgrep_par_sorted", &sorted_found);
assert!(chart.contains("%% verdict: PROVED bgrep_par_sorted"));
assert!(chart.contains("[*] --> Idle\n"));
assert!(chart.contains("Exited --> [*]"));
Ok(())
});
}

#[test]
fn bgrep_par_fail_first_mutation_gate_all_6_protocol_mutants_flush_0_sort_none_errors_sort_none_pipe_flood_hard_cap_frontie() {
rt::testing::check(|| {
let opts: crate::verify::ExploreOptions = deadlock_all_opts("bgrep_par");
let checks: Vec<crate::verify::BreakVerdict> = vec![crate::verify::breaks("flush_bytes_zero", &crate::verify::spec::<BgrepParSpec, ParState, ParAct>(BgrepParSpec { sort_mode: Some(true), fault: ParFault::FlushBytesZero, allow_epipe: false }).try_explore(&opts).verdict, &crate::verify::BreakOptions { op: Some(Str::lit("state")), kind: Some(crate::verify::FailureKind::Deadlock) }), crate::verify::breaks("sort_none_drop_walk_errors", &crate::verify::spec::<BgrepParSpec, ParState, ParAct>(BgrepParSpec { sort_mode: Some(false), fault: ParFault::SortNoneDropWalkErrors, allow_epipe: false }).try_explore(&opts).verdict, &crate::verify::BreakOptions { op: Some(Str::lit("errors")), kind: Some(crate::verify::FailureKind::Custom(Str::lit("exit_code_2"))) }), crate::verify::breaks("sort_none_unbounded_pipe", &crate::verify::spec::<BgrepParSpec, ParState, ParAct>(BgrepParSpec { sort_mode: Some(false), fault: ParFault::SortNoneUnboundedPipe, allow_epipe: false }).try_explore(&opts).verdict, &crate::verify::BreakOptions { op: Some(Str::lit("reorder")), kind: Some(crate::verify::FailureKind::Custom(Str::lit("hard_memory_bound"))) }), crate::verify::breaks("gate_exact_frontier_on_hard_cap", &crate::verify::spec::<BgrepParSpec, ParState, ParAct>(BgrepParSpec { sort_mode: Some(true), fault: ParFault::GateExactFrontierOnHardCap, allow_epipe: false }).try_explore(&opts).verdict, &crate::verify::BreakOptions { op: Some(Str::lit("state")), kind: Some(crate::verify::FailureKind::Deadlock) }), crate::verify::breaks("hold_fd_across_reorder_wait", &crate::verify::spec::<BgrepParSpec, ParState, ParAct>(BgrepParSpec { sort_mode: Some(true), fault: ParFault::HoldFdAcrossReorderWait, allow_epipe: false }).try_explore(&opts).verdict, &crate::verify::BreakOptions { op: Some(Str::lit("state")), kind: Some(crate::verify::FailureKind::Deadlock) }), crate::verify::breaks("drop_wake_token_on_steal", &crate::verify::spec::<BgrepParSpec, ParState, ParAct>(BgrepParSpec { sort_mode: Some(true), fault: ParFault::DropWakeTokenOnSteal, allow_epipe: false }).try_explore(&opts).verdict, &crate::verify::BreakOptions { op: Some(Str::lit("wake")), kind: Some(crate::verify::FailureKind::Custom(Str::lit("no_lost_wake"))) })];
assert!(crate::verify::all_break(&checks) == Ok(6));
Ok(())
});
}

/// Seeded `blood sim` campaign across randomized worker schedules in both sort modes.
/// Stride by `trials` (offset +1 so `options.seed` stays nonzero and runner seed `0` starts at the
/// default `CampaignOptions.seed = 1`) because `Spec.campaign` derives
/// `trial_seed = options.seed.wrapping_add(k)`, keeping consecutive runner seeds (`0..8`) disjoint.
#[test]
fn bgrep_par_seeded_schedule_campaign_preserves_safety_and_dfs_order_on_every_seed() {
fn run(seed: u64) -> TestResult {
let spec: BgrepParSpec = BgrepParSpec { sort_mode: None, fault: ParFault::None, allow_epipe: false };
let trials: u64 = 16;
crate::verify::spec::<BgrepParSpec, ParState, ParAct>(spec).campaign(&crate::verify::CampaignOptions { name: Str::lit("bgrep_par_sim"), seed: seed.wrapping_mul(trials).wrapping_add(1), trials, max_steps: 24, shrink_replays: 16 });
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn bgrep_par_epipe_cancellation_under_sort_path_exhaustive_bfs_deadlock_freedom_ltl_liveness_and_fail_first_mutant() {
rt::testing::check(|| {
let epipe = crate::verify::spec::<BgrepParSpec, ParState, ParAct>(BgrepParSpec { sort_mode: Some(true), fault: ParFault::None, allow_epipe: true });
let opts: crate::verify::ExploreOptions = deadlock_all_opts("bgrep_par_epipe_sorted");
let found = epipe.try_explore(&opts);
assert!((match &found.verdict {
crate::verify::Proof::Proved(crate::verify::ProofStats::Graph { states, edges, .. }) => *states >= 200 && *edges >= 400,
_ => false,
}));
epipe.liveness(&found.space, &crate::verify::LivenessOptions { name: Str::lit("bgrep_par_epipe_sorted") });
let mutant: crate::verify::BreakVerdict = crate::verify::breaks("epipe_forget_wake_close", &crate::verify::spec::<BgrepParSpec, ParState, ParAct>(BgrepParSpec { sort_mode: Some(true), fault: ParFault::EpipeForgetWakeClose, allow_epipe: true }).try_explore(&opts).verdict, &crate::verify::BreakOptions { op: Some(Str::lit("state")), kind: Some(crate::verify::FailureKind::Deadlock) });
assert!(crate::verify::all_break(&vec![mutant]) == Ok(1));
Ok(())
});
}

#[test]
fn bgrep_worker_sizing_cap_explicit_j_honor_and_scratch_dir_buffer_shrinking_bounds() {
rt::testing::check(|| {
assert_eq!(PAR_AUTO_MAX_WORKERS, 16);
{
let cpus: u64 = rt::os::cpu_count();
let max_auto: u64 = if cpus <= 1 {
1
} else if cpus > PAR_AUTO_MAX_WORKERS {
PAR_AUTO_MAX_WORKERS
} else {
cpus
};
let auto_w: u64 = par_threads(0);
assert!(auto_w >= 1 && auto_w <= max_auto);
assert_eq!(par_threads(1), 1);
assert_eq!(par_threads(7), 7);
assert_eq!(par_threads(16), 16);
assert_eq!(par_threads(PAR_MAX_WORKERS + 10), PAR_MAX_WORKERS);
}
let mut warm: Bytes = Bytes::with_capacity(WALKED_WHOLE_MAX as usize);
let warm_cap: u64 = warm.capacity() as u64;
shrink_scratch_if_large(&mut warm);
assert_eq!(warm.capacity() as u64, warm_cap);
let mut bloated: Bytes = Bytes::with_capacity((WALKED_WHOLE_MAX + 8192) as usize);
assert!(bloated.capacity() as u64 > WALKED_WHOLE_MAX);
shrink_scratch_if_large(&mut bloated);
assert!(bloated.capacity() as u64 >= READ_BLOCK && (bloated.capacity() as u64) <= WALKED_WHOLE_MAX);
let mut d_ok: Bytes = Bytes::with_capacity(WALKED_WHOLE_MAX as usize);
let d_cap: u64 = d_ok.capacity() as u64;
shrink_dir_buf_if_large(&mut d_ok);
assert_eq!(d_ok.capacity() as u64, d_cap);
let mut d_big: Bytes = Bytes::with_capacity((WALKED_WHOLE_MAX + 4096) as usize);
assert!(d_big.capacity() as u64 > WALKED_WHOLE_MAX);
shrink_dir_buf_if_large(&mut d_big);
assert_eq!(d_big.capacity() as u64, 0);
Ok(())
});
}

// ---------------------------------------------------------------------------
// Multi-core `-j` / `--threads` flag, slab parity, and huge-file window tests
// ---------------------------------------------------------------------------
#[test]
fn parse_argv_accepts_j_threads_h_forms_and_rejects_invalid_values() {
rt::testing::check(|| {
assert_eq!(argv_opts(&[Str::lit("needle")])?.threads, 0);
assert_eq!(argv_opts(&[Str::lit("-j"), Str::lit("0"), Str::lit("needle")])?.threads, 0);
assert_eq!(argv_opts(&[Str::lit("-j0"), Str::lit("needle")])?.threads, 0);
assert_eq!(argv_opts(&[Str::lit("-j"), Str::lit("1"), Str::lit("needle")])?.threads, 1);
assert_eq!(argv_opts(&[Str::lit("-j1"), Str::lit("needle")])?.threads, 1);
assert_eq!(argv_opts(&[Str::lit("-j"), Str::lit("4"), Str::lit("needle")])?.threads, 4);
assert_eq!(argv_opts(&[Str::lit("-j8"), Str::lit("needle")])?.threads, 8);
assert_eq!(argv_opts(&[Str::lit("--threads"), Str::lit("2"), Str::lit("needle")])?.threads, 2);
assert_eq!(argv_opts(&[Str::lit("--threads=16"), Str::lit("needle")])?.threads, 16);
assert_eq!(argv_opts(&[Str::lit("-H"), Str::lit("-j"), Str::lit("2"), Str::lit("needle")])?.threads, 2);
assert!(parse_fails(&vec![Str::lit("-j")]));
assert!(parse_fails(&vec![Str::lit("--threads")]));
assert!(parse_fails(&vec![Str::lit("-j"), Str::lit("abc"), Str::lit("needle")]));
assert!(parse_fails(&vec![Str::lit("-j"), Str::lit("-1"), Str::lit("needle")]));
assert!(parse_fails(&vec![Str::lit("-j"), Str::new(), Str::lit("needle")]));
assert!(parse_fails(&vec![Str::lit("--threads="), Str::lit("needle")]));
assert!(parse_fails(&vec![Str::lit("--threads=xyz"), Str::lit("needle")]));
assert!(parse_fails(&vec![Str::lit("-jabc"), Str::lit("needle")]));
Ok(())
});
}

#[test]
fn par_threads_resolves_auto_single_thread_explicit_and_clamped_worker_counts() {
rt::testing::check(|| {
assert_eq!(par_threads(1), 1);
assert_eq!(par_threads(2), 2);
assert_eq!(par_threads(4), 4);
assert_eq!(par_threads(8), 8);
assert_eq!(par_threads(32), 32);
assert_eq!(par_threads(9999), PAR_MAX_WORKERS);
let auto_w: u64 = par_threads(0);
assert!(auto_w >= 1 && auto_w <= PAR_AUTO_MAX_WORKERS);
Ok(())
});
}

#[test]
fn parallel_dirfd_multi_file_search_matches_sequential_byte_for_byte_across_j_1_2_4_8() {
rt::testing::check(|| {
{
let _layer_22 = rt::tasks::deterministic();
let _layer_23 = rt::sys::SystemProcess::provide();
let _layer_24 = rt::sys::SystemFs::provide();
let _layer_25 = FakePipe::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_par")?;
let end_20__ = 'defer_20: {
let sub: Str = rt::path::join(&root, "sub");
let deep: Str = rt::path::join(&sub, "nested");
match rt::sys::fs::make_dir_all(&deep) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) };
for i in 0u64..24 {
let name: Str = if i < 10 {
rt::text(&[&"f0", &i, &".txt"])
} else {
rt::text(&[&"f", &i, &".txt"])
};
let p: Str = if i % 5 == 0 {
rt::path::join(&deep, &name)
} else if i % 3 == 0 {
rt::path::join(&sub, &name)
} else {
rt::path::join(&root, &name)
};
if i == 5 {
match rt::sys::fs::write(&p, &"".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) };
} else if i == 11 {
let mut bin: Vec<u8> = "fn alpha Option warning\n".as_bytes().to_vec();
bin[4] = 0;
match rt::sys::fs::write(&p, &bin) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) };
} else if i == 17 {
match rt::sys::fs::write(&p, &"header\r\nOption foo OptionBox\r\nfn helper_17(x) alpha".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) };
} else if i % 4 == 0 {
match rt::sys::fs::write(&p, &rt::text(&[&"nothing interesting here\nplain line ", &i, &"\n"]).as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) };
} else {
let extra: Str = if i % 2 == 0 {
Str::lit("WARNING Beta delta\n")
} else {
rt::text(&[&"warning gamma fn bar_", &i, &"()\n"])
};
match rt::sys::fs::write(&p, &rt::text(&[&"top ", &i, &"\nOption one OptionTwo Option\nmid ", &i, &"\n", &extra, &"tail ", &i, &"\n"]).as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) };
}
}
assert!((match par_parity_ok(&root, &vec![Str::lit("Option")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("-c"), Str::lit("Option")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("-l"), Str::lit("Option")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("-o"), Str::lit("Option")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("-o"), Str::lit("-c"), Str::lit("Option")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("-w"), Str::lit("Option")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("-w"), Str::lit("-c"), Str::lit("Option")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("-w"), Str::lit("-l"), Str::lit("Option")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("-w"), Str::lit("-o"), Str::lit("Option")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("-w"), Str::lit("-q"), Str::lit("Option")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("-w"), Str::lit("-q"), Str::lit("NoSuchWord999")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("-v"), Str::lit("Option")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("-i"), Str::lit("warning")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("-S"), Str::lit("warning")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("-S"), Str::lit("WARNING")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("-F"), Str::lit("fn bar_")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("-C"), Str::lit("1"), Str::lit("Option")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("-m"), Str::lit("1"), Str::lit("Option")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("--color=always"), Str::lit("Option")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("--json"), Str::lit("Option")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("--heading"), Str::lit("Option")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("--heading"), Str::lit("-C"), Str::lit("1"), Str::lit("Option")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("--count-matches"), Str::lit("Option")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("--files-without-match"), Str::lit("Option")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("-r"), Str::lit("[$0]"), Str::lit("Option")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("fn [a-z0-9_]+\\(")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("alpha|beta|gamma|delta")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("-q"), Str::lit("gamma")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
assert!((match par_parity_ok(&root, &vec![Str::lit("-q"), Str::lit("definitely_absent_token")]) { Ok(v) => v, Err(e) => break 'defer_20 Err(e.into()) }));
Ok(())
};
t_cleanup(&root);
end_20__
}
});
}

#[test]
fn parallel_single_file_window_scan_matches_sequential_across_j_1_2_4_8_and_dense_render_wave() {
rt::testing::check(|| {
// 1,300 lines with > 1,024 hits for `line` to exercise the second parallel `par_render_slices` wave,
// plus no trailing newline on the final line.
let mut buf: Bytes = Bytes::with_capacity(65536);
for i in 0u64..1300 {
if i % 7 == 0 {
rt::push_bytes(&mut buf, rt::text(&[&"line ", &i, &": Option OptionBox WARN fn work_", &i, &"()\n"]).as_bytes());
} else if i == 1299 {
rt::push_bytes(&mut buf, "line 1299: final Option without newline".as_bytes());
} else {
rt::push_bytes(&mut buf, rt::text(&[&"line ", &i, &": plain payload alpha ", &i, &"\n"]).as_bytes());
}
}
let data = &buf[..];
let cases: Vec<Vec<Str>> = vec![vec![Str::lit("Option")], vec![Str::lit("-w"), Str::lit("Option")], vec![Str::lit("-w"), Str::lit("-c"), Str::lit("Option")], vec![Str::lit("-w"), Str::lit("-l"), Str::lit("Option")], vec![Str::lit("-w"), Str::lit("-o"), Str::lit("Option")], vec![Str::lit("-w"), Str::lit("-q"), Str::lit("Option")], vec![Str::lit("-i"), Str::lit("warn")], vec![Str::lit("-v"), Str::lit("Option")], vec![Str::lit("--color=always"), Str::lit("Option")], vec![Str::lit("--json"), Str::lit("Option")], vec![Str::lit("--json"), Str::lit("-c"), Str::lit("Option")], vec![Str::lit("--json"), Str::lit("-l"), Str::lit("Option")], vec![Str::lit("fn [a-z0-9_]+\\(")], vec![Str::lit("line")], vec![Str::lit("--json"), Str::lit("line")], vec![Str::lit("-o"), Str::lit("line")]];
for ci in 0..cases.len() as u64 {
let opts: Options = parse_argv(&cases[ci as usize])?;
let color: bool = matches!(opts.color, ColorMode::Always);
let (st1, o1) = window_out_for(data, &opts, color, 1)?;
if opts.json && !opts.quiet {
assert!(valid_json_stream(&o1));
}
let widths: [u64; 3] = [2, 4, 8];
for wi in 0u64..3 {
let (stw, ow) = window_out_for(data, &opts, color, widths[wi as usize])?;
assert_eq!(&*ow, &*o1);
assert_eq!(stw.matched_lines, st1.matched_lines);
assert_eq!(stw.matches, st1.matches);
assert_eq!(stw.base, st1.base);
if !(opts.quiet || matches!(opts.mode, Mode::List) || matches!(opts.mode, Mode::Count)) {
assert_eq!(stw.line_no, st1.line_no);
}
}
}
// Single giant line with no newline produces exactly 1 slice.
let single: Vec<u8> = "one_giant_unbroken_line_without_newline".as_bytes().to_vec();
let ranges: Vec<SliceRange> = split_line_slices(&single, 8);
assert!(ranges.len() == 1 && ranges[0].start == 0 && ranges[0].end == single.len() as u64);
Ok(())
});
}

#[test]
fn par_search_dir_closes_all_dirfd_and_file_descriptors_when_stdout_flush_fails() {
rt::testing::check(|| {
{
let _layer_31 = rt::tasks::deterministic();
let _layer_32 = rt::sys::SystemFs::provide();
let _layer_33 = FakePipe::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_fd")?;
let end_29__ = 'defer_29: {
let match_path: Str = rt::path::join(&root, "a_hit.txt");
match rt::sys::fs::write(&match_path, &"Option pending\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_29 Err(e.into()) };
let huge_path: Str = rt::path::join(&root, "b_huge.txt");
let big: Vec<u8> = vec![97; (HUGE + 64) as usize];
match rt::sys::fs::write(&huge_path, &big) { Ok(v) => v, Err(e) => break 'defer_29 Err(e.into()) };
let argv: Vec<Str> = vec![Str::lit("Option")];
let opts: Options = match parse_argv(&argv) { Ok(v) => v, Err(e) => break 'defer_29 Err(e.into()) };
let e: Engine = match Engine::new(&opts) { Ok(v) => v, Err(e) => break 'defer_29 Err(e.into()) };
let mut totals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let saved: i32 = match rt::host::os::libc::fcntl(1, 0, 10) { Ok(v) => v, Err(e) => break 'defer_29 Err(e.into()) };
rt::os::close_quiet(rt::os::from_raw(1));
let ro: i32 = match rt::host::os::libc::open("/dev/null", 0, 0) { Ok(v) => v, Err(e) => break 'defer_29 Err(e.into()) };
let probe_before: i32 = match rt::host::os::libc::open("/dev/null", 0, 0) { Ok(v) => v, Err(e) => break 'defer_29 Err(e.into()) };
rt::os::close_quiet(rt::os::from_raw(probe_before));
let failed: bool = match 'try_30: {
let _out: ParDirOutcome = match par_search_dir(root.as_bytes(), RootPrefix::Keep, &None, &[], &opts, &e, false, 4, SinkMode::Flush, &mut totals, &mut sink, &mut ctx) { Ok(v) => v, Err(e) => break 'try_30 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Errno { .. }) => true, };
let probe_after: i32 = match rt::host::os::libc::open("/dev/null", 0, 0) { Ok(v) => v, Err(e) => break 'defer_29 Err(e.into()) };
rt::os::close_quiet(rt::os::from_raw(probe_after));
rt::os::close_quiet(rt::os::from_raw(ro));
let restored: i32 = match rt::host::os::libc::fcntl(saved, 0, 1) { Ok(v) => v, Err(e) => break 'defer_29 Err(e.into()) };
rt::os::close_quiet(rt::os::from_raw(saved));
assert!(ro == 1 && restored == 1);
assert!(failed);
assert_eq!(probe_after, probe_before);
Ok(())
};
t_cleanup(&root);
end_29__
}
});
}

#[test]
fn huge_search_par_matches_j_1_byte_for_byte_on_8_mib_file_including_json_c() {
rt::testing::check(|| {
{
let _layer_37 = rt::tasks::deterministic();
let _layer_38 = rt::sys::SystemFs::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_huge")?;
let end_34__ = 'defer_34: {
let path: Str = rt::path::join(&root, "big.log");
let mut big: Bytes = Bytes::with_capacity((PAR_HUGE_MIN + 262144) as usize);
let pad: Str = Str::lit("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n");
let mut i: u64 = 0;
while (big.len() as u64) < PAR_HUGE_MIN + 65536 {
if i % 8192 == 0 {
rt::push_bytes(&mut big, rt::text(&[&"hit ", &i, &" Option alpha Option\r\n"]).as_bytes());
} else {
rt::push_bytes(&mut big, pad.as_bytes());
}
i = i + 1;
}
rt::push_bytes(&mut big, "tail Option without newline".as_bytes());
let wf: Fd = match rt::sys::fs::open(&path, OpenHow::Truncate) { Ok(v) => v, Err(e) => break 'defer_34 Err(e.into()) };
let _wf_guard = Scoped::new(wf, rt::sys::close_quiet);
match rt::sys::fs::write_all(wf, &big) { Ok(v) => v, Err(e) => break 'defer_34 Err(e.into()) };
let cases: Vec<Vec<Str>> = vec![vec![Str::lit("Option")], vec![Str::lit("-c"), Str::lit("Option")], vec![Str::lit("-l"), Str::lit("Option")], vec![Str::lit("--json"), Str::lit("Option")], vec![Str::lit("-c"), Str::lit("--json"), Str::lit("Option")], vec![Str::lit("-l"), Str::lit("--json"), Str::lit("Option")], vec![Str::lit("[0-9]{4} Option")]];
for ci in 0..cases.len() as u64 {
let (h1, o1) = match huge_file_run(&path, &rt::clone_vec(&cases[ci as usize]), 1) { Ok(v) => v, Err(e) => break 'defer_34 Err(e.into()) };
let (h4, o4) = match huge_file_run(&path, &rt::clone_vec(&cases[ci as usize]), 4) { Ok(v) => v, Err(e) => break 'defer_34 Err(e.into()) };
assert!(h4.matched == h1.matched);
assert_eq!(h4.matched_lines, h1.matched_lines);
assert_eq!(h4.matches, h1.matches);
assert_eq!(h4.searched, h1.searched);
let case_opts: Options = match parse_argv(&cases[ci as usize]) { Ok(v) => v, Err(e) => break 'defer_34 Err(e.into()) };
if case_opts.json {
assert_eq!(&*(match strip_json_elapsed(&o4) { Ok(v) => v, Err(e) => break 'defer_34 Err(e.into()) }), &*(match strip_json_elapsed(&o1) { Ok(v) => v, Err(e) => break 'defer_34 Err(e.into()) }));
assert!(valid_json_stream(&o1));
} else {
assert_eq!(&*o4, &*o1);
}
}
let (hj, oj) = match huge_file_run(&path, &vec![Str::lit("--json"), Str::lit("Option")], 1) { Ok(v) => v, Err(e) => break 'defer_34 Err(e.into()) };
let (hc, oc) = match huge_file_run(&path, &vec![Str::lit("-c"), Str::lit("--json"), Str::lit("Option")], 1) { Ok(v) => v, Err(e) => break 'defer_34 Err(e.into()) };
let (hl, ol) = match huge_file_run(&path, &vec![Str::lit("-l"), Str::lit("--json"), Str::lit("Option")], 1) { Ok(v) => v, Err(e) => break 'defer_34 Err(e.into()) };
assert!(hc.matched_lines == hj.matched_lines && (match strip_json_elapsed(&oc) { Ok(v) => v, Err(e) => break 'defer_34 Err(e.into()) }) == (match strip_json_elapsed(&oj) { Ok(v) => v, Err(e) => break 'defer_34 Err(e.into()) }));
assert!(hl.matched_lines == hj.matched_lines && (match strip_json_elapsed(&ol) { Ok(v) => v, Err(e) => break 'defer_34 Err(e.into()) }) == (match strip_json_elapsed(&oj) { Ok(v) => v, Err(e) => break 'defer_34 Err(e.into()) }));
Ok(())
};
t_cleanup(&root);
end_34__
}
});
}

#[test]
fn multiline_summary_direct_plain_blocks_huge_mmap_and_p_capture_elision() {
rt::testing::check(|| {
let ml_doc: Str = Str::lit("alpha\n  detail: beta\nskip\nalpha\n  detaildetail: beta\nalpha\n  detail: gamma\n");
assert_eq!(&*whole_out(&ml_doc, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("-P"), Str::lit("-c"), Str::lit("(alpha)\\n  (detail)+: (?=beta)")])?)?, "2\n");
assert_eq!(&*whole_out(&ml_doc, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("-P"), Str::lit("--count-matches"), Str::lit("(alpha)\\n  (detail)+: (?=beta)")])?)?, "2\n");
assert_eq!(&*whole_out(&ml_doc, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("-P"), Str::lit("(alpha)\\n  (detail)+: (?=beta)")])?)?, "alpha\n  detail: beta\nalpha\n  detaildetail: beta\n");
assert_eq!(&*whole_out(&ml_doc, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("-P"), Str::lit("-m"), Str::lit("1"), Str::lit("(alpha)\\n  (detail)+: (?=beta)")])?)?, "alpha\n  detail: beta\n");
assert_eq!(&*whole_out(&ml_doc, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("-P"), Str::lit("-c"), Str::lit("-m"), Str::lit("1"), Str::lit("(alpha)\\n  (detail)+: (?=beta)")])?)?, "1\n");
// Coalescing two matches sharing a line + unterminated final line in direct plain multiline mode.
let same_ln: Str = Str::lit("alpha\n  detail: beta and alpha\n  detail: beta");
assert_eq!(&*whole_out(&same_ln, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("-P"), Str::lit("-c"), Str::lit("(alpha)\\n  (detail)+: (?=beta)")])?)?, "2\n");
assert_eq!(&*whole_out(&same_ln, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("-P"), Str::lit("(alpha)\\n  (detail)+: (?=beta)")])?)?, "alpha\n  detail: beta and alpha\n  detail: beta\n");
// `-P -r` keeps captures while `-P` without `-r` keeps backreferenced groups.
assert_eq!(&*whole_out("alpha\n  detail: beta\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("-P"), Str::lit("-o"), Str::lit("-r"), Str::lit("$1/$2"), Str::lit("(alpha)\\n  (detail)+: (?=beta)")])?)?, "alpha/detail\n");
assert_eq!(&*whole_out("dup\ndup\ndup\ndiff\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("-P"), Str::lit("-c"), Str::lit("^([a-z]+)\\n\\1$")])?)?, "1\n");
// `--stats` under `-U -P -c` still tracks exact matched_lines vs total matches.
let o_st: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("--stats"), Str::lit("-U"), Str::lit("-P"), Str::lit("-c"), Str::lit("(alpha)\\n  (detail)+: (?=beta)")])?;
let mut s_st: Bytes = Bytes::new();
let mut c_st: Ctx = Ctx::new(0, 0);
let sh_st: Shape = file_shape(&o_st);
let p_st: Paint = make_paint(b"m.txt", &o_st, false, sh_st);
let ml_bytes: Vec<u8> = ml_doc.as_bytes().to_vec();
let h_st: FileHit = search_multiline_slice(b"m.txt", &o_st, &Engine::new(&o_st)?, false, &ml_bytes, BinaryCheck::Checked, &mut s_st, &mut c_st, &p_st, sh_st)?;
assert!(h_st.matched && h_st.matches == 2 && h_st.matched_lines == 4 && bytes_to_str(&s_st)? == "2\n");
// Huge (`> 2 MiB`) file-backed `-U -P` exercises zero-copy `ReadMap` in `search_multiline_fd`.
{
let _layer_41 = rt::tasks::deterministic();
let _layer_42 = rt::sys::SystemFs::provide();
let _layer_43 = EmptyEnv::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_up_mmap")?;
let end_39__ = 'defer_39: {
let big_p: Str = rt::path::join(&root, "huge_ml.txt");
let mut big_b: Bytes = Bytes::with_capacity(2_200_000);
for _i in 0u64..105_000 {
rt::push_bytes(&mut big_b, "alpha\n  detail: beta\n".as_bytes());
}
match rt::sys::fs::write(&big_p.clone(), &text(&(match bytes_to_str(&big_b) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) }))) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
let mut scratch: Bytes = Bytes::new();
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let o_hc: Options = match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("-P"), Str::lit("-c"), Str::lit("(alpha)\\n  (detail)+: (?=beta)")]) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
let h_hc: FileHit = match search_file(big_p.clone().as_bytes(), &o_hc, &(match Engine::new(&o_hc) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
assert!(h_hc.matched && h_hc.matches == 105_000 && (match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) }) == "105000\n");
sink.clear();
let o_hl: Options = match argv_opts(&[Str::lit("-U"), Str::lit("-P"), Str::lit("-l"), Str::lit("(alpha)\\n  (detail)+: (?=beta)")]) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
let h_hl: FileHit = match search_file(big_p.clone().as_bytes(), &o_hl, &(match Engine::new(&o_hl) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
assert!(h_hl.matched && (match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) }) == rt::text(&[&big_p, &"\n"]));
sink.clear();
let o_hm: Options = match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("-P"), Str::lit("-m"), Str::lit("2"), Str::lit("(alpha)\\n  (detail)+: (?=beta)")]) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
let h_hm: FileHit = match search_file(big_p.as_bytes(), &o_hm, &(match Engine::new(&o_hm) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) };
assert!(h_hm.matched && (match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_39 Err(e.into()) }) == "alpha\n  detail: beta\nalpha\n  detail: beta\n");
Ok(())
};
t_cleanup(&root);
end_39__
}
});
}

#[test]
fn v0_1_1_all_9_fixes_par_threads_0_p_ucp_word_u_raw_bytes_w_invalid_utf_8_1024_bounds_stats_json_q_l_t_r_and_p0_match_limi() {
rt::testing::check(|| {
{
let _layer_50 = rt::tasks::deterministic();
let _layer_51 = rt::sys::SystemFs::provide();
let _layer_52 = rt::sys::SystemStdio::provide();
let _layer_53 = rt::sys::SystemProcess::provide();
let _layer_54 = EmptyEnv::provide();

// Fix 1: par_threads(0) = min(cpus, 16) without /proc/loadavg backoff; explicit -j N up to 32.
let cpus: u64 = rt::os::cpu_count();
let exp_auto: u64 = if cpus <= 1 {
1
} else if cpus > PAR_AUTO_MAX_WORKERS {
PAR_AUTO_MAX_WORKERS
} else {
cpus
};
assert_eq!(par_threads(0), exp_auto);
assert!(par_threads(1) == 1 && par_threads(24) == 24 && par_threads(64) == 32);
// Fix 2: -P UCP \w excludes Mc (Bengali কোন -> ক and ন), while default regex \w keeps কোন.
assert_eq!(&*whole_out("কোন\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-P"), Str::lit("-o"), Str::lit("\\w+")])?)?, "ক\nন\n");
assert_eq!(&*whole_out("কোন\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("\\w+")])?)?, "কোন\n");
assert_eq!(&*whole_out("কোন\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-P"), Str::lit("-o"), Str::lit("-w"), Str::lit("ক")])?)?, "ক\n");
assert_eq!(&*whole_out("কোন\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("-w"), Str::lit("ক")])?)?, "");
// Fix 3 & 4: (?-u:\xff) raw byte match & -w invalid-UTF-8 boundaries across literal, alt, and regex.
let mut raw_line: Vec<u8> = "a".as_bytes().to_vec();
raw_line.push(0xff);
for &b in "b c\na b".as_bytes().to_vec().iter() {
raw_line.push(b);
}
raw_line.push(0xff);
for &b in "c\n".as_bytes().to_vec().iter() {
raw_line.push(b);
}
let o_raw: Options = argv_opts(&[Str::lit("-a"), Str::lit("-c"), Str::lit("(?-u:\\xff)")])?;
assert_eq!(count_block(&raw_line, &o_raw, &Engine::new(&o_raw)?, None)?, 2);
let o_wl: Options = argv_opts(&[Str::lit("-a"), Str::lit("-w"), Str::lit("-o"), Str::lit("b")])?;
assert_eq!(scan_block(&raw_line, &o_wl, &Engine::new(&o_wl)?, None, true)?.lines.len() as u64, 0);
let o_wa: Options = argv_opts(&[Str::lit("-a"), Str::lit("-w"), Str::lit("-o"), Str::lit("b|z")])?;
assert_eq!(scan_block(&raw_line, &o_wa, &Engine::new(&o_wa)?, None, true)?.lines.len() as u64, 0);
let o_wb_exp: Options = argv_opts(&[Str::lit("-a"), Str::lit("-o"), Str::lit("\\bb\\b")])?;
assert_eq!(scan_block(&raw_line, &o_wb_exp, &Engine::new(&o_wb_exp)?, None, true)?.lines.len() as u64, 2);
// Fix 5: > 1024 repetition bounds & chained quantifiers.
let mut xs1500: Str = Str::new();
for _i in 0u64..1500 {
xs1500.push_str("x");
}
xs1500.push_str("\n");
assert_eq!(&*whole_out(&xs1500, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-c"), Str::lit("x{1500}")])?)?, "1\n");
assert_eq!(&*whole_out(&xs1500, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-P"), Str::lit("-c"), Str::lit("x{1500}")])?)?, "1\n");
assert_eq!(&*whole_out("xxxxxx\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-c"), Str::lit("x{2}{3}")])?)?, "1\n");
// Fix 6: --stats -q and --json -q scan all files/matches without stopping on first match.
let o_q: Options = argv_opts(&[Str::lit("-q"), Str::lit("hit")])?;
let o_sq: Options = argv_opts(&[Str::lit("--stats"), Str::lit("-q"), Str::lit("hit")])?;
let o_jq: Options = argv_opts(&[Str::lit("--json"), Str::lit("-q"), Str::lit("hit")])?;
assert!(o_q.stop_on_match() && !o_sq.stop_on_match() && !o_jq.stop_on_match());
assert!(matches!(file_limit(&o_q), Some(1)) && matches!(file_limit(&o_sq), None) && matches!(file_limit(&o_jq), None));
// Fix 7b: keep_dir_entry filters broken symlinks by -t/-T and gates pos_type on matching type.
let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v011")?;
let end_47__ = 'defer_47: {
let sym_ok: bool = match t_try_make_file_link("nowhere", &t_host_join(&root, ".x")) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let broken_sym_checked: bool = if sym_ok {
let _ = match t_try_make_file_link("nowhere", &t_host_join(&root, "y")) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let _ = match t_try_make_file_link("nowhere", &t_host_join(&root, "z.py")) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let o_lt: Options = match argv_opts(&[Str::lit("-L"), Str::lit("-t"), Str::lit("py"), Str::lit("--files"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut totals_lt: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sink_lt: Bytes = Bytes::new();
let mut ctx_lt: Ctx = Ctx::new(0, 0);
let out_lt: ParDirOutcome = match par_search_dir(root.clone().as_bytes(), RootPrefix::Keep, &None, &[], &o_lt, &(match Engine::new(&o_lt) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) }), false, 1, SinkMode::Buffer, &mut totals_lt, &mut sink_lt, &mut ctx_lt) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let root_clean: Str = match rt::os::temp_dir("/tmp", "b2_bgrep_v011_clean") { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let end_48__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_48: {
rt::Flow::Value({
let _ = match t_try_make_file_link("nowhere", &t_host_join(&root_clean, ".x")) { Ok(v) => v, Err(e) => break 'defer_48 rt::Flow::Return(Err(e.into())) };
let _ = match t_try_make_file_link("nowhere", &t_host_join(&root_clean, "y")) { Ok(v) => v, Err(e) => break 'defer_48 rt::Flow::Return(Err(e.into())) };
let o_lt2: Options = match argv_opts(&[Str::lit("-L"), Str::lit("-t"), Str::lit("py"), Str::lit("--files"), root_clean.clone()]) { Ok(v) => v, Err(e) => break 'defer_48 rt::Flow::Return(Err(e.into())) };
let mut totals_lt2: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sink_lt2: Bytes = Bytes::new();
let mut ctx_lt2: Ctx = Ctx::new(0, 0);
let out_lt2: ParDirOutcome = match par_search_dir(root_clean.as_bytes(), RootPrefix::Keep, &None, &[], &o_lt2, &(match Engine::new(&o_lt2) { Ok(v) => v, Err(e) => break 'defer_48 rt::Flow::Return(Err(e.into())) }), false, 1, SinkMode::Buffer, &mut totals_lt2, &mut sink_lt2, &mut ctx_lt2) { Ok(v) => v, Err(e) => break 'defer_48 rt::Flow::Return(Err(e.into())) };
out_lt.had_error && !out_lt.matched && sink_lt.is_empty() && !out_lt2.had_error && !out_lt2.matched
})
};
let _ = rt::sys::fs::remove_tree(&root_clean);
match end_48__ {
rt::Flow::Value(v) => v,
rt::Flow::Return(v) => break 'defer_47 v,
}
} else {
true
};
assert!(broken_sym_checked);
// Fix 8: branch-reset distinct capture names with -r '$b'.
assert_eq!(&*(match whole_out("x y\n", &(match argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-P"), Str::lit("(?|(?<a>x)|(?<b>y))"), Str::lit("-r"), Str::lit("[$a|$b]")]) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) })) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) }), "[x|x] [y|y]\n");
// Fix 9: PCRE2 match limit exceeded propagates ERR_PCRE_MATCH_LIMIT (never silent false).
assert_eq!(&*fmt_errno_msg(b"evil.txt", ERR_PCRE_MATCH_LIMIT), "hgrep: evil.txt: PCRE2: error matching: match limit exceeded");
let evil_p: Str = rt::path::join(&root, "evil.txt");
let mut evil_b: Vec<u8> = vec![b'a'; 43];
evil_b[40] = b'!';
evil_b[41] = b'b';
evil_b[42] = b'\n';
match rt::sys::fs::write(&evil_p, &evil_b) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let o_ev: Options = match argv_opts(&[Str::lit("-P"), Str::lit("((a+)+)b\\1"), evil_p.clone()]) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let mut sc_ev: Bytes = Bytes::new();
let mut sk_ev: Bytes = Bytes::new();
let mut cx_ev: Ctx = Ctx::new(0, 0);
let mut got_code: i32 = 0;
match 'try_49: {
let _ = match search_file(evil_p.as_bytes(), &o_ev, &(match Engine::new(&o_ev) { Ok(v) => v, Err(e) => break 'try_49 Err(rt::OneOf3::C(e)) }), false, PathOrigin::Explicit, &mut sc_ev, &mut sk_ev, &mut cx_ev, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'try_49 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::B(e) }) };
Ok(())
} { Ok(()) => {}, Err(rt::OneOf3::A(Errno { code })) => {
got_code = code;
}, Err(e) => break 'defer_47 Err(e.into()), };
assert_eq!(got_code, ERR_PCRE_MATCH_LIMIT);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_47__
}
});
}

#[test]
fn unsorted_flush_separator_honors_context_separator_empty_disabled_and_crlf() {
rt::testing::check(|| {
let mut o: Options = Options::new();
o.before = 1;
assert!(matches!(file_shape(&o), Shape::Context));
let mut b: Bytes = Bytes::new();
assert_eq!(push_group_sep_if_needed(&mut b, &o), 3);
assert_eq!(&*rt::text::from_utf8_lossy(&b), "--\n");
b.clear();
o.context_separator = Some(Str::lit("~~"));
assert_eq!(push_group_sep_if_needed(&mut b, &o), 3);
assert_eq!(&*rt::text::from_utf8_lossy(&b), "~~\n");
b.clear();
o.context_separator = Some(Str::new());
assert_eq!(push_group_sep_if_needed(&mut b, &o), 1);
assert_eq!(&*rt::text::from_utf8_lossy(&b), "\n");
b.clear();
o.context_separator = None;
assert!(push_group_sep_if_needed(&mut b, &o) == 0 && b.is_empty());
o.context_separator = Some(Str::lit("~~"));
o.crlf = true;
b.clear();
assert_eq!(push_group_sep_if_needed(&mut b, &o), 4);
assert_eq!(&*rt::text::from_utf8_lossy(&b), "~~\r\n");
b.clear();
o.crlf = false;
o.context_separator = None;
o.heading = true;
assert_eq!(push_group_sep_if_needed(&mut b, &o), 1);
assert_eq!(&*rt::text::from_utf8_lossy(&b), "\n");
Ok(())
});
}

/// Runs an explicit CLI search over a temp file with a chosen worker count.
pub(crate) fn explicit_huge_run(path: &str, argv: &Vec<Str>, threads: u64) -> Result<(FileHit, Str), rt::OneOf5<Errno, Fault, Malformed, NotFound, heme_regex::Refused>> {
let mut opts: Options = parse_argv(argv).map_err(rt::OneOf5::B)?;
opts.threads = threads;
let e: Engine = Engine::new(&opts).map_err(rt::OneOf5::E)?;
let color: bool = matches!(opts.color, ColorMode::Always);
let mut scratch: Bytes = Bytes::new();
let mut sink: Bytes = Bytes::with_capacity(4096);
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
let hit: FileHit = search_file(path.as_bytes(), &opts, &e, color, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf5::A(e), rt::OneOf2::B(e) => rt::OneOf5::D(e) })?;
Ok((hit, bytes_to_str(&sink).map_err(rt::OneOf5::C)?))
}

#[test]
fn huge_serial_and_parallel_searches_agree_across_nul_skips_a_lone_match_past_a_late_nul_and_no_match() {
rt::testing::check(|| {
{
let _layer_61 = rt::tasks::deterministic();
let _layer_62 = rt::sys::SystemFs::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_huge_nul")?;
let end_55__ = 'defer_55: {
let path: Str = rt::path::join(&root, "big.txt");
let nul_path: Str = rt::path::join(&root, "big_nul.bin");
let late_path: Str = rt::path::join(&root, "late_nul.bin");
let pad: Str = Str::lit("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n");
let mut big: Bytes = Bytes::with_capacity((PAR_HUGE_MIN + 131072) as usize);
let mut i: u64 = 0;
while (big.len() as u64) < PAR_HUGE_MIN + 65536 {
if i % 8192 == 0 {
rt::push_bytes(&mut big, "hit fn alpha\n".as_bytes());
} else {
rt::push_bytes(&mut big, pad.as_bytes());
}
i = i + 1;
}
let mut bn: Bytes = Bytes::with_capacity(big.len());
rt::push_bytes(&mut bn, &big);
let _ns = &mut bn[100000..100001];
_ns[0] = 0;
// The only match sits past a NUL beyond the 64 KiB head, so no early hit keeps it serial.
let mut late: Bytes = Bytes::with_capacity((PAR_HUGE_MIN + 131072) as usize);
while (late.len() as u64) < PAR_HUGE_MIN {
rt::push_bytes(&mut late, pad.as_bytes());
}
rt::push_bytes(&mut late, "hit fn alpha\n".as_bytes());
while (late.len() as u64) < PAR_HUGE_MIN + 65536 {
rt::push_bytes(&mut late, pad.as_bytes());
}
let _ln = &mut late[100000..100001];
_ln[0] = 0;
let w1: Fd = match rt::sys::fs::open(&path, OpenHow::Truncate) { Ok(v) => v, Err(e) => break 'defer_55 Err(e.into()) };
let _w1_guard = Scoped::new(w1, rt::sys::close_quiet);
match rt::sys::fs::write_all(w1, &big) { Ok(v) => v, Err(e) => break 'defer_55 Err(e.into()) };
let w2: Fd = match rt::sys::fs::open(&nul_path, OpenHow::Truncate) { Ok(v) => v, Err(e) => break 'defer_55 Err(e.into()) };
let _w2_guard = Scoped::new(w2, rt::sys::close_quiet);
match rt::sys::fs::write_all(w2, &bn) { Ok(v) => v, Err(e) => break 'defer_55 Err(e.into()) };
let w3: Fd = match rt::sys::fs::open(&late_path, OpenHow::Truncate) { Ok(v) => v, Err(e) => break 'defer_55 Err(e.into()) };
let _w3_guard = Scoped::new(w3, rt::sys::close_quiet);
match rt::sys::fs::write_all(w3, &late) { Ok(v) => v, Err(e) => break 'defer_55 Err(e.into()) };
let files: Vec<Str> = vec![path, nul_path, late_path.clone()];
let cases: Vec<Vec<Str>> = vec![vec![Str::lit("-c"), Str::lit("fn ")], vec![Str::lit("-l"), Str::lit("fn ")], vec![Str::lit("-q"), Str::lit("fn ")], vec![Str::lit("--files-without-match"), Str::lit("fn ")], vec![Str::lit("fn ")], vec![Str::lit("-c"), Str::lit("[f]n ")], vec![Str::lit("-l"), Str::lit("[f]n ")], vec![Str::lit("-q"), Str::lit("[f]n ")], vec![Str::lit("--files-without-match"), Str::lit("[f]n ")], vec![Str::lit("[f]n ")], vec![Str::lit("-c"), Str::lit("zzz")], vec![Str::lit("-l"), Str::lit("zzz")], vec![Str::lit("-q"), Str::lit("zzz")], vec![Str::lit("--files-without-match"), Str::lit("zzz")], vec![Str::lit("zzz")]];
for fi in 0..files.len() as u64 {
for ci in 0..cases.len() as u64 {
let (h1, o1) = match explicit_huge_run(&files[fi as usize], &rt::clone_vec(&cases[ci as usize]), 1) { Ok(v) => v, Err(e) => break 'defer_55 Err(e.into()) };
let (h4, o4) = match explicit_huge_run(&files[fi as usize], &rt::clone_vec(&cases[ci as usize]), 4) { Ok(v) => v, Err(e) => break 'defer_55 Err(e.into()) };
assert!(h1.matched == h4.matched && h1.matched_lines == h4.matched_lines);
assert_eq!(&*o1, &*o4);
}
}
// A NUL-free literal skips the NUL scan, so the lone late match keeps every verdict.
let late_line: Str = rt::text(&[&late_path, &"\n"]);
let (hc, _oc) = match explicit_huge_run(&late_path, &vec![Str::lit("-c"), Str::lit("fn ")], 4) { Ok(v) => v, Err(e) => break 'defer_55 Err(e.into()) };
assert!(hc.matched && hc.matched_lines == 1);
let (hq, oq) = match explicit_huge_run(&late_path, &vec![Str::lit("-q"), Str::lit("fn ")], 4) { Ok(v) => v, Err(e) => break 'defer_55 Err(e.into()) };
assert!(hq.matched && oq == "");
let (_hl, ol) = match explicit_huge_run(&late_path, &vec![Str::lit("-l"), Str::lit("fn ")], 4) { Ok(v) => v, Err(e) => break 'defer_55 Err(e.into()) };
assert_eq!(&*ol, &*late_line);
let (_hw, ow) = match explicit_huge_run(&late_path, &vec![Str::lit("--files-without-match"), Str::lit("fn ")], 4) { Ok(v) => v, Err(e) => break 'defer_55 Err(e.into()) };
assert_eq!(&*ow, "");
let (hz, _oz) = match explicit_huge_run(&late_path, &vec![Str::lit("-c"), Str::lit("zzz")], 4) { Ok(v) => v, Err(e) => break 'defer_55 Err(e.into()) };
assert!(!hz.matched);
let (_hzl, ozl) = match explicit_huge_run(&late_path, &vec![Str::lit("-l"), Str::lit("zzz")], 4) { Ok(v) => v, Err(e) => break 'defer_55 Err(e.into()) };
assert_eq!(&*ozl, "");
let (_hzw, ozw) = match explicit_huge_run(&late_path, &vec![Str::lit("--files-without-match"), Str::lit("zzz")], 4) { Ok(v) => v, Err(e) => break 'defer_55 Err(e.into()) };
assert_eq!(&*ozw, &*late_line);
Ok(())
};
t_cleanup(&root);
end_55__
}
});
}

#[test]
fn flat_dir_wants_par_gates_small_flat_directories_by_size_and_preserves_sorted_unsorted_parity() {
rt::testing::check(|| {
{
let _layer_67 = rt::tasks::deterministic();
let _layer_68 = rt::sys::SystemProcess::provide();
let _layer_69 = rt::sys::SystemFs::provide();
let _layer_70 = FakePipe::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_flatpar")?;
let end_63__ = 'defer_63: {
let d_tiny: Str = rt::path::join(&root, "tiny");
let d_one: Str = rt::path::join(&root, "one_big");
let d_big: Str = rt::path::join(&root, "multi_big");
match rt::sys::fs::make_dir_all(&d_tiny) { Ok(v) => v, Err(e) => break 'defer_63 Err(e.into()) };
match rt::sys::fs::make_dir_all(&d_one) { Ok(v) => v, Err(e) => break 'defer_63 Err(e.into()) };
match rt::sys::fs::make_dir_all(&d_big) { Ok(v) => v, Err(e) => break 'defer_63 Err(e.into()) };
for i in 0u64..10 {
match rt::sys::fs::write(&rt::path::join(&d_tiny, &rt::text(&[&"f", &i, &".txt"])), &"alpha beta\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_63 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&d_one, &rt::text(&[&"f", &i, &".txt"])), &"alpha beta\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_63 Err(e.into()) };
}
let line64: Str = Str::lit("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde\n");
let mut big_1200k: Bytes = Bytes::with_capacity(1_228_864);
for _ in 0u64..19_200 {
rt::push_bytes(&mut big_1200k, line64.as_bytes());
}
rt::push_bytes(&mut big_1200k, "NEEDLE_ONE\n".as_bytes());
let big_vec: Vec<u8> = (match bytes_to_str(&big_1200k) { Ok(v) => v, Err(e) => break 'defer_63 Err(e.into()) }).as_bytes().to_vec();
let mut mid_300k: Bytes = Bytes::with_capacity(307_264);
for _ in 0u64..4_800 {
rt::push_bytes(&mut mid_300k, line64.as_bytes());
}
rt::push_bytes(&mut mid_300k, "NEEDLE_TWO\nNEEDLE_TWO\n".as_bytes());
let mid_vec: Vec<u8> = (match bytes_to_str(&mid_300k) { Ok(v) => v, Err(e) => break 'defer_63 Err(e.into()) }).as_bytes().to_vec();
match rt::sys::fs::write(&rt::path::join(&d_one, "huge.txt"), &big_vec) { Ok(v) => v, Err(e) => break 'defer_63 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&d_big, "a_small.txt"), &"NEEDLE_THREE\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_63 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&d_big, "b_mid.txt"), &mid_vec) { Ok(v) => v, Err(e) => break 'defer_63 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&d_big, "c_big.txt"), &big_vec) { Ok(v) => v, Err(e) => break 'defer_63 Err(e.into()) };
let opts_def: Options = match argv_opts(&[Str::lit("-c"), Str::lit("NEEDLE")]) { Ok(v) => v, Err(e) => break 'defer_63 Err(e.into()) };
let opts_files: Options = match argv_opts(&[Str::lit("--files")]) { Ok(v) => v, Err(e) => break 'defer_63 Err(e.into()) };
let opts_max: Options = match argv_opts(&[Str::lit("-c"), Str::lit("--max-filesize"), Str::lit("500K"), Str::lit("NEEDLE")]) { Ok(v) => v, Err(e) => break 'defer_63 Err(e.into()) };
let mut dent: Bytes = Bytes::new();
let mut names: Bytes = Bytes::new();
let mut spans: Vec<heme_walk::RawDirItem> = Vec::new();
let lcfg: ListCfg = ListCfg { has_excludes: false, sort_entries: false };
let fd_tiny: DirFd = match open_dir_cstr(&make_cstr_bytes(d_tiny.as_bytes()), true) { Ok(v) => v, Err(e) => break 'defer_63 Err(e.into()) };
let mut fd_tiny_scope = Scoped::new(fd_tiny, rt::DirFd::close_quiet);
let fd_tiny = &mut *fd_tiny_scope;
let _ = match bgrep_list_dir_raw(fd_tiny, &opts_def, lcfg, &mut dent, &mut names, &mut spans) { Ok(v) => v, Err(e) => break 'defer_63 Err(e.into()) };
assert!(!flat_dir_wants_par(fd_tiny, &names, &spans, &opts_def));
let fd_one: DirFd = match open_dir_cstr(&make_cstr_bytes(d_one.as_bytes()), true) { Ok(v) => v, Err(e) => break 'defer_63 Err(e.into()) };
let mut fd_one_scope = Scoped::new(fd_one, rt::DirFd::close_quiet);
let fd_one = &mut *fd_one_scope;
let _ = match bgrep_list_dir_raw(fd_one, &opts_def, lcfg, &mut dent, &mut names, &mut spans) { Ok(v) => v, Err(e) => break 'defer_63 Err(e.into()) };
assert!(!flat_dir_wants_par(fd_one, &names, &spans, &opts_def));
let fd_big: DirFd = match open_dir_cstr(&make_cstr_bytes(d_big.as_bytes()), true) { Ok(v) => v, Err(e) => break 'defer_63 Err(e.into()) };
let mut fd_big_scope = Scoped::new(fd_big, rt::DirFd::close_quiet);
let fd_big = &mut *fd_big_scope;
let _ = match bgrep_list_dir_raw(fd_big, &opts_def, lcfg, &mut dent, &mut names, &mut spans) { Ok(v) => v, Err(e) => break 'defer_63 Err(e.into()) };
assert!(flat_dir_wants_par(fd_big, &names, &spans, &opts_def));
assert!(!flat_dir_wants_par(fd_big, &names, &spans, &opts_files));
assert!(!flat_dir_wants_par(fd_big, &names, &spans, &opts_max));
// Regression: [2, i64::MAX, i64::MAX] must not overflow total before early exit, and max_filesize checks uncapped size.
let imax: u64 = 0x7fff_ffff_ffff_ffff;
let huge3: [heme_walk::RawDirItem; 3] = [heme_walk::RawDirItem { off: 0, len: 0, kind: FileKind::File, meta: heme_walk::BulkMeta { present: true, size: 2, mode: 0x81A4, disk: 0, mtime_ns: 0 }, hidden: false, ino: 0 }, heme_walk::RawDirItem { off: 0, len: 0, kind: FileKind::File, meta: heme_walk::BulkMeta { present: true, size: imax, mode: 0x81A4, disk: 0, mtime_ns: 0 }, hidden: false, ino: 0 }, heme_walk::RawDirItem { off: 0, len: 0, kind: FileKind::File, meta: heme_walk::BulkMeta { present: true, size: imax, mode: 0x81A4, disk: 0, mtime_ns: 0 }, hidden: false, ino: 0 }];
assert!(flat_dir_wants_par(fd_tiny, &names, &huge3, &opts_def));
let opts_max_1g: Options = match argv_opts(&[Str::lit("-c"), Str::lit("--max-filesize"), Str::lit("1G"), Str::lit("NEEDLE")]) { Ok(v) => v, Err(e) => break 'defer_63 Err(e.into()) };
assert!(!flat_dir_wants_par(fd_tiny, &names, &huge3, &opts_max_1g));
let ordered: Vec<heme_walk::RawDirItem> = sort_spans_desc_by_size(fd_big, &names, &spans, &opts_def);
assert_eq!(ordered.len() as u64, 3);
let n0 = &(&names)[ordered[0].off as u64 as usize..(ordered[0].off + ordered[0].len) as u64 as usize];
let n1 = &(&names)[ordered[1].off as u64 as usize..(ordered[1].off + ordered[1].len) as u64 as usize];
let n2 = &(&names)[ordered[2].off as u64 as usize..(ordered[2].off + ordered[2].len) as u64 as usize];
assert!(n0 == b"c_big.txt" && n1 == b"b_mid.txt" && n2 == b"a_small.txt");
assert!((match par_parity_ok(&d_big, &vec![Str::lit("-c"), Str::lit("NEEDLE")]) { Ok(v) => v, Err(e) => break 'defer_63 Err(e.into()) }));
assert!((match par_parity_ok(&d_big, &vec![Str::lit("--no-ignore"), Str::lit("-c"), Str::lit("NEEDLE")]) { Ok(v) => v, Err(e) => break 'defer_63 Err(e.into()) }));
assert!((match par_parity_ok(&d_big, &vec![Str::lit("--sort"), Str::lit("path"), Str::lit("-c"), Str::lit("NEEDLE")]) { Ok(v) => v, Err(e) => break 'defer_63 Err(e.into()) }));
assert!((match par_parity_ok(&d_big, &vec![Str::lit("--no-ignore"), Str::lit("--sort"), Str::lit("path"), Str::lit("-c"), Str::lit("NEEDLE")]) { Ok(v) => v, Err(e) => break 'defer_63 Err(e.into()) }));
assert!((match par_parity_ok(&d_big, &vec![Str::lit("NEEDLE")]) { Ok(v) => v, Err(e) => break 'defer_63 Err(e.into()) }));
assert!((match par_parity_ok(&d_big, &vec![Str::lit("--no-ignore"), Str::lit("NEEDLE")]) { Ok(v) => v, Err(e) => break 'defer_63 Err(e.into()) }));
assert!((match par_parity_ok(&d_tiny, &vec![Str::lit("-c"), Str::lit("alpha")]) { Ok(v) => v, Err(e) => break 'defer_63 Err(e.into()) }));
Ok(())
};
t_cleanup(&root);
end_63__
}
});
}

#[test]
fn flat_stripe_mode_find_next_nl_fd_run_flat_stripe_one_and_huge_mmap_guards() {
rt::testing::check(|| {
{
let _layer_81 = rt::tasks::deterministic();
let _layer_82 = rt::sys::SystemFs::provide();
let _layer_83 = FakePipe::provide();

let o_c: Options = argv_opts(&[Str::lit("-c"), Str::lit("needle")])?;
let o_h: Options = argv_opts(&[Str::lit("-N"), Str::lit("needle")])?;
let o_hn: Options = argv_opts(&[Str::lit("-n"), Str::lit("needle")])?;
let o_v: Options = argv_opts(&[Str::lit("-c"), Str::lit("-v"), Str::lit("needle")])?;
let o_o: Options = argv_opts(&[Str::lit("-o"), Str::lit("needle")])?;
let o_m: Options = argv_opts(&[Str::lit("-c"), Str::lit("-m"), Str::lit("1"), Str::lit("needle")])?;
let o_sp: Options = argv_opts(&[Str::lit("-c"), Str::lit("--sort"), Str::lit("path"), Str::lit("needle")])?;
let o_sr: Options = argv_opts(&[Str::lit("-c"), Str::lit("--sortr"), Str::lit("path"), Str::lit("needle")])?;
let o_cq: Options = argv_opts(&[Str::lit("-c"), Str::lit("-q"), Str::lit("needle")])?;
assert!(matches!(flat_stripe_mode(&o_c, false, file_shape(&o_c), 0, 4), None));
assert!(matches!(flat_stripe_mode(&o_c, false, file_shape(&o_c), 1, 4), None));
assert!(matches!(flat_stripe_mode(&o_c, false, file_shape(&o_c), 4, 0), None));
assert!(matches!(flat_stripe_mode(&o_c, false, file_shape(&o_c), 4, 1), None));
assert!(matches!(flat_stripe_mode(&o_c, false, file_shape(&o_c), 4, 65), None));
assert!(matches!(flat_stripe_mode(&o_c, false, file_shape(&o_c), 4, 2), Some(FlatStripeMode::Count)));
assert!(matches!(flat_stripe_mode(&o_h, false, file_shape(&o_h), 2, 2), Some(FlatStripeMode::Human)));
assert!(matches!(flat_stripe_mode(&o_sp, false, file_shape(&o_sp), 2, 2), Some(FlatStripeMode::Count)));
assert!(matches!(flat_stripe_mode(&o_sr, false, file_shape(&o_sr), 2, 2), None));
assert!(matches!(flat_stripe_mode(&o_hn, false, file_shape(&o_hn), 2, 2), None));
assert!(matches!(flat_stripe_mode(&o_v, false, file_shape(&o_v), 2, 2), None));
assert!(matches!(flat_stripe_mode(&o_o, false, file_shape(&o_o), 2, 2), None));
assert!(matches!(flat_stripe_mode(&o_m, false, file_shape(&o_m), 2, 2), None));
assert!(matches!(flat_stripe_mode(&o_cq, false, file_shape(&o_cq), 4, 2), None));
assert!(matches!(flat_stripe_mode(&o_c, false, Shape::Quiet, 4, 2), None));
let mut peek: Bytes = Bytes::new();
let umax: u64 = u64::MAX;
assert!(matches!(find_next_nl_fd(-1, 0, 0, 4096, &mut peek), None));
assert!(matches!(find_next_nl_fd(-1, 10, 10, 4096, &mut peek), None));
assert!(matches!(find_next_nl_fd(-1, 0, 100, 0, &mut peek), None));
assert!(matches!(find_next_nl_fd(-1, umax, umax, umax, &mut peek), None));
assert!(matches!(find_next_nl_fd(-1, 0, 100, 4096, &mut peek), None));
let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_w3guard")?;
let end_71__ = 'defer_71: {
let fpath: Str = rt::path::join(&root, "lines.txt");
let mut content: Bytes = Bytes::with_capacity(9000);
for _ in 0u64..8200 {
rt::push_byte(&mut content, b'x');
}
rt::push_byte(&mut content, NL);
rt::push_bytes(&mut content, b"tail");
let wf1: Fd = match rt::sys::fs::open(&fpath, OpenHow::Truncate) { Ok(v) => v, Err(e) => break 'defer_71 Err(e.into()) };
let _wf1_guard = Scoped::new(wf1, rt::os::close_quiet);
match rt::sys::fs::write_all(wf1, &content) { Ok(v) => v, Err(e) => break 'defer_71 Err(e.into()) };
let dir: DirFd = match open_dir_cstr(&make_cstr_bytes(root.as_bytes()), true) { Ok(v) => v, Err(e) => break 'defer_71 Err(e.into()) };
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
let mut names: Bytes = Bytes::new();
rt::push_bytes(&mut names, b"lines.txt");
rt::push_byte(&mut names, 0);
let fd: Fd = match dir.open_file_at_in(&names, 0, 9) { Ok(v) => v, Err(e) => break 'defer_71 Err(e.into()) };
let end_73__ = 'defer_73: {
let raw_fd: i32 = fd.raw;
assert!(find_next_nl_fd(raw_fd, 0, content.len() as u64, 65536, &mut peek) == Some(8201));
assert!(matches!(find_next_nl_fd(raw_fd, 0, content.len() as u64, 4096, &mut peek), None));
assert!(matches!(find_next_nl_fd(raw_fd, 8201, content.len() as u64, 65536, &mut peek), None));
let sp_oob: heme_walk::RawDirItem = heme_walk::RawDirItem { off: 20, len: 5, kind: FileKind::File, meta: heme_walk::BulkMeta { present: false, size: 0, mode: 0, disk: 0, mtime_ns: 0 }, hidden: false, ino: 0 };
let sp_ok: heme_walk::RawDirItem = heme_walk::RawDirItem { off: 0, len: 9, kind: FileKind::File, meta: heme_walk::BulkMeta { present: false, size: content.len() as u64, mode: 0, disk: 0, mtime_ns: 0 }, hidden: false, ino: 0 };
let mut rbuf: Bytes = Bytes::new();
let mut pbuf: Bytes = Bytes::new();
let e_c: Engine = match Engine::new(&o_c) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
let used_a: Atomic<u64> = rt::Atomic::<u64>::new(0);
let peak_a: Atomic<u64> = rt::Atomic::<u64>::new(0);
assert_eq!(run_flat_stripe_one(dir, &names, sp_oob, FlatStripe { file_idx: 0, start: 0, end: 1 }, &used_a, &peak_a, 4096, b"", FlatStripeMode::Count, &o_c, &e_c, &mut rbuf, &mut pbuf).err, COUNT_RANGE_FALLBACK);
assert_eq!(run_flat_stripe_one(dir, &names, sp_ok, FlatStripe { file_idx: 0, start: 5, end: 3 }, &used_a, &peak_a, 4096, b"", FlatStripeMode::Count, &o_c, &e_c, &mut rbuf, &mut pbuf).err, COUNT_RANGE_FALLBACK);
let r_empty: FlatStripeOut = run_flat_stripe_one(dir, &names, sp_ok, FlatStripe { file_idx: 0, start: 4, end: 4 }, &used_a, &peak_a, 4096, b"", FlatStripeMode::Count, &o_c, &e_c, &mut rbuf, &mut pbuf);
assert!(r_empty.err == 0 && r_empty.count == 0 && r_empty.out.is_empty());
let e_h: Engine = match Engine::new(&o_h) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
let r_zcap: FlatStripeOut = run_flat_stripe_one(dir, &names, sp_ok, FlatStripe { file_idx: 0, start: 0, end: content.len() as u64 }, &used_a, &peak_a, 0, b"", FlatStripeMode::Human, &o_h, &e_h, &mut rbuf, &mut pbuf);
assert!(r_zcap.err == COUNT_RANGE_FALLBACK && r_zcap.out.is_empty());
let next_a: Atomic<u64> = rt::Atomic::<u64>::new(0);
let mut all_d: Vec<Vec<FlatStripeDone>> = Vec::new();
fork_flat_stripes(0, dir, &names, &[], &[], &[], &next_a, &used_a, &peak_a, 0, b"", FlatStripeMode::Human, &o_h, &e_h, &mut all_d);
assert!(all_d.len() == 1 && all_d[0].is_empty());
let mut all_max: Vec<Vec<FlatStripeDone>> = Vec::new();
fork_flat_stripes(umax, dir, &names, &[], &[], &[], &next_a, &used_a, &peak_a, umax, b"", FlatStripeMode::Count, &o_c, &e_c, &mut all_max);
assert_eq!(all_max.len() as u64, PAR_MAX_WORKERS);
for wi in 0u64..all_max.len() as u64 {
assert_eq!(all_max[wi as usize].len() as u64, 0);
}
assert!(!flat_stripe_reserve(&used_a, &peak_a, 0, 1));
assert!((!flat_stripe_reserve(&used_a, &peak_a, umax, umax) || flat_stripe_fail(&used_a, umax, 0).out.is_empty()));
let mut sr_res: u64 = 0;
let mut sr_out: Bytes = Bytes::new();
assert!(matches!(scan_flat_stripe_human(b"", &o_h, &e_h, 0, 0, umax, &used_a, &peak_a, &mut pbuf, &mut sr_out, &mut sr_res), Ok(0)));
assert!(matches!(scan_flat_stripe_human(b"x\n", &o_h, &e_h, 0, 8192, 0, &used_a, &peak_a, &mut pbuf, &mut sr_out, &mut sr_res), Err(COUNT_RANGE_FALLBACK)));
assert!(matches!(scan_flat_stripe_human(b"x\n", &o_h, &e_h, 8192, 8192, umax, &used_a, &peak_a, &mut pbuf, &mut sr_out, &mut sr_res), Err(COUNT_RANGE_FALLBACK)));
let _ = rt::Atomic::<u64>::into_inner(next_a);
assert_eq!(rt::Atomic::<u64>::into_inner(used_a), 0);
let _ = rt::Atomic::<u64>::into_inner(peak_a);
let mut t_tot: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut t_sink: Bytes = Bytes::new();
let mut t_ctx: Ctx = Ctx::new(0, 0);
let dflt_caps: ReorderCaps = default_reorder_caps();
assert!(matches!(match try_search_flat_striped(dir, &names, &[], b"", &[], &heme_walk::RootIgnore::empty(), &heme_walk::DirIgnore::root(false), &o_c, &e_c, FlatStripeCfg { workers: umax, color: false, sink_mode: SinkMode::Buffer, caps: dflt_caps }, &[], &mut t_tot, &mut t_sink, &mut t_ctx) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) }, None));
// Two >= 16 MiB regular files exercise try_search_flat_striped with workers = u64::MAX (clamp
// at PAR_MAX_WORKERS) and exact sparse-match peak_buffered_bytes reporting in human mode.
let sdir: Str = rt::path::join(&root, "stripe_big");
match rt::sys::fs::make_dir_all(&sdir) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
let filler: Str = Str::lit("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde\n");
let mut pad_blk: Bytes = Bytes::with_capacity(CHUNK as usize);
while (pad_blk.len() as u64) < CHUNK {
rt::push_bytes(&mut pad_blk, filler.as_bytes());
}
let fa_path: Str = rt::path::join(&sdir, "a.txt");
let fa: Fd = match rt::sys::fs::open(&fa_path, OpenHow::Truncate) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
let _fa_guard = Scoped::new(fa, rt::os::close_quiet);
match rt::sys::fs::write_all(fa, b"first needle line\n") { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
for _ in 0u64..33 {
match rt::sys::fs::write_all(fa, &pad_blk) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
}
match rt::sys::fs::write_all(fa, b"second needle line\n") { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
for _ in 0u64..33 {
match rt::sys::fs::write_all(fa, &pad_blk) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
}
let fb_path: Str = rt::path::join(&sdir, "b.txt");
let fb: Fd = match rt::sys::fs::open(&fb_path, OpenHow::Truncate) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
let _fb_guard = Scoped::new(fb, rt::os::close_quiet);
match rt::sys::fs::write_all(fb, b"third needle line\n") { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
for _ in 0u64..64 {
match rt::sys::fs::write_all(fb, &pad_blk) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
}
let sfd: DirFd = match open_dir_cstr(&make_cstr_bytes(sdir.as_bytes()), true) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
let mut sfd_scope = Scoped::new(sfd, rt::DirFd::close_quiet);
let sfd = &mut *sfd_scope;
let mut sdent: Bytes = Bytes::new();
let mut snames: Bytes = Bytes::new();
let mut sspans: Vec<heme_walk::RawDirItem> = Vec::new();
let o_cs: Options = match argv_opts(&[Str::lit("-H"), Str::lit("-c"), Str::lit("--sort"), Str::lit("path"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
let _ = match bgrep_list_dir_raw(sfd, &o_cs, ListCfg { has_excludes: false, sort_entries: true }, &mut sdent, &mut snames, &mut sspans) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
assert!(matches!(match try_search_flat_striped(sfd, &snames, &sspans, b"", &[], &heme_walk::RootIgnore::empty(), &heme_walk::DirIgnore::root(false), &o_cs, &e_c, FlatStripeCfg { workers: 4, color: false, sink_mode: SinkMode::LineFlush, caps: dflt_caps }, &[], &mut t_tot, &mut t_sink, &mut t_ctx) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) }, None));
let c_out: Option<ParDirOutcome> = match try_search_flat_striped(sfd, &snames, &sspans, b"", &[], &heme_walk::RootIgnore::empty(), &heme_walk::DirIgnore::root(false), &o_cs, &e_c, FlatStripeCfg { workers: umax, color: false, sink_mode: SinkMode::Buffer, caps: dflt_caps }, &[], &mut t_tot, &mut t_sink, &mut t_ctx) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
let Some(co) = c_out else {
assert!(false);
break 'defer_73 Ok(());
};
assert!(co.matched && !co.had_error && co.peak_buffered_bytes == 0);
assert_eq!(&*(match bytes_to_str(&t_sink) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) }), "a.txt:2\nb.txt:1\n");
let o_hs: Options = match argv_opts(&[Str::lit("-H"), Str::lit("-N"), Str::lit("--sort"), Str::lit("path"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
let mut h_tot: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut h_sink: Bytes = Bytes::new();
let mut h_ctx: Ctx = Ctx::new(0, 0);
let h_out: Option<ParDirOutcome> = match try_search_flat_striped(sfd, &snames, &sspans, b"", &[], &heme_walk::RootIgnore::empty(), &heme_walk::DirIgnore::root(false), &o_hs, &(match Engine::new(&o_hs) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) }), FlatStripeCfg { workers: 4, color: false, sink_mode: SinkMode::Buffer, caps: dflt_caps }, &[], &mut h_tot, &mut h_sink, &mut h_ctx) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
let Some(ho) = h_out else {
assert!(false);
break 'defer_73 Ok(());
};
let expect_h: Str = Str::lit("a.txt:first needle line\na.txt:second needle line\nb.txt:third needle line\n");
assert!(ho.matched && !ho.had_error && ho.peak_buffered_bytes == expect_h.len() as u64 && (match bytes_to_str(&h_sink) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) }) == expect_h);
// try_search_huge_mapped_lines guard checks (size < HUGE, umax, walked, no-mmap).
let mut carry: Bytes = Bytes::new();
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let o_mm: Options = match argv_opts(&[Str::lit("--mmap"), Str::lit("-c"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
let o_nm: Options = match argv_opts(&[Str::lit("--no-mmap"), Str::lit("-c"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
let paint: Paint = make_paint(fpath.as_bytes(), &o_mm, false, file_shape(&o_mm));
assert!(matches!(match try_search_huge_mapped_lines(fpath.as_bytes(), &o_mm, &e_c, fd, 0, PathOrigin::Explicit, &mut carry, &mut sink, &mut ctx, &paint, file_shape(&o_mm), SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) }, None));
assert!(matches!(match try_search_huge_mapped_lines(fpath.as_bytes(), &o_mm, &e_c, fd, HUGE - 1, PathOrigin::Explicit, &mut carry, &mut sink, &mut ctx, &paint, file_shape(&o_mm), SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) }, None));
assert!(matches!(match try_search_huge_mapped_lines(fpath.as_bytes(), &o_mm, &e_c, fd, umax, PathOrigin::Explicit, &mut carry, &mut sink, &mut ctx, &paint, file_shape(&o_mm), SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) }, None));
assert!(matches!(match try_search_huge_mapped_lines(fpath.as_bytes(), &o_mm, &e_c, fd, HUGE, PathOrigin::Walked, &mut carry, &mut sink, &mut ctx, &paint, file_shape(&o_mm), SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) }, None));
assert!(matches!(match try_search_huge_mapped_lines(fpath.as_bytes(), &o_nm, &e_c, fd, HUGE, PathOrigin::Explicit, &mut carry, &mut sink, &mut ctx, &paint, file_shape(&o_nm), SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) }, None));
// Explicit --mmap vs --no-mmap parity on > HUGE file with a match before and a late NUL past 64 KiB.
let hpath: Str = rt::path::join(&root, "huge_late.bin");
let mut hbuf: Bytes = Bytes::with_capacity((HUGE + 131_072) as usize);
rt::push_bytes(&mut hbuf, b"first needle line\n");
while (hbuf.len() as u64) < HUGE / 2 {
rt::push_bytes(&mut hbuf, filler.as_bytes());
}
rt::push_bytes(&mut hbuf, b"before\x00needle after nul\n");
while (hbuf.len() as u64) < HUGE + 65_536 {
rt::push_bytes(&mut hbuf, filler.as_bytes());
}
let wf2: Fd = match rt::sys::fs::open(&hpath, OpenHow::Truncate) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
let _wf2_guard = Scoped::new(wf2, rt::os::close_quiet);
match rt::sys::fs::write_all(wf2, &hbuf) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
let (hm_c, om_c) = match explicit_huge_run(&hpath, &vec![Str::lit("--mmap"), Str::lit("-c"), Str::lit("needle")], 1) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
let (hn_c, on_c) = match explicit_huge_run(&hpath, &vec![Str::lit("--no-mmap"), Str::lit("-c"), Str::lit("needle")], 1) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
assert!(hm_c.matched == hn_c.matched && om_c == on_c);
// Without -a, late NUL past 64 KiB exercises try_search_huge_mapped_lines -> search_mapped_rest.
let (hm_hb, om_hb) = match explicit_huge_run(&hpath, &vec![Str::lit("--mmap"), Str::lit("-n"), Str::lit("needle")], 1) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
let (hn_hb, on_hb) = match explicit_huge_run(&hpath, &vec![Str::lit("--no-mmap"), Str::lit("-n"), Str::lit("needle")], 1) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
assert!(hm_hb.matched == hn_hb.matched && om_hb == on_hb && !om_hb.is_empty());
let (hm_h, om_h) = match explicit_huge_run(&hpath, &vec![Str::lit("--mmap"), Str::lit("-a"), Str::lit("-n"), Str::lit("needle")], 1) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
let (hn_h, on_h) = match explicit_huge_run(&hpath, &vec![Str::lit("--no-mmap"), Str::lit("-a"), Str::lit("-n"), Str::lit("needle")], 1) { Ok(v) => v, Err(e) => break 'defer_73 Err(e.into()) };
assert!(hm_h.matched == hn_h.matched && om_h == on_h);
Ok(())
};
rt::os::close_quiet(fd);
end_73__
};
t_cleanup(&root);
end_71__
}
});
}

#[test]
fn flat_stripe_enforces_human_mode_reorder_cap_drops_rejected_buffers_and_matches_serial_output() {
rt::testing::check(|| {
{
let _layer_93 = rt::tasks::deterministic();
let _layer_94 = rt::sys::SystemProcess::provide();
let _layer_95 = rt::sys::SystemFs::provide();
let _layer_96 = FakePipe::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_w3cap")?;
let end_84__ = 'defer_84: {
let ddir: Str = rt::path::join(&root, "dense");
match rt::sys::fs::make_dir_all(&ddir) { Ok(v) => v, Err(e) => break 'defer_84 Err(e.into()) };
// 1. Single 256 KiB chunk of "x\n" with a 200-byte shown prefix rejects before formatting.
let xdir: Str = rt::path::join(&root, "unit");
match rt::sys::fs::make_dir_all(&xdir) { Ok(v) => v, Err(e) => break 'defer_84 Err(e.into()) };
let mut xchunk: Bytes = Bytes::with_capacity(CHUNK as usize);
while (xchunk.len() as u64) < CHUNK {
rt::push_bytes(&mut xchunk, b"x\n");
}
let xf: Fd = match rt::sys::fs::open(&rt::path::join(&xdir, "x.txt"), OpenHow::Truncate) { Ok(v) => v, Err(e) => break 'defer_84 Err(e.into()) };
let _xf_guard = Scoped::new(xf, rt::os::close_quiet);
match rt::sys::fs::write_all(xf, &xchunk) { Ok(v) => v, Err(e) => break 'defer_84 Err(e.into()) };
let nf: Fd = match rt::sys::fs::open(&rt::path::join(&xdir, "nul.bin"), OpenHow::Truncate) { Ok(v) => v, Err(e) => break 'defer_84 Err(e.into()) };
let _nf_guard = Scoped::new(nf, rt::os::close_quiet);
let pad: Str = Str::lit("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde\n");
let mut pad_blk: Bytes = Bytes::with_capacity(CHUNK as usize);
while (pad_blk.len() as u64) < CHUNK {
rt::push_bytes(&mut pad_blk, pad.as_bytes());
}
match rt::sys::fs::write_all(nf, b"early x match\n") { Ok(v) => v, Err(e) => break 'defer_84 Err(e.into()) };
match rt::sys::fs::write_all(nf, &pad_blk) { Ok(v) => v, Err(e) => break 'defer_84 Err(e.into()) };
match rt::sys::fs::write_all(nf, b"late\x00nul\n") { Ok(v) => v, Err(e) => break 'defer_84 Err(e.into()) };
let xfd: DirFd = match open_dir_cstr(&make_cstr_bytes(xdir.as_bytes()), true) { Ok(v) => v, Err(e) => break 'defer_84 Err(e.into()) };
let mut xfd_scope = Scoped::new(xfd, rt::DirFd::close_quiet);
let xfd = &mut *xfd_scope;
let mut xnames: Bytes = Bytes::new();
rt::push_bytes(&mut xnames, b"x.txt");
rt::push_byte(&mut xnames, 0);
let nul_off: u32 = xnames.len() as u64 as u32;
rt::push_bytes(&mut xnames, b"nul.bin");
rt::push_byte(&mut xnames, 0);
let sp_x: heme_walk::RawDirItem = heme_walk::RawDirItem { off: 0, len: 5, kind: FileKind::File, meta: heme_walk::BulkMeta { present: false, size: CHUNK, mode: 0, disk: 0, mtime_ns: 0 }, hidden: false, ino: 0 };
let nul_sz: u64 = 14 + pad_blk.len() as u64 + 9;
let sp_n: heme_walk::RawDirItem = heme_walk::RawDirItem { off: nul_off, len: 7, kind: FileKind::File, meta: heme_walk::BulkMeta { present: false, size: nul_sz, mode: 0, disk: 0, mtime_ns: 0 }, hidden: false, ino: 0 };
let mut long_pfx: Bytes = Bytes::with_capacity(200);
for _ in 0u64..199 {
rt::push_byte(&mut long_pfx, b'p');
}
rt::push_byte(&mut long_pfx, b'/');
let o_x: Options = match argv_opts(&[Str::lit("-H"), Str::lit("-N"), Str::lit("-F"), Str::lit("x")]) { Ok(v) => v, Err(e) => break 'defer_84 Err(e.into()) };
let e_x: Engine = match Engine::new(&o_x) { Ok(v) => v, Err(e) => break 'defer_84 Err(e.into()) };
let used_u: Atomic<u64> = rt::Atomic::<u64>::new(0);
let peak_u: Atomic<u64> = rt::Atomic::<u64>::new(0);
let mut rbuf: Bytes = Bytes::new();
let mut pbuf: Bytes = Bytes::new();
let rx: FlatStripeOut = run_flat_stripe_one(xfd, &xnames, sp_x, FlatStripe { file_idx: 0, start: 0, end: CHUNK }, &used_u, &peak_u, 8192, &long_pfx, FlatStripeMode::Human, &o_x, &e_x, &mut rbuf, &mut pbuf);
assert!(rx.err == COUNT_RANGE_FALLBACK && rx.out.is_empty());
assert!(used_u.load(rt::sync::Ordering::Acquire) == 0 && peak_u.load(rt::sync::Ordering::Acquire) == 0);
// Late NUL in chunk 2 releases bytes reserved by chunk 1 and drops the partial buffer.
let rn: FlatStripeOut = run_flat_stripe_one(xfd, &xnames, sp_n, FlatStripe { file_idx: 1, start: 0, end: nul_sz }, &used_u, &peak_u, 8192, b"", FlatStripeMode::Human, &o_x, &e_x, &mut rbuf, &mut pbuf);
assert!(rn.err == COUNT_RANGE_FALLBACK && rn.out.is_empty());
assert_eq!(rt::Atomic::<u64>::into_inner(used_u), 0);
let pk_u: u64 = rt::Atomic::<u64>::into_inner(peak_u);
assert!(pk_u > 0 && pk_u <= 8192);
// 2. Two >= 16 MiB files with dense hits (> 64 KiB total) under tight hard_cap = 8192.
let mut hit_blk: Bytes = Bytes::with_capacity(65_536);
for _ in 0u64..1024 {
rt::push_bytes(&mut hit_blk, b"DENSE_HIT payload=0123456789abcdef0123456789abcdef0123456789ab\n");
}
let da: Fd = match rt::sys::fs::open(&rt::path::join(&ddir, "a.txt"), OpenHow::Truncate) { Ok(v) => v, Err(e) => break 'defer_84 Err(e.into()) };
let _da_guard = Scoped::new(da, rt::os::close_quiet);
match rt::sys::fs::write_all(da, &hit_blk) { Ok(v) => v, Err(e) => break 'defer_84 Err(e.into()) };
for _ in 0u64..33 {
match rt::sys::fs::write_all(da, &pad_blk) { Ok(v) => v, Err(e) => break 'defer_84 Err(e.into()) };
}
match rt::sys::fs::write_all(da, &hit_blk) { Ok(v) => v, Err(e) => break 'defer_84 Err(e.into()) };
for _ in 0u64..33 {
match rt::sys::fs::write_all(da, &pad_blk) { Ok(v) => v, Err(e) => break 'defer_84 Err(e.into()) };
}
let db: Fd = match rt::sys::fs::open(&rt::path::join(&ddir, "b.txt"), OpenHow::Truncate) { Ok(v) => v, Err(e) => break 'defer_84 Err(e.into()) };
let _db_guard = Scoped::new(db, rt::os::close_quiet);
match rt::sys::fs::write_all(db, b"DENSE_HIT single sparse stripe 0\n") { Ok(v) => v, Err(e) => break 'defer_84 Err(e.into()) };
for _ in 0u64..33 {
match rt::sys::fs::write_all(db, &pad_blk) { Ok(v) => v, Err(e) => break 'defer_84 Err(e.into()) };
}
match rt::sys::fs::write_all(db, &hit_blk) { Ok(v) => v, Err(e) => break 'defer_84 Err(e.into()) };
for _ in 0u64..33 {
match rt::sys::fs::write_all(db, &pad_blk) { Ok(v) => v, Err(e) => break 'defer_84 Err(e.into()) };
}
let opts_d: Options = match argv_opts(&[Str::lit("-H"), Str::lit("-N"), Str::lit("--sort"), Str::lit("path"), Str::lit("-F"), Str::lit("DENSE_HIT")]) { Ok(v) => v, Err(e) => break 'defer_84 Err(e.into()) };
let (_, _, t_seq, out_seq) = match run_seq_dir(&ddir, &opts_d, false) { Ok(v) => v, Err(e) => break 'defer_84 Err(e.into()) };
assert!(out_seq.len() > 65_536);
let tight: ReorderCaps = ReorderCaps { soft_cap: 4096, hard_cap: 8192, flush_bytes: 4096 };
let mut t_par: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sink_par: Bytes = Bytes::new();
let mut ctx_par: Ctx = Ctx::new(0, 0);
let res: ParDirOutcome = match par_search_dir_with_caps(ddir.as_bytes(), RootPrefix::Keep, &None, &[], &opts_d, &(match Engine::new(&opts_d) { Ok(v) => v, Err(e) => break 'defer_84 Err(e.into()) }), false, 4, tight, SinkMode::Buffer, &mut t_par, &mut sink_par, &mut ctx_par) { Ok(v) => v, Err(e) => break 'defer_84 Err(e.into()) };
assert!(res.matched && !res.had_error);
assert!(res.peak_buffered_bytes <= 8192);
assert!(totals_eq(t_par, t_seq));
assert_eq!(&*(match bytes_to_str(&sink_par) { Ok(v) => v, Err(e) => break 'defer_84 Err(e.into()) }), &*out_seq);
Ok(())
};
t_cleanup(&root);
end_84__
}
});
}

#[test]
fn w4_try_search_walked_mapped_guards_copy_options_and_walked_mmap_vs_no_mmap_parity() {
rt::testing::check(|| {
{
let _layer_109 = rt::tasks::deterministic();
let _layer_110 = rt::sys::SystemProcess::provide();
let _layer_111 = rt::sys::SystemFs::provide();
let _layer_112 = FakePipe::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_w4wm")?;
let end_97__ = 'defer_97: {
let wdir: Str = rt::path::join(&root, "walk");
match rt::sys::fs::make_dir_all(&wdir) { Ok(v) => v, Err(e) => break 'defer_97 Err(e.into()) };
// Genuine >= HUGE (2 MiB + 142 B) regular file with planted matches at lines 1, 16386, 32772
// (including a NUL byte on line 16386 and no trailing newline on line 32772).
let hpath: Str = rt::path::join(&wdir, "blob.bin");
let filler: Str = Str::lit("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde\n");
assert_eq!(filler.len() as u64, 64);
let mut hbuf: Bytes = Bytes::with_capacity((HUGE + 256) as usize);
rt::push_bytes(&mut hbuf, b"top NEEDLE_MMAP_W4 line\n");
for _ in 0u64..16_384 {
rt::push_bytes(&mut hbuf, filler.as_bytes());
}
rt::push_bytes(&mut hbuf, b"mid\x00NEEDLE_MMAP_W4 after nul\n");
for _ in 0u64..16_385 {
rt::push_bytes(&mut hbuf, filler.as_bytes());
}
rt::push_bytes(&mut hbuf, b"tail NEEDLE_MMAP_W4 no nl");
let hlen: u64 = hbuf.len() as u64;
assert_eq!(hlen, HUGE + 142);
{
let hf_w: Fd = match rt::sys::fs::open(&hpath, OpenHow::Truncate) { Ok(v) => v, Err(e) => break 'defer_97 Err(e.into()) };
let _hf_w_guard = Scoped::new(hf_w, rt::os::close_quiet);
match rt::sys::fs::write_all(hf_w, &hbuf) { Ok(v) => v, Err(e) => break 'defer_97 Err(e.into()) };
}
// Sub-HUGE companion file in the same walked directory.
let spath: Str = rt::path::join(&wdir, "small.txt");
{
let sf_w: Fd = match rt::sys::fs::open(&spath, OpenHow::Truncate) { Ok(v) => v, Err(e) => break 'defer_97 Err(e.into()) };
let _sf_w_guard = Scoped::new(sf_w, rt::os::close_quiet);
match rt::sys::fs::write_all(sf_w, b"companion NEEDLE_MMAP_W4 line\n") { Ok(v) => v, Err(e) => break 'defer_97 Err(e.into()) };
}
let hfd: Fd = match rt::sys::fs::open(&hpath, OpenHow::Read) { Ok(v) => v, Err(e) => break 'defer_97 Err(e.into()) };
let end_100__ = 'defer_100: {
let sfd: Fd = match rt::sys::fs::open(&spath, OpenHow::Read) { Ok(v) => v, Err(e) => break 'defer_100 Err(e.into()) };
let end_101__ = 'defer_101: {
let mut base_o: Options = match argv_opts(&[Str::lit("-a"), Str::lit("-c"), Str::lit("-F"), Str::lit("NEEDLE_MMAP_W4")]) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
base_o.walk_mmap = true;
assert!(matches!(base_o.encoding, Encoding::Auto));
let cloned_t: Options = copy_options(&base_o);
assert!(cloned_t.walk_mmap);
let mut base_f: Options = copy_options(&base_o);
base_f.walk_mmap = false;
assert!(!copy_options(&base_f).walk_mmap);
let mut base_h: Options = match argv_opts(&[Str::lit("-a"), Str::lit("-n"), Str::lit("-F"), Str::lit("NEEDLE_MMAP_W4")]) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
base_h.walk_mmap = true;
let e: Engine = match Engine::new(&base_o) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
let e_h: Engine = match Engine::new(&base_h) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
let hp_v: Vec<u8> = hpath.as_bytes().to_vec();
let hp = &hp_v[..];
let sp_v: Vec<u8> = spath.as_bytes().to_vec();
let sp = &sp_v[..];
let mut carry: Bytes = Bytes::new();
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let sh: Shape = file_shape(&base_o);
let paint: Paint = make_paint(hp, &base_o, false, sh);
let sh_h: Shape = file_shape(&base_h);
let paint_h: Paint = make_paint(hp, &base_h, false, sh_h);
let paint_h_color: Paint = make_paint(hp, &base_h, true, sh_h);
let on_linux: bool = cfg!(target_os = "linux");
let mut exp_c3: Bytes = Bytes::new();
rt::push_bytes(&mut exp_c3, hpath.as_bytes());
rt::push_bytes(&mut exp_c3, b":3\n");
let mut exp_c2: Bytes = Bytes::new();
rt::push_bytes(&mut exp_c2, hpath.as_bytes());
rt::push_bytes(&mut exp_c2, b":2\n");
let mut exp_h: Bytes = Bytes::new();
rt::push_bytes(&mut exp_h, hpath.as_bytes());
rt::push_bytes(&mut exp_h, b":1:top NEEDLE_MMAP_W4 line\n");
rt::push_bytes(&mut exp_h, hpath.as_bytes());
rt::push_bytes(&mut exp_h, b":16386:mid\x00NEEDLE_MMAP_W4 after nul\n");
rt::push_bytes(&mut exp_h, hpath.as_bytes());
rt::push_bytes(&mut exp_h, b":32772:tail NEEDLE_MMAP_W4 no nl\n");
// Positive controls on the >= HUGE fd: .Some on Linux with exact output, .None elsewhere.
carry.clear();
sink.clear();
assert_eq!(match hfd.lseek(0, rt::os::SEEK_SET) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, 0);
let pos_c: Option<FileHit> = match try_search_walked_mapped(hp, &base_o, &e, hfd, hlen, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
if on_linux {
match pos_c {
Some(hit) => { assert!(hit.matched && hit.matched_lines == 3 && hit.searched == hlen); },
None => { assert!(false); },
}
assert!(&sink == &exp_c3);
} else {
assert!(matches!(pos_c, None) && sink.is_empty() && carry.is_empty());
}
let mut o_enc_none: Options = copy_options(&base_o);
o_enc_none.encoding = Encoding::None;
carry.clear();
sink.clear();
assert_eq!(match hfd.lseek(0, rt::os::SEEK_SET) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, 0);
let pos_en: Option<FileHit> = match try_search_walked_mapped(hp, &o_enc_none, &e, hfd, hlen, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
if on_linux {
match pos_en {
Some(hit) => { assert!(hit.matched && hit.matched_lines == 3 && hit.searched == hlen); },
None => { assert!(false); },
}
assert!(&sink == &exp_c3);
} else {
assert!(matches!(pos_en, None) && sink.is_empty() && carry.is_empty());
}
carry.clear();
sink.clear();
assert_eq!(match hfd.lseek(0, rt::os::SEEK_SET) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, 0);
let pos_h: Option<FileHit> = match try_search_walked_mapped(hp, &base_h, &e_h, hfd, hlen, &mut carry, &mut sink, &mut ctx, &paint_h, sh_h, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
if on_linux {
match pos_h {
Some(hit) => { assert!(hit.matched && hit.matched_lines == 3 && hit.searched == hlen); },
None => { assert!(false); },
}
assert!(&sink == &exp_h);
} else {
assert!(matches!(pos_h, None) && sink.is_empty() && carry.is_empty());
}
// Exact lower boundary size = HUGE maps prefix [0..HUGE], covering lines 1 and 16386 (line 32772 starts at 2_097_269 > HUGE).
carry.clear();
sink.clear();
assert_eq!(match hfd.lseek(0, rt::os::SEEK_SET) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, 0);
let pos_lo: Option<FileHit> = match try_search_walked_mapped(hp, &base_o, &e, hfd, HUGE, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
if on_linux {
match pos_lo {
Some(hit) => { assert!(hit.matched && hit.matched_lines == 2 && hit.searched == HUGE); },
None => { assert!(false); },
}
assert!(&sink == &exp_c2);
} else {
assert!(matches!(pos_lo, None) && sink.is_empty() && carry.is_empty());
}
// Direct search_mapped_lines_inner positive controls against the same >= HUGE fd.
carry.clear();
sink.clear();
assert_eq!(match hfd.lseek(0, rt::os::SEEK_SET) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, 0);
let pos_iw: Option<FileHit> = match search_mapped_lines_inner(hp, &base_o, &e, hfd, hlen, PathOrigin::Walked, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
if on_linux {
match pos_iw {
Some(hit) => { assert!(hit.matched && hit.matched_lines == 3 && hit.searched == hlen); },
None => { assert!(false); },
}
assert!(&sink == &exp_c3);
} else {
assert!(matches!(pos_iw, None) && sink.is_empty() && carry.is_empty());
}
let mut o_exp_mm: Options = copy_options(&base_o);
o_exp_mm.mmap = MmapMode::Always;
carry.clear();
sink.clear();
assert_eq!(match hfd.lseek(0, rt::os::SEEK_SET) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, 0);
let pos_ie: Option<FileHit> = match search_mapped_lines_inner(hp, &o_exp_mm, &e, hfd, hlen, PathOrigin::Explicit, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
match pos_ie {
Some(hit) => { assert!(hit.matched && hit.matched_lines == 3 && hit.searched == hlen); },
None => { assert!(false); },
}
assert!(&sink == &exp_c3);
// Every rejected try_search_walked_mapped guard against the exact same >= HUGE fd
// (verified .None with untouched sink, carry, and fd offset).
let mut o_notext: Options = copy_options(&base_o);
o_notext.text = false;
let mut o_h_notext: Options = copy_options(&base_h);
o_h_notext.text = false;
let mut o_bin: Options = copy_options(&base_o);
o_bin.binary = true;
let mut o_ml: Options = copy_options(&base_o);
o_ml.multiline = true;
let mut o_nd: Options = copy_options(&base_o);
o_nd.null_data = true;
let mut o_js: Options = copy_options(&base_o);
o_js.json = true;
let mut o_st: Options = copy_options(&base_o);
o_st.stats = true;
let mut o_h_om: Options = copy_options(&base_h);
o_h_om.only_matching = true;
let mut o_h_crlf: Options = copy_options(&base_h);
o_h_crlf.crlf = true;
let empty_req: TrigramReq = TrigramReq { desc: 0, bit: 0, slot: 0 };
let empty_plan: FragmentPlan = FragmentPlan { is_and: true, count: 0, reqs: [empty_req; 8] };
let mut o_frag: Options = copy_options(&base_o);
o_frag.fragments = Some(FragmentCache { path: Str::new(), root: DevIno { dev: 1, ino: 1 }, plan: empty_plan, before: 100, written: 0, header_before: 0, row_count: 0, table_len: 0, table_mask: 0, rows_off: 0, dir_section_off: 0, dir_snap_ok: false, dir_filter_sig: 0, dir_has_loaded: false, dir_count: 0, dir_table_len: 0, dir_table_mask: 0, dir_blob_off: 0, dir_blob_end: 0, active_slot_count: 0, active_descs: [0u32; 8], evicted_mask: 0, has_loaded: false });
let mut o_enc_utf8: Options = copy_options(&base_o);
o_enc_utf8.encoding = Encoding::Utf8;
let mut o_enc_u16: Options = copy_options(&base_o);
o_enc_u16.encoding = Encoding::Utf16;
let mut o_enc_u16le: Options = copy_options(&base_o);
o_enc_u16le.encoding = Encoding::Utf16Le;
let mut o_enc_u16be: Options = copy_options(&base_o);
o_enc_u16be.encoding = Encoding::Utf16Be;
let mut o_enc_lat1: Options = copy_options(&base_o);
o_enc_lat1.encoding = Encoding::Latin1;
let mut o_enc_w1252: Options = copy_options(&base_o);
o_enc_w1252.encoding = Encoding::Windows1252;
let umax: u64 = u64::MAX;
carry.clear();
sink.clear();
assert_eq!(match hfd.lseek(0, rt::os::SEEK_SET) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, 0);
assert!(matches!(match try_search_walked_mapped(hp, &base_f, &e, hfd, hlen, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty() && (match hfd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }) == 0);
assert!(matches!(match try_search_walked_mapped(hp, &o_notext, &e, hfd, hlen, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty() && (match hfd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }) == 0);
assert!(matches!(match try_search_walked_mapped(hp, &o_h_notext, &e_h, hfd, hlen, &mut carry, &mut sink, &mut ctx, &paint_h, sh_h, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty() && (match hfd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }) == 0);
assert!(matches!(match try_search_walked_mapped(hp, &o_bin, &e, hfd, hlen, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty() && (match hfd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }) == 0);
assert!(matches!(match try_search_walked_mapped(hp, &o_ml, &e, hfd, hlen, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty() && (match hfd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }) == 0);
assert!(matches!(match try_search_walked_mapped(hp, &o_nd, &e, hfd, hlen, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty() && (match hfd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }) == 0);
assert!(matches!(match try_search_walked_mapped(hp, &o_js, &e, hfd, hlen, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty() && (match hfd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }) == 0);
assert!(matches!(match try_search_walked_mapped(hp, &o_st, &e, hfd, hlen, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty() && (match hfd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }) == 0);
assert!(matches!(match try_search_walked_mapped(hp, &base_o, &e, hfd, hlen, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::LineFlush) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty() && (match hfd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }) == 0);
assert!(matches!(match try_search_walked_mapped(hp, &o_frag, &e, hfd, hlen, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty() && (match hfd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }) == 0);
assert!(matches!(match try_search_walked_mapped(hp, &o_enc_utf8, &e, hfd, hlen, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty() && (match hfd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }) == 0);
assert!(matches!(match try_search_walked_mapped(hp, &o_enc_u16, &e, hfd, hlen, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty() && (match hfd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }) == 0);
assert!(matches!(match try_search_walked_mapped(hp, &o_enc_u16le, &e, hfd, hlen, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty() && (match hfd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }) == 0);
assert!(matches!(match try_search_walked_mapped(hp, &o_enc_u16be, &e, hfd, hlen, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty() && (match hfd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }) == 0);
assert!(matches!(match try_search_walked_mapped(hp, &o_enc_lat1, &e, hfd, hlen, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty() && (match hfd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }) == 0);
assert!(matches!(match try_search_walked_mapped(hp, &o_enc_w1252, &e, hfd, hlen, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty() && (match hfd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }) == 0);
assert!(matches!(match try_search_walked_mapped(hp, &base_o, &e, hfd, 0, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty() && (match hfd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }) == 0);
assert!(matches!(match try_search_walked_mapped(hp, &base_o, &e, hfd, HUGE - 1, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty() && (match hfd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }) == 0);
// Overflow-safety check on u64::MAX (no POSIX regular file can exceed i64::MAX; exact
// WALK_MMAP_MAX + 1 bound is verified below on a sparse file whose actual st_size >=
// requested length so mmap_ro_fd's size < bytes check cannot mask it).
assert!(matches!(match try_search_walked_mapped(hp, &base_o, &e, hfd, WALK_MMAP_MAX + 1, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty() && (match hfd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }) == 0);
assert!(matches!(match try_search_walked_mapped(hp, &base_o, &e, hfd, umax, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty() && (match hfd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }) == 0);
// Pre-map shrunk file (claimed size > actual file_len) returns .None without mutating sink, carry, or fd offset.
assert!(matches!(match try_search_walked_mapped(hp, &base_o, &e, hfd, hlen + 1, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty() && (match hfd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }) == 0);
assert!(matches!(match try_search_walked_mapped(hp, &base_o, &e, hfd, hlen + 4096, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty() && (match hfd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }) == 0);
assert!(matches!(match try_search_walked_mapped(sp, &base_o, &e, sfd, HUGE, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty() && (match sfd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }) == 0);
// Unsupported inner output modes (neither count-only nor direct-human).
assert!(matches!(match try_search_walked_mapped(hp, &o_h_om, &e_h, hfd, hlen, &mut carry, &mut sink, &mut ctx, &paint_h, sh_h, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty() && (match hfd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }) == 0);
assert!(matches!(match try_search_walked_mapped(hp, &o_h_crlf, &e_h, hfd, hlen, &mut carry, &mut sink, &mut ctx, &paint_h, sh_h, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty() && (match hfd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }) == 0);
assert!(matches!(match try_search_walked_mapped(hp, &base_h, &e_h, hfd, hlen, &mut carry, &mut sink, &mut ctx, &paint_h_color, sh_h, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty() && (match hfd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }) == 0);
// Direct search_mapped_lines_inner guards against the same >= HUGE fd for both origins.
assert!(matches!(match search_mapped_lines_inner(hp, &base_o, &e, hfd, 0, PathOrigin::Walked, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty());
assert!(matches!(match search_mapped_lines_inner(hp, &base_o, &e, hfd, HUGE - 1, PathOrigin::Walked, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty());
assert!(matches!(match search_mapped_lines_inner(hp, &base_o, &e, hfd, WALK_MMAP_MAX + 1, PathOrigin::Walked, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty());
assert!(matches!(match search_mapped_lines_inner(hp, &base_f, &e, hfd, hlen, PathOrigin::Walked, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty());
assert!(matches!(match search_mapped_lines_inner(hp, &o_notext, &e, hfd, hlen, PathOrigin::Walked, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty());
assert!(matches!(match search_mapped_lines_inner(hp, &o_h_notext, &e_h, hfd, hlen, PathOrigin::Walked, &mut carry, &mut sink, &mut ctx, &paint_h, sh_h, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty());
assert!(matches!(match search_mapped_lines_inner(hp, &o_frag, &e, hfd, hlen, PathOrigin::Walked, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty());
assert!(matches!(match search_mapped_lines_inner(hp, &o_bin, &e, hfd, hlen, PathOrigin::Walked, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty());
assert!(matches!(match search_mapped_lines_inner(hp, &o_ml, &e, hfd, hlen, PathOrigin::Walked, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty());
assert!(matches!(match search_mapped_lines_inner(hp, &o_nd, &e, hfd, hlen, PathOrigin::Walked, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty());
assert!(matches!(match search_mapped_lines_inner(hp, &o_js, &e, hfd, hlen, PathOrigin::Walked, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty());
assert!(matches!(match search_mapped_lines_inner(hp, &o_st, &e, hfd, hlen, PathOrigin::Walked, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty());
assert!(matches!(match search_mapped_lines_inner(hp, &base_o, &e, hfd, hlen, PathOrigin::Walked, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::LineFlush) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty());
assert!(matches!(match search_mapped_lines_inner(hp, &o_enc_u16le, &e, hfd, hlen, PathOrigin::Walked, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty());
assert!(matches!(match search_mapped_lines_inner(hp, &o_h_om, &e_h, hfd, hlen, PathOrigin::Walked, &mut carry, &mut sink, &mut ctx, &paint_h, sh_h, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty());
assert!(matches!(match search_mapped_lines_inner(hp, &base_o, &e, hfd, hlen + 4096, PathOrigin::Walked, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty() && (match hfd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }) == 0);
let mut o_exp_nm: Options = copy_options(&base_o);
o_exp_nm.mmap = MmapMode::Never;
let mut o_exp_auto: Options = copy_options(&base_o);
o_exp_auto.mmap = MmapMode::Auto;
assert!(matches!(match search_mapped_lines_inner(hp, &o_exp_nm, &e, hfd, hlen, PathOrigin::Explicit, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty());
assert!(matches!(match search_mapped_lines_inner(hp, &o_exp_auto, &e, hfd, hlen, PathOrigin::Explicit, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty());
assert!(matches!(match search_mapped_lines_inner(hp, &o_exp_mm, &e, hfd, umax, PathOrigin::Explicit, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty());
// Unmasked boundary checks on sparse regular files stored outside wdir (cleaned by defer t_cleanup(root)).
// Each file writes a 24-byte needle line at offset 0, seeks to target_len - 1, and writes '\n' so
// actual fstat size and SEEK_END equal target_len with zero intermediate blocks allocated.
// Actual st_size equals requested_len, so std.os.mmap_ro_fd's `size < bytes` check cannot mask the WALK_MMAP_MAX guard.
{
let sw_max_len: u64 = WALK_MMAP_MAX;
let sw_over_len: u64 = WALK_MMAP_MAX + 1;
let large_len: u64 = 1_073_741_824;
let sp_line: &[u8] = b"top NEEDLE_MMAP_W4 line\n";
assert_eq!(sp_line.len() as u64, 24);
let sw_max_path: Str = rt::path::join(&root, "sparse_walk_max.bin");
{
let wf: Fd = match rt::sys::fs::open(&sw_max_path, OpenHow::Truncate) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
let end_102__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_102: {
rt::Flow::Value({
match rt::sys::fs::write_all(wf, sp_line) { Ok(v) => v, Err(e) => break 'defer_102 rt::Flow::Return(Err(e.into())) };
assert_eq!(match wf.lseek((sw_max_len - 1) as i64, rt::os::SEEK_SET) { Ok(v) => v, Err(e) => break 'defer_102 rt::Flow::Return(Err(e.into())) }, sw_max_len - 1);
match rt::sys::fs::write_all(wf, b"\n") { Ok(v) => v, Err(e) => break 'defer_102 rt::Flow::Return(Err(e.into())) };
})
};
rt::os::close_quiet(wf);
match end_102__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => break 'defer_101 v,
}
}
let sw_over_path: Str = rt::path::join(&root, "sparse_walk_over.bin");
{
let wf: Fd = match rt::sys::fs::open(&sw_over_path, OpenHow::Truncate) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
let end_103__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_103: {
rt::Flow::Value({
match rt::sys::fs::write_all(wf, sp_line) { Ok(v) => v, Err(e) => break 'defer_103 rt::Flow::Return(Err(e.into())) };
assert_eq!(match wf.lseek((sw_over_len - 1) as i64, rt::os::SEEK_SET) { Ok(v) => v, Err(e) => break 'defer_103 rt::Flow::Return(Err(e.into())) }, sw_over_len - 1);
match rt::sys::fs::write_all(wf, b"\n") { Ok(v) => v, Err(e) => break 'defer_103 rt::Flow::Return(Err(e.into())) };
})
};
rt::os::close_quiet(wf);
match end_103__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => break 'defer_101 v,
}
}
let large_path: Str = rt::path::join(&root, "sparse_explicit_large.bin");
{
let wf: Fd = match rt::sys::fs::open(&large_path, OpenHow::Truncate) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
let end_104__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_104: {
rt::Flow::Value({
match rt::sys::fs::write_all(wf, sp_line) { Ok(v) => v, Err(e) => break 'defer_104 rt::Flow::Return(Err(e.into())) };
assert_eq!(match wf.lseek((large_len - 1) as i64, rt::os::SEEK_SET) { Ok(v) => v, Err(e) => break 'defer_104 rt::Flow::Return(Err(e.into())) }, large_len - 1);
match rt::sys::fs::write_all(wf, b"\n") { Ok(v) => v, Err(e) => break 'defer_104 rt::Flow::Return(Err(e.into())) };
})
};
rt::os::close_quiet(wf);
match end_104__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => break 'defer_101 v,
}
}
let sw_max_fd: Fd = match rt::sys::fs::open(&sw_max_path, OpenHow::Read) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
let end_105__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_105: {
rt::Flow::Value({
let sw_over_fd: Fd = match rt::sys::fs::open(&sw_over_path, OpenHow::Read) { Ok(v) => v, Err(e) => break 'defer_105 rt::Flow::Return(Err(e.into())) };
let end_106__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_106: {
rt::Flow::Value({
let large_fd: Fd = match rt::sys::fs::open(&large_path, OpenHow::Read) { Ok(v) => v, Err(e) => break 'defer_106 rt::Flow::Return(Err(e.into())) };
let end_107__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_107: {
rt::Flow::Value({
assert_eq!(rt::sys::stat_size(match sw_max_fd.fstat() { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }), sw_max_len as i64);
assert_eq!(match sw_max_fd.lseek(0, rt::os::SEEK_END) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }, sw_max_len);
assert_eq!(match sw_max_fd.lseek(0, rt::os::SEEK_SET) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }, 0);
assert_eq!(rt::sys::stat_size(match sw_over_fd.fstat() { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }), sw_over_len as i64);
assert_eq!(match sw_over_fd.lseek(0, rt::os::SEEK_END) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }, sw_over_len);
assert_eq!(match sw_over_fd.lseek(0, rt::os::SEEK_SET) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }, 0);
assert_eq!(rt::sys::stat_size(match large_fd.fstat() { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }), large_len as i64);
assert_eq!(match large_fd.lseek(0, rt::os::SEEK_END) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }, large_len);
assert_eq!(match large_fd.lseek(0, rt::os::SEEK_SET) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }, 0);
// Prove mmap_ro_fd itself accepts the exact +1 length without touching the fd cursor.
{
let probe_w: ReadMap = match rt::os::mmap_ro_fd(sw_over_fd, sw_over_len) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) };
{
assert_eq!(rt::ReadMap::view_of(&probe_w).len() as u64, sw_over_len);
}
{
let _ = rt::ReadMap::close(probe_w);

}
}
assert_eq!(match sw_over_fd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }, 0);
let swm_v: Vec<u8> = sw_max_path.as_bytes().to_vec();
let swm_p = &swm_v[..];
let swo_v: Vec<u8> = sw_over_path.as_bytes().to_vec();
let swo_p = &swo_v[..];
let large_v: Vec<u8> = large_path.as_bytes().to_vec();
let large_p = &large_v[..];
let mut exp_swm_c: Bytes = Bytes::new();
rt::push_bytes(&mut exp_swm_c, sw_max_path.as_bytes());
rt::push_bytes(&mut exp_swm_c, b":1\n");
let mut exp_swm_h: Bytes = Bytes::new();
rt::push_bytes(&mut exp_swm_h, sw_max_path.as_bytes());
rt::push_bytes(&mut exp_swm_h, b":1:top NEEDLE_MMAP_W4 line\n");
let mut exp_swo_c: Bytes = Bytes::new();
rt::push_bytes(&mut exp_swo_c, sw_over_path.as_bytes());
rt::push_bytes(&mut exp_swo_c, b":1\n");
let mut exp_large_c: Bytes = Bytes::new();
rt::push_bytes(&mut exp_large_c, large_path.as_bytes());
rt::push_bytes(&mut exp_large_c, b":1\n");
let mut o_m1: Options = copy_options(&base_o);
o_m1.limit = Some(1);
let mut o_h_m1: Options = copy_options(&base_h);
o_h_m1.limit = Some(1);
let mut o_exp_m1: Options = copy_options(&o_exp_mm);
o_exp_m1.limit = Some(1);
// Accepted boundary controls at exact WALK_MMAP_MAX (128 MiB):
// try_search_walked_mapped (full unlimited count, -m 1 count, -m 1 human) and search_mapped_lines_inner (Walked).
carry.clear();
sink.clear();
assert_eq!(match sw_max_fd.lseek(0, rt::os::SEEK_SET) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }, 0);
let pos_swm_full: Option<FileHit> = match try_search_walked_mapped(swm_p, &base_o, &e, sw_max_fd, sw_max_len, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) };
if on_linux {
match pos_swm_full {
Some(hit) => { assert!(hit.matched && hit.matched_lines == 1 && hit.searched == sw_max_len); },
None => { assert!(false); },
}
assert!(&sink == &exp_swm_c);
} else {
assert!(matches!(pos_swm_full, None) && sink.is_empty() && carry.is_empty());
}
assert_eq!(match sw_max_fd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }, 0);
carry.clear();
sink.clear();
assert_eq!(match sw_max_fd.lseek(0, rt::os::SEEK_SET) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }, 0);
let pos_swm_m1: Option<FileHit> = match try_search_walked_mapped(swm_p, &o_m1, &e, sw_max_fd, sw_max_len, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) };
if on_linux {
match pos_swm_m1 {
Some(hit) => { assert!(hit.matched && hit.matched_lines == 1 && hit.searched == sw_max_len); },
None => { assert!(false); },
}
assert!(&sink == &exp_swm_c);
} else {
assert!(matches!(pos_swm_m1, None) && sink.is_empty() && carry.is_empty());
}
assert_eq!(match sw_max_fd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }, 0);
carry.clear();
sink.clear();
assert_eq!(match sw_max_fd.lseek(0, rt::os::SEEK_SET) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }, 0);
let pos_swm_h: Option<FileHit> = match try_search_walked_mapped(swm_p, &o_h_m1, &e_h, sw_max_fd, sw_max_len, &mut carry, &mut sink, &mut ctx, &paint_h, sh_h, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) };
if on_linux {
match pos_swm_h {
Some(hit) => { assert!(hit.matched && hit.matched_lines == 1 && hit.searched == sp_line.len() as u64); },
None => { assert!(false); },
}
assert!(&sink == &exp_swm_h);
} else {
assert!(matches!(pos_swm_h, None) && sink.is_empty() && carry.is_empty());
}
assert_eq!(match sw_max_fd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }, 0);
carry.clear();
sink.clear();
assert_eq!(match sw_max_fd.lseek(0, rt::os::SEEK_SET) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }, 0);
let pos_swm_iw: Option<FileHit> = match search_mapped_lines_inner(swm_p, &o_m1, &e, sw_max_fd, sw_max_len, PathOrigin::Walked, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) };
if on_linux {
match pos_swm_iw {
Some(hit) => { assert!(hit.matched && hit.matched_lines == 1 && hit.searched == sw_max_len); },
None => { assert!(false); },
}
assert!(&sink == &exp_swm_c);
} else {
assert!(matches!(pos_swm_iw, None) && sink.is_empty() && carry.is_empty());
}
assert_eq!(match sw_max_fd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }, 0);
// Rejected WALK_MMAP_MAX + 1 on sparse_walk_over.bin (actual st_size == WALK_MMAP_MAX + 1).
carry.clear();
sink.clear();
assert_eq!(match sw_over_fd.lseek(0, rt::os::SEEK_SET) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }, 0);
assert!(matches!(match try_search_walked_mapped(swo_p, &base_o, &e, sw_over_fd, sw_over_len, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }, None) && sink.is_empty() && carry.is_empty() && (match sw_over_fd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }) == 0);
assert!(matches!(match try_search_walked_mapped(swo_p, &o_m1, &e, sw_over_fd, sw_over_len, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }, None) && sink.is_empty() && carry.is_empty() && (match sw_over_fd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }) == 0);
assert!(matches!(match try_search_walked_mapped(swo_p, &base_h, &e_h, sw_over_fd, sw_over_len, &mut carry, &mut sink, &mut ctx, &paint_h, sh_h, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }, None) && sink.is_empty() && carry.is_empty() && (match sw_over_fd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }) == 0);
assert!(matches!(match try_search_walked_mapped(swo_p, &o_h_m1, &e_h, sw_over_fd, sw_over_len, &mut carry, &mut sink, &mut ctx, &paint_h, sh_h, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }, None) && sink.is_empty() && carry.is_empty() && (match sw_over_fd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }) == 0);
assert!(matches!(match search_mapped_lines_inner(swo_p, &base_o, &e, sw_over_fd, sw_over_len, PathOrigin::Walked, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }, None) && sink.is_empty() && carry.is_empty() && (match sw_over_fd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }) == 0);
assert!(matches!(match search_mapped_lines_inner(swo_p, &o_m1, &e, sw_over_fd, sw_over_len, PathOrigin::Walked, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }, None) && sink.is_empty() && carry.is_empty() && (match sw_over_fd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }) == 0);
// Same sw_over_fd at WALK_MMAP_MAX + 1 succeeds for PathOrigin.Explicit.
let pos_swo_exp: Option<FileHit> = match search_mapped_lines_inner(swo_p, &o_exp_m1, &e, sw_over_fd, sw_over_len, PathOrigin::Explicit, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) };
match pos_swo_exp {
Some(hit) => { assert!(hit.matched && hit.matched_lines == 1 && hit.searched == sw_over_len); },
None => { assert!(false); },
}
assert!(&sink == &exp_swo_c && (match sw_over_fd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }) == 0);
// Explicit 1 GiB sparse file maps without a streaming cap on both entry points.
carry.clear();
sink.clear();
assert_eq!(match large_fd.lseek(0, rt::os::SEEK_SET) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }, 0);
let pos_large_ie: Option<FileHit> = match search_mapped_lines_inner(large_p, &o_exp_m1, &e, large_fd, large_len, PathOrigin::Explicit, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) };
match pos_large_ie {
Some(hit) => { assert!(hit.matched && hit.matched_lines == 1 && hit.searched == large_len); },
None => { assert!(false); },
}
assert!(&sink == &exp_large_c && (match large_fd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }) == 0);
carry.clear();
sink.clear();
assert_eq!(match large_fd.lseek(0, rt::os::SEEK_SET) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }, 0);
let pos_large_he: Option<FileHit> = match try_search_huge_mapped_lines(large_p, &o_exp_m1, &e, large_fd, large_len, PathOrigin::Explicit, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) };
match pos_large_he {
Some(hit) => { assert!(hit.matched && hit.matched_lines == 1 && hit.searched == large_len); },
None => { assert!(false); },
}
assert!(&sink == &exp_large_c && (match large_fd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }) == 0);
// PathOrigin.Walked still rejects the 1 GiB file at WALK_MMAP_MAX.
carry.clear();
sink.clear();
assert_eq!(match large_fd.lseek(0, rt::os::SEEK_SET) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }, 0);
assert!(matches!(match try_search_walked_mapped(large_p, &base_o, &e, large_fd, large_len, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }, None) && sink.is_empty() && carry.is_empty() && (match large_fd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }) == 0);
assert!(matches!(match search_mapped_lines_inner(large_p, &base_o, &e, large_fd, large_len, PathOrigin::Walked, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }, None) && sink.is_empty() && carry.is_empty() && (match large_fd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }) == 0);
assert!(matches!(match search_mapped_lines_inner(large_p, &o_m1, &e, large_fd, large_len, PathOrigin::Walked, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }, None) && sink.is_empty() && carry.is_empty() && (match large_fd.lseek(0, rt::os::SEEK_CUR) { Ok(v) => v, Err(e) => break 'defer_107 rt::Flow::Return(Err(e.into())) }) == 0);
carry.clear();
sink.clear();
})
};
rt::os::close_quiet(large_fd);
match end_107__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => break 'defer_106 rt::Flow::Return(v),
}
})
};
rt::os::close_quiet(sw_over_fd);
match end_106__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => break 'defer_105 rt::Flow::Return(v),
}
})
};
rt::os::close_quiet(sw_max_fd);
match end_105__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => break 'defer_101 v,
}
}
// Directory fd (non-regular) returns .None cleanly without failing or mutating sink/carry.
let dfd: Fd = match rt::sys::fs::open(&wdir, OpenHow::Read) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
let _dfd_guard = Scoped::new(dfd, rt::os::close_quiet);
let rp_v: Vec<u8> = wdir.as_bytes().to_vec();
assert!(matches!(match try_search_walked_mapped(&rp_v, &base_o, &e, dfd, hlen, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty());
assert!(matches!(match search_mapped_lines_inner(&rp_v, &base_o, &e, dfd, HUGE, PathOrigin::Walked, &mut carry, &mut sink, &mut ctx, &paint, sh, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }, None) && sink.is_empty() && carry.is_empty());
// Production 1-worker directory traversal via par_search_dir(..., 1u64, ...), which routes
// unconditionally to seq_search_dir_fd (plan.workers <= 1) with WalkFileCfg.allow_mmap = opts.walk_mmap,
// exercising both search_walked_direct_reuse mapped branches (-a -c via search_walked_in_dir,
// -a -n via direct-human) across blob.bin (>= HUGE) and small.txt (< HUGE).
let mut exp_wc: Bytes = Bytes::new();
rt::push_bytes(&mut exp_wc, hpath.as_bytes());
rt::push_bytes(&mut exp_wc, b":3\n");
rt::push_bytes(&mut exp_wc, spath.as_bytes());
rt::push_bytes(&mut exp_wc, b":1\n");
let mut oc_on: Options = match argv_opts(&[Str::lit("-H"), Str::lit("--no-ignore"), Str::lit("--sort"), Str::lit("path"), Str::lit("-a"), Str::lit("-c"), Str::lit("-F"), Str::lit("NEEDLE_MMAP_W4")]) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
oc_on.walk_mmap = true;
let mut oc_off: Options = match argv_opts(&[Str::lit("-H"), Str::lit("--no-ignore"), Str::lit("--sort"), Str::lit("path"), Str::lit("-a"), Str::lit("-c"), Str::lit("-F"), Str::lit("NEEDLE_MMAP_W4")]) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
oc_off.walk_mmap = false;
let mut tc1: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sc1: Bytes = Bytes::new();
let mut cc1: Ctx = Ctx::new(0, 0);
let mut tc2: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sc2: Bytes = Bytes::new();
let mut cc2: Ctx = Ctx::new(0, 0);
let rc1: ParDirOutcome = match par_search_dir(wdir.as_bytes(), RootPrefix::Keep, &None, &[], &oc_on, &(match Engine::new(&oc_on) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }), false, 1, SinkMode::Buffer, &mut tc1, &mut sc1, &mut cc1) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
let rc2: ParDirOutcome = match par_search_dir(wdir.as_bytes(), RootPrefix::Keep, &None, &[], &oc_off, &(match Engine::new(&oc_off) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }), false, 1, SinkMode::Buffer, &mut tc2, &mut sc2, &mut cc2) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
assert!(rc1.matched && rc2.matched && !rc1.had_error && !rc2.had_error);
assert!(totals_eq(tc1, tc2) && tc1.searches == 2 && tc1.matched_files == 2 && tc1.lines == 4);
assert!(&sc1 == &sc2 && &sc1 == &exp_wc);
let mut exp_wn: Bytes = Bytes::new();
rt::push_bytes(&mut exp_wn, hpath.as_bytes());
rt::push_bytes(&mut exp_wn, b":1:top NEEDLE_MMAP_W4 line\n");
rt::push_bytes(&mut exp_wn, hpath.as_bytes());
rt::push_bytes(&mut exp_wn, b":16386:mid\x00NEEDLE_MMAP_W4 after nul\n");
rt::push_bytes(&mut exp_wn, hpath.as_bytes());
rt::push_bytes(&mut exp_wn, b":32772:tail NEEDLE_MMAP_W4 no nl\n");
rt::push_bytes(&mut exp_wn, spath.as_bytes());
rt::push_bytes(&mut exp_wn, b":1:companion NEEDLE_MMAP_W4 line\n");
let mut on_on: Options = match argv_opts(&[Str::lit("-H"), Str::lit("--no-ignore"), Str::lit("--sort"), Str::lit("path"), Str::lit("-a"), Str::lit("-n"), Str::lit("-F"), Str::lit("NEEDLE_MMAP_W4")]) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
on_on.walk_mmap = true;
let mut on_off: Options = match argv_opts(&[Str::lit("-H"), Str::lit("--no-ignore"), Str::lit("--sort"), Str::lit("path"), Str::lit("-a"), Str::lit("-n"), Str::lit("-F"), Str::lit("NEEDLE_MMAP_W4")]) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
on_off.walk_mmap = false;
let mut tn1: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sn1: Bytes = Bytes::new();
let mut cn1: Ctx = Ctx::new(0, 0);
let mut tn2: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sn2: Bytes = Bytes::new();
let mut cn2: Ctx = Ctx::new(0, 0);
let rn1: ParDirOutcome = match par_search_dir(wdir.as_bytes(), RootPrefix::Keep, &None, &[], &on_on, &(match Engine::new(&on_on) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }), false, 1, SinkMode::Buffer, &mut tn1, &mut sn1, &mut cn1) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
let rn2: ParDirOutcome = match par_search_dir(wdir.as_bytes(), RootPrefix::Keep, &None, &[], &on_off, &(match Engine::new(&on_off) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) }), false, 1, SinkMode::Buffer, &mut tn2, &mut sn2, &mut cn2) { Ok(v) => v, Err(e) => break 'defer_101 Err(e.into()) };
assert!(rn1.matched && rn2.matched && !rn1.had_error && !rn2.had_error);
assert!(totals_eq(tn1, tn2) && tn1.searches == 2 && tn1.matched_files == 2 && tn1.lines == 4);
assert!(&sn1 == &sn2 && &sn1 == &exp_wn);
Ok(())
};
rt::os::close_quiet(sfd);
end_101__
};
rt::os::close_quiet(hfd);
end_100__
};
t_cleanup(&root);
end_97__
}
});
}

pub(crate) fn make_files_reopen_batch(entries: &[Str], kinds: &[FileKind]) -> (Bytes, Vec<heme_walk::RawDirItem>) {
assert_eq!(entries.len() as u64, kinds.len() as u64);
let mut names: Bytes = Bytes::new();
let mut spans: Vec<heme_walk::RawDirItem> = Vec::new();
let mut i: u64 = 0;
while i < entries.len() as u64 {
let name = &entries[i as usize];
let nb = name.as_bytes();
let off: u32 = names.len() as u64 as u32;
rt::push_bytes(&mut names, nb);
rt::push_byte(&mut names, 0);
spans.push(heme_walk::RawDirItem { off, len: nb.len() as u64 as u32, kind: kinds[i as usize], hidden: false, ino: 0, meta: heme_walk::BulkMeta { present: false, size: 0, disk: 0, mtime_ns: 0, mode: 0 } });
i += 1;
}
(names, spans)
}

pub(crate) fn run_sorted_files_once(root: &str, sub_rel: &str, entries: &[Str], kinds: &[FileKind], args: &[Str]) -> Result<(bool, bool, u64, Str), rt::OneOf3<Errno, Fault, heme_regex::Refused>> {
let opts: Options = argv_opts(args).map_err(rt::OneOf3::B)?;
let engine: Engine = Engine::new(&opts).map_err(rt::OneOf3::C)?;
let root_b = root.as_bytes();
let root_cstr: Bytes = make_cstr_bytes(root_b);
let root_dir: DirFd = open_dir_cstr(&root_cstr, true).map_err(rt::OneOf3::A)?;
let mut root_dir_scope = Scoped::new(root_dir, rt::DirFd::close_quiet);
let root_dir = &mut *root_dir_scope;
let sub_b = sub_rel.as_bytes();
let sub_path: Str = t_host_join(root, sub_rel);
let sub_cstr: Bytes = make_cstr_bytes(sub_path.as_bytes());
let rel_off: u32 = (root_b.len() as u64 + (if needs_path_sep_in(rt::path::host_flavor(), root_b) {
1
} else {
0
})) as u32;
let (names, spans) = make_files_reopen_batch(entries, kinds);
let mut slot: DirSlot = new_dir_slot(0, 0, 0, ROOT_DFS_HI);
slot.listed = true;
slot.plan = vec![PlanStep::Files(0)];
slot.batches = vec![None];
slot.batch_done = vec![false];
let init_st: WalkState = WalkState { dirs: vec![slot], dig_bank: heme_walk::DigBank::new(), work_heap: Vec::new(), frontier: vec![FrontierFrame { dir_id: 0, step_idx: 0 }], coalesce_out: Bytes::new(), spare_out: Bytes::new(), free_bufs: Vec::new(), coalesce_err: Vec::new(), in_flight_reserved: 64, pending_units: 1, buffered_bytes: 0, active_flush_bytes: 0, peak_buffered_bytes: 0, parked_waiters: 0, flushing: false, printed_any: false, totals: Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 }, matched: false, had_error: false, epipe: false, write_errno: 0, flushes_done: 0, heap_scan_queue: Vec::new() };
let cfg: WalkRunCfg = WalkRunCfg { color: false, sink_mode: SinkMode::Buffer, caps: ReorderCaps { soft_cap: 65536, hard_cap: 131072, flush_bytes: 65536 }, sub_batch_cap: 65536, unit_reserve: 64, max_free_bufs: 1 };
let run = SortedRun { shown_prefix: make_shown_prefix_bytes(root_b, RootPrefix::Keep), glob_prefix: Bytes::new(), opts: &opts, engine: &engine };
let pool: SortedPool = SortedPool { mutex: rt::Mutex::new(init_st), wake: rt::Channel::<()>::unbounded(), captured: rt::Mutex::new(Bytes::new()), cfg };
let mut worker: SortedWorker = SortedWorker { list: SortedListBufs { dent: Bytes::new(), names: Bytes::new(), spans: Vec::new() }, scratch: Bytes::new(), ctx: Ctx::new(0, 0), log: FragmentLog { rows: Bytes::new(), dir_rows: Bytes::new(), dirty: false } };
let ft: FileTask = FileTask { dir_id: 0, dfs_key: 0, step_idx: 0, batch_idx: 0, at: 0, names, spans, reserved: 64, deferred_huge: false };
let dref: SortedDirRef = SortedDirRef { rel: path_bytes(sub_b), cstr: sub_cstr, off: rel_off };
rt::tasks::scope(|scope_114__| {
let tok: CancelToken = rt::tasks::scope_token();
process_sorted_files(ft, Bytes::new(), &dref, root_dir, &run, &pool, &tok, &mut worker);
});
let SortedPool { mutex: wm, wake: wc, captured: cap, cfg: _c } = pool;
wc.close();
let _ = rt::Channel::into_vec(wc);
let mut cap_bytes: Bytes = rt::Mutex::into_inner(cap);
let mut final_st: WalkState = rt::Mutex::into_inner(wm);
drain_frontier_into_coalesce(&mut final_st, &opts, u64::MAX, cfg.max_free_bufs);
for msg in final_st.coalesce_err.iter() {
rt::sys::stdio::eprintln(msg);
}
rt::push_bytes(&mut cap_bytes, &final_st.coalesce_out);
let out_s: Str = rt::text::from_utf8_lossy(&cap_bytes);
Ok((final_st.matched, final_st.had_error, final_st.in_flight_reserved + final_st.pending_units, out_s))
}

#[test]
fn process_sorted_files_in_files_max_filesize_mode_reports_dir_reopen_failure_instead_of_emitting_unfiltered_paths() {
rt::testing::check(|| {
{
let _layer_118 = rt::tasks::deterministic();
let _layer_119 = rt::sys::SystemFs::provide();
let _layer_120 = rt::sys::stdio::Capture::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_c194")?;
let end_116__ = 'defer_116: {
let sub: Str = t_host_join(&root, "sub");
match rt::sys::fs::make_dir_all(&sub) { Ok(v) => v, Err(e) => break 'defer_116 Err(e.into()) };
match rt::sys::fs::write(&t_host_join(&sub, "small.txt"), &text("ok")) { Ok(v) => v, Err(e) => break 'defer_116 Err(e.into()) };
match rt::sys::fs::write(&t_host_join(&sub, "big.txt"), &text("0123456789abcdef")) { Ok(v) => v, Err(e) => break 'defer_116 Err(e.into()) };
// Positive control: readable subdir filters out big.txt (> 8 bytes) and keeps small.txt.
rt::sys::stdio::Capture::clear_stderr();
let (ok_m, ok_e, ok_rem, ok_out) = match run_sorted_files_once(&root, "sub", &[Str::lit("big.txt"), Str::lit("small.txt")], &[FileKind::File, FileKind::File], &[Str::lit("--files"), Str::lit("--max-filesize"), Str::lit("8"), Str::lit("--sort=path")]) { Ok(v) => v, Err(e) => break 'defer_116 Err(e.into()) };
assert!(ok_m && !ok_e && ok_rem == 0 && (match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_116 Err(e.into()) }) == "");
assert!(ok_out.contains("small.txt") && !ok_out.contains("big.txt"));
// Missing subdir (ENOENT, all OSes and root): sets had_error, records diagnostic, emits nothing.
rt::sys::stdio::Capture::clear_stderr();
let (miss_m, miss_e, miss_rem, miss_out) = match run_sorted_files_once(&root, "gone", &[Str::lit("big.txt")], &[FileKind::File], &[Str::lit("--files"), Str::lit("--max-filesize"), Str::lit("8"), Str::lit("--sort=path")]) { Ok(v) => v, Err(e) => break 'defer_116 Err(e.into()) };
let miss_err: Str = match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_116 Err(e.into()) };
assert!(!miss_m && miss_e && miss_rem == 0 && miss_out == "");
assert!(miss_err.contains("big.txt") && miss_err.contains("hgrep: "));
// --no-messages suppresses stderr while still failing closed with had_error=true and no stdout.
rt::sys::stdio::Capture::clear_stderr();
let (nm_m, nm_e, nm_rem, nm_out) = match run_sorted_files_once(&root, "gone", &[Str::lit("big.txt")], &[FileKind::File], &[Str::lit("--files"), Str::lit("--max-filesize"), Str::lit("8"), Str::lit("--sort=path"), Str::lit("--no-messages")]) { Ok(v) => v, Err(e) => break 'defer_116 Err(e.into()) };
assert!(!nm_m && nm_e && nm_rem == 0 && nm_out == "" && (match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_116 Err(e.into()) }) == "");
// Unreadable subdir (chmod 000 -> EACCES on POSIX non-root): restore mode via defer.
if rt::os::current_euid().unwrap_or(0) != 0 {
let sfd: Fd = match rt::os::open(&sub, rt::os::O_RDONLY, 0) { Ok(v) => v, Err(e) => break 'defer_116 Err(e.into()) };
let end_117__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_117: {
rt::Flow::Value({
match rt::os::fchmod(sfd.raw, 0) { Ok(v) => v, Err(e) => break 'defer_117 rt::Flow::Return(Err(e.into())) };
rt::sys::stdio::Capture::clear_stderr();
let (acc_m, acc_e, acc_rem, acc_out) = match run_sorted_files_once(&root, "sub", &[Str::lit("big.txt")], &[FileKind::File], &[Str::lit("--files"), Str::lit("--max-filesize"), Str::lit("8"), Str::lit("--sort=path")]) { Ok(v) => v, Err(e) => break 'defer_117 rt::Flow::Return(Err(e.into())) };
let acc_err: Str = match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_117 rt::Flow::Return(Err(e.into())) };
assert!(!acc_m && acc_e && acc_rem == 0 && acc_out == "");
assert!(acc_err.contains("big.txt") && acc_err.contains("hgrep: "));
})
};
{
let _ = rt::os::fchmod(sfd.raw, 493);
rt::os::close_quiet(sfd);
}
match end_117__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => break 'defer_116 v,
}
};
Ok(())
};
t_cleanup(&root);
end_116__
}
});
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PruneItemId {
pub(crate) is_dir: bool,
pub(crate) dir_id: u32,
pub(crate) step_idx: u32,
pub(crate) batch_idx: u32,
pub(crate) dfs_key: u64,
pub(crate) deferred_huge: bool,
}

pub(crate) fn prune_item_id(item: &WorkItem) -> PruneItemId {
match item {
WorkItem::Dir(dt) => PruneItemId { is_dir: true, dir_id: dt.dir_id, step_idx: 0, batch_idx: 0, dfs_key: dt.dfs_key, deferred_huge: false },
WorkItem::Files(ft) => PruneItemId { is_dir: false, dir_id: ft.dir_id, step_idx: ft.step_idx, batch_idx: ft.batch_idx, dfs_key: ft.dfs_key, deferred_huge: ft.deferred_huge },
}
}

pub(crate) fn prune_item_eq(a: PruneItemId, b: PruneItemId) -> bool {
a.is_dir == b.is_dir && a.dir_id == b.dir_id && a.step_idx == b.step_idx && a.batch_idx == b.batch_idx && a.dfs_key == b.dfs_key && a.deferred_huge == b.deferred_huge
}

pub(crate) fn make_prune_cfg(soft_cap: u64, hard_cap: u64, unit_reserve: u64) -> WalkRunCfg {
WalkRunCfg { color: false, sink_mode: SinkMode::Buffer, caps: ReorderCaps { soft_cap, hard_cap, flush_bytes: 16 }, sub_batch_cap: 16, unit_reserve, max_free_bufs: 4 }
}

pub(crate) fn make_prune_state(root_hi: u64) -> WalkState {
WalkState { dirs: vec![new_dir_slot(0, 0, 0, root_hi)], dig_bank: heme_walk::DigBank::new(), work_heap: Vec::new(), frontier: vec![FrontierFrame { dir_id: 0, step_idx: 0 }], coalesce_out: Bytes::new(), spare_out: Bytes::new(), free_bufs: Vec::new(), coalesce_err: Vec::new(), buffered_bytes: 0, in_flight_reserved: 0, active_flush_bytes: 0, peak_buffered_bytes: 0, pending_units: 0, parked_waiters: 0, flushing: false, printed_any: false, totals: Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 }, matched: false, had_error: false, epipe: false, write_errno: 0, flushes_done: 0, heap_scan_queue: Vec::new() }
}

pub(crate) fn make_prune_child_dir(order_pos: u32) -> PendingChildDir {
PendingChildDir { rel: Bytes::new(), path_cstr: Bytes::new(), rel_off: 0, order_pos }
}

pub(crate) fn make_prune_file_batch(order_pos: u32) -> FileBatch {
FileBatch { names: Bytes::new(), spans: Vec::new(), order_pos }
}

pub(crate) fn make_prune_dir_task(dir_id: u32, dfs_key: u64) -> WorkItem {
WorkItem::Dir(DirTask { dir_id, dfs_key, rel: Bytes::new(), path_cstr: Bytes::new(), rel_off: 0, dig_id: 0, inline_ok: false, depth: 0, ancestors: Vec::new() })
}

pub(crate) fn make_prune_file_task(dir_id: u32, dfs_key: u64, step_idx: u32, batch_idx: u32, deferred_huge: bool) -> WorkItem {
WorkItem::Files(FileTask { dir_id, dfs_key, step_idx, batch_idx, at: 0, names: Bytes::new(), spans: Vec::new(), reserved: 0, deferred_huge })
}

pub(crate) fn publish_prune_dir(st: &mut WalkState, dir_id: u32, depth: u32, subdirs: Vec<PendingChildDir>, batches: Vec<FileBatch>, total_steps: u32, consume_self: bool, opts: &Options) {
publish_dir_plan(st, dir_id, depth, Bytes::new(), Bytes::new(), 0, heme_walk::DirIgnore::root(false), Vec::new(), Vec::new(), subdirs, batches, total_steps, None, consume_self, opts, 4);
}

pub(crate) fn assert_prune_min_heap(st: &WalkState) {
let n: u64 = st.work_heap.len() as u64;
if n <= 1 {
return;
}
for i in 1u64..n {
let p: u64 = (i - 1) / 2;
let ki: u64 = match &st.work_heap[i as usize] {
WorkItem::Dir(d) => d.dfs_key,
WorkItem::Files(f) => f.dfs_key,
};
let kp: u64 = match &st.work_heap[p as usize] {
WorkItem::Dir(d) => d.dfs_key,
WorkItem::Files(f) => f.dfs_key,
};
assert!(kp <= ki);
}
}

pub(crate) fn oracle_is_exact(st: &WalkState, item: &WorkItem) -> bool {
if st.frontier.is_empty() {
return false;
}
let f: FrontierFrame = st.frontier[st.frontier.len() - 1];
let fd: u64 = f.dir_id as u64;
if fd >= st.dirs.len() as u64 {
return false;
}
match item {
WorkItem::Dir(dt) => if !st.dirs[fd as usize].listed {
dt.dir_id == f.dir_id
} else {
let step: u64 = f.step_idx as u64;
step < st.dirs[fd as usize].plan.len() as u64 && matches!(st.dirs[fd as usize].plan[step as usize], PlanStep::SubDir(child_dir_id) if child_dir_id == dt.dir_id)
},
WorkItem::Files(ft) => st.dirs[fd as usize].listed && ft.dir_id == f.dir_id && ft.step_idx == f.step_idx,
}
}

pub(crate) fn oracle_is_under(st: &WalkState, item: &WorkItem) -> bool {
if st.frontier.is_empty() {
return false;
}
let f: FrontierFrame = st.frontier[st.frontier.len() - 1];
let mut cur: u32 = match item {
WorkItem::Dir(dt) => dt.dir_id,
WorkItem::Files(ft) => ft.dir_id,
};
if cur == f.dir_id {
return match item {
WorkItem::Dir(_) => true,
WorkItem::Files(ft) => ft.step_idx >= f.step_idx,
};
}
let mut guard: u64 = st.dirs.len() as u64 + 1;
while cur != 0 && guard > 0 {
guard -= 1;
let idx: u64 = cur as u64;
if idx >= st.dirs.len() as u64 {
return false;
}
let p: u32 = st.dirs[idx as usize].parent_dir_id;
if p == f.dir_id {
return st.dirs[idx as usize].parent_step_idx >= f.step_idx;
}
cur = p;
}
false
}

pub(crate) fn oracle_is_deferred(st: &WalkState, item: &WorkItem, live: u64, soft_cap: u64) -> bool {
match item {
WorkItem::Files(ft) => ft.deferred_huge && live >= soft_cap && !is_exact_frontier_step(st, ft.dir_id, ft.step_idx),
WorkItem::Dir(_) => false,
}
}

pub(crate) fn oracle_find_admissible(st: &WalkState, cfg: WalkRunCfg) -> Option<(u64, bool)> {
let len: u64 = st.work_heap.len() as u64;
if len == 0 {
return None;
}
let live: u64 = live_reorder_bytes(st);
if live + st.in_flight_reserved < cfg.caps.soft_cap {
return Some((0, oracle_is_exact(st, &st.work_heap[0])));
}
if st.flushing && live >= cfg.caps.hard_cap {
return None;
}
if oracle_is_exact(st, &st.work_heap[0]) {
return Some((0, true));
}
let allow_under: bool = live + st.in_flight_reserved < cfg.caps.hard_cap;
let mut under_idx: Option<u64> = None;
let mut best_key: u64 = u64::MAX;
for i in 0u64..len {
if oracle_is_exact(st, &st.work_heap[i as usize]) {
return Some((i, true));
}
if allow_under && !oracle_is_deferred(st, &st.work_heap[i as usize], live, cfg.caps.soft_cap) && oracle_is_under(st, &st.work_heap[i as usize]) {
let k: u64 = match &st.work_heap[i as usize] {
WorkItem::Dir(d) => d.dfs_key,
WorkItem::Files(f) => f.dfs_key,
};
if matches!(under_idx, None) || k < best_key {
under_idx = Some(i);
best_key = k;
}
}
}
match under_idx {
Some(j) => Some((j, false)),
None => None,
}
}

pub(crate) fn oracle_wake_budget(st: &WalkState, cfg: WalkRunCfg, has_any: bool) -> u64 {
let qlen: u64 = st.work_heap.len() as u64;
if qlen == 0 || st.parked_waiters == 0 || !has_any {
return 0;
}
let used: u64 = live_reorder_bytes(st) + st.in_flight_reserved;
if used >= cfg.caps.hard_cap {
return 1;
}
let ceiling: u64 = if used >= cfg.caps.soft_cap {
cfg.caps.hard_cap
} else {
cfg.caps.soft_cap
};
let room: u64 = ceiling - used;
let by_mem: u64 = if cfg.unit_reserve > 0 {
(room / cfg.unit_reserve) + 1
} else {
qlen
};
let mut cap: u64 = if qlen < by_mem {
qlen
} else {
by_mem
};
if st.parked_waiters < cap {
cap = st.parked_waiters;
}
if cap == 0 {
1
} else {
cap
}
}

pub(crate) fn assert_admissible_parity(st: &mut WalkState, cfg: WalkRunCfg, do_pop: bool) -> Option<(PruneItemId, bool)> {
assert_prune_min_heap(st);
let want: Option<(u64, bool)> = oracle_find_admissible(st, cfg);
let prev_len: u64 = st.work_heap.len() as u64;
let prev_parked: u64 = st.parked_waiters;
let want_wake: u64 = oracle_wake_budget(st, cfg, matches!(want, Some(_)));
assert_eq!(admissible_wake_budget(st, cfg), want_wake);
assert!(st.work_heap.len() as u64 == prev_len && st.parked_waiters == prev_parked);
let got: Option<(u64, bool)> = find_admissible_index(st, cfg, false);
let same_idx: bool = match got {
Some(gp) => match want {
Some(wp) => {
let (gi, ge) = gp;
let (wi, we) = wp;
gi == wi && ge == we
},
None => false,
},
None => matches!(want, None),
};
assert!(same_idx);
if !do_pop {
return match want {
Some(wp) => {
let (wi, we) = wp;
Some((prune_item_id(&st.work_heap[wi as usize]), we))
},
None => None,
};
}
let prev_resv: u64 = st.in_flight_reserved;
match want {
Some(wp) => {
let (wi, we) = wp;
let want_id: PruneItemId = prune_item_id(&st.work_heap[wi as usize]);
match pop_work_item(st, cfg, PopCfg { cancelled: false, quiet: true }) {
PopOutcome::Work { item, .. } => {
let got_id: PruneItemId = prune_item_id(&item);
assert!(prune_item_eq(got_id, want_id));
let want_resv: u64 = if !want_id.is_dir && !we {
cfg.unit_reserve
} else {
0
};
assert_eq!(st.in_flight_reserved, prev_resv + want_resv);
assert_eq!(st.parked_waiters, prev_parked);
assert_eq!(st.work_heap.len() as u64, prev_len - 1);
Some((got_id, we))
},
_ => {
assert!(false);
None
},
}
},
None => {
match pop_work_item(st, cfg, PopCfg { cancelled: false, quiet: true }) {
PopOutcome::Wait => {
assert_eq!(st.in_flight_reserved, prev_resv);
assert_eq!(st.parked_waiters, prev_parked + 1);
assert_eq!(st.work_heap.len() as u64, prev_len);
},
_ => { assert!(false); },
}
None
},
}
}

pub(crate) fn assert_pop_some(res: Option<(PruneItemId, bool)>, is_dir: bool, dir_id: u32, step_idx: u32, batch_idx: u32, is_exact: bool) {
match res {
Some(pair) => {
let (id, exact) = pair;
assert!(id.is_dir == is_dir && id.dir_id == dir_id && id.step_idx == step_idx && id.batch_idx == batch_idx && exact == is_exact);
},
None => { assert!(false); },
}
}

#[test]
fn reorder_sink_heap_pruned_admission_and_wake_budget_match_linear_scan_oracle() {
rt::testing::check(|| {
let mut opts: Options = Options::new();
opts.sort_mode = SortMode::Path;
let cfg: WalkRunCfg = make_prune_cfg(100, 200, 10);
// (a) Wide tree with 1,200 sibling directories after the active frontier.
let mut wide: WalkState = make_prune_state(ROOT_DFS_HI);
let mut wide_subs: Vec<PendingChildDir> = Vec::with_capacity(1201);
for i in 0u32..1201 {
wide_subs.push(make_prune_child_dir(i));
}
publish_prune_dir(&mut wide, 0, 0, wide_subs, Vec::new(), 1201, false, &opts);
wide.parked_waiters = 4;
assert_pop_some(assert_admissible_parity(&mut wide, cfg, true), true, 1, 0, 0, true);
assert_eq!(wide.work_heap.len() as u64, 1200);
wide.frontier = vec![FrontierFrame { dir_id: 0, step_idx: 1 }, FrontierFrame { dir_id: 1, step_idx: 0 }];
wide.buffered_bytes = 100;
assert!(matches!(assert_admissible_parity(&mut wide, cfg, true), None));
publish_prune_dir(&mut wide, 1, 1, Vec::new(), vec![make_prune_file_batch(0), make_prune_file_batch(1)], 2, true, &opts);
assert_pop_some(assert_admissible_parity(&mut wide, cfg, true), false, 1, 0, 0, true);
wide.buffered_bytes = 200;
assert!(matches!(assert_admissible_parity(&mut wide, cfg, false), None));
wide.buffered_bytes = 100;
assert_pop_some(assert_admissible_parity(&mut wide, cfg, true), false, 1, 1, 1, false);
assert!(matches!(assert_admissible_parity(&mut wide, cfg, true), None));
// (a2) Wide root frontier mid-plan and earlier-step subtree exclusion (`parent_step_idx < f.step_idx`).
let mut mid: WalkState = make_prune_state(ROOT_DFS_HI);
let mut mid_batches: Vec<FileBatch> = Vec::with_capacity(1200);
for i in 0u32..1200 {
mid_batches.push(make_prune_file_batch(i));
}
publish_prune_dir(&mut mid, 0, 0, Vec::new(), mid_batches, 1200, false, &opts);
mid.frontier = vec![FrontierFrame { dir_id: 0, step_idx: 600 }];
mid.buffered_bytes = 100;
mid.parked_waiters = 3;
assert_pop_some(assert_admissible_parity(&mut mid, cfg, true), false, 0, 600, 600, true);
mid.buffered_bytes = 200;
assert!(matches!(assert_admissible_parity(&mut mid, cfg, false), None));
mid.buffered_bytes = 100;
assert_pop_some(assert_admissible_parity(&mut mid, cfg, true), false, 0, 601, 601, false);
let mut sib: WalkState = make_prune_state(ROOT_DFS_HI);
publish_prune_dir(&mut sib, 0, 0, vec![make_prune_child_dir(0), make_prune_child_dir(1), make_prune_child_dir(2)], Vec::new(), 3, false, &opts);
publish_prune_dir(&mut sib, 1, 1, Vec::new(), vec![make_prune_file_batch(0)], 1, false, &opts);
sib.frontier = vec![FrontierFrame { dir_id: 0, step_idx: 1 }];
sib.buffered_bytes = 100;
sib.parked_waiters = 2;
assert_pop_some(assert_admissible_parity(&mut sib, cfg, true), true, 2, 0, 0, true);
assert_pop_some(assert_admissible_parity(&mut sib, cfg, true), true, 3, 0, 0, false);
assert!(matches!(assert_admissible_parity(&mut sib, cfg, true), None));
// (b) Deep tree where `stride == 0` under a narrow root (`[0, 16]`) and degenerate `[0, 0]`.
let mut deep: WalkState = make_prune_state(16);
for d in 0u32..40 {
publish_prune_dir(&mut deep, d, d, vec![make_prune_child_dir(0)], vec![make_prune_file_batch(1)], 2, false, &opts);
}
publish_prune_dir(&mut deep, 40, 40, Vec::new(), vec![make_prune_file_batch(0), make_prune_file_batch(1)], 2, false, &opts);
deep.work_heap.clear();
for d in 30u32..40 {
work_heap_push(&mut deep.work_heap, make_prune_file_task(d, 0, 1, 0, false));
}
work_heap_push(&mut deep.work_heap, make_prune_file_task(40, 0, 1, 1, false));
work_heap_push(&mut deep.work_heap, make_prune_file_task(40, 0, 0, 0, false));
work_heap_push(&mut deep.work_heap, make_prune_file_task(1, 1, 1, 0, false));
work_heap_push(&mut deep.work_heap, make_prune_file_task(0, 5, 1, 0, false));
deep.frontier = vec![FrontierFrame { dir_id: 40, step_idx: 0 }];
deep.pending_units = 200;
deep.parked_waiters = 4;
deep.buffered_bytes = 200;
assert_pop_some(assert_admissible_parity(&mut deep, cfg, false), false, 40, 0, 0, true);
deep.buffered_bytes = 100;
assert_pop_some(assert_admissible_parity(&mut deep, cfg, true), false, 40, 0, 0, true);
deep.buffered_bytes = 200;
assert!(matches!(assert_admissible_parity(&mut deep, cfg, false), None));
deep.buffered_bytes = 100;
assert_pop_some(assert_admissible_parity(&mut deep, cfg, true), false, 40, 1, 1, false);
assert!(matches!(assert_admissible_parity(&mut deep, cfg, true), None));
let mut zero: WalkState = make_prune_state(0);
publish_prune_dir(&mut zero, 0, 0, vec![make_prune_child_dir(0)], vec![make_prune_file_batch(1)], 2, false, &opts);
publish_prune_dir(&mut zero, 1, 1, Vec::new(), vec![make_prune_file_batch(0), make_prune_file_batch(1)], 2, false, &opts);
zero.work_heap.clear();
work_heap_push(&mut zero.work_heap, make_prune_file_task(0, 0, 1, 0, false));
work_heap_push(&mut zero.work_heap, make_prune_file_task(1, 0, 1, 1, false));
work_heap_push(&mut zero.work_heap, make_prune_file_task(1, 0, 0, 0, false));
zero.frontier = vec![FrontierFrame { dir_id: 1, step_idx: 0 }];
zero.pending_units = 10;
zero.parked_waiters = 2;
zero.buffered_bytes = 100;
assert_pop_some(assert_admissible_parity(&mut zero, cfg, true), false, 1, 0, 0, true);
assert_pop_some(assert_admissible_parity(&mut zero, cfg, true), false, 1, 1, 1, false);
assert!(matches!(assert_admissible_parity(&mut zero, cfg, true), None));
// (c) Tied `dfs_key` values: duplicate exact items (`i = 2` vs `i = 3`) and earliest-index under-frontier tie-break.
let mut dup: WalkState = make_prune_state(0);
let mut dup_batches: Vec<FileBatch> = Vec::new();
for i in 0u32..4 {
dup_batches.push(make_prune_file_batch(i));
}
publish_prune_dir(&mut dup, 0, 0, Vec::new(), dup_batches, 4, false, &opts);
dup.work_heap.clear();
work_heap_push(&mut dup.work_heap, make_prune_file_task(0, 0, 1, 1, false));
work_heap_push(&mut dup.work_heap, make_prune_file_task(0, 0, 2, 2, false));
work_heap_push(&mut dup.work_heap, make_prune_file_task(0, 0, 0, 0, false));
work_heap_push(&mut dup.work_heap, make_prune_file_task(0, 0, 0, 9, false));
dup.frontier = vec![FrontierFrame { dir_id: 0, step_idx: 0 }];
dup.pending_units = 10;
dup.parked_waiters = 2;
dup.buffered_bytes = 100;
assert_pop_some(assert_admissible_parity(&mut dup, cfg, true), false, 0, 0, 0, true);
let mut tied: WalkState = make_prune_state(1000);
let mut tied_batches: Vec<FileBatch> = Vec::new();
for i in 0u32..9 {
tied_batches.push(make_prune_file_batch(i));
}
publish_prune_dir(&mut tied, 0, 0, Vec::new(), tied_batches, 9, false, &opts);
tied.work_heap.clear();
work_heap_push(&mut tied.work_heap, make_prune_file_task(0, 100, 1, 1, true));
work_heap_push(&mut tied.work_heap, make_prune_file_task(0, 300, 3, 30, false));
work_heap_push(&mut tied.work_heap, make_prune_file_task(0, 200, 2, 20, false));
work_heap_push(&mut tied.work_heap, make_prune_file_task(0, 300, 3, 31, false));
work_heap_push(&mut tied.work_heap, make_prune_file_task(0, 300, 3, 32, false));
work_heap_push(&mut tied.work_heap, make_prune_file_task(0, 200, 2, 21, false));
tied.frontier = vec![FrontierFrame { dir_id: 0, step_idx: 0 }];
tied.pending_units = 10;
tied.parked_waiters = 3;
tied.buffered_bytes = 100;
assert_pop_some(assert_admissible_parity(&mut tied, cfg, true), false, 0, 2, 20, false);
assert_pop_some(assert_admissible_parity(&mut tied, cfg, true), false, 0, 2, 21, false);
let _ = assert_admissible_parity(&mut tied, cfg, true);
// (d) `deferred_huge`: descend past blocked `i = 2` to unblocked `i = 5`, allow when `live < soft_cap`, and allow exact.
let mut def_st: WalkState = make_prune_state(1000);
let mut def_batches: Vec<FileBatch> = Vec::new();
for i in 0u32..9 {
def_batches.push(make_prune_file_batch(i));
}
publish_prune_dir(&mut def_st, 0, 0, Vec::new(), def_batches, 9, false, &opts);
def_st.work_heap.clear();
work_heap_push(&mut def_st.work_heap, make_prune_file_task(0, 100, 1, 1, true));
work_heap_push(&mut def_st.work_heap, make_prune_file_task(0, 300, 3, 3, false));
work_heap_push(&mut def_st.work_heap, make_prune_file_task(0, 200, 2, 2, true));
work_heap_push(&mut def_st.work_heap, make_prune_file_task(0, 300, 3, 4, false));
work_heap_push(&mut def_st.work_heap, make_prune_file_task(0, 300, 3, 5, false));
work_heap_push(&mut def_st.work_heap, make_prune_file_task(0, 200, 2, 6, false));
def_st.frontier = vec![FrontierFrame { dir_id: 0, step_idx: 0 }];
def_st.pending_units = 10;
def_st.parked_waiters = 3;
def_st.buffered_bytes = 100;
assert_pop_some(assert_admissible_parity(&mut def_st, cfg, true), false, 0, 2, 6, false);
def_st.buffered_bytes = 50;
def_st.in_flight_reserved = 60;
assert_pop_some(assert_admissible_parity(&mut def_st, cfg, true), false, 0, 1, 1, false);
work_heap_push(&mut def_st.work_heap, make_prune_file_task(0, 0, 0, 0, true));
def_st.buffered_bytes = 250;
def_st.in_flight_reserved = 0;
assert_pop_some(assert_admissible_parity(&mut def_st, cfg, true), false, 0, 0, 0, true);
// (e) `allow_under == false`, `flushing`, unlisted frontier, sibling at exact `f_hi` with `stride == 0`, empty frontier, and zero waiters.
let mut edge: WalkState = make_prune_state(10);
publish_prune_dir(&mut edge, 0, 0, vec![make_prune_child_dir(0), make_prune_child_dir(1)], Vec::new(), 2, false, &opts);
publish_prune_dir(&mut edge, 2, 1, Vec::new(), vec![make_prune_file_batch(0), make_prune_file_batch(1), make_prune_file_batch(2)], 3, false, &opts);
edge.parked_waiters = 2;
assert_pop_some(assert_admissible_parity(&mut edge, cfg, true), true, 1, 0, 0, true);
edge.frontier = vec![FrontierFrame { dir_id: 0, step_idx: 1 }, FrontierFrame { dir_id: 1, step_idx: 0 }];
edge.buffered_bytes = 100;
assert!(matches!(assert_admissible_parity(&mut edge, cfg, false), None));
work_heap_push(&mut edge.work_heap, make_prune_dir_task(1, 0));
edge.buffered_bytes = 150;
edge.in_flight_reserved = 60;
edge.flushing = true;
assert_pop_some(assert_admissible_parity(&mut edge, cfg, false), true, 1, 0, 0, true);
edge.buffered_bytes = 200;
edge.in_flight_reserved = 0;
assert!(matches!(assert_admissible_parity(&mut edge, cfg, false), None));
edge.flushing = false;
assert_pop_some(assert_admissible_parity(&mut edge, cfg, false), true, 1, 0, 0, true);
edge.parked_waiters = 0;
assert_pop_some(assert_admissible_parity(&mut edge, cfg, false), true, 1, 0, 0, true);
edge.parked_waiters = 2;
edge.frontier = vec![FrontierFrame { dir_id: 0, step_idx: 1 }];
assert_pop_some(assert_admissible_parity(&mut edge, cfg, false), true, 2, 0, 0, true);
edge.frontier = Vec::new();
edge.buffered_bytes = 0;
assert_pop_some(assert_admissible_parity(&mut edge, cfg, false), true, 1, 0, 0, false);
edge.buffered_bytes = 100;
assert!(matches!(assert_admissible_parity(&mut edge, cfg, false), None));
Ok(())
});
}

pub(crate) fn unwrap_walk_done(step: WalkFileStep) -> Result<FileHit, i32> {
match step {
WalkFileStep::Done(res) => res,
WalkFileStep::Huge { fd, .. } => {
rt::os::close_quiet(fd);
Err(libc::EINVAL)
},
}
}

pub(crate) fn assert_par_step_matches_seq(dir: &DirFd, name: &str, shown_str: &str, args: &Vec<Str>, trust_short: bool) -> Result<(FileHit, Str), Malformed> {
let opts: Options = match argv_opts(args) { Ok(v) => v, Err(_) => {
assert!(false);
return Ok((no_hit(), Str::new()));
}, };
let engine: Engine = match Engine::new(&opts) { Ok(v) => v, Err(_) => {
assert!(false);
return Ok((no_hit(), Str::new()));
}, };
let shape: Shape = file_shape(&opts);
let fcfg: WalkFileCfg = WalkFileCfg { color: false, shape, early_64k: is_early_stream(&opts, shape), sink_mode: SinkMode::Buffer, expect_reg: false, trust_short: false, allow_mmap: false };
assert!(!opts.search_zip && !opts.null_data && !fcfg.early_64k && is_direct_human(&opts, fcfg.color, fcfg.shape));
let mut names: Bytes = Bytes::with_capacity(name.len() + 1);
rt::push_bytes(&mut names, name.as_bytes());
rt::push_byte(&mut names, 0);
let mut shown_buf: Bytes = Bytes::with_capacity(shown_str.len());
rt::push_bytes(&mut shown_buf, shown_str.as_bytes());
let mut p_scratch: Bytes = Bytes::new();
let mut p_out: Bytes = Bytes::new();
let mut p_ctx: Ctx = Ctx::new(0, 0);
let mut p_log: FragmentLog = FragmentLog { rows: Bytes::new(), dir_rows: Bytes::new(), dirty: false };
let p_res: Result<FileHit, i32> = unwrap_walk_done(par_walked_step(dir, &names, 0, name.len() as u64, &mut shown_buf, &opts, &engine, fcfg, trust_short, b"", &mut p_scratch, &mut p_out, &mut p_ctx, &mut p_log));
let mut s_scratch: Bytes = Bytes::new();
let mut s_out: Bytes = Bytes::new();
let mut s_ctx: Ctx = Ctx::new(0, 0);
let mut s_log: FragmentLog = FragmentLog { rows: Bytes::new(), dir_rows: Bytes::new(), dirty: false };
let s_res: Result<FileHit, i32> = unwrap_walk_done(search_walked_in_dir(dir, &names, 0, name.len() as u64, &shown_buf, &opts, &engine, fcfg, b"", &mut s_scratch, &mut s_out, &mut s_ctx, &mut s_log));
match (p_res, s_res) {
(Ok(ph), Ok(sh)) => {
assert!(ph.matched == sh.matched);
assert_eq!(ph.matched_lines, sh.matched_lines);
assert_eq!(ph.matches, sh.matches);
assert_eq!(ph.searched, sh.searched);
assert!(&p_out == &s_out);
Ok((ph, bytes_to_str(&p_out)?))
},
_ => {
assert!(false);
Ok((no_hit(), Str::new()))
},
}
}

#[test]
fn par_walked_step_matches_search_walked_in_dir_on_all_binary_layouts() {
rt::testing::check(|| {
{
let _layer_135 = rt::tasks::deterministic();
let _layer_136 = rt::sys::SystemFs::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_par_bin")?;
let end_131__ = 'defer_131: {
// 1. NUL on line 1 (line_begin == 0): skipped outright even when needle sits on that line.
match rt::sys::fs::write(&rt::path::join(&root, "line1.bin"), &b"foo\x00bar\n".to_vec()) { Ok(v) => v, Err(e) => break 'defer_131 Err(e.into()) };
// 2. Matching line ending inside the 3-byte BOM_PEEK: emits match + stopped-after-match notice.
match rt::sys::fs::write(&rt::path::join(&root, "pre_hit.bin"), &b"fo\n\x00bar\n".to_vec()) { Ok(v) => v, Err(e) => break 'defer_131 Err(e.into()) };
// 3. Complete non-matching line before NUL, needle only after NUL.
match rt::sys::fs::write(&rt::path::join(&root, "pre_miss.bin"), &b"zzz\n\x00foo\n".to_vec()) { Ok(v) => v, Err(e) => break 'defer_131 Err(e.into()) };
// 4. NUL in the first READ_BLOCK with no line inside BOM_PEEK: skipped outright without reopening.
let mut mid: Vec<u8> = Vec::with_capacity(9200);
mid.extend_from_slice(b"foo\n");
for _i in 0u64..9000 {
mid.push(b'x');
}
mid.push(0);
match rt::sys::fs::write(&rt::path::join(&root, "mid.bin"), &mid) { Ok(v) => v, Err(e) => break 'defer_131 Err(e.into()) };
// 5. NUL >= READ_BLOCK: streams 64 KiB block and reports match before NUL.
let mut late: Vec<u8> = Vec::with_capacity(70100);
late.extend_from_slice(b"foo\n");
for _i in 0u64..70000 {
late.push(b'x');
}
late.push(b'\n');
late.push(0);
match rt::sys::fs::write(&rt::path::join(&root, "late.bin"), &late) { Ok(v) => v, Err(e) => break 'defer_131 Err(e.into()) };
let dir: DirFd = match rt::DirFd::open_dir_bytes(root.as_bytes()) { Ok(v) => v, Err(e) => break 'defer_131 Err(e.into()) };
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
let flags: [bool; 2] = [false, true];
for fi in 0u64..2 {
let ts: bool = flags[fi as usize];
let (h1, o1) = match assert_par_step_matches_seq(dir, "line1.bin", "line1.bin", &vec![Str::lit("--no-line-number"), Str::lit("foo")], ts) { Ok(v) => v, Err(e) => break 'defer_131 Err(e.into()) };
assert!(!h1.matched && o1.is_empty());
let (h2, o2) = match assert_par_step_matches_seq(dir, "pre_hit.bin", "pre_hit.bin", &vec![Str::lit("--no-line-number"), Str::lit("fo")], ts) { Ok(v) => v, Err(e) => break 'defer_131 Err(e.into()) };
assert!(h2.matched && o2.contains("fo") && o2.contains("binary"));
let (h3, o3) = match assert_par_step_matches_seq(dir, "pre_miss.bin", "pre_miss.bin", &vec![Str::lit("--no-line-number"), Str::lit("foo")], ts) { Ok(v) => v, Err(e) => break 'defer_131 Err(e.into()) };
assert!(!h3.matched && o3.is_empty());
let (h4, o4) = match assert_par_step_matches_seq(dir, "mid.bin", "mid.bin", &vec![Str::lit("--no-line-number"), Str::lit("foo")], ts) { Ok(v) => v, Err(e) => break 'defer_131 Err(e.into()) };
assert!(!h4.matched && o4.is_empty());
let (h5, o5) = match assert_par_step_matches_seq(dir, "late.bin", "late.bin", &vec![Str::lit("--no-line-number"), Str::lit("foo")], ts) { Ok(v) => v, Err(e) => break 'defer_131 Err(e.into()) };
assert!(h5.matched && o5.contains("foo"));
// `--binary` searches past NUL and reports `binary file matches`.
let (hb1, ob1) = match assert_par_step_matches_seq(dir, "line1.bin", "line1.bin", &vec![Str::lit("--binary"), Str::lit("--no-line-number"), Str::lit("foo")], ts) { Ok(v) => v, Err(e) => break 'defer_131 Err(e.into()) };
assert!(hb1.matched && ob1.contains("binary"));
let (hb3, ob3) = match assert_par_step_matches_seq(dir, "pre_miss.bin", "pre_miss.bin", &vec![Str::lit("--binary"), Str::lit("--no-line-number"), Str::lit("foo")], ts) { Ok(v) => v, Err(e) => break 'defer_131 Err(e.into()) };
assert!(hb3.matched && ob3.contains("binary"));
// `-v` stays aligned with `search_walked_in_dir`.
let _ = match assert_par_step_matches_seq(dir, "line1.bin", "line1.bin", &vec![Str::lit("-v"), Str::lit("--no-line-number"), Str::lit("foo")], ts) { Ok(v) => v, Err(e) => break 'defer_131 Err(e.into()) };
let _ = match assert_par_step_matches_seq(dir, "pre_miss.bin", "pre_miss.bin", &vec![Str::lit("-v"), Str::lit("--no-line-number"), Str::lit("foo")], ts) { Ok(v) => v, Err(e) => break 'defer_131 Err(e.into()) };
}
Ok(())
};
t_cleanup(&root);
end_131__
}
});
}

pub(crate) fn run_stream_huge_zero(carry_bytes: &[u8], args: &Vec<Str>, sub_batch_cap: u64, cancel_before: bool) -> Result<(bool, u64, Str, Str), rt::OneOf3<Errno, Fault, heme_regex::Refused>> {
let opts: Options = argv_opts(args).map_err(rt::OneOf3::B)?;
let engine: Engine = Engine::new(&opts).map_err(rt::OneOf3::C)?;
let run = SortedRun { shown_prefix: Bytes::new(), glob_prefix: Bytes::new(), opts: &opts, engine: &engine };
let cfg: WalkRunCfg = WalkRunCfg { color: false, sink_mode: SinkMode::Buffer, caps: ReorderCaps { soft_cap: 65536, hard_cap: 131072, flush_bytes: 65536 }, sub_batch_cap, unit_reserve: 64, max_free_bufs: 1 };
let mut slot: DirSlot = new_dir_slot(0, 0, 0, ROOT_DFS_HI);
slot.listed = true;
slot.plan = vec![PlanStep::Files(0)];
slot.batches = vec![None];
slot.batch_done = vec![false];
let init_st: WalkState = WalkState { dirs: vec![slot], dig_bank: heme_walk::DigBank::new(), work_heap: Vec::new(), frontier: vec![FrontierFrame { dir_id: 0, step_idx: 0 }], coalesce_out: Bytes::new(), spare_out: Bytes::new(), free_bufs: Vec::new(), coalesce_err: Vec::new(), in_flight_reserved: 64, pending_units: 1, buffered_bytes: 0, active_flush_bytes: 0, peak_buffered_bytes: 0, parked_waiters: 0, flushing: false, printed_any: false, totals: Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 }, matched: false, had_error: false, epipe: false, write_errno: 0, flushes_done: 0, heap_scan_queue: Vec::new() };
let fd: Fd = rt::os::open("/dev/null", rt::os::O_RDONLY, 0).map_err(rt::OneOf3::A)?;
let pool: SortedPool = SortedPool { mutex: rt::Mutex::new(init_st), wake: rt::Channel::<()>::unbounded(), captured: rt::Mutex::new(Bytes::new()), cfg };
let mut scratch: Bytes = Bytes::new();
rt::push_bytes(&mut scratch, carry_bytes);
let mut w: SortedWorker = SortedWorker { list: SortedListBufs { dent: Bytes::new(), names: Bytes::new(), spans: Vec::new() }, scratch, ctx: Ctx::new(0, 0), log: FragmentLog { rows: Bytes::new(), dir_rows: Bytes::new(), dirty: false } };
let mut out: Bytes = Bytes::new();
let mut prog: SortedStreamProg = SortedStreamProg { first_seen: false, starts_sep: false };
let mut matched: bool = false;
let mut out_len: u64 = 0;
let mut out_s: Str = Str::new();
let mut err_code: i32 = 0;
rt::tasks::scope(|scope_137__| {
let tok: CancelToken = rt::tasks::scope_token();
if cancel_before {
tok.cancel();
}
let res: Result<FileHit, i32> = match 'try_138: {
Ok(Ok(match stream_walked_huge_sorted(b"zero", SortedHugeJob { fd, size: 0, dir_id: 0, batch_idx: 0 }, &run, &pool, &tok, &mut w, &mut out, &mut prog, false) { Ok(v) => v, Err(e) => break 'try_138 Err(e) }))
} { Ok(v) => v, Err(rt::OneOf2::A(Errno { code })) => Err(code), Err(rt::OneOf2::B(NotFound {  })) => Err(libc::EINVAL), };
match res {
Ok(hit) => {
matched = hit.matched;
out_len = out.len() as u64;
out_s = rt::text::from_utf8_lossy(&out);
},
Err(code) => {
err_code = code;
},
}
});
let SortedPool { mutex: wm, wake: wc, captured: cap, cfg: _c } = pool;
wc.close();
let _ = rt::Channel::into_vec(wc);
let mut cap_bytes: Bytes = rt::Mutex::into_inner(cap);
let mut final_st: WalkState = rt::Mutex::into_inner(wm);
drain_frontier_into_coalesce(&mut final_st, &opts, u64::MAX, cfg.max_free_bufs);
for msg in final_st.coalesce_err.iter() {
rt::sys::stdio::eprintln(msg);
}
rt::push_bytes(&mut cap_bytes, &final_st.coalesce_out);
let pub_s: Str = rt::text::from_utf8_lossy(&cap_bytes);
assert_eq!(err_code, 0);
Ok((matched, out_len, out_s, pub_s))
}

pub(crate) fn par_spawn_fifo_writer(root: &str, fifo_name: &str, src_name: &str) -> Result<(), IoError> {
let fifo: Str = rt::path::join(root, fifo_name);
let src: Str = rt::path::join(root, src_name);
let mut mk: Command = rt::sys::command("/usr/bin/env");
rt::sys::arg(&mut mk, "sh");
rt::sys::arg(&mut mk, "-c");
rt::sys::arg(&mut mk, &rt::text(&[&"mkfifo '", &fifo, &"' && ( ( cat '", &src, &"' > '", &fifo, &"' ) </dev/null >/dev/null 2>&1 & )"]));
let out: Output = rt::sys::process::run_status(&mk)?;
assert!(matches!(out.status, Exit::Code(0)));
Ok(())
}

pub(crate) fn run_try_inline_batch_once(root: &str, fifo_name: &str, reg_name: &str, kinds: &[FileKind], args: &Vec<Str>, sub_batch_cap: u64) -> Result<InlineBatch, rt::OneOf3<Errno, Fault, heme_regex::Refused>> {
let opts: Options = argv_opts(args).map_err(rt::OneOf3::B)?;
let engine: Engine = Engine::new(&opts).map_err(rt::OneOf3::C)?;
let root_dir: DirFd = rt::DirFd::open_dir_bytes(root.as_bytes()).map_err(rt::OneOf3::A)?;
let mut root_dir_scope = Scoped::new(root_dir, rt::DirFd::close_quiet);
let root_dir = &mut *root_dir_scope;
let (names, spans) = make_files_reopen_batch(&[rt::owned(&fifo_name), rt::owned(&reg_name)], kinds);
let fb: FileBatch = FileBatch { names, spans, order_pos: 0 };
let init_st: WalkState = WalkState { dirs: Vec::new(), dig_bank: heme_walk::DigBank::new(), work_heap: Vec::new(), frontier: Vec::new(), coalesce_out: Bytes::new(), spare_out: Bytes::new(), free_bufs: Vec::new(), coalesce_err: Vec::new(), buffered_bytes: 0, in_flight_reserved: 0, active_flush_bytes: 0, peak_buffered_bytes: 0, pending_units: 0, parked_waiters: 0, flushing: false, printed_any: false, totals: Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 }, matched: false, had_error: false, epipe: false, write_errno: 0, flushes_done: 0, heap_scan_queue: Vec::new() };
let cfg: WalkRunCfg = WalkRunCfg { color: false, sink_mode: SinkMode::Buffer, caps: ReorderCaps { soft_cap: 65536, hard_cap: 131072, flush_bytes: 65536 }, sub_batch_cap, unit_reserve: 64, max_free_bufs: 1 };
let run = SortedRun { shown_prefix: Bytes::new(), glob_prefix: Bytes::new(), opts: &opts, engine: &engine };
let pool: SortedPool = SortedPool { mutex: rt::Mutex::new(init_st), wake: rt::Channel::<()>::unbounded(), captured: rt::Mutex::new(Bytes::new()), cfg };
let mut worker: SortedWorker = SortedWorker { list: SortedListBufs { dent: Bytes::new(), names: Bytes::new(), spans: Vec::new() }, scratch: Bytes::new(), ctx: Ctx::new(0, 0), log: FragmentLog { rows: Bytes::new(), dir_rows: Bytes::new(), dirty: false } };
let mut result: InlineBatch = InlineBatch::Bail;
rt::tasks::scope(|scope_140__| {
let tok: CancelToken = rt::tasks::scope_token();
result = try_inline_batch(root_dir, b"", &fb, Bytes::new(), &run, &pool, &tok, &mut worker);
});
let SortedPool { mutex: wm, wake: wc, captured: cap, cfg: _c } = pool;
wc.close();
let _ = rt::Channel::into_vec(wc);
let _ = rt::Mutex::into_inner(wm);
let _ = rt::Mutex::into_inner(cap);
Ok(result)
}

#[test]
fn par_walked_step_inlines_load_hugebom_for_a_utf_16le_bom_regular_file() {
rt::testing::check(|| {
{
let _layer_144 = rt::tasks::deterministic();
let _layer_145 = rt::sys::SystemFs::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_par_hugebom")?;
let end_141__ = 'defer_141: {
let mut raw: Bytes = Bytes::with_capacity(620_000);
rt::push_byte(&mut raw, 0xFF);
rt::push_byte(&mut raw, 0xFE);
let mut i: u64 = 0;
while i < 300_000 {
rt::push_byte(&mut raw, b'x');
rt::push_byte(&mut raw, 0);
if i % 63 == 62 {
rt::push_byte(&mut raw, b'\n');
rt::push_byte(&mut raw, 0);
}
i = i + 1;
}
rt::push_byte(&mut raw, b'\n');
rt::push_byte(&mut raw, 0);
rt::push_bytes(&mut raw, b"f\x00o\x00o\x00\n\x00");
match rt::sys::fs::write(&rt::path::join(&root, "bom16.txt"), &raw) { Ok(v) => v, Err(e) => break 'defer_141 Err(e.into()) };
let dir: DirFd = match rt::DirFd::open_dir_bytes(root.as_bytes()) { Ok(v) => v, Err(e) => break 'defer_141 Err(e.into()) };
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
let flags: [bool; 2] = [false, true];
for fi in 0u64..2 {
let ts: bool = flags[fi as usize];
let (hit, out) = match assert_par_step_matches_seq(dir, "bom16.txt", "bom16.txt", &vec![Str::lit("--no-line-number"), Str::lit("foo")], ts) { Ok(v) => v, Err(e) => break 'defer_141 Err(e.into()) };
assert!(hit.matched && out.contains("foo"));
}
Ok(())
};
t_cleanup(&root);
end_141__
}
});
}

#[test]
fn stream_walked_huge_sorted_handles_size_0_pre_read_raw_prefixes_with_binary_and_encoding_parity() {
rt::testing::check(|| {
{
let _layer_146 = rt::tasks::deterministic();
let _layer_147 = rt::sys::SystemStdio::provide();

let (m1, l1, o1, _p1) = run_stream_huge_zero(b"foo\x00bar\n", &vec![Str::lit("--no-line-number"), Str::lit("foo")], 1_048_576, false)?;
assert!(!m1 && l1 == 0 && o1 == "");
let (m2, _l2, o2, _p2) = run_stream_huge_zero(b"fo\n\x00bar\n", &vec![Str::lit("--no-line-number"), Str::lit("fo")], 1_048_576, false)?;
assert!(m2 && o2.contains("fo") && o2.contains("binary") && !o2.contains("bar"));
let u16_foo: &[u8] = &[0xFF, 0xFE, 0x66, 0, 0x6F, 0, 0x6F, 0, 0x0A, 0];
let (m3, _l3, o3, _p3) = run_stream_huge_zero(u16_foo, &vec![Str::lit("--no-line-number"), Str::lit("foo")], 1_048_576, false)?;
assert!(m3 && o3.contains("foo"));
let u16_multi: &[u8] = &[0xFF, 0xFE, 0x66, 0, 0x6F, 0, 0x6F, 0, 0x0A, 0, 0x62, 0, 0x61, 0, 0x72, 0, 0x0A, 0];
let (m4, _l4, o4, _p4) = run_stream_huge_zero(u16_multi, &vec![Str::lit("-U"), Str::lit("--no-line-number"), Str::lit("foo\nbar")], 1_048_576, false)?;
assert!(m4 && o4.contains("foo") && o4.contains("bar"));
Ok(())
}
});
}

#[test]
fn try_inline_batch_and_search_sorted_batch_never_close_and_requeue_size_0_fifos() {
rt::testing::check(|| {
{
let _layer_151 = rt::tasks::deterministic();
let _layer_152 = rt::sys::SystemFs::provide();
let _layer_153 = rt::sys::SystemProcess::provide();
let _layer_154 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_fifo_sorted")?;
let end_148__ = 'defer_148: {
let mut fifo_data: Bytes = Bytes::with_capacity(85_000);
let mut i: u64 = 0;
while i < 80_000 {
rt::push_byte(&mut fifo_data, b'x');
if i % 63 == 62 {
rt::push_byte(&mut fifo_data, b'\n');
}
i = i + 1;
}
rt::push_bytes(&mut fifo_data, b"\nneedle\ntail\n");
match rt::sys::fs::write(&rt::path::join(&root, "a.src"), &fifo_data) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "z.txt"), &"after\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
match par_spawn_fifo_writer(&root, "a.fifo", "a.src") { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
let res_opt: InlineBatch = match run_try_inline_batch_once(&root, "a.fifo", "z.txt", &[FileKind::Other, FileKind::File], &vec![Str::lit("--no-line-number"), Str::lit("needle|after")], 1) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
match res_opt {
InlineBatch::Partial { res, next_idx } => {
assert_eq!(next_idx, 1);
assert!(res.matched);
let out_s: Str = rt::text::from_utf8_lossy(&res.out);
assert!(out_s.contains("needle") && !out_s.contains("after"));
},
InlineBatch::Done(..) => { assert!(false); },
InlineBatch::Bail => { assert!(false); },
}
match par_spawn_fifo_writer(&root, "a2.fifo", "a.src") { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
let res2: InlineBatch = match run_try_inline_batch_once(&root, "a2.fifo", "z.txt", &[FileKind::Other, FileKind::File], &vec![Str::lit("--no-line-number"), Str::lit("needle|after")], 1_048_576) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
match res2 {
InlineBatch::Done(res) => {
assert!(res.matched);
let out_s2: Str = rt::text::from_utf8_lossy(&res.out);
assert!(out_s2.contains("needle") && out_s2.contains("after"));
},
InlineBatch::Bail => { assert!(false); },
InlineBatch::Partial { .. } => { assert!(false); },
}
// search_sorted_batch: regular file at i=0, then a size == 0 FIFO at i=1 > start_i.
let mut fifo2: Bytes = Bytes::with_capacity(85_000);
let mut j: u64 = 0;
while j < 80_000 {
rt::push_byte(&mut fifo2, b'y');
if j % 63 == 62 {
rt::push_byte(&mut fifo2, b'\n');
}
j = j + 1;
}
rt::push_bytes(&mut fifo2, b"\nneedle\n");
match rt::sys::fs::write(&rt::path::join(&root, "b.src"), &fifo2) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "a.txt"), &"before\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
match par_spawn_fifo_writer(&root, "b.fifo", "b.src") { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
let (m, had_err, rem, out) = match run_sorted_files_once(&root, "", &[Str::lit("a.txt"), Str::lit("b.fifo")], &[FileKind::File, FileKind::Other], &[Str::lit("--no-line-number"), Str::lit("before|needle"), Str::lit("--sort=path")]) { Ok(v) => v, Err(e) => break 'defer_148 Err(e.into()) };
assert!(m && !had_err && rem == 0 && out.contains("before") && out.contains("needle"));
Ok(())
};
t_cleanup(&root);
end_148__
}
});
}

pub(crate) fn bom_fifo_source(needle: &[u8]) -> Vec<u8> {
let mut raw: Bytes = Bytes::with_capacity(85_000);
rt::push_byte(&mut raw, 0xEF);
rt::push_byte(&mut raw, 0xBB);
rt::push_byte(&mut raw, 0xBF);
let mut i: u64 = 0;
while i < 80_000 {
rt::push_byte(&mut raw, b'x');
if i % 63 == 62 {
rt::push_byte(&mut raw, b'\n');
}
i += 1;
}
rt::push_bytes(&mut raw, b"\n");
rt::push_bytes(&mut raw, needle);
rt::push_bytes(&mut raw, b"\n");
raw
}

#[test]
fn par_walked_step_and_try_inline_batch_keep_one_shot_utf_8_bom_fifos_inline() {
rt::testing::check(|| {
{
let _layer_157 = rt::tasks::deterministic();
let _layer_158 = rt::sys::SystemFs::provide();
let _layer_159 = rt::sys::SystemProcess::provide();
let _layer_160 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_bom_fifo")?;
let end_156__ = 'defer_156: {
match rt::sys::fs::write(&rt::path::join(&root, "c.src"), &bom_fifo_source(b"bom_needle")) { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) };
match par_spawn_fifo_writer(&root, "c.fifo", "c.src") { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) };
let opts: Options = match argv_opts(&[Str::lit("--no-line-number"), Str::lit("bom_needle")]) { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) };
let engine: Engine = match Engine::new(&opts) { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) };
let shape: Shape = file_shape(&opts);
let fcfg: WalkFileCfg = WalkFileCfg { color: false, shape, early_64k: is_early_stream(&opts, shape), sink_mode: SinkMode::Buffer, expect_reg: false, trust_short: false, allow_mmap: false };
let dir: DirFd = match rt::DirFd::open_dir_bytes(root.as_bytes()) { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) };
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
let nm: Str = Str::lit("c.fifo");
let mut names: Bytes = Bytes::with_capacity(nm.len() + 1);
rt::push_bytes(&mut names, nm.as_bytes());
rt::push_byte(&mut names, 0);
let mut shown_buf: Bytes = Bytes::with_capacity(nm.len());
rt::push_bytes(&mut shown_buf, nm.as_bytes());
let mut scratch: Bytes = Bytes::new();
let mut out: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let mut log: FragmentLog = FragmentLog { rows: Bytes::new(), dir_rows: Bytes::new(), dirty: false };
let mut nr: bool = false;
let step: WalkFileStep = par_walked_step_in(dir, &names, 0, nm.len() as u64, &mut shown_buf, &opts, &engine, fcfg, true, b"", &mut scratch, &mut out, &mut ctx, &mut log, &mut nr);
let res: Result<FileHit, i32> = unwrap_walk_done(step);
assert!(nr);
match res {
Ok(hit) => {
assert!(hit.matched);
},
Err(_) => {
assert!(false);
},
}
let out_s: Str = rt::text::from_utf8_lossy(&out);
assert!(out_s.contains("bom_needle"));
match rt::sys::fs::write(&rt::path::join(&root, "d.src"), &bom_fifo_source(b"bom_needle")) { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "z.txt"), &"after\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) };
match par_spawn_fifo_writer(&root, "d.fifo", "d.src") { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) };
let res_opt: InlineBatch = match run_try_inline_batch_once(&root, "d.fifo", "z.txt", &[FileKind::File, FileKind::File], &vec![Str::lit("--no-line-number"), Str::lit("bom_needle|after")], 1) { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) };
match res_opt {
InlineBatch::Partial { res, next_idx } => {
assert_eq!(next_idx, 1);
assert!(res.matched);
let out_s2: Str = rt::text::from_utf8_lossy(&res.out);
assert!(out_s2.contains("bom_needle") && !out_s2.contains("after"));
},
InlineBatch::Done(..) => { assert!(false); },
InlineBatch::Bail => { assert!(false); },
}
match rt::sys::fs::write(&rt::path::join(&root, "e.src"), &bom_fifo_source(b"bom_needle")) { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "z.txt"), &"after\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) };
match par_spawn_fifo_writer(&root, "e.fifo", "e.src") { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) };
let res_nd: InlineBatch = match run_try_inline_batch_once(&root, "e.fifo", "z.txt", &[FileKind::File, FileKind::File], &vec![Str::lit("--no-line-number"), Str::lit("--stats"), Str::lit("bom_needle|after")], 1) { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) };
match res_nd {
InlineBatch::Bail => {},
InlineBatch::Done(..) => { assert!(false); },
InlineBatch::Partial { .. } => { assert!(false); },
}
let eopts: Options = match argv_opts(&[Str::lit("--no-line-number"), Str::lit("--stats"), Str::lit("bom_needle")]) { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) };
let eengine: Engine = match Engine::new(&eopts) { Ok(v) => v, Err(e) => break 'defer_156 Err(e.into()) };
let eshape: Shape = file_shape(&eopts);
let efcfg: WalkFileCfg = WalkFileCfg { color: false, shape: eshape, early_64k: is_early_stream(&eopts, eshape), sink_mode: SinkMode::Buffer, expect_reg: false, trust_short: false, allow_mmap: false };
let enm: Str = Str::lit("e.fifo");
let mut enames: Bytes = Bytes::with_capacity(enm.len() + 1);
rt::push_bytes(&mut enames, enm.as_bytes());
rt::push_byte(&mut enames, 0);
let mut eshown_buf: Bytes = Bytes::with_capacity(enm.len());
rt::push_bytes(&mut eshown_buf, enm.as_bytes());
let mut escratch: Bytes = Bytes::new();
let mut eout: Bytes = Bytes::new();
let mut ectx: Ctx = Ctx::new(0, 0);
let mut elog: FragmentLog = FragmentLog { rows: Bytes::new(), dir_rows: Bytes::new(), dirty: false };
let mut enr: bool = false;
let estep: WalkFileStep = par_walked_step_in(dir, &enames, 0, enm.len() as u64, &mut eshown_buf, &eopts, &eengine, efcfg, true, b"", &mut escratch, &mut eout, &mut ectx, &mut elog, &mut enr);
let eres: Result<FileHit, i32> = unwrap_walk_done(estep);
assert!(enr);
match eres {
Ok(hit) => {
assert!(hit.matched);
},
Err(_) => {
assert!(false);
},
}
let eout_s: Str = rt::text::from_utf8_lossy(&eout);
assert!(eout_s.contains("bom_needle"));
Ok(())
};
t_cleanup(&root);
end_156__
}
});
}

#[test]
fn try_inline_batch_preserves_utf_16le_prefix_and_splits_huge_regular_file_into_queued_tail() {
rt::testing::check(|| {
{
let _layer_165 = rt::tasks::deterministic();
let _layer_166 = rt::sys::SystemFs::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_inline_tail")?;
let end_161__ = 'defer_161: {
let mut raw: Bytes = Bytes::with_capacity(640_000);
rt::push_byte(&mut raw, 0xFF);
rt::push_byte(&mut raw, 0xFE);
let mut i: u64 = 0;
while i < 310_000 {
rt::push_byte(&mut raw, b'a');
rt::push_byte(&mut raw, 0);
if i % 63 == 62 {
rt::push_byte(&mut raw, b'\n');
rt::push_byte(&mut raw, 0);
}
i += 1;
}
rt::push_byte(&mut raw, b'\n');
rt::push_byte(&mut raw, 0);
match rt::sys::fs::write(&rt::path::join(&root, "a_u16.txt"), &raw) { Ok(v) => v, Err(e) => break 'defer_161 Err(e.into()) };
let mut huge: Bytes = Bytes::with_capacity(320_000);
let mut h: u64 = 0;
while h < 26_000 {
rt::push_bytes(&mut huge, b"huge_needle\n");
h += 1;
}
match rt::sys::fs::write(&rt::path::join(&root, "b_huge.txt"), &huge) { Ok(v) => v, Err(e) => break 'defer_161 Err(e.into()) };
let ib0: InlineBatch = match run_try_inline_batch_once(&root, "a_u16.txt", "b_huge.txt", &[FileKind::File, FileKind::File], &vec![Str::lit("--no-line-number"), Str::lit("huge_needle")], 1_048_576) { Ok(v) => v, Err(e) => break 'defer_161 Err(e.into()) };
match ib0 {
InlineBatch::Partial { res, next_idx } => {
assert_eq!(next_idx, 1);
assert!(!res.matched);
assert_eq!(res.out.len() as u64, 0);
},
InlineBatch::Done(..) => { assert!(false); },
InlineBatch::Bail => { assert!(false); },
}
let mut hit: Bytes = Bytes::with_capacity(640_016);
rt::push_byte(&mut hit, 0xFF);
rt::push_byte(&mut hit, 0xFE);
let mut j: u64 = 0;
while j < 310_000 {
rt::push_byte(&mut hit, b'a');
rt::push_byte(&mut hit, 0);
if j % 63 == 62 {
rt::push_byte(&mut hit, b'\n');
rt::push_byte(&mut hit, 0);
}
j += 1;
}
rt::push_byte(&mut hit, b'\n');
rt::push_byte(&mut hit, 0);
rt::push_bytes(&mut hit, b"b\x00o\x00m\x00_\x00h\x00i\x00t\x00\n\x00");
match rt::sys::fs::write(&rt::path::join(&root, "a_u16.txt"), &hit) { Ok(v) => v, Err(e) => break 'defer_161 Err(e.into()) };
let ib1: InlineBatch = match run_try_inline_batch_once(&root, "a_u16.txt", "b_huge.txt", &[FileKind::File, FileKind::File], &vec![Str::lit("--no-line-number"), Str::lit("bom_hit|huge_needle")], 1_048_576) { Ok(v) => v, Err(e) => break 'defer_161 Err(e.into()) };
match ib1 {
InlineBatch::Partial { res, next_idx } => {
assert_eq!(next_idx, 1);
assert!(res.matched);
let out_s: Str = rt::text::from_utf8_lossy(&res.out);
assert!(out_s.contains("bom_hit") && !out_s.contains("huge_needle"));
},
InlineBatch::Done(..) => { assert!(false); },
InlineBatch::Bail => { assert!(false); },
}
let mut split_subs: Vec<PendingChildDir> = Vec::new();
split_subs.push(PendingChildDir { rel: Bytes::new(), path_cstr: Bytes::new(), rel_off: 0, order_pos: 0 });
split_subs.push(PendingChildDir { rel: Bytes::new(), path_cstr: Bytes::new(), rel_off: 0, order_pos: 2 });
let mut b0_names: Bytes = Bytes::new();
rt::push_bytes(&mut b0_names, b"aa");
rt::push_byte(&mut b0_names, 0);
rt::push_bytes(&mut b0_names, b"bb");
rt::push_byte(&mut b0_names, 0);
rt::push_bytes(&mut b0_names, b"cc");
rt::push_byte(&mut b0_names, 0);
let s0: heme_walk::RawDirItem = heme_walk::RawDirItem { off: 0, len: 2, kind: FileKind::File, hidden: false, ino: 0, meta: heme_walk::BulkMeta { present: false, size: 0, disk: 0, mtime_ns: 0, mode: 0 } };
let s1: heme_walk::RawDirItem = heme_walk::RawDirItem { off: 3, len: 2, kind: FileKind::File, hidden: false, ino: 0, meta: heme_walk::BulkMeta { present: false, size: 0, disk: 0, mtime_ns: 0, mode: 0 } };
let s2: heme_walk::RawDirItem = heme_walk::RawDirItem { off: 6, len: 2, kind: FileKind::File, hidden: false, ino: 0, meta: heme_walk::BulkMeta { present: false, size: 0, disk: 0, mtime_ns: 0, mode: 0 } };
let b0_spans: Vec<heme_walk::RawDirItem> = vec![s0, s1, s2];
let mut split_batches: Vec<FileBatch> = Vec::new();
split_batches.push(FileBatch { names: b0_names, spans: b0_spans, order_pos: 1 });
split_batches.push(FileBatch { names: Bytes::new(), spans: Vec::new(), order_pos: 3 });
let (new_batches, new_steps) = split_inline_batch_head(&mut split_subs, split_batches, 4, 1);
assert_eq!(new_steps, 5);
assert_eq!(new_batches.len() as u64, 3);
assert_eq!(new_batches[0].order_pos, 1);
assert_eq!(new_batches[0].spans.len() as u64, 0);
assert_eq!(new_batches[1].order_pos, 2);
assert_eq!(new_batches[1].spans.len() as u64, 2);
assert!(new_batches[1].spans[0].off == 3 && new_batches[1].spans[0].len == 2);
assert!(new_batches[1].spans[1].off == 6 && new_batches[1].spans[1].len == 2);
assert!(&new_batches[1].names == b"aa\x00bb\x00cc\x00");
assert_eq!(new_batches[2].order_pos, 4);
assert_eq!(split_subs[0].order_pos, 0);
assert_eq!(split_subs[1].order_pos, 3);
Ok(())
};
t_cleanup(&root);
end_161__
}
});
}

#[test]
fn stream_walked_huge_sorted_flushes_bounded_chunks_and_stops_on_cancellation_for_size_0() {
rt::testing::check(|| {
{
let _layer_177 = rt::tasks::deterministic();
let _layer_178 = rt::sys::SystemFs::provide();
let _layer_179 = rt::sys::SystemStdio::provide();

let (mf, lf, of, pf) = run_stream_huge_zero(b"alpha\nbeta\n", &vec![Str::lit("--no-line-number"), Str::lit("alpha|beta")], 8, false)?;
assert!(mf && lf == 0 && of == "" && pf.contains("alpha") && pf.contains("beta"));
let (mc, lc, oc, pc) = run_stream_huge_zero(b"alpha\n", &vec![Str::lit("--no-line-number"), Str::lit("alpha")], 1_048_576, true)?;
assert!(!mc && lc == 0 && oc == "" && pc == "");
let (mh, lh, oh, ph) = run_stream_huge_zero(b"foo\n\x00bar\n", &vec![Str::lit("--no-line-number"), Str::lit("foo")], 1_048_576, true)?;
assert!(!mh && lh == 0 && oh == "" && ph == "");
let (mb, lb, ob, pb) = run_stream_huge_zero(b"foo\n\x00bar\n", &vec![Str::lit("--no-line-number"), Str::lit("--binary"), Str::lit("foo")], 1_048_576, true)?;
assert!(!mb && lb == 0 && ob == "" && pb == "");
let (mu, lu, ou, pu) = run_stream_huge_zero(b"alpha\n", &vec![Str::lit("--no-line-number"), Str::lit("-U"), Str::lit("alpha")], 1_048_576, true)?;
assert!(!mu && lu == 0 && ou == "" && pu == "");
let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_stream_nul")?;
let end_167__ = 'defer_167: {
let nul_path: Str = rt::path::join(&root, "nul.bin");
let mut nraw: Bytes = Bytes::with_capacity(145_600);
rt::push_bytes(&mut nraw, b"\nneedle\n");
let mut xni: u64 = 0;
while xni < 65_500 {
rt::push_byte(&mut nraw, b'x');
xni += 1;
}
rt::push_byte(&mut nraw, 0);
rt::push_bytes(&mut nraw, b"tail\n");
let mut yni: u64 = 0;
while yni < 80_000 {
rt::push_byte(&mut nraw, b'y');
yni += 1;
}
match rt::sys::fs::write(&nul_path, &nraw) { Ok(v) => v, Err(e) => break 'defer_167 Err(e.into()) };
let nopts: Options = match argv_opts(&[Str::lit("--no-line-number"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_167 Err(e.into()) };
let nengine: Engine = match Engine::new(&nopts) { Ok(v) => v, Err(e) => break 'defer_167 Err(e.into()) };
let nrun = SortedRun { shown_prefix: Bytes::new(), glob_prefix: Bytes::new(), opts: &nopts, engine: &nengine };
let ncfg: WalkRunCfg = WalkRunCfg { color: false, sink_mode: SinkMode::Buffer, caps: ReorderCaps { soft_cap: 65536, hard_cap: 131072, flush_bytes: 65536 }, sub_batch_cap: 1_048_576, unit_reserve: 64, max_free_bufs: 1 };
let mut nslot: DirSlot = new_dir_slot(0, 0, 0, ROOT_DFS_HI);
nslot.listed = true;
nslot.plan = vec![PlanStep::Files(0)];
nslot.batches = vec![None];
nslot.batch_done = vec![false];
let ninit_st: WalkState = WalkState { dirs: vec![nslot], dig_bank: heme_walk::DigBank::new(), work_heap: Vec::new(), frontier: vec![FrontierFrame { dir_id: 0, step_idx: 0 }], coalesce_out: Bytes::new(), spare_out: Bytes::new(), free_bufs: Vec::new(), coalesce_err: Vec::new(), in_flight_reserved: 64, pending_units: 1, buffered_bytes: 0, active_flush_bytes: 0, peak_buffered_bytes: 0, parked_waiters: 0, flushing: false, printed_any: false, totals: Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 }, matched: false, had_error: false, epipe: false, write_errno: 0, flushes_done: 0, heap_scan_queue: Vec::new() };
let nfd: Fd = match rt::os::open(&nul_path, rt::os::O_RDONLY, 0) { Ok(v) => v, Err(e) => break 'defer_167 Err(e.into()) };
let npool: SortedPool = SortedPool { mutex: rt::Mutex::new(ninit_st), wake: rt::Channel::<()>::unbounded(), captured: rt::Mutex::new(Bytes::new()), cfg: ncfg };
let mut nscratch: Bytes = Bytes::with_capacity(262_144);
let mut ali: u64 = 0;
while ali < 1086 {
let mut aci: u64 = 0;
while aci < 63 {
rt::push_byte(&mut nscratch, b'a');
aci += 1;
}
rt::push_byte(&mut nscratch, b'\n');
ali += 1;
}
let mut aei: u64 = 0;
while aei < 28 {
rt::push_byte(&mut nscratch, b'a');
aei += 1;
}
rt::push_byte(&mut nscratch, b'\n');
rt::push_bytes(&mut nscratch, b"xxx");
let mut nw: SortedWorker = SortedWorker { list: SortedListBufs { dent: Bytes::new(), names: Bytes::new(), spans: Vec::new() }, scratch: nscratch, ctx: Ctx::new(0, 0), log: FragmentLog { rows: Bytes::new(), dir_rows: Bytes::new(), dirty: false } };
let mut nout: Bytes = Bytes::new();
let mut nprog: SortedStreamProg = SortedStreamProg { first_seen: false, starts_sep: false };
let mut nmatched: bool = false;
let mut nout_len: u64 = 0;
let mut nout_s: Str = Str::new();
let mut nerr_code: i32 = 0;
let mut npub_s: Str = Str::new();
rt::tasks::scope(|scope_173__| {
let tok: CancelToken = rt::tasks::scope_token();
let res: Result<FileHit, i32> = match 'try_174: {
Ok(Ok(match stream_walked_huge_sorted(b"zero", SortedHugeJob { fd: nfd, size: 0, dir_id: 0, batch_idx: 0 }, &nrun, &npool, &tok, &mut nw, &mut nout, &mut nprog, false) { Ok(v) => v, Err(e) => break 'try_174 Err(e) }))
} { Ok(v) => v, Err(rt::OneOf2::A(Errno { code })) => Err(code), Err(rt::OneOf2::B(NotFound {  })) => Err(libc::EINVAL), };
match res {
Ok(hit) => {
nmatched = hit.matched;
nout_len = nout.len() as u64;
nout_s = rt::text::from_utf8_lossy(&nout);
},
Err(code) => {
nerr_code = code;
},
}
});
let SortedPool { mutex: nwm, wake: nwc, captured: ncap, cfg: _nc } = npool;
nwc.close();
let _ = rt::Channel::into_vec(nwc);
let mut ncap_bytes: Bytes = rt::Mutex::into_inner(ncap);
let mut nfinal_st: WalkState = rt::Mutex::into_inner(nwm);
drain_frontier_into_coalesce(&mut nfinal_st, &nopts, u64::MAX, ncfg.max_free_bufs);
for msg in nfinal_st.coalesce_err.iter() {
rt::sys::stdio::eprintln(msg);
}
rt::push_bytes(&mut ncap_bytes, &nfinal_st.coalesce_out);
npub_s = rt::text::from_utf8_lossy(&ncap_bytes);
assert_eq!(nerr_code, 0);
assert!(!nmatched && nout_len == 0 && nout_s == "" && npub_s == "");
let cap_path: Str = rt::path::join(&root, "cap.bin");
let mut craw: Bytes = Bytes::with_capacity(100_000);
let mut cri: u64 = 0;
while cri < 100_000 {
rt::push_byte(&mut craw, b'z');
cri += 1;
}
match rt::sys::fs::write(&cap_path, &craw) { Ok(v) => v, Err(e) => break 'defer_167 Err(e.into()) };
let cfd: Fd = match rt::os::open(&cap_path, rt::os::O_RDONLY, 0) { Ok(v) => v, Err(e) => break 'defer_167 Err(e.into()) };
let _cfd_guard = Scoped::new(cfd, rt::os::close_quiet);
let mut cbuf: Bytes = Bytes::with_capacity(262_144);
rt::push_bytes(&mut cbuf, b"xxx");
let cgot: u64 = match read_stream_step(cfd, &mut cbuf, READ_BLOCK) { Ok(v) => v, Err(e) => break 'defer_167 Err(e.into()) };
assert!(cgot > 0 && cgot <= READ_BLOCK && cbuf.len() as u64 == 3 + cgot);
Ok(())
};
t_cleanup(&root);
end_167__
}
});
}
