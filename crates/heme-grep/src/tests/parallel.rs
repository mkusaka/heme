//! Parallel search and exhaustive scheduler verification.
use super::*;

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
#[derive(Hash, PartialOrd, Ord, Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkerPhase {
    Idle,
    ParkedReorder,
    ParkedHoldFd,
    WaitFd { unit: u8, reserved: u8 },
    ExecUnit { unit: u8, reserved: u8 },
    Flushing { chunk_cost: u8 },
    Exited,
}

/// 5-unit canonical walk tree over `W = 2` workers and `FD_PERMITS = 1` (`< W`):
/// - Unit 0: `Dir(1, has_err = true)` (frontier step 0; publishes Unit 1 + walk error)
/// - Units 1..4: 4 sub-batch-split `Files` units (each `cost = 1`, total cost = `4 > HARD_CAP + 1 = 3`)
///
/// Initial LIFO stack (bottom -> top): `[0, 4, 3, 2]` (frontier Unit 0 buried below 3 sibling batches),
/// `SOFT_CAP = 2`, `HARD_CAP = 2`.
#[derive(Hash, Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(Hash, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParAct {
    WorkerPop { w: u8 },
    WorkerRecvWake { w: u8 },
    WorkerAcquireFd { w: u8 },
    WorkerExecComplete { w: u8 },
    WorkerFlushStep { w: u8 },
    WorkerFlushEpipe { w: u8 },
    IdleDone,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BgrepParSpec {
    pub sort_mode: Option<bool>,
    pub fault: ParFault,
    pub allow_epipe: bool,
}

pub const SPEC_SOFT_CAP: u8 = 2;

pub const SPEC_HARD_CAP: u8 = 2;

pub const SPEC_FLUSH_BYTES: u8 = 1;

pub const SPEC_MAX_COALESCE: u8 = 2;

#[inline]
pub fn unit_cost(u: u8) -> u8 {
    if (1..=4).contains(&u) { 1 } else { 0 }
}

#[inline]
pub fn stack_get(bits: u16, idx: u8) -> u8 {
    ((bits >> (idx * 3) as u16) & 7) as u8 - 1
}

#[inline]
pub fn stack_push(bits: u16, len: u8, u: u8) -> (u16, u8) {
    let shift = (len * 3) as u16;
    let next_bits = (bits & !(7 << shift)) | (((u + 1) as u16 & 7) << shift);
    (next_bits, len + 1)
}

pub fn stack_swap_pop(bits: u16, len: u8, idx: u8) -> (u16, u8, u8) {
    let picked = stack_get(bits, idx);
    let last_idx = len - 1;
    let top_u = stack_get(bits, last_idx);
    let top_mask = !(7 << (last_idx * 3) as u16);
    let mut next_bits = bits & top_mask;
    if idx < last_idx {
        let idx_shift = (idx * 3) as u16;
        next_bits = (next_bits & !(7 << idx_shift)) | (((top_u + 1) as u16 & 7) << idx_shift);
    }
    (next_bits, last_idx, picked)
}

#[inline]
pub fn get_worker(s: ParState, w: u8) -> WorkerPhase {
    if w == 0 { s.w0 } else { s.w1 }
}

#[inline]
pub fn set_worker(s: ParState, w: u8, ph: WorkerPhase) -> ParState {
    if w == 0 {
        ParState { w0: ph, ..s }
    } else {
        ParState { w1: ph, ..s }
    }
}

#[inline]
pub fn active_flush_cost(s: ParState) -> u8 {
    let c0: u8 = match s.w0 {
        WorkerPhase::Flushing { chunk_cost } => chunk_cost,
        _ => 0,
    };
    let c1: u8 = match s.w1 {
        WorkerPhase::Flushing { chunk_cost } => chunk_cost,
        _ => 0,
    };
    c0 + c1
}

#[inline]
pub fn live_spec_cost(s: ParState) -> u8 {
    s.buffered_cost + s.coalesce_cost + active_flush_cost(s)
}

#[inline]
pub fn is_exact_frontier_unit(s: ParState, u: u8) -> bool {
    s.frontier_step <= 4 && u == s.frontier_step
}

pub fn spec_find_admissible(s: ParState, fault: ParFault) -> Option<(u8, bool)> {
    if s.stack_len == 0 {
        return None;
    }
    let live = live_spec_cost(s);
    if !s.sort_paths {
        if !matches!(fault, ParFault::SortNoneUnboundedPipe)
            && (s.flushing || live > 0 || s.in_flight_reserved > 0)
            && live + s.in_flight_reserved >= SPEC_HARD_CAP
        {
            return None;
        }
        return Some((s.stack_len - 1, false));
    }
    if live + s.in_flight_reserved < SPEC_SOFT_CAP {
        let top_idx = s.stack_len - 1;
        let top_u = stack_get(s.stack_bits, top_idx);
        return Some((top_idx, is_exact_frontier_unit(s, top_u)));
    }
    if s.flushing && live >= SPEC_HARD_CAP {
        return None;
    }
    if matches!(fault, ParFault::GateExactFrontierOnHardCap) && live >= SPEC_HARD_CAP {
        return None;
    }
    let mut i = s.stack_len;
    while i > 0 {
        i -= 1;
        let u = stack_get(s.stack_bits, i);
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

pub fn spec_drain_frontier(in_s: ParState, fault: ParFault) -> ParState {
    if !in_s.sort_paths {
        return in_s;
    }
    let mut s = in_s;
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
            let u = s.frontier_step;
            let bit = 1 << u;
            if (s.batch_ready_mask & bit) == 0 {
                break;
            }
            if s.coalesce_cost >= max_coal {
                break;
            }
            let c = unit_cost(u);
            s.batch_ready_mask &= !bit;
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

pub fn spec_claim_flush_and_wakes(in_s: ParState, worker: u8, fault: ParFault) -> ParState {
    if in_s.epipe {
        let mut cs = in_s;
        cs.stack_bits = 0;
        cs.stack_len = 0;
        cs.pending_units = 0;
        if !matches!(fault, ParFault::EpipeForgetWakeClose) {
            cs.wake_closed = true;
        }
        return set_worker(cs, worker, WorkerPhase::Idle);
    }
    let mut s = spec_drain_frontier(in_s, fault);
    let mut next_ph = WorkerPhase::Idle;
    let can_flush = !s.flushing
        && (s.coalesce_errs > 0
            || (s.coalesce_cost > 0
                && (s.pending_units == 0
                    || s.coalesce_cost >= SPEC_FLUSH_BYTES
                    || live_spec_cost(s) >= SPEC_SOFT_CAP)));
    if can_flush {
        s.flushing = true;
        let took_cost = s.coalesce_cost;
        s.coalesce_cost = 0;
        s.coalesce_errs = 0;
        next_ph = WorkerPhase::Flushing {
            chunk_cost: took_cost,
        };
    }
    if s.pending_units == 0 && !s.flushing && s.coalesce_cost == 0 && s.coalesce_errs == 0 {
        s.wake_closed = true;
    } else if !s.wake_closed && s.parked_waiters > 0 && spec_find_admissible(s, fault).is_some() {
        s.parked_waiters -= 1;
        if !matches!(fault, ParFault::DropWakeTokenOnSteal) {
            s.wake_tokens += 1;
        }
    }
    set_worker(s, worker, next_ph)
}

pub fn make_init_state(sort_paths: bool) -> ParState {
    // Initial LIFO stack bottom->top: [0, 4, 3, 2] (frontier Unit 0 buried below sibling batches 2..4).
    let (ba, la) = stack_push(0, 0, 0);
    let (b0, l0) = stack_push(ba, la, 4);
    let (b1, l1) = stack_push(b0, l0, 3);
    let (b2, l2) = stack_push(b1, l1, 2);
    ParState {
        w0: WorkerPhase::Idle,
        w1: WorkerPhase::Idle,
        sort_paths,
        fd_avail: 1,
        fd_in_flight: 0,
        fd_waiters: 0,
        fd_wake_tokens: 0,
        stack_bits: b2,
        stack_len: l2,
        dir1_listed: false,
        dir1_err_pending: false,
        batch_ready_mask: 0,
        frontier_step: 0,
        buffered_cost: 0,
        in_flight_reserved: 0,
        coalesce_cost: 0,
        coalesce_errs: 0,
        flushing: false,
        pending_units: 4,
        parked_waiters: 0,
        wake_tokens: 0,
        wake_closed: false,
        had_error: false,
        emitted_count: 0,
        order_violated: false,
        epipe: false,
    }
}

pub fn is_terminated_cleanly(s: ParState) -> bool {
    matches!(s.w0, WorkerPhase::Exited)
        && matches!(s.w1, WorkerPhase::Exited)
        && !s.flushing
        && s.fd_in_flight == 0
}

impl verify::Symmetric<ParState> for BgrepParSpec {
    fn canonical(&self, s: ParState) -> ParState {
        if s.w1 < s.w0 {
            ParState {
                w0: s.w1,
                w1: s.w0,
                ..s
            }
        } else {
            s
        }
    }
}

impl verify::Model<ParState, ParAct> for BgrepParSpec {
    fn init(&self, out: &mut Vec<ParState>) {
        match self.sort_mode {
            Some(sp) => {
                out.push(make_init_state(sp));
            }
            None => {
                out.push(make_init_state(true));
                out.push(make_init_state(false));
            }
        }
    }
    fn actions(&self, s: ParState, out: &mut Vec<ParAct>) {
        if is_terminated_cleanly(s) {
            out.push(ParAct::IdleDone);
            return;
        }
        for w in 0..2 {
            match get_worker(s, w) {
                WorkerPhase::Idle => {
                    out.push(ParAct::WorkerPop { w });
                }
                WorkerPhase::ParkedReorder | WorkerPhase::ParkedHoldFd => {
                    if s.wake_closed || s.wake_tokens > 0 {
                        out.push(ParAct::WorkerRecvWake { w });
                    }
                }
                WorkerPhase::WaitFd { .. } => {
                    if s.fd_avail > 0 && (s.fd_waiters == 0 || s.fd_wake_tokens > 0) {
                        out.push(ParAct::WorkerAcquireFd { w });
                    }
                }
                WorkerPhase::ExecUnit { .. } => {
                    out.push(ParAct::WorkerExecComplete { w });
                }
                WorkerPhase::Flushing { .. } => {
                    out.push(ParAct::WorkerFlushStep { w });
                    if self.allow_epipe && !s.epipe {
                        out.push(ParAct::WorkerFlushEpipe { w });
                    }
                }
                WorkerPhase::Exited => {}
            }
        }
    }
    fn step(&self, s: ParState, a: ParAct) -> Option<ParState> {
        match a {
            ParAct::IdleDone => {
                if is_terminated_cleanly(s) {
                    Some(s)
                } else {
                    None
                }
            }
            ParAct::WorkerPop { w } => {
                if !matches!(get_worker(s, w), WorkerPhase::Idle) {
                    return None;
                }
                if s.epipe {
                    let mut es = s;
                    es.stack_bits = 0;
                    es.stack_len = 0;
                    es.pending_units = 0;
                    if !matches!(self.fault, ParFault::EpipeForgetWakeClose) {
                        es.wake_closed = true;
                    }
                    return Some(set_worker(es, w, WorkerPhase::Exited));
                }
                if s.pending_units == 0 {
                    let mut done_s = spec_drain_frontier(s, self.fault);
                    if !done_s.flushing && (done_s.coalesce_cost > 0 || done_s.coalesce_errs > 0) {
                        done_s.flushing = true;
                        let chunk = done_s.coalesce_cost;
                        done_s.coalesce_cost = 0;
                        done_s.coalesce_errs = 0;
                        return Some(set_worker(
                            done_s,
                            w,
                            WorkerPhase::Flushing { chunk_cost: chunk },
                        ));
                    }
                    if !done_s.flushing {
                        done_s.wake_closed = true;
                        return Some(set_worker(done_s, w, WorkerPhase::Exited));
                    }
                    done_s.parked_waiters += 1;
                    return Some(set_worker(done_s, w, WorkerPhase::ParkedReorder));
                }
                if matches!(self.fault, ParFault::HoldFdAcrossReorderWait)
                    && spec_find_admissible(s, self.fault).is_none()
                    && s.fd_avail > 0
                {
                    // Buggy lock-order inversion: acquires FD permit before parking on reorder gate!
                    let mut inv = s;
                    inv.fd_avail -= 1;
                    inv.fd_in_flight += 1;
                    inv.parked_waiters += 1;
                    return Some(set_worker(inv, w, WorkerPhase::ParkedHoldFd));
                }
                match spec_find_admissible(s, self.fault) {
                    Some((idx, is_exact)) => {
                        let (nb, nl, u) = stack_swap_pop(s.stack_bits, s.stack_len, idx);
                        let resv: u8 = if u == 0 || is_exact { 0 } else { 1 };
                        let mut ns = ParState {
                            stack_bits: nb,
                            stack_len: nl,
                            in_flight_reserved: s.in_flight_reserved + resv,
                            ..s
                        };
                        if ns.fd_avail > 0 && ns.fd_wake_tokens == 0 {
                            ns.fd_avail -= 1;
                            ns.fd_in_flight += 1;
                            Some(set_worker(
                                ns,
                                w,
                                WorkerPhase::ExecUnit {
                                    unit: u,
                                    reserved: resv,
                                },
                            ))
                        } else {
                            ns.fd_waiters += 1;
                            Some(set_worker(
                                ns,
                                w,
                                WorkerPhase::WaitFd {
                                    unit: u,
                                    reserved: resv,
                                },
                            ))
                        }
                    }
                    None => {
                        let mut ws = s;
                        ws.parked_waiters += 1;
                        Some(set_worker(ws, w, WorkerPhase::ParkedReorder))
                    }
                }
            }
            ParAct::WorkerRecvWake { w } => {
                let ph = get_worker(s, w);
                if !(matches!(ph, WorkerPhase::ParkedReorder)
                    || matches!(ph, WorkerPhase::ParkedHoldFd))
                {
                    return None;
                }
                let held_fd = matches!(ph, WorkerPhase::ParkedHoldFd);
                if s.wake_closed {
                    let mut cs = s;
                    if held_fd {
                        cs.fd_avail += 1;
                        cs.fd_in_flight -= 1;
                    }
                    return Some(set_worker(cs, w, WorkerPhase::Exited));
                }
                if s.wake_tokens == 0 {
                    return None;
                }
                let mut ws = s;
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
            }
            ParAct::WorkerAcquireFd { w } => {
                let WorkerPhase::WaitFd { unit, reserved } = get_worker(s, w) else {
                    return None;
                };
                if s.fd_avail == 0 {
                    return None;
                }
                let mut ns = s;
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
            }
            ParAct::WorkerExecComplete { w } => {
                let WorkerPhase::ExecUnit { unit, reserved } = get_worker(s, w) else {
                    return None;
                };
                let mut ns = s;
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
                    let c = unit_cost(unit);
                    if ns.sort_paths {
                        ns.batch_ready_mask |= 1 << unit;
                        ns.buffered_cost += c;
                    } else {
                        ns.coalesce_cost += c;
                        ns.emitted_count += 1;
                    }
                }
                Some(spec_claim_flush_and_wakes(ns, w, self.fault))
            }
            ParAct::WorkerFlushStep { w } => {
                if !matches!(get_worker(s, w), WorkerPhase::Flushing { .. }) {
                    return None;
                }
                let mut ns = s;
                ns.flushing = false;
                Some(spec_claim_flush_and_wakes(ns, w, self.fault))
            }
            ParAct::WorkerFlushEpipe { w } => {
                if !self.allow_epipe
                    || s.epipe
                    || !matches!(get_worker(s, w), WorkerPhase::Flushing { .. })
                {
                    return None;
                }
                // Models `run_flush_lease` hitting EPIPE: clears work_stack, zeroes pending_units,
                // marks epipe, cancels scope token, and closes wake_ch immediately.
                let mut ns = s;
                ns.epipe = true;
                ns.flushing = false;
                ns.stack_bits = 0;
                ns.stack_len = 0;
                ns.pending_units = 0;
                if !matches!(self.fault, ParFault::EpipeForgetWakeClose) {
                    ns.wake_closed = true;
                }
                Some(set_worker(ns, w, WorkerPhase::Idle))
            }
        }
    }
    fn check(&self, s: ParState, broken: &mut Vec<verify::FailureId>) {
        let fd_holders = (if matches!(s.w0, WorkerPhase::ExecUnit { .. })
            || matches!(s.w0, WorkerPhase::ParkedHoldFd)
        {
            1
        } else {
            0
        }) + (if matches!(s.w1, WorkerPhase::ExecUnit { .. })
            || matches!(s.w1, WorkerPhase::ParkedHoldFd)
        {
            1
        } else {
            0
        });
        if s.fd_avail + s.fd_in_flight != 1 || s.fd_in_flight != fd_holders {
            broken.push(verify::FailureId::invariant(
                "fd",
                verify::FailureKind::Custom("conservation"),
            ));
        }
        let fd_waiting = (if matches!(s.w0, WorkerPhase::WaitFd { .. }) {
            1
        } else {
            0
        }) + (if matches!(s.w1, WorkerPhase::WaitFd { .. }) {
            1
        } else {
            0
        });
        if fd_waiting != s.fd_waiters + s.fd_wake_tokens {
            broken.push(verify::FailureId::invariant(
                "fd",
                verify::FailureKind::Custom("no_lost_wake"),
            ));
        }
        if !s.wake_closed {
            let parked = (if matches!(s.w0, WorkerPhase::ParkedReorder)
                || matches!(s.w0, WorkerPhase::ParkedHoldFd)
            {
                1
            } else {
                0
            }) + (if matches!(s.w1, WorkerPhase::ParkedReorder)
                || matches!(s.w1, WorkerPhase::ParkedHoldFd)
            {
                1
            } else {
                0
            });
            if parked != s.parked_waiters + s.wake_tokens {
                broken.push(verify::FailureId::invariant(
                    "wake",
                    verify::FailureKind::Custom("no_lost_wake"),
                ));
            }
        }
        if s.order_violated {
            broken.push(verify::FailureId::invariant(
                "reorder",
                verify::FailureKind::Custom("exact_dfs_order"),
            ));
        }
        if live_spec_cost(s) > SPEC_HARD_CAP + 1 {
            broken.push(verify::FailureId::invariant(
                "reorder",
                verify::FailureKind::Custom("hard_memory_bound"),
            ));
        }
        if matches!(s.w0, WorkerPhase::Exited)
            && matches!(s.w1, WorkerPhase::Exited)
            && !s.epipe
            && (s.dir1_err_pending || s.coalesce_errs != 0 || !s.had_error || s.emitted_count != 4)
        {
            broken.push(verify::FailureId::invariant(
                "errors",
                verify::FailureKind::Custom("exit_code_2"),
            ));
        }
    }
}

impl verify::Named<ParAct> for BgrepParSpec {
    fn action_name(&self, a: ParAct) -> String {
        match a {
            ParAct::WorkerPop { w } => format!("w{w}_pop"),
            ParAct::WorkerRecvWake { w } => format!("w{w}_recv_wake"),
            ParAct::WorkerAcquireFd { w } => format!("w{w}_acquire_fd"),
            ParAct::WorkerExecComplete { w } => format!("w{w}_complete"),
            ParAct::WorkerFlushStep { w } => format!("w{w}_flush"),
            ParAct::WorkerFlushEpipe { w } => format!("w{w}_flush_epipe"),
            ParAct::IdleDone => "terminated".to_string(),
        }
    }
}

#[derive(Hash, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParPred {
    TerminatedCleanly,
    AnyParkedReorder,
    ReorderProgress,
    AnyWaitFd,
    FdProgress,
}

#[derive(Hash, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParLaw {
    WorkerStep,
    FdStep,
    FlushStep,
}

impl verify::Temporal<ParState, ParAct, ParPred, ParLaw> for BgrepParSpec {
    fn holds(&self, p: ParPred, s: ParState) -> bool {
        match p {
            ParPred::TerminatedCleanly => is_terminated_cleanly(s),
            ParPred::AnyParkedReorder => {
                matches!(s.w0, WorkerPhase::ParkedReorder)
                    || matches!(s.w1, WorkerPhase::ParkedReorder)
            }
            ParPred::ReorderProgress => {
                !(matches!(s.w0, WorkerPhase::ParkedReorder)
                    || matches!(s.w1, WorkerPhase::ParkedReorder))
                    || s.wake_tokens > 0
                    || s.wake_closed
            }
            ParPred::AnyWaitFd => {
                matches!(s.w0, WorkerPhase::WaitFd { .. })
                    || matches!(s.w1, WorkerPhase::WaitFd { .. })
            }
            ParPred::FdProgress => {
                !(matches!(s.w0, WorkerPhase::WaitFd { .. })
                    || matches!(s.w1, WorkerPhase::WaitFd { .. }))
                    || s.fd_avail > 0
            }
        }
    }
    fn law(&self, a: ParAct) -> Option<ParLaw> {
        match a {
            ParAct::WorkerPop { .. }
            | ParAct::WorkerRecvWake { .. }
            | ParAct::WorkerExecComplete { .. } => Some(ParLaw::WorkerStep),
            ParAct::WorkerAcquireFd { .. } => Some(ParLaw::FdStep),
            ParAct::WorkerFlushStep { .. } | ParAct::WorkerFlushEpipe { .. } => {
                Some(ParLaw::FlushStep)
            }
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
    fn properties(
        &self,
        props: &mut Vec<verify::Property<ParPred>>,
        fair: &mut Vec<verify::Fairness<ParLaw>>,
    ) {
        props.push(verify::Property::EventuallyAlways {
            pred: ParPred::TerminatedCleanly,
        });
        props.push(verify::Property::LeadsTo {
            trigger: ParPred::AnyParkedReorder,
            response: ParPred::ReorderProgress,
        });
        props.push(verify::Property::LeadsTo {
            trigger: ParPred::AnyWaitFd,
            response: ParPred::FdProgress,
        });
        fair.push(verify::Fairness::Weak {
            law: ParLaw::WorkerStep,
        });
        fair.push(verify::Fairness::Weak {
            law: ParLaw::FdStep,
        });
        fair.push(verify::Fairness::Weak {
            law: ParLaw::FlushStep,
        });
    }
}

// ---------------------------------------------------------------------------
// Genuine `Spec.refine` SUT driving REAL production `WalkState`
// (`apps/bgrep/walk/reorder_sink.blood`: `new_dir_slot`, `publish_dir_plan`,
// `pop_work_item`, `finish_batch_chunk_state`, `claim_flush_and_wakes`,
// `finish_flush_step_state`) with zero calls to `verify.Model.step`!
// ---------------------------------------------------------------------------
#[derive(Hash, PartialOrd, Ord, Clone, Copy, Debug, PartialEq, Eq)]
pub enum SinkWorkerObs {
    Idle,
    Parked,
    Exec {
        unit: u8,
        reserved: u8,
    },
    Flushing {
        chunk_bytes: u8,
        chunk_errs: u8,
        chunk_seq: u16,
    },
    Exited,
}

/// Abstract specification state of `apps/bgrep/walk/reorder_sink.blood` over the 5-unit tree:
/// Root `Dir(0)` has `[SubDir(Dir(1)), Batch(2 -> '2'), Batch(3 -> '3'), Batch(4 -> '4')]`;
/// `Dir(1)` publishes walk error `"bgrep: d1: Permission denied"` + `[Batch(1 -> '1')]`,
/// with `soft_cap = 2`, `hard_cap = 2`, `flush_bytes = 1`, `unit_reserve = 1` over `W = 2` workers.
#[derive(Hash, Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(Hash, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReorderAct {
    Pop { w: u8 },
    RecvWake { w: u8 },
    Complete { w: u8 },
    Flush { w: u8 },
    IdleDone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReorderSinkSpec {}

#[inline]
pub fn seq_append_digit(seq: u16, len: u8, digit: u8) -> (u16, u8) {
    let shift = (len as u16) * 3;
    (seq | ((digit as u16 & 7) << shift), len + 1)
}

#[inline]
pub fn seq_concat(dst_seq: u16, dst_len: u8, src_seq: u16, src_len: u8) -> (u16, u8) {
    let mut seq = dst_seq;
    let mut len = dst_len;
    for i in 0..src_len {
        let d = ((src_seq >> (i as u16 * 3)) & 7) as u8;
        let (ns, nl) = seq_append_digit(seq, len, d);
        seq = ns;
        len = nl;
    }
    (seq, len)
}

#[inline]
pub fn sink_get_w(s: ReorderSpecState, w: u8) -> SinkWorkerObs {
    if w == 0 { s.w0 } else { s.w1 }
}

#[inline]
pub fn sink_set_w(s: ReorderSpecState, w: u8, ph: SinkWorkerObs) -> ReorderSpecState {
    if w == 0 {
        ReorderSpecState { w0: ph, ..s }
    } else {
        ReorderSpecState { w1: ph, ..s }
    }
}

#[inline]
pub fn sink_live_bytes(s: ReorderSpecState) -> u8 {
    s.buffered_bytes + s.coalesce_bytes + s.active_flush_bytes
}

#[inline]
pub fn sink_is_exact_unit(s: ReorderSpecState, u: u8) -> bool {
    s.frontier_pos <= 4 && u == s.frontier_pos
}

/// Min-heap admissibility matching `find_admissible_index` in
/// `apps/bgrep/walk/reorder_sink.blood`.
pub fn sink_spec_admissible(s: ReorderSpecState) -> Option<(u8, bool)> {
    if s.heap_mask == 0 {
        return None;
    }
    let mut min_u: u8 = 255;
    for u in 0..5 {
        if (s.heap_mask & (1 << u)) != 0 {
            min_u = u;
            break;
        }
    }
    if min_u == 255 {
        return None;
    }
    let live = sink_live_bytes(s);
    if live + s.in_flight_reserved < SPEC_SOFT_CAP {
        return Some((min_u, sink_is_exact_unit(s, min_u)));
    }
    if s.flushing && live >= SPEC_HARD_CAP {
        return None;
    }
    if sink_is_exact_unit(s, min_u) {
        return Some((min_u, true));
    }
    for u in 0..5 {
        if (s.heap_mask & (1 << u)) != 0 && sink_is_exact_unit(s, u) {
            return Some((u, true));
        }
    }
    if live + s.in_flight_reserved < SPEC_HARD_CAP {
        // Every remaining unit in Dir(0)/Dir(1) is at or after the active frontier step (`is_under_frontier`).
        return Some((min_u, false));
    }
    None
}

pub fn sink_spec_drain(in_s: ReorderSpecState) -> ReorderSpecState {
    let mut s = in_s;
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
            let u = s.frontier_pos;
            let bit = 1 << u;
            if (s.ready_mask & bit) == 0 {
                break;
            }
            if s.coalesce_bytes >= SPEC_MAX_COALESCE {
                break;
            }
            s.ready_mask &= !bit;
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

pub fn sink_spec_claim(in_s: ReorderSpecState, w: u8) -> ReorderSpecState {
    let mut s = sink_spec_drain(in_s);
    let mut next_ph = SinkWorkerObs::Idle;
    if !s.flushing && (s.coalesce_errs > 0 || s.coalesce_bytes > 0) {
        s.flushing = true;
        let cb = s.coalesce_bytes;
        let ce = s.coalesce_errs;
        let cs = s.coalesce_seq;
        s.active_flush_bytes = cb;
        s.coalesce_bytes = 0;
        s.coalesce_seq = 0;
        s.coalesce_errs = 0;
        next_ph = SinkWorkerObs::Flushing {
            chunk_bytes: cb,
            chunk_errs: ce,
            chunk_seq: cs,
        };
    }
    if s.pending_units == 0 {
        s.wake_closed = true;
    } else if !s.wake_closed && s.parked_waiters > 0 && sink_spec_admissible(s).is_some() {
        s.parked_waiters -= 1;
        s.wake_tokens += 1;
    }
    sink_set_w(s, w, next_ph)
}

pub fn sink_spec_init() -> ReorderSpecState {
    // Root published with Unit 0 (Dir 1) and Units 2, 3, 4 (mask = 0b11101 = 29).
    ReorderSpecState {
        w0: SinkWorkerObs::Idle,
        w1: SinkWorkerObs::Idle,
        heap_mask: 29,
        dir1_listed: false,
        dir1_err_pending: false,
        ready_mask: 0,
        frontier_pos: 0,
        buffered_bytes: 0,
        in_flight_reserved: 0,
        coalesce_bytes: 0,
        coalesce_seq: 0,
        coalesce_errs: 0,
        active_flush_bytes: 0,
        flushing: false,
        pending_units: 4,
        parked_waiters: 0,
        wake_tokens: 0,
        wake_closed: false,
        had_error: false,
        flushed_seq: 0,
        flushed_len: 0,
        flushed_errs: 0,
    }
}

pub fn sink_spec_terminated(s: ReorderSpecState) -> bool {
    matches!(s.w0, SinkWorkerObs::Exited) && matches!(s.w1, SinkWorkerObs::Exited) && !s.flushing
}

impl verify::Model<ReorderSpecState, ReorderAct> for ReorderSinkSpec {
    fn init(&self, out: &mut Vec<ReorderSpecState>) {
        out.push(sink_spec_init());
    }
    fn actions(&self, s: ReorderSpecState, out: &mut Vec<ReorderAct>) {
        if sink_spec_terminated(s) {
            out.push(ReorderAct::IdleDone);
            return;
        }
        for w in 0..2 {
            match sink_get_w(s, w) {
                SinkWorkerObs::Idle => {
                    out.push(ReorderAct::Pop { w });
                }
                SinkWorkerObs::Parked => {
                    if s.wake_closed || s.wake_tokens > 0 {
                        out.push(ReorderAct::RecvWake { w });
                    }
                }
                SinkWorkerObs::Exec { .. } => {
                    out.push(ReorderAct::Complete { w });
                }
                SinkWorkerObs::Flushing { .. } => {
                    out.push(ReorderAct::Flush { w });
                }
                SinkWorkerObs::Exited => {}
            }
        }
    }
    fn step(&self, s: ReorderSpecState, a: ReorderAct) -> Option<ReorderSpecState> {
        match a {
            ReorderAct::IdleDone => {
                if sink_spec_terminated(s) {
                    Some(s)
                } else {
                    None
                }
            }
            ReorderAct::Pop { w } => {
                if !matches!(sink_get_w(s, w), SinkWorkerObs::Idle) {
                    return None;
                }
                if s.pending_units == 0 {
                    return Some(sink_set_w(s, w, SinkWorkerObs::Exited));
                }
                match sink_spec_admissible(s) {
                    Some((u, is_exact)) => {
                        let resv: u8 = if u == 0 || is_exact { 0 } else { 1 };
                        let ns = ReorderSpecState {
                            heap_mask: s.heap_mask & !(1 << u),
                            in_flight_reserved: s.in_flight_reserved + resv,
                            ..s
                        };
                        Some(sink_set_w(
                            ns,
                            w,
                            SinkWorkerObs::Exec {
                                unit: u,
                                reserved: resv,
                            },
                        ))
                    }
                    None => {
                        let mut ws = s;
                        ws.parked_waiters += 1;
                        Some(sink_set_w(ws, w, SinkWorkerObs::Parked))
                    }
                }
            }
            ReorderAct::RecvWake { w } => {
                if !matches!(sink_get_w(s, w), SinkWorkerObs::Parked) {
                    return None;
                }
                if s.wake_closed {
                    return Some(sink_set_w(s, w, SinkWorkerObs::Exited));
                }
                if s.wake_tokens == 0 {
                    return None;
                }
                let mut ws = s;
                ws.wake_tokens -= 1;
                Some(sink_set_w(ws, w, SinkWorkerObs::Idle))
            }
            ReorderAct::Complete { w } => {
                let SinkWorkerObs::Exec { unit, reserved } = sink_get_w(s, w) else {
                    return None;
                };
                let mut ns = s;
                ns.in_flight_reserved = ns.in_flight_reserved.saturating_sub(reserved);
                if unit == 0 {
                    ns.heap_mask |= 1 << 1;
                    ns.dir1_listed = true;
                    ns.dir1_err_pending = true;
                } else {
                    if ns.pending_units > 0 {
                        ns.pending_units -= 1;
                    }
                    ns.ready_mask |= 1 << unit;
                    ns.buffered_bytes += 1;
                }
                Some(sink_spec_claim(ns, w))
            }
            ReorderAct::Flush { w } => {
                let SinkWorkerObs::Flushing {
                    chunk_bytes,
                    chunk_errs,
                    chunk_seq,
                } = sink_get_w(s, w)
                else {
                    return None;
                };
                let mut ns = s;
                let (fs, fl) = seq_concat(ns.flushed_seq, ns.flushed_len, chunk_seq, chunk_bytes);
                ns.flushed_seq = fs;
                ns.flushed_len = fl;
                ns.flushed_errs += chunk_errs;
                ns.flushing = false;
                ns.active_flush_bytes = 0;
                Some(sink_spec_claim(ns, w))
            }
        }
    }
    fn check(&self, s: ReorderSpecState, broken: &mut Vec<verify::FailureId>) {
        let expected_1234 = 1 | (2 << 3) | (3 << 6) | (4 << 9);
        for i in 0..s.flushed_len {
            let got_d = ((s.flushed_seq >> (i as u16 * 3)) & 7) as u8;
            if got_d != i + 1 {
                broken.push(verify::FailureId::invariant(
                    "reorder_sink",
                    verify::FailureKind::Custom("exact_dfs_order"),
                ));
            }
        }
        if sink_live_bytes(s) > SPEC_HARD_CAP + 1 {
            broken.push(verify::FailureId::invariant(
                "reorder_sink",
                verify::FailureKind::Custom("hard_memory_bound"),
            ));
        }
        if !s.wake_closed {
            let parked = (if matches!(s.w0, SinkWorkerObs::Parked) {
                1
            } else {
                0
            }) + (if matches!(s.w1, SinkWorkerObs::Parked) {
                1
            } else {
                0
            });
            if parked != s.parked_waiters + s.wake_tokens {
                broken.push(verify::FailureId::invariant(
                    "reorder_sink",
                    verify::FailureKind::Custom("no_lost_wake"),
                ));
            }
        }
        if sink_spec_terminated(s)
            && (s.flushed_len != 4
                || s.flushed_seq != expected_1234
                || s.flushed_errs != 1
                || !s.had_error
                || s.buffered_bytes != 0
                || s.in_flight_reserved != 0)
        {
            broken.push(verify::FailureId::invariant(
                "reorder_sink",
                verify::FailureKind::Custom("complete_ordered_drain"),
            ));
        }
    }
}

impl verify::Named<ReorderAct> for ReorderSinkSpec {
    fn action_name(&self, a: ReorderAct) -> String {
        match a {
            ReorderAct::Pop { w } => format!("w{w}_pop"),
            ReorderAct::RecvWake { w } => format!("w{w}_recv_wake"),
            ReorderAct::Complete { w } => format!("w{w}_complete"),
            ReorderAct::Flush { w } => format!("w{w}_flush"),
            ReorderAct::IdleDone => "terminated".to_string(),
        }
    }
}

/// Live worker lease held against the real `WalkState` inside `ReorderSinkSut`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RealWorkerSlot {
    Idle,
    Parked,
    ExecDir {
        dir_id: u32,
        depth: u32,
    },
    ExecFiles {
        dir_id: u32,
        batch_idx: u32,
        reserved: usize,
    },
    Flushing {
        out_chunk: Vec<u8>,
        err_chunk: Vec<String>,
    },
    Exited,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirSlotSnap {
    pub dir_rel: String,
    pub rel_off: u32,
    pub parent_dir_id: u32,
    pub parent_step_idx: u32,
    pub dfs_lo: usize,
    pub dfs_hi: usize,
    pub listed: bool,
    pub errors_emitted: bool,
    pub walk_errors: Vec<String>,
    pub plan: Vec<PlanStep>,
    pub batches: Vec<Option<Vec<u8>>>,
    pub batch_done: Vec<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkItemSnap {
    Dir {
        dir_id: u32,
        dfs_key: usize,
        depth: u32,
    },
    Files {
        dir_id: u32,
        dfs_key: usize,
        step_idx: u32,
        batch_idx: u32,
        reserved: usize,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkerSlotSnap {
    Idle,
    Parked,
    ExecDir {
        dir_id: u32,
        depth: u32,
    },
    ExecFiles {
        dir_id: u32,
        batch_idx: u32,
        reserved: usize,
    },
    Flushing {
        out_bytes: Vec<u8>,
        err_chunk: Vec<String>,
    },
    Exited,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReorderSnap {
    pub dirs: Vec<DirSlotSnap>,
    pub work_heap: Vec<WorkItemSnap>,
    pub frontier: Vec<FrontierFrame>,
    pub coalesce_out: Vec<u8>,
    pub coalesce_err: Vec<String>,
    pub buffered_bytes: usize,
    pub in_flight_reserved: usize,
    pub active_flush_bytes: usize,
    pub peak_buffered_bytes: usize,
    pub pending_units: usize,
    pub parked_waiters: usize,
    pub flushing: bool,
    pub printed_any: bool,
    pub matched: bool,
    pub had_error: bool,
    pub flushes_done: usize,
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
#[derive()]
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

pub fn make_dummy_file_batch(order_pos: u32) -> FileBatch {
    let mut names = Vec::with_capacity(3);
    names.push(b'f');
    names.push(0);
    FileBatch {
        names,
        spans: vec![walker::RawDirItem {
            off: 0,
            len: 1,
            kind: sys::FileKind::File,
            ino: 0,
            meta: walker::BulkMeta::default(),
        }],
        order_pos,
    }
}

pub fn unit_for_work_item(item: &WorkItem) -> u8 {
    match item {
        WorkItem::Dir(_) => 0,
        WorkItem::Files(ft) => {
            if ft.dir_id == 1 {
                1
            } else {
                (ft.batch_idx + 2) as u8
            }
        }
    }
}

pub fn pack_bytes_seq(data: &[u8]) -> (u16, u8) {
    let mut seq: u16 = 0;
    let mut len: u8 = 0;
    for i in 0..data.len() {
        let b = data[i];
        let d: u8 = if (b'1'..=b'4').contains(&b) {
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

pub fn observe_worker_slot(slot: &RealWorkerSlot) -> SinkWorkerObs {
    match slot {
        RealWorkerSlot::Idle => SinkWorkerObs::Idle,
        RealWorkerSlot::Parked => SinkWorkerObs::Parked,
        RealWorkerSlot::ExecDir { .. } => SinkWorkerObs::Exec {
            unit: 0,
            reserved: 0,
        },
        RealWorkerSlot::ExecFiles {
            dir_id,
            batch_idx,
            reserved,
        } => {
            let u: u8 = if *dir_id == 1 {
                1
            } else {
                (*batch_idx + 2) as u8
            };
            SinkWorkerObs::Exec {
                unit: u,
                reserved: *reserved as u8,
            }
        }
        RealWorkerSlot::Flushing {
            out_chunk,
            err_chunk,
        } => {
            let (cs, cb) = pack_bytes_seq(&out_chunk[..]);
            SinkWorkerObs::Flushing {
                chunk_bytes: cb,
                chunk_errs: err_chunk.len() as u8,
                chunk_seq: cs,
            }
        }
        RealWorkerSlot::Exited => SinkWorkerObs::Exited,
    }
}

impl ReorderSinkSut {
    pub fn fresh() -> ReorderSinkSut {
        let mut opts = Options::new();
        opts.sort_mode = SortMode::Path;
        let cfg = WalkRunCfg {
            color: false,
            sink_mode: SinkMode::Buffer,
            caps: ReorderCaps {
                soft_cap: SPEC_SOFT_CAP as usize,
                hard_cap: SPEC_HARD_CAP as usize,
                flush_bytes: SPEC_FLUSH_BYTES as usize,
            },
            sub_batch_cap: 16,
            unit_reserve: 1,
            max_free_bufs: 4,
        };
        let mut ws = WalkState {
            dirs: vec![new_dir_slot(0, 0, 0, ROOT_DFS_HI)],
            dig_bank: walker::DigBank::new(),
            work_heap: Vec::new(),
            frontier: vec![FrontierFrame {
                dir_id: 0,
                step_idx: 0,
            }],
            coalesce_out: Vec::new(),
            spare_out: Vec::new(),
            free_bufs: Vec::new(),
            coalesce_err: Vec::new(),
            buffered_bytes: 0,
            in_flight_reserved: 0,
            active_flush_bytes: 0,
            peak_buffered_bytes: 0,
            pending_units: 0,
            parked_waiters: 0,
            flushing: false,
            printed_any: false,
            totals: Totals::default(),
            matched: false,
            had_error: false,
            epipe: false,
            write_errno: 0,
            flushes_done: 0,
            heap_scan_queue: Vec::new(),
        };
        let subdirs: Vec<PendingChildDir> = vec![PendingChildDir {
            rel: path_bytes(b"d1"),
            path_cstr: walker::new_cstr("root/d1".as_bytes()),
            rel_off: 5,
            order_pos: 0,
        }];
        let batches: Vec<FileBatch> = vec![
            make_dummy_file_batch(1),
            make_dummy_file_batch(2),
            make_dummy_file_batch(3),
        ];
        publish_dir_plan(
            &mut ws,
            0,
            0,
            Vec::new(),
            walker::new_cstr("root".as_bytes()),
            5,
            walker::DirIgnore::root(false),
            Vec::new(),
            Vec::new(),
            subdirs,
            batches,
            4,
            None,
            false,
            &opts,
            cfg.max_free_bufs,
        );
        ReorderSinkSut {
            ws,
            opts,
            cfg,
            w0: RealWorkerSlot::Idle,
            w1: RealWorkerSlot::Idle,
            wake_tokens: 0,
            wake_closed: false,
            flushed_seq: 0,
            flushed_len: 0,
            flushed_errs: 0,
        }
    }
}

pub fn take_real_worker(sut: &mut ReorderSinkSut, w: u8) -> RealWorkerSlot {
    if w == 0 {
        std::mem::replace(&mut sut.w0, RealWorkerSlot::Idle)
    } else {
        std::mem::replace(&mut sut.w1, RealWorkerSlot::Idle)
    }
}

pub fn put_real_worker(sut: &mut ReorderSinkSut, w: u8, slot: RealWorkerSlot) {
    if w == 0 {
        sut.w0 = slot;
    } else {
        sut.w1 = slot;
    }
}

pub fn apply_real_lease(sut: &mut ReorderSinkSut, w: u8, lease: FlushLease) {
    if lease.close_wake {
        sut.wake_closed = true;
    } else if lease.wake_n > 0 {
        sut.wake_tokens += lease.wake_n as u8;
    }
    if lease.took {
        put_real_worker(
            sut,
            w,
            RealWorkerSlot::Flushing {
                out_chunk: lease.out_chunk,
                err_chunk: lease.err_chunk,
            },
        );
    } else {
        put_real_worker(sut, w, RealWorkerSlot::Idle);
    }
}

pub fn step_real_reorder_sut(
    sut: &mut ReorderSinkSut,
    a: ReorderAct,
) -> Result<(), verify::Refused> {
    match a {
        ReorderAct::IdleDone => {
            if !(matches!(sut.w0, RealWorkerSlot::Exited)
                && matches!(sut.w1, RealWorkerSlot::Exited)
                && !sut.ws.flushing)
            {
                return Err(verify::Refused {});
            }
            Ok(())
        }
        ReorderAct::Pop { w } => {
            let cur = take_real_worker(sut, w);
            if !matches!(cur, RealWorkerSlot::Idle) {
                put_real_worker(sut, w, cur);
                return Err(verify::Refused {});
            }
            match pop_work_item(
                &mut sut.ws,
                sut.cfg,
                PopCfg {
                    cancelled: false,
                    quiet: false,
                },
            ) {
                PopOutcome::Done => {
                    put_real_worker(sut, w, RealWorkerSlot::Exited);
                    Ok(())
                }
                PopOutcome::Wait => {
                    put_real_worker(sut, w, RealWorkerSlot::Parked);
                    Ok(())
                }
                PopOutcome::Work { item, .. } => match item {
                    WorkItem::Dir(dt) => {
                        put_real_worker(
                            sut,
                            w,
                            RealWorkerSlot::ExecDir {
                                dir_id: dt.dir_id,
                                depth: dt.depth,
                            },
                        );
                        Ok(())
                    }
                    WorkItem::Files(ft) => {
                        put_real_worker(
                            sut,
                            w,
                            RealWorkerSlot::ExecFiles {
                                dir_id: ft.dir_id,
                                batch_idx: ft.batch_idx,
                                reserved: ft.reserved,
                            },
                        );
                        Ok(())
                    }
                },
            }
        }
        ReorderAct::RecvWake { w } => {
            let cur = take_real_worker(sut, w);
            if !matches!(cur, RealWorkerSlot::Parked) {
                put_real_worker(sut, w, cur);
                return Err(verify::Refused {});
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
                Err(verify::Refused {})
            }
        }
        ReorderAct::Complete { w } => {
            let cur = take_real_worker(sut, w);
            match cur {
                RealWorkerSlot::ExecDir { dir_id, depth } => {
                    let b1: Vec<FileBatch> = vec![make_dummy_file_batch(0)];
                    let errs: Vec<String> = vec!["hgrep: root/d1: Permission denied".to_string()];
                    publish_dir_plan(
                        &mut sut.ws,
                        dir_id,
                        depth,
                        path_bytes(b"d1"),
                        walker::new_cstr("root/d1".as_bytes()),
                        5,
                        walker::DirIgnore::root(false),
                        Vec::new(),
                        errs,
                        Vec::new(),
                        b1,
                        1,
                        None,
                        true,
                        &sut.opts,
                        sut.cfg.max_free_bufs,
                    );
                    let lease = claim_flush_and_wakes(&mut sut.ws, &sut.opts, sut.cfg);
                    apply_real_lease(sut, w, lease);
                    Ok(())
                }
                RealWorkerSlot::ExecFiles {
                    dir_id,
                    batch_idx,
                    reserved,
                } => {
                    let u: u8 = if dir_id == 1 {
                        1
                    } else {
                        (batch_idx + 2) as u8
                    };
                    let mut payload = Vec::with_capacity(1);
                    payload.push(b'0' + u);
                    let bres = BatchResult {
                        out: payload,
                        errs: Vec::new(),
                        totals: Totals {
                            searches: 1,
                            matched_files: 1,
                            bytes: 1,
                            lines: 1,
                            matches: 1,
                            ..Totals::default()
                        },
                        matched: true,
                        had_error: false,
                        starts_with_sep: false,
                        set_printed_any: true,
                    };
                    let lease = finish_batch_chunk_state(
                        &mut sut.ws,
                        &sut.opts,
                        sut.cfg,
                        dir_id,
                        batch_idx,
                        bres,
                        true,
                        reserved,
                        None,
                    );
                    apply_real_lease(sut, w, lease);
                    Ok(())
                }
                other => {
                    put_real_worker(sut, w, other);
                    Err(verify::Refused {})
                }
            }
        }
        ReorderAct::Flush { w } => {
            let cur = take_real_worker(sut, w);
            match cur {
                RealWorkerSlot::Flushing {
                    out_chunk,
                    err_chunk,
                } => {
                    let (cs, cb) = pack_bytes_seq(&out_chunk[..]);
                    let (ns, nl) = seq_concat(sut.flushed_seq, sut.flushed_len, cs, cb);
                    sut.flushed_seq = ns;
                    sut.flushed_len = nl;
                    sut.flushed_errs += err_chunk.len() as u8;
                    let recycled = Vec::with_capacity(out_chunk.capacity());
                    let lease = finish_flush_step_state(&mut sut.ws, &sut.opts, sut.cfg, recycled);
                    apply_real_lease(sut, w, lease);
                    Ok(())
                }
                other => {
                    put_real_worker(sut, w, other);
                    Err(verify::Refused {})
                }
            }
        }
    }
}

pub fn vec_from_bytes_view(v: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(v.len());
    for i in 0..v.len() {
        out.push(v[i]);
    }
    out
}

pub fn bytes_from_vec(v: &[u8]) -> Vec<u8> {
    let mut b = Vec::with_capacity(v.len());
    if !v.is_empty() {
        b.extend_from_slice(v);
    }
    b
}

pub fn save_worker_slot(slot: &RealWorkerSlot) -> WorkerSlotSnap {
    match slot {
        RealWorkerSlot::Idle => WorkerSlotSnap::Idle,
        RealWorkerSlot::Parked => WorkerSlotSnap::Parked,
        RealWorkerSlot::ExecDir { dir_id, depth } => WorkerSlotSnap::ExecDir {
            dir_id: *dir_id,
            depth: *depth,
        },
        RealWorkerSlot::ExecFiles {
            dir_id,
            batch_idx,
            reserved,
        } => WorkerSlotSnap::ExecFiles {
            dir_id: *dir_id,
            batch_idx: *batch_idx,
            reserved: *reserved,
        },
        RealWorkerSlot::Flushing {
            out_chunk,
            err_chunk,
        } => WorkerSlotSnap::Flushing {
            out_bytes: vec_from_bytes_view(&out_chunk[..]),
            err_chunk: err_chunk.to_vec(),
        },
        RealWorkerSlot::Exited => WorkerSlotSnap::Exited,
    }
}

pub fn restore_worker_slot(snap: &WorkerSlotSnap) -> RealWorkerSlot {
    match snap {
        WorkerSlotSnap::Idle => RealWorkerSlot::Idle,
        WorkerSlotSnap::Parked => RealWorkerSlot::Parked,
        WorkerSlotSnap::ExecDir { dir_id, depth } => RealWorkerSlot::ExecDir {
            dir_id: *dir_id,
            depth: *depth,
        },
        WorkerSlotSnap::ExecFiles {
            dir_id,
            batch_idx,
            reserved,
        } => RealWorkerSlot::ExecFiles {
            dir_id: *dir_id,
            batch_idx: *batch_idx,
            reserved: *reserved,
        },
        WorkerSlotSnap::Flushing {
            out_bytes,
            err_chunk,
        } => RealWorkerSlot::Flushing {
            out_chunk: bytes_from_vec(&out_bytes[..]),
            err_chunk: err_chunk.to_vec(),
        },
        WorkerSlotSnap::Exited => RealWorkerSlot::Exited,
    }
}

impl verify::Snapshot<ReorderSnap> for ReorderSinkSut {
    fn save(&self) -> ReorderSnap {
        let mut dirs = Vec::with_capacity(self.ws.dirs.len());
        for di in 0..self.ws.dirs.len() {
            let mut bs = Vec::with_capacity(self.ws.dirs[di].batches.len());
            for bi in 0..self.ws.dirs[di].batches.len() {
                match &self.ws.dirs[di].batches[bi] {
                    None => {
                        bs.push(None);
                    }
                    Some(br) => {
                        bs.push(Some(vec_from_bytes_view(&br.out[..])));
                    }
                }
            }
            dirs.push(DirSlotSnap {
                dir_rel: path_lossy(&self.ws.dirs[di].dir_rel[..]),
                rel_off: self.ws.dirs[di].rel_off,
                parent_dir_id: self.ws.dirs[di].parent_dir_id,
                parent_step_idx: self.ws.dirs[di].parent_step_idx,
                dfs_lo: self.ws.dirs[di].dfs_lo,
                dfs_hi: self.ws.dirs[di].dfs_hi,
                listed: self.ws.dirs[di].listed,
                errors_emitted: self.ws.dirs[di].errors_emitted,
                walk_errors: self.ws.dirs[di].walk_errors.clone(),
                plan: self.ws.dirs[di].plan.clone(),
                batches: bs,
                batch_done: self.ws.dirs[di].batch_done.clone(),
            });
        }
        let mut wh = Vec::with_capacity(self.ws.work_heap.len());
        for hi in 0..self.ws.work_heap.len() {
            match &self.ws.work_heap[hi] {
                WorkItem::Dir(dt) => {
                    wh.push(WorkItemSnap::Dir {
                        dir_id: dt.dir_id,
                        dfs_key: dt.dfs_key,
                        depth: dt.depth,
                    });
                }
                WorkItem::Files(ft) => {
                    wh.push(WorkItemSnap::Files {
                        dir_id: ft.dir_id,
                        dfs_key: ft.dfs_key,
                        step_idx: ft.step_idx,
                        batch_idx: ft.batch_idx,
                        reserved: ft.reserved,
                    });
                }
            }
        }
        ReorderSnap {
            dirs,
            work_heap: wh,
            frontier: self.ws.frontier.clone(),
            coalesce_out: vec_from_bytes_view(&self.ws.coalesce_out[..]),
            coalesce_err: self.ws.coalesce_err.clone(),
            buffered_bytes: self.ws.buffered_bytes,
            in_flight_reserved: self.ws.in_flight_reserved,
            active_flush_bytes: self.ws.active_flush_bytes,
            peak_buffered_bytes: self.ws.peak_buffered_bytes,
            pending_units: self.ws.pending_units,
            parked_waiters: self.ws.parked_waiters,
            flushing: self.ws.flushing,
            printed_any: self.ws.printed_any,
            matched: self.ws.matched,
            had_error: self.ws.had_error,
            flushes_done: self.ws.flushes_done,
            w0: save_worker_slot(&self.w0),
            w1: save_worker_slot(&self.w1),
            wake_tokens: self.wake_tokens,
            wake_closed: self.wake_closed,
            flushed_seq: self.flushed_seq,
            flushed_len: self.flushed_len,
            flushed_errs: self.flushed_errs,
        }
    }
    fn restore(&mut self, snap: ReorderSnap) {
        let mut dirs = Vec::with_capacity(snap.dirs.len());
        for di in 0..snap.dirs.len() {
            let mut bs = Vec::with_capacity(snap.dirs[di].batches.len());
            for bi in 0..snap.dirs[di].batches.len() {
                match &snap.dirs[di].batches[bi] {
                    None => {
                        bs.push(None);
                    }
                    Some(bv) => {
                        bs.push(Some(BatchResult {
                            out: bytes_from_vec(&bv[..]),
                            errs: Vec::new(),
                            totals: Totals {
                                searches: 1,
                                matched_files: 1,
                                bytes: bv.len(),
                                lines: 1,
                                matches: 1,
                                ..Totals::default()
                            },
                            matched: true,
                            had_error: false,
                            starts_with_sep: false,
                            set_printed_any: true,
                        }));
                    }
                }
            }
            let mut cstr_b = Vec::with_capacity(snap.dirs[di].dir_rel.len() + 6);
            cstr_b.extend_from_slice("root".as_bytes());
            if !snap.dirs[di].dir_rel.is_empty() {
                cstr_b.push(b'/');
                cstr_b.extend_from_slice(snap.dirs[di].dir_rel.as_bytes());
            }
            dirs.push(DirSlot {
                dir_rel: path_bytes(snap.dirs[di].dir_rel.as_bytes()),
                dir_cstr: make_cstr_bytes(&cstr_b[..]),
                rel_off: snap.dirs[di].rel_off,
                parent_dir_id: snap.dirs[di].parent_dir_id,
                parent_step_idx: snap.dirs[di].parent_step_idx,
                dfs_lo: snap.dirs[di].dfs_lo,
                dfs_hi: snap.dirs[di].dfs_hi,
                listed: snap.dirs[di].listed,
                errors_emitted: snap.dirs[di].errors_emitted,
                walk_errors: snap.dirs[di].walk_errors.clone(),
                plan: snap.dirs[di].plan.clone(),
                batches: bs,
                batch_done: snap.dirs[di].batch_done.clone(),
            });
        }
        let mut wh = Vec::with_capacity(snap.work_heap.len());
        for hi in 0..snap.work_heap.len() {
            match snap.work_heap[hi] {
                WorkItemSnap::Dir {
                    dir_id,
                    dfs_key,
                    depth,
                } => {
                    wh.push(WorkItem::Dir(DirTask {
                        dir_id,
                        dfs_key,
                        depth,
                        rel: path_bytes(b"d1"),
                        path_cstr: walker::new_cstr("root/d1".as_bytes()),
                        rel_off: 5,
                        dig_id: 0,
                        ancestors: Vec::new(),
                        inline_ok: false,
                    }));
                }
                WorkItemSnap::Files {
                    dir_id,
                    dfs_key,
                    step_idx,
                    batch_idx,
                    reserved,
                } => {
                    let fb = make_dummy_file_batch(step_idx);
                    wh.push(WorkItem::Files(FileTask {
                        dir_id,
                        dfs_key,
                        step_idx,
                        batch_idx,
                        at: 0,
                        names: fb.names,
                        spans: fb.spans,
                        reserved,
                        deferred_huge: false,
                    }));
                }
            }
        }
        self.ws = WalkState {
            dirs,
            dig_bank: walker::DigBank::new(),
            work_heap: wh,
            frontier: snap.frontier.clone(),
            coalesce_out: bytes_from_vec(&snap.coalesce_out[..]),
            spare_out: Vec::new(),
            free_bufs: Vec::new(),
            coalesce_err: snap.coalesce_err.clone(),
            buffered_bytes: snap.buffered_bytes,
            in_flight_reserved: snap.in_flight_reserved,
            active_flush_bytes: snap.active_flush_bytes,
            peak_buffered_bytes: snap.peak_buffered_bytes,
            pending_units: snap.pending_units,
            parked_waiters: snap.parked_waiters,
            flushing: snap.flushing,
            printed_any: snap.printed_any,
            matched: snap.matched,
            had_error: snap.had_error,
            flushes_done: snap.flushes_done,
            totals: Totals::default(),
            epipe: false,
            write_errno: 0,
            heap_scan_queue: Vec::new(),
        };
        self.w0 = restore_worker_slot(&snap.w0);
        self.w1 = restore_worker_slot(&snap.w1);
        self.wake_tokens = snap.wake_tokens;
        self.wake_closed = snap.wake_closed;
        self.flushed_seq = snap.flushed_seq;
        self.flushed_len = snap.flushed_len;
        self.flushed_errs = snap.flushed_errs;
    }
}

impl verify::Sut<ReorderSpecState, ReorderAct> for ReorderSinkSut {
    fn reset(&mut self) {
        *self = ReorderSinkSut::fresh();
    }
    fn observe(&self) -> ReorderSpecState {
        let mut heap_mask: u8 = 0;
        for i in 0..self.ws.work_heap.len() {
            let u = unit_for_work_item(&self.ws.work_heap[i]);
            heap_mask |= 1 << u;
        }
        let dir1_listed = self.ws.dirs.len() > 1 && self.ws.dirs[1].listed;
        let dir1_err_pending = self.ws.dirs.len() > 1
            && self.ws.dirs[1].listed
            && !self.ws.dirs[1].errors_emitted
            && !self.ws.dirs[1].walk_errors.is_empty();
        let mut ready_mask: u8 = 0;
        if self.ws.dirs.len() > 1
            && !self.ws.dirs[1].batch_done.is_empty()
            && self.ws.dirs[1].batches[0].is_some()
        {
            ready_mask |= 1 << 1;
        }
        for bi in 0..self.ws.dirs[0].batches.len() {
            if self.ws.dirs[0].batches[bi].is_some() {
                ready_mask |= 1 << (bi + 2) as u8;
            }
        }
        let frontier_pos: u8 = if self.ws.frontier.is_empty() {
            5
        } else {
            let top = self.ws.frontier[self.ws.frontier.len() - 1];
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
        let (c_seq, c_len) = pack_bytes_seq(&self.ws.coalesce_out[..]);
        ReorderSpecState {
            w0: observe_worker_slot(&self.w0),
            w1: observe_worker_slot(&self.w1),
            heap_mask,
            dir1_listed,
            dir1_err_pending,
            ready_mask,
            frontier_pos,
            buffered_bytes: self.ws.buffered_bytes as u8,
            in_flight_reserved: self.ws.in_flight_reserved as u8,
            coalesce_bytes: c_len,
            coalesce_seq: c_seq,
            coalesce_errs: self.ws.coalesce_err.len() as u8,
            active_flush_bytes: self.ws.active_flush_bytes as u8,
            flushing: self.ws.flushing,
            pending_units: self.ws.pending_units as u8,
            parked_waiters: self.ws.parked_waiters as u8,
            wake_tokens: self.wake_tokens,
            wake_closed: self.wake_closed,
            had_error: self.ws.had_error,
            flushed_seq: self.flushed_seq,
            flushed_len: self.flushed_len,
            flushed_errs: self.flushed_errs,
        }
    }
    fn apply(&mut self, a: ReorderAct) -> Result<(), verify::Refused> {
        step_real_reorder_sut(self, a)?;
        Ok(())
    }
}

#[test]
fn bgrep_worker_sizing_cap_explicit_j_honor_and_scratch_dir_buffer_shrinking_bounds() {
    assert_eq!(PAR_AUTO_MAX_WORKERS, 16);
    {
        let cpus = os::cpu_count();
        let max_auto: usize = if cpus <= 1 {
            1
        } else if cpus > PAR_AUTO_MAX_WORKERS {
            PAR_AUTO_MAX_WORKERS
        } else {
            cpus
        };
        let auto_w = par_threads(0);
        assert!(auto_w >= 1 && auto_w <= max_auto);
        assert_eq!(par_threads(1), 1);
        assert_eq!(par_threads(7), 7);
        assert_eq!(par_threads(16), 16);
        assert_eq!(par_threads(PAR_MAX_WORKERS + 10), PAR_MAX_WORKERS);
    };
    let mut warm = Vec::with_capacity(WALKED_WHOLE_MAX);
    let warm_cap = warm.capacity();
    shrink_scratch_if_large(&mut warm);
    assert_eq!(warm.capacity(), warm_cap);
    let mut bloated = Vec::with_capacity(WALKED_WHOLE_MAX + 8192);
    assert!(bloated.capacity() > WALKED_WHOLE_MAX);
    shrink_scratch_if_large(&mut bloated);
    assert!(bloated.capacity() >= READ_BLOCK && bloated.capacity() <= WALKED_WHOLE_MAX);
    let mut d_ok = Vec::with_capacity(WALKED_WHOLE_MAX);
    let d_cap = d_ok.capacity();
    shrink_dir_buf_if_large(&mut d_ok);
    assert_eq!(d_ok.capacity(), d_cap);
    let mut d_big = Vec::with_capacity(WALKED_WHOLE_MAX + 4096);
    assert!(d_big.capacity() > WALKED_WHOLE_MAX);
    shrink_dir_buf_if_large(&mut d_big);
    assert_eq!(d_big.capacity(), 0);
}

// ---------------------------------------------------------------------------
// Multi-core `-j` / `--threads` flag, slab parity, and huge-file window tests
// ---------------------------------------------------------------------------
#[test]
fn parse_argv_accepts_j_threads_h_forms_and_rejects_invalid_values() {
    assert_eq!(argv_opts(&["needle".to_string()]).unwrap().threads, 0);
    assert_eq!(
        argv_opts(&["-j".to_string(), "0".to_string(), "needle".to_string()])
            .unwrap()
            .threads,
        0
    );
    assert_eq!(
        argv_opts(&["-j0".to_string(), "needle".to_string()])
            .unwrap()
            .threads,
        0
    );
    assert_eq!(
        argv_opts(&["-j".to_string(), "1".to_string(), "needle".to_string()])
            .unwrap()
            .threads,
        1
    );
    assert_eq!(
        argv_opts(&["-j1".to_string(), "needle".to_string()])
            .unwrap()
            .threads,
        1
    );
    assert_eq!(
        argv_opts(&["-j".to_string(), "4".to_string(), "needle".to_string()])
            .unwrap()
            .threads,
        4
    );
    assert_eq!(
        argv_opts(&["-j8".to_string(), "needle".to_string()])
            .unwrap()
            .threads,
        8
    );
    assert_eq!(
        argv_opts(&[
            "--threads".to_string(),
            "2".to_string(),
            "needle".to_string()
        ])
        .unwrap()
        .threads,
        2
    );
    assert_eq!(
        argv_opts(&["--threads=16".to_string(), "needle".to_string()])
            .unwrap()
            .threads,
        16
    );
    assert_eq!(
        argv_opts(&[
            "-H".to_string(),
            "-j".to_string(),
            "2".to_string(),
            "needle".to_string()
        ])
        .unwrap()
        .threads,
        2
    );
    assert!(parse_fails(&["-j".to_string()]));
    assert!(parse_fails(&["--threads".to_string()]));
    assert!(parse_fails(&[
        "-j".to_string(),
        "abc".to_string(),
        "needle".to_string()
    ]));
    assert!(parse_fails(&[
        "-j".to_string(),
        "-1".to_string(),
        "needle".to_string()
    ]));
    assert!(parse_fails(&[
        "-j".to_string(),
        String::new(),
        "needle".to_string()
    ]));
    assert!(parse_fails(&[
        "--threads=".to_string(),
        "needle".to_string()
    ]));
    assert!(parse_fails(&[
        "--threads=xyz".to_string(),
        "needle".to_string()
    ]));
    assert!(parse_fails(&["-jabc".to_string(), "needle".to_string()]));
}

#[test]
fn par_threads_resolves_auto_single_thread_explicit_and_clamped_worker_counts() {
    {
        assert_eq!(par_threads(1), 1);
        assert_eq!(par_threads(2), 2);
        assert_eq!(par_threads(4), 4);
        assert_eq!(par_threads(8), 8);
        assert_eq!(par_threads(32), 32);
        assert_eq!(par_threads(9999), PAR_MAX_WORKERS);
        let auto_w = par_threads(0);
        assert!((1..=PAR_AUTO_MAX_WORKERS).contains(&auto_w));
    };
}

#[test]
fn parallel_dirfd_multi_file_search_matches_sequential_byte_for_byte_across_j_1_2_4_8() {
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_par").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let sub = path::join(&root, "sub");
        let deep = path::join(&sub, "nested");
        sys::Fs::make_dir_all(&deep).unwrap();
        for i in 0..24 {
            let name = if i < 10 {
                format!("f0{i}.txt")
            } else {
                format!("f{i}.txt")
            };
            let p = if i % 5 == 0 {
                path::join(&deep, &name)
            } else if i % 3 == 0 {
                path::join(&sub, &name)
            } else {
                path::join(&root, &name)
            };
            if i == 5 {
                sys::Fs::write(&p, "".as_bytes()).unwrap();
            } else if i == 11 {
                let mut bin = "fn alpha Option warning\n".as_bytes().to_vec();
                bin[4] = 0;
                sys::Fs::write(&p, &bin).unwrap();
            } else if i == 17 {
                sys::Fs::write(
                    &p,
                    "header\r\nOption foo OptionBox\r\nfn helper_17(x) alpha".as_bytes(),
                )
                .unwrap();
            } else if i % 4 == 0 {
                sys::Fs::write(
                    &p,
                    format!("nothing interesting here\nplain line {i}\n").as_bytes(),
                )
                .unwrap();
            } else {
                let extra = if i % 2 == 0 {
                    "WARNING Beta delta\n".to_string()
                } else {
                    format!("warning gamma fn bar_{i}()\n")
                };
                sys::Fs::write(
                    &p,
                    format!("top {i}\nOption one OptionTwo Option\nmid {i}\n{extra}tail {i}\n")
                        .as_bytes(),
                )
                .unwrap();
            }
        }
        assert!(par_parity_ok(&root, &["Option".to_string()]).unwrap());
        assert!(par_parity_ok(&root, &["-c".to_string(), "Option".to_string()]).unwrap());
        assert!(par_parity_ok(&root, &["-l".to_string(), "Option".to_string()]).unwrap());
        assert!(par_parity_ok(&root, &["-o".to_string(), "Option".to_string()]).unwrap());
        assert!(
            par_parity_ok(
                &root,
                &["-o".to_string(), "-c".to_string(), "Option".to_string()]
            )
            .unwrap()
        );
        assert!(par_parity_ok(&root, &["-w".to_string(), "Option".to_string()]).unwrap());
        assert!(
            par_parity_ok(
                &root,
                &["-w".to_string(), "-c".to_string(), "Option".to_string()]
            )
            .unwrap()
        );
        assert!(
            par_parity_ok(
                &root,
                &["-w".to_string(), "-l".to_string(), "Option".to_string()]
            )
            .unwrap()
        );
        assert!(
            par_parity_ok(
                &root,
                &["-w".to_string(), "-o".to_string(), "Option".to_string()]
            )
            .unwrap()
        );
        assert!(
            par_parity_ok(
                &root,
                &["-w".to_string(), "-q".to_string(), "Option".to_string()]
            )
            .unwrap()
        );
        assert!(
            par_parity_ok(
                &root,
                &[
                    "-w".to_string(),
                    "-q".to_string(),
                    "NoSuchWord999".to_string()
                ]
            )
            .unwrap()
        );
        assert!(par_parity_ok(&root, &["-v".to_string(), "Option".to_string()]).unwrap());
        assert!(par_parity_ok(&root, &["-i".to_string(), "warning".to_string()]).unwrap());
        assert!(par_parity_ok(&root, &["-S".to_string(), "warning".to_string()]).unwrap());
        assert!(par_parity_ok(&root, &["-S".to_string(), "WARNING".to_string()]).unwrap());
        assert!(par_parity_ok(&root, &["-F".to_string(), "fn bar_".to_string()]).unwrap());
        assert!(
            par_parity_ok(
                &root,
                &["-C".to_string(), "1".to_string(), "Option".to_string()]
            )
            .unwrap()
        );
        assert!(
            par_parity_ok(
                &root,
                &["-m".to_string(), "1".to_string(), "Option".to_string()]
            )
            .unwrap()
        );
        assert!(
            par_parity_ok(&root, &["--color=always".to_string(), "Option".to_string()]).unwrap()
        );
        assert!(par_parity_ok(&root, &["--json".to_string(), "Option".to_string()]).unwrap());
        assert!(par_parity_ok(&root, &["--heading".to_string(), "Option".to_string()]).unwrap());
        assert!(
            par_parity_ok(
                &root,
                &[
                    "--heading".to_string(),
                    "-C".to_string(),
                    "1".to_string(),
                    "Option".to_string()
                ]
            )
            .unwrap()
        );
        assert!(
            par_parity_ok(
                &root,
                &["--count-matches".to_string(), "Option".to_string()]
            )
            .unwrap()
        );
        assert!(
            par_parity_ok(
                &root,
                &["--files-without-match".to_string(), "Option".to_string()]
            )
            .unwrap()
        );
        assert!(
            par_parity_ok(
                &root,
                &["-r".to_string(), "[$0]".to_string(), "Option".to_string()]
            )
            .unwrap()
        );
        assert!(par_parity_ok(&root, &["fn [a-z0-9_]+\\(".to_string()]).unwrap());
        assert!(par_parity_ok(&root, &["alpha|beta|gamma|delta".to_string()]).unwrap());
        assert!(par_parity_ok(&root, &["-q".to_string(), "gamma".to_string()]).unwrap());
        assert!(
            par_parity_ok(
                &root,
                &["-q".to_string(), "definitely_absent_token".to_string()]
            )
            .unwrap()
        );
    };
}

#[test]
fn parallel_single_file_window_scan_matches_sequential_across_j_1_2_4_8_and_dense_render_wave() {
    // Run on real pool workers (matching `bgrep.main`): the 1,300-line x 16-case x 4-width matrix
    // exceeds the BIR VM's non-freeing 64 MiB byte cap under `Tasks.Deterministic`.
    {
        let _layers = layers(&["PoolTasks"]);
        // 1,300 lines with > 1,024 hits for `line` to exercise the second parallel `par_render_slices` wave,
        // plus no trailing newline on the final line.
        let mut buf = Vec::with_capacity(65536);
        for i in 0..1300 {
            if i % 7 == 0 {
                buf.extend_from_slice(
                    format!("line {i}: Option OptionBox WARN fn work_{i}()\n").as_bytes(),
                );
            } else if i == 1299 {
                buf.extend_from_slice("line 1299: final Option without newline".as_bytes());
            } else {
                buf.extend_from_slice(format!("line {i}: plain payload alpha {i}\n").as_bytes());
            }
        }
        let data = &buf[..];
        let cases: Vec<Vec<String>> = vec![
            vec!["Option".to_string()],
            vec!["-w".to_string(), "Option".to_string()],
            vec!["-w".to_string(), "-c".to_string(), "Option".to_string()],
            vec!["-w".to_string(), "-l".to_string(), "Option".to_string()],
            vec!["-w".to_string(), "-o".to_string(), "Option".to_string()],
            vec!["-w".to_string(), "-q".to_string(), "Option".to_string()],
            vec!["-i".to_string(), "warn".to_string()],
            vec!["-v".to_string(), "Option".to_string()],
            vec!["--color=always".to_string(), "Option".to_string()],
            vec!["--json".to_string(), "Option".to_string()],
            vec!["--json".to_string(), "-c".to_string(), "Option".to_string()],
            vec!["--json".to_string(), "-l".to_string(), "Option".to_string()],
            vec!["fn [a-z0-9_]+\\(".to_string()],
            vec!["line".to_string()],
            vec!["--json".to_string(), "line".to_string()],
            vec!["-o".to_string(), "line".to_string()],
        ];
        for ci in 0..cases.len() {
            let opts = parse_argv(&cases[ci][..]).unwrap();
            let color = matches!(opts.color, sys::ColorMode::Always);
            let (st1, o1) = window_out_for(data, &opts, color, 1).unwrap();
            if opts.json && !opts.quiet {
                assert!(valid_json_stream(&o1));
            }
            let widths: [usize; 3] = [2, 4, 8];
            for wi in 0..3 {
                let (stw, ow) = window_out_for(data, &opts, color, widths[wi]).unwrap();
                assert_eq!(ow, o1);
                assert_eq!(stw.matched_lines, st1.matched_lines);
                assert_eq!(stw.matches, st1.matches);
                assert_eq!(stw.base, st1.base);
                if !(opts.quiet
                    || matches!(opts.mode, Mode::List)
                    || matches!(opts.mode, Mode::Count))
                {
                    assert_eq!(stw.line_no, st1.line_no);
                }
            }
        }
        // Single giant line with no newline produces exactly 1 slice.
        let single = "one_giant_unbroken_line_without_newline"
            .as_bytes()
            .to_vec();
        let ranges = split_line_slices(&single[..], 8);
        assert!(ranges.len() == 1 && ranges[0].start == 0 && ranges[0].end == single.len());
    };
}

#[test]
fn par_search_dir_closes_all_dirfd_and_file_descriptors_when_stdout_flush_fails() {
    if os::target_os() == 2 {
        return;
    }
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_fd").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let match_path = path::join(&root, "a_hit.txt");
        sys::Fs::write(&match_path, "Option pending\n".as_bytes()).unwrap();
        let huge_path = path::join(&root, "b_huge.txt");
        let big = vec![97; HUGE + 64];
        sys::Fs::write(&huge_path, &big).unwrap();
        let argv: Vec<String> = vec!["Option".to_string()];
        let opts = parse_argv(&argv[..]).unwrap();
        let e = Engine::new(&opts).unwrap();
        let mut totals = Totals {
            searches: 0,
            matched_files: 0,
            bytes: 0,
            lines: 0,
            matches: 0,
            ..Totals::default()
        };
        let mut sink = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        let saved = os::Libc::fcntl(1, 0, 10).unwrap();
        os::close_quiet(os::from_raw(1));
        let ro = os::Libc::open("/dev/null", 0, 0).unwrap();
        let probe_before = os::Libc::open("/dev/null", 0, 0).unwrap();
        os::close_quiet(os::from_raw(probe_before));
        let failed = (|| -> Result<bool, os::Errno> {
            let _out = par_search_dir(
                root.as_bytes(),
                RootPrefix::Keep,
                None,
                &[],
                &opts,
                &e,
                false,
                4,
                SinkMode::Flush,
                &mut totals,
                &mut sink,
                &mut ctx,
            )?;
            Ok(false)
        })()
        .unwrap_or(true);
        let probe_after = os::Libc::open("/dev/null", 0, 0).unwrap();
        os::close_quiet(os::from_raw(probe_after));
        os::close_quiet(os::from_raw(ro));
        let restored = os::Libc::fcntl(saved, 0, 1).unwrap();
        os::close_quiet(os::from_raw(saved));
        assert!(ro == 1 && restored == 1);
        assert!(failed);
        assert_eq!(probe_after, probe_before);
    };
}

#[test]
fn huge_search_par_matches_j_1_byte_for_byte_on_8_mib_file_including_json_c() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_huge").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let path = path::join(&root, "big.log");
        let mut big = Vec::with_capacity(PAR_HUGE_MIN + 262144);
        let pad = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n".to_string();
        let mut i: usize = 0;
        while big.len() < PAR_HUGE_MIN + 65536 {
            if i.is_multiple_of(8192) {
                big.extend_from_slice(format!("hit {i} Option alpha Option\r\n").as_bytes());
            } else {
                big.extend_from_slice(pad.as_bytes());
            }
            i += 1;
        }
        big.extend_from_slice("tail Option without newline".as_bytes());
        let wf = sys::Fs::open(&path, sys::OpenHow::Truncate).unwrap();

        sys::Fs::write_all(&wf, &big[..]).unwrap();
        let cases: Vec<Vec<String>> = vec![
            vec!["Option".to_string()],
            vec!["-c".to_string(), "Option".to_string()],
            vec!["-l".to_string(), "Option".to_string()],
            vec!["--json".to_string(), "Option".to_string()],
            vec!["-c".to_string(), "--json".to_string(), "Option".to_string()],
            vec!["-l".to_string(), "--json".to_string(), "Option".to_string()],
            vec!["[0-9]{4} Option".to_string()],
        ];
        for ci in 0..cases.len() {
            let (h1, o1) = huge_file_run(&path, &cases[ci].clone(), 1).unwrap();
            let (h4, o4) = huge_file_run(&path, &cases[ci].clone(), 4).unwrap();
            assert_eq!(h4.matched, h1.matched);
            assert_eq!(h4.matched_lines, h1.matched_lines);
            assert_eq!(h4.matches, h1.matches);
            assert_eq!(h4.searched, h1.searched);
            let case_opts = parse_argv(&cases[ci][..]).unwrap();
            if case_opts.json {
                assert_eq!(
                    strip_json_elapsed(&o4).unwrap(),
                    strip_json_elapsed(&o1).unwrap()
                );
                assert!(valid_json_stream(&o1));
            } else {
                assert_eq!(o4, o1);
            }
        }
        let (hj, oj) =
            huge_file_run(&path, &["--json".to_string(), "Option".to_string()], 1).unwrap();
        let (hc, oc) = huge_file_run(
            &path,
            &["-c".to_string(), "--json".to_string(), "Option".to_string()],
            1,
        )
        .unwrap();
        let (hl, ol) = huge_file_run(
            &path,
            &["-l".to_string(), "--json".to_string(), "Option".to_string()],
            1,
        )
        .unwrap();
        assert!(
            hc.matched_lines == hj.matched_lines
                && strip_json_elapsed(&oc).unwrap() == strip_json_elapsed(&oj).unwrap()
        );
        assert!(
            hl.matched_lines == hj.matched_lines
                && strip_json_elapsed(&ol).unwrap() == strip_json_elapsed(&oj).unwrap()
        );
    };
}

#[test]
fn multiline_summary_direct_plain_blocks_huge_mmap_and_p_capture_elision() {
    let ml_doc =
        "alpha\n  detail: beta\nskip\nalpha\n  detaildetail: beta\nalpha\n  detail: gamma\n"
            .to_string();
    assert_eq!(
        whole_out(
            &ml_doc,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-U".to_string(),
                "-P".to_string(),
                "-c".to_string(),
                "(alpha)\\n  (detail)+: (?=beta)".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "2\n"
    );
    assert_eq!(
        whole_out(
            &ml_doc,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-U".to_string(),
                "-P".to_string(),
                "--count-matches".to_string(),
                "(alpha)\\n  (detail)+: (?=beta)".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "2\n"
    );
    assert_eq!(
        whole_out(
            &ml_doc,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-U".to_string(),
                "-P".to_string(),
                "(alpha)\\n  (detail)+: (?=beta)".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "alpha\n  detail: beta\nalpha\n  detaildetail: beta\n"
    );
    assert_eq!(
        whole_out(
            &ml_doc,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-U".to_string(),
                "-P".to_string(),
                "-m".to_string(),
                "1".to_string(),
                "(alpha)\\n  (detail)+: (?=beta)".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "alpha\n  detail: beta\n"
    );
    assert_eq!(
        whole_out(
            &ml_doc,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-U".to_string(),
                "-P".to_string(),
                "-c".to_string(),
                "-m".to_string(),
                "1".to_string(),
                "(alpha)\\n  (detail)+: (?=beta)".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1\n"
    );
    // Coalescing two matches sharing a line + unterminated final line in direct plain multiline mode.
    let same_ln = "alpha\n  detail: beta and alpha\n  detail: beta".to_string();
    assert_eq!(
        whole_out(
            &same_ln,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-U".to_string(),
                "-P".to_string(),
                "-c".to_string(),
                "(alpha)\\n  (detail)+: (?=beta)".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "2\n"
    );
    assert_eq!(
        whole_out(
            &same_ln,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-U".to_string(),
                "-P".to_string(),
                "(alpha)\\n  (detail)+: (?=beta)".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "alpha\n  detail: beta and alpha\n  detail: beta\n"
    );
    // `-P -r` keeps captures while `-P` without `-r` keeps backreferenced groups.
    assert_eq!(
        whole_out(
            "alpha\n  detail: beta\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-U".to_string(),
                "-P".to_string(),
                "-o".to_string(),
                "-r".to_string(),
                "$1/$2".to_string(),
                "(alpha)\\n  (detail)+: (?=beta)".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "alpha/detail\n"
    );
    assert_eq!(
        whole_out(
            "dup\ndup\ndup\ndiff\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-U".to_string(),
                "-P".to_string(),
                "-c".to_string(),
                "^([a-z]+)\\n\\1$".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1\n"
    );
    // `--stats` under `-U -P -c` still tracks exact matched_lines vs total matches.
    let o_st = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "--stats".to_string(),
        "-U".to_string(),
        "-P".to_string(),
        "-c".to_string(),
        "(alpha)\\n  (detail)+: (?=beta)".to_string(),
    ])
    .unwrap();
    let mut s_st = Vec::new();
    let mut c_st = Ctx::new(0, 0);
    let sh_st = file_shape(&o_st);
    let p_st = make_paint("m.txt".as_bytes(), &o_st, false, sh_st);
    let ml_bytes = ml_doc.as_bytes().to_vec();
    let h_st = search_multiline_slice(
        "m.txt".as_bytes(),
        &o_st,
        &Engine::new(&o_st).unwrap(),
        false,
        &ml_bytes[..],
        BinaryCheck::Checked,
        &mut s_st,
        &mut c_st,
        &p_st,
        sh_st,
    )
    .unwrap();
    assert!(
        h_st.matched
            && h_st.matches == 2
            && h_st.matched_lines == 4
            && to_str(&s_st).unwrap() == "2\n"
    );
    // Huge (`> 2 MiB`) file-backed `-U -P` exercises zero-copy `ReadMap` in `search_multiline_fd`.
    {
        let _layers = layers(&["EmptyEnv", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_up_mmap").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let big_p = path::join(&root, "huge_ml.txt");
        let mut big_b = Vec::with_capacity(2_200_000);
        for _i in 0..105_000 {
            big_b.extend_from_slice("alpha\n  detail: beta\n".as_bytes());
        }
        sys::Fs::write(&big_p.clone(), &text(&to_str(&big_b).unwrap())).unwrap();
        let mut scratch = Vec::new();
        let mut sink = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        let o_hc = argv_opts(&[
            "-I".to_string(),
            "-N".to_string(),
            "-U".to_string(),
            "-P".to_string(),
            "-c".to_string(),
            "(alpha)\\n  (detail)+: (?=beta)".to_string(),
        ])
        .unwrap();
        let h_hc = search_file(
            big_p.clone().as_bytes(),
            &o_hc,
            &Engine::new(&o_hc).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_hc.matched && h_hc.matches == 105_000 && to_str(&sink).unwrap() == "105000\n");
        sink.clear();
        let o_hl = argv_opts(&[
            "-U".to_string(),
            "-P".to_string(),
            "-l".to_string(),
            "(alpha)\\n  (detail)+: (?=beta)".to_string(),
        ])
        .unwrap();
        let h_hl = search_file(
            big_p.clone().as_bytes(),
            &o_hl,
            &Engine::new(&o_hl).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_hl.matched && to_str(&sink).unwrap() == format!("{big_p}\n"));
        sink.clear();
        let o_hm = argv_opts(&[
            "-I".to_string(),
            "-N".to_string(),
            "-U".to_string(),
            "-P".to_string(),
            "-m".to_string(),
            "2".to_string(),
            "(alpha)\\n  (detail)+: (?=beta)".to_string(),
        ])
        .unwrap();
        let h_hm = search_file(
            big_p.as_bytes(),
            &o_hm,
            &Engine::new(&o_hm).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(
            h_hm.matched
                && to_str(&sink).unwrap() == "alpha\n  detail: beta\nalpha\n  detail: beta\n"
        );
    };
}

#[test]
fn v0_1_1_all_9_fixes_par_threads_0_p_ucp_word_u_raw_bytes_w_invalid_utf_8_1024_bounds_stats_json_q_l_t_r_and_p0_match_limit()
 {
    {
        let _layers = layers(&["EmptyEnv", "Tasks.Deterministic"]);
        // Fix 1: par_threads(0) = min(cpus, 16) without /proc/loadavg backoff; explicit -j N up to 32.
        let cpus = os::cpu_count();
        let exp_auto: usize = if cpus <= 1 {
            1
        } else if cpus > PAR_AUTO_MAX_WORKERS {
            PAR_AUTO_MAX_WORKERS
        } else {
            cpus
        };
        assert_eq!(par_threads(0), exp_auto);
        assert!(par_threads(1) == 1 && par_threads(24) == 24 && par_threads(64) == 32);
        // Fix 2: -P UCP \w excludes Mc (Bengali কোন -> ক and ন), while default regex \w keeps কোন.
        assert_eq!(
            whole_out(
                "কোন\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-P".to_string(),
                    "-o".to_string(),
                    "\\w+".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "ক\nন\n"
        );
        assert_eq!(
            whole_out(
                "কোন\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-o".to_string(),
                    "\\w+".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "কোন\n"
        );
        assert_eq!(
            whole_out(
                "কোন\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-P".to_string(),
                    "-o".to_string(),
                    "-w".to_string(),
                    "ক".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "ক\n"
        );
        assert_eq!(
            whole_out(
                "কোন\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-o".to_string(),
                    "-w".to_string(),
                    "ক".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            ""
        );
        // Fix 3 & 4: (?-u:\xff) raw byte match & -w invalid-UTF-8 boundaries across literal, alt, and regex.
        let mut raw_line = "a".as_bytes().to_vec();
        raw_line.push(0xff);
        for b in "b c\na b".as_bytes() {
            raw_line.push(*b);
        }
        raw_line.push(0xff);
        for b in "c\n".as_bytes() {
            raw_line.push(*b);
        }
        let o_raw = argv_opts(&[
            "-a".to_string(),
            "-c".to_string(),
            "(?-u:\\xff)".to_string(),
        ])
        .unwrap();
        assert_eq!(
            count_block(&raw_line[..], &o_raw, &Engine::new(&o_raw).unwrap(), None).unwrap(),
            2
        );
        let o_wl = argv_opts(&[
            "-a".to_string(),
            "-w".to_string(),
            "-o".to_string(),
            "b".to_string(),
        ])
        .unwrap();
        assert_eq!(
            scan_block(
                &raw_line[..],
                &o_wl,
                &Engine::new(&o_wl).unwrap(),
                None,
                true
            )
            .unwrap()
            .lines
            .len(),
            0
        );
        let o_wa = argv_opts(&[
            "-a".to_string(),
            "-w".to_string(),
            "-o".to_string(),
            "b|z".to_string(),
        ])
        .unwrap();
        assert_eq!(
            scan_block(
                &raw_line[..],
                &o_wa,
                &Engine::new(&o_wa).unwrap(),
                None,
                true
            )
            .unwrap()
            .lines
            .len(),
            0
        );
        let o_wb_exp =
            argv_opts(&["-a".to_string(), "-o".to_string(), "\\bb\\b".to_string()]).unwrap();
        assert_eq!(
            scan_block(
                &raw_line[..],
                &o_wb_exp,
                &Engine::new(&o_wb_exp).unwrap(),
                None,
                true
            )
            .unwrap()
            .lines
            .len(),
            2
        );
        // Fix 5: > 1024 repetition bounds & chained quantifiers.
        let mut xs1500 = String::new();
        for _i in 0..1500 {
            xs1500.push('x');
        }
        xs1500.push('\n');
        assert_eq!(
            whole_out(
                &xs1500,
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-c".to_string(),
                    "x{1500}".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "1\n"
        );
        assert_eq!(
            whole_out(
                &xs1500,
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-P".to_string(),
                    "-c".to_string(),
                    "x{1500}".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "1\n"
        );
        assert_eq!(
            whole_out(
                "xxxxxx\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-c".to_string(),
                    "x{2}{3}".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "1\n"
        );
        // Fix 6: --stats -q and --json -q scan all files/matches without stopping on first match.
        let o_q = argv_opts(&["-q".to_string(), "hit".to_string()]).unwrap();
        let o_sq =
            argv_opts(&["--stats".to_string(), "-q".to_string(), "hit".to_string()]).unwrap();
        let o_jq = argv_opts(&["--json".to_string(), "-q".to_string(), "hit".to_string()]).unwrap();
        assert!(o_q.stop_on_match() && !o_sq.stop_on_match() && !o_jq.stop_on_match());
        assert!(
            matches!(file_limit(&o_q), Some(1))
                && file_limit(&o_sq).is_none()
                && file_limit(&o_jq).is_none()
        );
        // Fix 7b: keep_dir_entry filters broken symlinks by -t/-T and gates pos_type on matching type.
        let root = os::temp_dir("/tmp", "b2_hgrep_v011").unwrap();
        let _later = Defer(|| {
            let _ = sys::Fs::remove_tree(&root);
        });
        let sym_ok = t_try_make_file_link("nowhere", &t_host_join(&root, ".x")).unwrap();
        let broken_sym_checked = if sym_ok {
            let _ = t_try_make_file_link("nowhere", &t_host_join(&root, "y")).unwrap();
            let _ = t_try_make_file_link("nowhere", &t_host_join(&root, "z.py")).unwrap();
            let o_lt = argv_opts(&[
                "-L".to_string(),
                "-t".to_string(),
                "py".to_string(),
                "--files".to_string(),
                root.clone(),
            ])
            .unwrap();
            let mut totals_lt = Totals::default();
            let mut sink_lt = Vec::new();
            let mut ctx_lt = Ctx::new(0, 0);
            let out_lt = par_search_dir(
                root.clone().as_bytes(),
                RootPrefix::Keep,
                None,
                &[],
                &o_lt,
                &Engine::new(&o_lt).unwrap(),
                false,
                1,
                SinkMode::Buffer,
                &mut totals_lt,
                &mut sink_lt,
                &mut ctx_lt,
            )
            .unwrap();
            let root_clean = os::temp_dir("/tmp", "b2_hgrep_v011_clean").unwrap();
            let _later = Defer(|| {
                let _ = sys::Fs::remove_tree(&root_clean);
            });
            let _ = t_try_make_file_link("nowhere", &t_host_join(&root_clean, ".x")).unwrap();
            let _ = t_try_make_file_link("nowhere", &t_host_join(&root_clean, "y")).unwrap();
            let o_lt2 = argv_opts(&[
                "-L".to_string(),
                "-t".to_string(),
                "py".to_string(),
                "--files".to_string(),
                root_clean.clone(),
            ])
            .unwrap();
            let mut totals_lt2 = Totals::default();
            let mut sink_lt2 = Vec::new();
            let mut ctx_lt2 = Ctx::new(0, 0);
            let out_lt2 = par_search_dir(
                root_clean.as_bytes(),
                RootPrefix::Keep,
                None,
                &[],
                &o_lt2,
                &Engine::new(&o_lt2).unwrap(),
                false,
                1,
                SinkMode::Buffer,
                &mut totals_lt2,
                &mut sink_lt2,
                &mut ctx_lt2,
            )
            .unwrap();
            out_lt.had_error
                && !out_lt.matched
                && sink_lt.is_empty()
                && !out_lt2.had_error
                && !out_lt2.matched
        } else {
            true
        };
        assert!(broken_sym_checked);
        // Fix 8: branch-reset distinct capture names with -r '$b'.
        assert_eq!(
            whole_out(
                "x y\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-P".to_string(),
                    "(?|(?<a>x)|(?<b>y))".to_string(),
                    "-r".to_string(),
                    "[$a|$b]".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "[x|x] [y|y]\n"
        );
        // Fix 9: PCRE2 match limit exceeded propagates ERR_PCRE_MATCH_LIMIT (never silent false).
        assert_eq!(
            fmt_errno_msg("evil.txt".as_bytes(), ERR_PCRE_MATCH_LIMIT),
            "hgrep: evil.txt: PCRE2: error matching: match limit exceeded"
        );
        let evil_p = path::join(&root, "evil.txt");
        let mut evil_b = vec![b'a'; 43];
        evil_b[40] = b'!';
        evil_b[41] = b'b';
        evil_b[42] = b'\n';
        sys::Fs::write(&evil_p, &evil_b).unwrap();
        let o_ev =
            argv_opts(&["-P".to_string(), "((a+)+)b\\1".to_string(), evil_p.clone()]).unwrap();
        let mut sc_ev = Vec::new();
        let mut sk_ev = Vec::new();
        let mut cx_ev = Ctx::new(0, 0);
        let mut got_code: i32 = 0;
        match (|| -> Result<(), Failure> {
            let _ = search_file(
                evil_p.as_bytes(),
                &o_ev,
                &Engine::new(&o_ev)?,
                false,
                PathOrigin::Explicit,
                &mut sc_ev,
                &mut sk_ev,
                &mut cx_ev,
                SinkMode::Buffer,
            )?;
            Ok(())
        })() {
            Ok(v) => v,
            Err(Failure::Errno(os::Errno { code })) => {
                got_code = code;
            }
            Err(e) => panic!("{e:?}"),
        }
        assert_eq!(got_code, ERR_PCRE_MATCH_LIMIT);
    };
}

#[test]
fn unsorted_flush_separator_honors_context_separator_empty_disabled_and_crlf() {
    let mut o = Options::new();
    o.before = 1;
    assert!(matches!(file_shape(&o), Shape::Context));
    let mut b = Vec::new();
    assert_eq!(push_group_sep_if_needed(&mut b, &o), 3);
    assert_eq!(from_utf8_lossy(&b[..]), "--\n");
    b.clear();
    o.context_separator = Some("~~".to_string());
    assert_eq!(push_group_sep_if_needed(&mut b, &o), 3);
    assert_eq!(from_utf8_lossy(&b[..]), "~~\n");
    b.clear();
    o.context_separator = Some(String::new());
    assert_eq!(push_group_sep_if_needed(&mut b, &o), 1);
    assert_eq!(from_utf8_lossy(&b[..]), "\n");
    b.clear();
    o.context_separator = None;
    assert!(push_group_sep_if_needed(&mut b, &o) == 0 && b.is_empty());
    o.context_separator = Some("~~".to_string());
    o.crlf = true;
    b.clear();
    assert_eq!(push_group_sep_if_needed(&mut b, &o), 4);
    assert_eq!(from_utf8_lossy(&b[..]), "~~\r\n");
    b.clear();
    o.crlf = false;
    o.context_separator = None;
    o.heading = true;
    assert_eq!(push_group_sep_if_needed(&mut b, &o), 1);
    assert_eq!(from_utf8_lossy(&b[..]), "\n");
}

/// Runs an explicit CLI search over a temp file with a chosen worker count.
pub fn explicit_huge_run(
    path: &str,
    argv: &[String],
    threads: usize,
) -> Result<(FileHit, String), Failure> {
    let mut opts = parse_argv(argv)?;
    opts.threads = threads;
    let e = Engine::new(&opts)?;
    let color = matches!(opts.color, sys::ColorMode::Always);
    let mut scratch = Vec::new();
    let mut sink = Vec::with_capacity(4096);
    let mut ctx = Ctx::new(opts.before, opts.after);
    let hit = search_file(
        path.as_bytes(),
        &opts,
        &e,
        color,
        PathOrigin::Explicit,
        &mut scratch,
        &mut sink,
        &mut ctx,
        SinkMode::Buffer,
    )?;
    Ok((hit, to_str(&sink)?))
}

#[test]
fn huge_serial_and_parallel_searches_agree_across_nul_skips_a_lone_match_past_a_late_nul_and_no_match()
 {
    if os::windows() || os::target_os() == 3 {
        return;
    }
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_huge_nul").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let path = path::join(&root, "big.txt");
        let nul_path = path::join(&root, "big_nul.bin");
        let late_path = path::join(&root, "late_nul.bin");
        let pad = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n".to_string();
        let mut big = Vec::with_capacity(PAR_HUGE_MIN + 131072);
        let mut i: usize = 0;
        while big.len() < PAR_HUGE_MIN + 65536 {
            if i.is_multiple_of(8192) {
                big.extend_from_slice("hit fn alpha\n".as_bytes());
            } else {
                big.extend_from_slice(pad.as_bytes());
            }
            i += 1;
        }
        let mut bn = Vec::with_capacity(big.len());
        bn.extend_from_slice(&big[..]);
        let mut _ns = &mut bn[100000..100001];
        _ns[0] = 0;
        // The only match sits past a NUL beyond the 64 KiB head, so no early hit keeps it serial.
        let mut late = Vec::with_capacity(PAR_HUGE_MIN + 131072);
        while late.len() < PAR_HUGE_MIN {
            late.extend_from_slice(pad.as_bytes());
        }
        late.extend_from_slice("hit fn alpha\n".as_bytes());
        while late.len() < PAR_HUGE_MIN + 65536 {
            late.extend_from_slice(pad.as_bytes());
        }
        let mut _ln = &mut late[100000..100001];
        _ln[0] = 0;
        let w1 = sys::Fs::open(&path, sys::OpenHow::Truncate).unwrap();

        sys::Fs::write_all(&w1, &big[..]).unwrap();
        let w2 = sys::Fs::open(&nul_path, sys::OpenHow::Truncate).unwrap();

        sys::Fs::write_all(&w2, &bn[..]).unwrap();
        let w3 = sys::Fs::open(&late_path, sys::OpenHow::Truncate).unwrap();

        sys::Fs::write_all(&w3, &late[..]).unwrap();
        let files: Vec<String> = vec![path, nul_path, late_path.clone()];
        let cases: Vec<Vec<String>> = vec![
            vec!["-c".to_string(), "fn ".to_string()],
            vec!["-l".to_string(), "fn ".to_string()],
            vec!["-q".to_string(), "fn ".to_string()],
            vec!["--files-without-match".to_string(), "fn ".to_string()],
            vec!["fn ".to_string()],
            vec!["-c".to_string(), "[f]n ".to_string()],
            vec!["-l".to_string(), "[f]n ".to_string()],
            vec!["-q".to_string(), "[f]n ".to_string()],
            vec!["--files-without-match".to_string(), "[f]n ".to_string()],
            vec!["[f]n ".to_string()],
            vec!["-c".to_string(), "zzz".to_string()],
            vec!["-l".to_string(), "zzz".to_string()],
            vec!["-q".to_string(), "zzz".to_string()],
            vec!["--files-without-match".to_string(), "zzz".to_string()],
            vec!["zzz".to_string()],
        ];
        for fi in 0..files.len() {
            for ci in 0..cases.len() {
                let (h1, o1) = explicit_huge_run(&files[fi], &cases[ci].clone(), 1).unwrap();
                let (h4, o4) = explicit_huge_run(&files[fi], &cases[ci].clone(), 4).unwrap();
                assert!(h1.matched == h4.matched && h1.matched_lines == h4.matched_lines);
                assert_eq!(o1, o4);
            }
        }
        // A NUL-free literal skips the NUL scan, so the lone late match keeps every verdict.
        let late_line = format!("{late_path}\n");
        let (hc, _oc) =
            explicit_huge_run(&late_path, &["-c".to_string(), "fn ".to_string()], 4).unwrap();
        assert!(hc.matched && hc.matched_lines == 1);
        let (hq, oq) =
            explicit_huge_run(&late_path, &["-q".to_string(), "fn ".to_string()], 4).unwrap();
        assert!(hq.matched && oq.is_empty());
        let (_hl, ol) =
            explicit_huge_run(&late_path, &["-l".to_string(), "fn ".to_string()], 4).unwrap();
        assert_eq!(ol, late_line);
        let (_hw, ow) = explicit_huge_run(
            &late_path,
            &["--files-without-match".to_string(), "fn ".to_string()],
            4,
        )
        .unwrap();
        assert_eq!(ow, "");
        let (hz, _oz) =
            explicit_huge_run(&late_path, &["-c".to_string(), "zzz".to_string()], 4).unwrap();
        assert!(!hz.matched);
        let (_hzl, ozl) =
            explicit_huge_run(&late_path, &["-l".to_string(), "zzz".to_string()], 4).unwrap();
        assert_eq!(ozl, "");
        let (_hzw, ozw) = explicit_huge_run(
            &late_path,
            &["--files-without-match".to_string(), "zzz".to_string()],
            4,
        )
        .unwrap();
        assert_eq!(ozw, late_line);
    };
}

#[test]
fn flat_dir_wants_par_gates_small_flat_directories_by_size_and_preserves_sorted_unsorted_parity() {
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_flatpar").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let d_tiny = path::join(&root, "tiny");
        let d_one = path::join(&root, "one_big");
        let d_big = path::join(&root, "multi_big");
        sys::Fs::make_dir_all(&d_tiny).unwrap();
        sys::Fs::make_dir_all(&d_one).unwrap();
        sys::Fs::make_dir_all(&d_big).unwrap();
        for i in 0..10 {
            sys::Fs::write(
                &path::join(&d_tiny, &format!("f{i}.txt")),
                "alpha beta\n".as_bytes(),
            )
            .unwrap();
            sys::Fs::write(
                &path::join(&d_one, &format!("f{i}.txt")),
                "alpha beta\n".as_bytes(),
            )
            .unwrap();
        }
        let line64 =
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde\n".to_string();
        let mut big_1200k = Vec::with_capacity(1_228_864);
        for _ in 0..19_200 {
            big_1200k.extend_from_slice(line64.as_bytes());
        }
        big_1200k.extend_from_slice("NEEDLE_ONE\n".as_bytes());
        let big_vec = to_str(&big_1200k).unwrap().as_bytes().to_vec();
        let mut mid_300k = Vec::with_capacity(307_264);
        for _ in 0..4_800 {
            mid_300k.extend_from_slice(line64.as_bytes());
        }
        mid_300k.extend_from_slice("NEEDLE_TWO\nNEEDLE_TWO\n".as_bytes());
        let mid_vec = to_str(&mid_300k).unwrap().as_bytes().to_vec();
        sys::Fs::write(&path::join(&d_one, "huge.txt"), &big_vec).unwrap();
        sys::Fs::write(
            &path::join(&d_big, "a_small.txt"),
            "NEEDLE_THREE\n".as_bytes(),
        )
        .unwrap();
        sys::Fs::write(&path::join(&d_big, "b_mid.txt"), &mid_vec).unwrap();
        sys::Fs::write(&path::join(&d_big, "c_big.txt"), &big_vec).unwrap();
        let opts_def = argv_opts(&["-c".to_string(), "NEEDLE".to_string()]).unwrap();
        let opts_files = argv_opts(&["--files".to_string()]).unwrap();
        let opts_max = argv_opts(&[
            "-c".to_string(),
            "--max-filesize".to_string(),
            "500K".to_string(),
            "NEEDLE".to_string(),
        ])
        .unwrap();
        let mut dent = Vec::new();
        let mut names = Vec::new();
        let mut spans: Vec<walker::RawDirItem> = Vec::new();
        let lcfg = ListCfg {
            has_excludes: false,
            sort_entries: false,
        };
        let fd_tiny = open_dir_cstr(&make_cstr_bytes(d_tiny.as_bytes()), true).unwrap();

        let _ = bgrep_list_dir_raw(&fd_tiny, &opts_def, lcfg, &mut dent, &mut names, &mut spans)
            .unwrap();
        assert!(!flat_dir_wants_par(&fd_tiny, &names, &spans[..], &opts_def));
        let fd_one = open_dir_cstr(&make_cstr_bytes(d_one.as_bytes()), true).unwrap();

        let _ = bgrep_list_dir_raw(&fd_one, &opts_def, lcfg, &mut dent, &mut names, &mut spans)
            .unwrap();
        assert!(!flat_dir_wants_par(&fd_one, &names, &spans[..], &opts_def));
        let fd_big = open_dir_cstr(&make_cstr_bytes(d_big.as_bytes()), true).unwrap();

        let _ = bgrep_list_dir_raw(&fd_big, &opts_def, lcfg, &mut dent, &mut names, &mut spans)
            .unwrap();
        assert!(flat_dir_wants_par(&fd_big, &names, &spans[..], &opts_def));
        assert!(!flat_dir_wants_par(
            &fd_big,
            &names,
            &spans[..],
            &opts_files
        ));
        assert!(!flat_dir_wants_par(&fd_big, &names, &spans[..], &opts_max));
        // Regression: [2, i64::MAX, i64::MAX] must not overflow total before early exit, and max_filesize checks uncapped size.
        let imax: usize = 0x7fff_ffff_ffff_ffff;
        let huge3: [walker::RawDirItem; 3] = [
            walker::RawDirItem {
                off: 0,
                len: 0,
                kind: sys::FileKind::File,
                meta: walker::BulkMeta {
                    present: true,
                    size: 2,
                    mode: 0x81A4,
                    ..walker::BulkMeta::default()
                },
                ino: 0,
            },
            walker::RawDirItem {
                off: 0,
                len: 0,
                kind: sys::FileKind::File,
                meta: walker::BulkMeta {
                    present: true,
                    size: imax as u64,
                    mode: 0x81A4,
                    ..walker::BulkMeta::default()
                },
                ino: 0,
            },
            walker::RawDirItem {
                off: 0,
                len: 0,
                kind: sys::FileKind::File,
                meta: walker::BulkMeta {
                    present: true,
                    size: imax as u64,
                    mode: 0x81A4,
                    ..walker::BulkMeta::default()
                },
                ino: 0,
            },
        ];
        assert!(flat_dir_wants_par(&fd_tiny, &names, &huge3, &opts_def));
        let opts_max_1g = argv_opts(&[
            "-c".to_string(),
            "--max-filesize".to_string(),
            "1G".to_string(),
            "NEEDLE".to_string(),
        ])
        .unwrap();
        assert!(!flat_dir_wants_par(&fd_tiny, &names, &huge3, &opts_max_1g));
        let ordered = sort_spans_desc_by_size(&fd_big, &names, &spans[..], &opts_def);
        assert_eq!(ordered.len(), 3);
        let n0 = &names[ordered[0].off as usize..(ordered[0].off + ordered[0].len) as usize];
        let n1 = &names[ordered[1].off as usize..(ordered[1].off + ordered[1].len) as usize];
        let n2 = &names[ordered[2].off as usize..(ordered[2].off + ordered[2].len) as usize];
        assert!(n0 == b"c_big.txt" && n1 == b"b_mid.txt" && n2 == b"a_small.txt");
        assert!(par_parity_ok(&d_big, &["-c".to_string(), "NEEDLE".to_string()]).unwrap());
        assert!(
            par_parity_ok(
                &d_big,
                &[
                    "--no-ignore".to_string(),
                    "-c".to_string(),
                    "NEEDLE".to_string()
                ]
            )
            .unwrap()
        );
        assert!(
            par_parity_ok(
                &d_big,
                &[
                    "--sort".to_string(),
                    "path".to_string(),
                    "-c".to_string(),
                    "NEEDLE".to_string()
                ]
            )
            .unwrap()
        );
        assert!(
            par_parity_ok(
                &d_big,
                &[
                    "--no-ignore".to_string(),
                    "--sort".to_string(),
                    "path".to_string(),
                    "-c".to_string(),
                    "NEEDLE".to_string()
                ]
            )
            .unwrap()
        );
        assert!(par_parity_ok(&d_big, &["NEEDLE".to_string()]).unwrap());
        assert!(par_parity_ok(&d_big, &["--no-ignore".to_string(), "NEEDLE".to_string()]).unwrap());
        assert!(par_parity_ok(&d_tiny, &["-c".to_string(), "alpha".to_string()]).unwrap());
    };
}

#[test]
fn flat_stripe_mode_find_next_nl_fd_run_flat_stripe_one_and_huge_mmap_guards() {
    if os::windows() || os::target_os() == 3 {
        return;
    }
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        let o_c = argv_opts(&["-c".to_string(), "needle".to_string()]).unwrap();
        let o_h = argv_opts(&["-N".to_string(), "needle".to_string()]).unwrap();
        let o_hn = argv_opts(&["-n".to_string(), "needle".to_string()]).unwrap();
        let o_v = argv_opts(&["-c".to_string(), "-v".to_string(), "needle".to_string()]).unwrap();
        let o_o = argv_opts(&["-o".to_string(), "needle".to_string()]).unwrap();
        let o_m = argv_opts(&[
            "-c".to_string(),
            "-m".to_string(),
            "1".to_string(),
            "needle".to_string(),
        ])
        .unwrap();
        let o_sp = argv_opts(&[
            "-c".to_string(),
            "--sort".to_string(),
            "path".to_string(),
            "needle".to_string(),
        ])
        .unwrap();
        let o_sr = argv_opts(&[
            "-c".to_string(),
            "--sortr".to_string(),
            "path".to_string(),
            "needle".to_string(),
        ])
        .unwrap();
        let o_cq = argv_opts(&["-c".to_string(), "-q".to_string(), "needle".to_string()]).unwrap();
        assert!(flat_stripe_mode(&o_c, false, file_shape(&o_c), 0, 4).is_none());
        assert!(flat_stripe_mode(&o_c, false, file_shape(&o_c), 1, 4).is_none());
        assert!(flat_stripe_mode(&o_c, false, file_shape(&o_c), 4, 0).is_none());
        assert!(flat_stripe_mode(&o_c, false, file_shape(&o_c), 4, 1).is_none());
        assert!(flat_stripe_mode(&o_c, false, file_shape(&o_c), 4, 65).is_none());
        assert!(matches!(
            flat_stripe_mode(&o_c, false, file_shape(&o_c), 4, 2),
            Some(FlatStripeMode::Count)
        ));
        assert!(matches!(
            flat_stripe_mode(&o_h, false, file_shape(&o_h), 2, 2),
            Some(FlatStripeMode::Human)
        ));
        assert!(matches!(
            flat_stripe_mode(&o_sp, false, file_shape(&o_sp), 2, 2),
            Some(FlatStripeMode::Count)
        ));
        assert!(flat_stripe_mode(&o_sr, false, file_shape(&o_sr), 2, 2).is_none());
        assert!(flat_stripe_mode(&o_hn, false, file_shape(&o_hn), 2, 2).is_none());
        assert!(flat_stripe_mode(&o_v, false, file_shape(&o_v), 2, 2).is_none());
        assert!(flat_stripe_mode(&o_o, false, file_shape(&o_o), 2, 2).is_none());
        assert!(flat_stripe_mode(&o_m, false, file_shape(&o_m), 2, 2).is_none());
        assert!(flat_stripe_mode(&o_cq, false, file_shape(&o_cq), 4, 2).is_none());
        assert!(flat_stripe_mode(&o_c, false, Shape::Quiet, 4, 2).is_none());
        let mut peek = Vec::new();
        let umax = usize::MAX;
        assert!(find_next_nl_fd(-1, 0, 0, 4096, &mut peek).is_none());
        assert!(find_next_nl_fd(-1, 10, 10, 4096, &mut peek).is_none());
        assert!(find_next_nl_fd(-1, 0, 100, 0, &mut peek).is_none());
        assert!(find_next_nl_fd(-1, umax, umax, umax, &mut peek).is_none());
        assert!(find_next_nl_fd(-1, 0, 100, 4096, &mut peek).is_none());
        let root = os::temp_dir("/tmp", "b2_hgrep_w3guard").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let fpath = path::join(&root, "lines.txt");
        let mut content = Vec::with_capacity(9000);
        for _ in 0..8200 {
            content.push(b'x');
        }
        content.push(NL);
        content.extend_from_slice(b"tail");
        let wf1 = sys::Fs::open(&fpath, sys::OpenHow::Truncate).unwrap();

        sys::Fs::write_all(&wf1, &content[..]).unwrap();
        let dir = open_dir_cstr(&make_cstr_bytes(root.as_bytes()), true).unwrap();

        let mut names = Vec::new();
        names.extend_from_slice(b"lines.txt");
        names.push(0);
        let fd = dir.open_file_at_in(&names, 0, 9).unwrap();

        let raw_fd = fd.borrow().raw_fd();
        assert_eq!(
            find_next_nl_fd(raw_fd, 0, content.len(), 65536, &mut peek),
            Some(8201)
        );
        assert!(find_next_nl_fd(raw_fd, 0, content.len(), 4096, &mut peek).is_none());
        assert!(find_next_nl_fd(raw_fd, 8201, content.len(), 65536, &mut peek).is_none());
        let sp_oob = walker::RawDirItem {
            off: 20,
            len: 5,
            kind: sys::FileKind::File,
            meta: walker::BulkMeta {
                present: false,
                size: 0,
                mode: 0,
                ..walker::BulkMeta::default()
            },
            ino: 0,
        };
        let sp_ok = walker::RawDirItem {
            off: 0,
            len: 9,
            kind: sys::FileKind::File,
            meta: walker::BulkMeta {
                present: false,
                size: content.len() as u64,
                mode: 0,
                ..walker::BulkMeta::default()
            },
            ino: 0,
        };
        let mut rbuf = Vec::new();
        let mut pbuf = Vec::new();
        let e_c = Engine::new(&o_c).unwrap();
        let used_a = AtomicUsize::new(0);
        let peak_a = AtomicUsize::new(0);
        assert_eq!(
            run_flat_stripe_one(
                &dir,
                &names,
                sp_oob,
                FlatStripe {
                    file_idx: 0,
                    start: 0,
                    end: 1
                },
                &used_a,
                &peak_a,
                4096,
                b"",
                FlatStripeMode::Count,
                &o_c,
                &e_c,
                &mut rbuf,
                &mut pbuf
            )
            .err,
            COUNT_RANGE_FALLBACK
        );
        assert_eq!(
            run_flat_stripe_one(
                &dir,
                &names,
                sp_ok,
                FlatStripe {
                    file_idx: 0,
                    start: 5,
                    end: 3
                },
                &used_a,
                &peak_a,
                4096,
                b"",
                FlatStripeMode::Count,
                &o_c,
                &e_c,
                &mut rbuf,
                &mut pbuf
            )
            .err,
            COUNT_RANGE_FALLBACK
        );
        let r_empty = run_flat_stripe_one(
            &dir,
            &names,
            sp_ok,
            FlatStripe {
                file_idx: 0,
                start: 4,
                end: 4,
            },
            &used_a,
            &peak_a,
            4096,
            b"",
            FlatStripeMode::Count,
            &o_c,
            &e_c,
            &mut rbuf,
            &mut pbuf,
        );
        assert!(r_empty.err == 0 && r_empty.count == 0 && r_empty.out.is_empty());
        let e_h = Engine::new(&o_h).unwrap();
        let r_zcap = run_flat_stripe_one(
            &dir,
            &names,
            sp_ok,
            FlatStripe {
                file_idx: 0,
                start: 0,
                end: content.len(),
            },
            &used_a,
            &peak_a,
            0,
            b"",
            FlatStripeMode::Human,
            &o_h,
            &e_h,
            &mut rbuf,
            &mut pbuf,
        );
        assert!(r_zcap.err == COUNT_RANGE_FALLBACK && r_zcap.out.is_empty());
        let next_a = AtomicUsize::new(0);
        let mut all_d: Vec<Vec<FlatStripeDone>> = Vec::new();
        fork_flat_stripes(
            0,
            &dir,
            &names,
            &[],
            &[],
            &[],
            &next_a,
            &used_a,
            &peak_a,
            0,
            b"",
            FlatStripeMode::Human,
            &o_h,
            &e_h,
            &mut all_d,
        );
        assert!(all_d.len() == 1 && all_d[0].is_empty());
        let mut all_max: Vec<Vec<FlatStripeDone>> = Vec::new();
        fork_flat_stripes(
            umax,
            &dir,
            &names,
            &[],
            &[],
            &[],
            &next_a,
            &used_a,
            &peak_a,
            umax,
            b"",
            FlatStripeMode::Count,
            &o_c,
            &e_c,
            &mut all_max,
        );
        assert_eq!(all_max.len(), PAR_MAX_WORKERS);
        for wi in 0..all_max.len() {
            assert_eq!(all_max[wi].len(), 0);
        }
        assert!(!flat_stripe_reserve(&used_a, &peak_a, 0, 1));
        assert!(
            !flat_stripe_reserve(&used_a, &peak_a, umax, umax)
                || flat_stripe_fail(&used_a, umax, 0).out.is_empty()
        );
        let mut sr_res: usize = 0;
        let mut sr_out = Vec::new();
        assert!(matches!(
            scan_flat_stripe_human(
                b"",
                &o_h,
                &e_h,
                0,
                0,
                umax,
                &used_a,
                &peak_a,
                &mut pbuf,
                &mut sr_out,
                &mut sr_res
            ),
            Ok(0)
        ));
        assert!(matches!(
            scan_flat_stripe_human(
                b"x\n",
                &o_h,
                &e_h,
                0,
                8192,
                0,
                &used_a,
                &peak_a,
                &mut pbuf,
                &mut sr_out,
                &mut sr_res
            ),
            Err(COUNT_RANGE_FALLBACK)
        ));
        assert!(matches!(
            scan_flat_stripe_human(
                b"x\n",
                &o_h,
                &e_h,
                8192,
                8192,
                umax,
                &used_a,
                &peak_a,
                &mut pbuf,
                &mut sr_out,
                &mut sr_res
            ),
            Err(COUNT_RANGE_FALLBACK)
        ));
        let _ = next_a.into_inner();
        assert_eq!(used_a.into_inner(), 0);
        let _ = peak_a.into_inner();
        let mut t_tot = Totals::default();
        let mut t_sink = Vec::new();
        let mut t_ctx = Ctx::new(0, 0);
        let dflt_caps = default_reorder_caps();
        assert!(
            try_search_flat_striped(
                &dir,
                &names,
                &[],
                b"",
                &[],
                &walker::RootIgnore::empty(),
                &walker::DirIgnore::root(false),
                &o_c,
                &e_c,
                FlatStripeCfg {
                    workers: umax,
                    color: false,
                    sink_mode: SinkMode::Buffer,
                    caps: dflt_caps
                },
                &[],
                &mut t_tot,
                &mut t_sink,
                &mut t_ctx
            )
            .unwrap()
            .is_none()
        );
        // Two >= 16 MiB regular files exercise try_search_flat_striped with workers = u64::MAX (clamp
        // at PAR_MAX_WORKERS) and exact sparse-match peak_buffered_bytes reporting in human mode.
        let sdir = path::join(&root, "stripe_big");
        sys::Fs::make_dir_all(&sdir).unwrap();
        let filler =
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde\n".to_string();
        let mut pad_blk = Vec::with_capacity(CHUNK);
        while pad_blk.len() < CHUNK {
            pad_blk.extend_from_slice(filler.as_bytes());
        }
        let fa_path = path::join(&sdir, "a.txt");
        let fa = sys::Fs::open(&fa_path, sys::OpenHow::Truncate).unwrap();

        sys::Fs::write_all(&fa, b"first needle line\n").unwrap();
        for _ in 0..33 {
            sys::Fs::write_all(&fa, &pad_blk[..]).unwrap();
        }
        sys::Fs::write_all(&fa, b"second needle line\n").unwrap();
        for _ in 0..33 {
            sys::Fs::write_all(&fa, &pad_blk[..]).unwrap();
        }
        let fb_path = path::join(&sdir, "b.txt");
        let fb = sys::Fs::open(&fb_path, sys::OpenHow::Truncate).unwrap();

        sys::Fs::write_all(&fb, b"third needle line\n").unwrap();
        for _ in 0..64 {
            sys::Fs::write_all(&fb, &pad_blk[..]).unwrap();
        }
        let sfd = open_dir_cstr(&make_cstr_bytes(sdir.as_bytes()), true).unwrap();

        let mut sdent = Vec::new();
        let mut snames = Vec::new();
        let mut sspans: Vec<walker::RawDirItem> = Vec::new();
        let o_cs = argv_opts(&[
            "-H".to_string(),
            "-c".to_string(),
            "--sort".to_string(),
            "path".to_string(),
            "needle".to_string(),
        ])
        .unwrap();
        let _ = bgrep_list_dir_raw(
            &sfd,
            &o_cs,
            ListCfg {
                has_excludes: false,
                sort_entries: true,
            },
            &mut sdent,
            &mut snames,
            &mut sspans,
        )
        .unwrap();
        assert!(
            try_search_flat_striped(
                &sfd,
                &snames,
                &sspans[..],
                b"",
                &[],
                &walker::RootIgnore::empty(),
                &walker::DirIgnore::root(false),
                &o_cs,
                &e_c,
                FlatStripeCfg {
                    workers: 4,
                    color: false,
                    sink_mode: SinkMode::LineFlush,
                    caps: dflt_caps
                },
                &[],
                &mut t_tot,
                &mut t_sink,
                &mut t_ctx
            )
            .unwrap()
            .is_none()
        );
        let c_out: Option<ParDirOutcome> = try_search_flat_striped(
            &sfd,
            &snames,
            &sspans[..],
            b"",
            &[],
            &walker::RootIgnore::empty(),
            &walker::DirIgnore::root(false),
            &o_cs,
            &e_c,
            FlatStripeCfg {
                workers: umax,
                color: false,
                sink_mode: SinkMode::Buffer,
                caps: dflt_caps,
            },
            &[],
            &mut t_tot,
            &mut t_sink,
            &mut t_ctx,
        )
        .unwrap();
        let Some(co) = c_out else {
            unreachable!();
        };
        assert!(co.matched && !co.had_error && co.peak_buffered_bytes == 0);
        assert_eq!(to_str(&t_sink).unwrap(), "a.txt:2\nb.txt:1\n");
        let o_hs = argv_opts(&[
            "-H".to_string(),
            "-N".to_string(),
            "--sort".to_string(),
            "path".to_string(),
            "needle".to_string(),
        ])
        .unwrap();
        let mut h_tot = Totals::default();
        let mut h_sink = Vec::new();
        let mut h_ctx = Ctx::new(0, 0);
        let h_out: Option<ParDirOutcome> = try_search_flat_striped(
            &sfd,
            &snames,
            &sspans[..],
            b"",
            &[],
            &walker::RootIgnore::empty(),
            &walker::DirIgnore::root(false),
            &o_hs,
            &Engine::new(&o_hs).unwrap(),
            FlatStripeCfg {
                workers: 4,
                color: false,
                sink_mode: SinkMode::Buffer,
                caps: dflt_caps,
            },
            &[],
            &mut h_tot,
            &mut h_sink,
            &mut h_ctx,
        )
        .unwrap();
        let Some(ho) = h_out else {
            unreachable!();
        };
        let expect_h =
            "a.txt:first needle line\na.txt:second needle line\nb.txt:third needle line\n"
                .to_string();
        assert!(
            ho.matched
                && !ho.had_error
                && ho.peak_buffered_bytes == expect_h.len()
                && to_str(&h_sink).unwrap() == expect_h
        );
        // try_search_huge_mapped_lines guard checks (size < HUGE, umax, walked, no-mmap).
        let mut carry = Vec::new();
        let mut sink = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        let o_mm =
            argv_opts(&["--mmap".to_string(), "-c".to_string(), "needle".to_string()]).unwrap();
        let o_nm = argv_opts(&[
            "--no-mmap".to_string(),
            "-c".to_string(),
            "needle".to_string(),
        ])
        .unwrap();
        let paint = make_paint(fpath.as_bytes(), &o_mm, false, file_shape(&o_mm));
        assert!(
            try_search_huge_mapped_lines(
                fpath.as_bytes(),
                &o_mm,
                &e_c,
                &fd,
                0,
                PathOrigin::Explicit,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                file_shape(&o_mm),
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
        );
        assert!(
            try_search_huge_mapped_lines(
                fpath.as_bytes(),
                &o_mm,
                &e_c,
                &fd,
                HUGE - 1,
                PathOrigin::Explicit,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                file_shape(&o_mm),
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
        );
        assert!(
            try_search_huge_mapped_lines(
                fpath.as_bytes(),
                &o_mm,
                &e_c,
                &fd,
                umax,
                PathOrigin::Explicit,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                file_shape(&o_mm),
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
        );
        assert!(
            try_search_huge_mapped_lines(
                fpath.as_bytes(),
                &o_mm,
                &e_c,
                &fd,
                HUGE,
                PathOrigin::Walked,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                file_shape(&o_mm),
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
        );
        assert!(
            try_search_huge_mapped_lines(
                fpath.as_bytes(),
                &o_nm,
                &e_c,
                &fd,
                HUGE,
                PathOrigin::Explicit,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                file_shape(&o_nm),
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
        );
        // Explicit --mmap vs --no-mmap parity on > HUGE file with a match before and a late NUL past 64 KiB.
        let hpath = path::join(&root, "huge_late.bin");
        let mut hbuf = Vec::with_capacity(HUGE + 131_072);
        hbuf.extend_from_slice(b"first needle line\n");
        while hbuf.len() < HUGE / 2 {
            hbuf.extend_from_slice(filler.as_bytes());
        }
        hbuf.extend_from_slice(b"before\x00needle after nul\n");
        while hbuf.len() < HUGE + 65_536 {
            hbuf.extend_from_slice(filler.as_bytes());
        }
        let wf2 = sys::Fs::open(&hpath, sys::OpenHow::Truncate).unwrap();

        sys::Fs::write_all(&wf2, &hbuf[..]).unwrap();
        let (hm_c, om_c) = explicit_huge_run(
            &hpath,
            &["--mmap".to_string(), "-c".to_string(), "needle".to_string()],
            1,
        )
        .unwrap();
        let (hn_c, on_c) = explicit_huge_run(
            &hpath,
            &[
                "--no-mmap".to_string(),
                "-c".to_string(),
                "needle".to_string(),
            ],
            1,
        )
        .unwrap();
        assert!(hm_c.matched == hn_c.matched && om_c == on_c);
        // Without -a, late NUL past 64 KiB exercises try_search_huge_mapped_lines -> search_mapped_rest.
        let (hm_hb, om_hb) = explicit_huge_run(
            &hpath,
            &["--mmap".to_string(), "-n".to_string(), "needle".to_string()],
            1,
        )
        .unwrap();
        let (hn_hb, on_hb) = explicit_huge_run(
            &hpath,
            &[
                "--no-mmap".to_string(),
                "-n".to_string(),
                "needle".to_string(),
            ],
            1,
        )
        .unwrap();
        assert!(hm_hb.matched == hn_hb.matched && om_hb == on_hb && !om_hb.is_empty());
        let (hm_h, om_h) = explicit_huge_run(
            &hpath,
            &[
                "--mmap".to_string(),
                "-a".to_string(),
                "-n".to_string(),
                "needle".to_string(),
            ],
            1,
        )
        .unwrap();
        let (hn_h, on_h) = explicit_huge_run(
            &hpath,
            &[
                "--no-mmap".to_string(),
                "-a".to_string(),
                "-n".to_string(),
                "needle".to_string(),
            ],
            1,
        )
        .unwrap();
        assert!(hm_h.matched == hn_h.matched && om_h == on_h);
    };
}

#[test]
fn flat_stripe_enforces_human_mode_reorder_cap_drops_rejected_buffers_and_matches_serial_output() {
    if os::windows() || os::target_os() == 3 {
        return;
    }
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_w3cap").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let ddir = path::join(&root, "dense");
        sys::Fs::make_dir_all(&ddir).unwrap();
        // 1. Single 256 KiB chunk of "x\n" with a 200-byte shown prefix rejects before formatting.
        let xdir = path::join(&root, "unit");
        sys::Fs::make_dir_all(&xdir).unwrap();
        let mut xchunk = Vec::with_capacity(CHUNK);
        while xchunk.len() < CHUNK {
            xchunk.extend_from_slice(b"x\n");
        }
        let xf = sys::Fs::open(&path::join(&xdir, "x.txt"), sys::OpenHow::Truncate).unwrap();

        sys::Fs::write_all(&xf, &xchunk[..]).unwrap();
        let nf = sys::Fs::open(&path::join(&xdir, "nul.bin"), sys::OpenHow::Truncate).unwrap();

        let pad = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde\n".to_string();
        let mut pad_blk = Vec::with_capacity(CHUNK);
        while pad_blk.len() < CHUNK {
            pad_blk.extend_from_slice(pad.as_bytes());
        }
        sys::Fs::write_all(&nf, b"early x match\n").unwrap();
        sys::Fs::write_all(&nf, &pad_blk[..]).unwrap();
        sys::Fs::write_all(&nf, b"late\x00nul\n").unwrap();
        let xfd = open_dir_cstr(&make_cstr_bytes(xdir.as_bytes()), true).unwrap();

        let mut xnames = Vec::new();
        xnames.extend_from_slice(b"x.txt");
        xnames.push(0);
        let nul_off = xnames.len() as u32;
        xnames.extend_from_slice(b"nul.bin");
        xnames.push(0);
        let sp_x = walker::RawDirItem {
            off: 0,
            len: 5,
            kind: sys::FileKind::File,
            meta: walker::BulkMeta {
                present: false,
                size: CHUNK as u64,
                mode: 0,
                ..walker::BulkMeta::default()
            },
            ino: 0,
        };
        let nul_sz = 14 + pad_blk.len() + 9;
        let sp_n = walker::RawDirItem {
            off: nul_off,
            len: 7,
            kind: sys::FileKind::File,
            meta: walker::BulkMeta {
                present: false,
                size: nul_sz as u64,
                mode: 0,
                ..walker::BulkMeta::default()
            },
            ino: 0,
        };
        let mut long_pfx = Vec::with_capacity(200);
        for _ in 0..199 {
            long_pfx.push(b'p');
        }
        long_pfx.push(b'/');
        let o_x = argv_opts(&[
            "-H".to_string(),
            "-N".to_string(),
            "-F".to_string(),
            "x".to_string(),
        ])
        .unwrap();
        let e_x = Engine::new(&o_x).unwrap();
        let used_u = AtomicUsize::new(0);
        let peak_u = AtomicUsize::new(0);
        let mut rbuf = Vec::new();
        let mut pbuf = Vec::new();
        let rx = run_flat_stripe_one(
            &xfd,
            &xnames,
            sp_x,
            FlatStripe {
                file_idx: 0,
                start: 0,
                end: CHUNK,
            },
            &used_u,
            &peak_u,
            8192,
            &long_pfx[..],
            FlatStripeMode::Human,
            &o_x,
            &e_x,
            &mut rbuf,
            &mut pbuf,
        );
        assert!(rx.err == COUNT_RANGE_FALLBACK && rx.out.is_empty());
        assert!(
            used_u.load(sync::Ordering::Acquire) == 0 && peak_u.load(sync::Ordering::Acquire) == 0
        );
        // Late NUL in chunk 2 releases bytes reserved by chunk 1 and drops the partial buffer.
        let rn = run_flat_stripe_one(
            &xfd,
            &xnames,
            sp_n,
            FlatStripe {
                file_idx: 1,
                start: 0,
                end: nul_sz,
            },
            &used_u,
            &peak_u,
            8192,
            b"",
            FlatStripeMode::Human,
            &o_x,
            &e_x,
            &mut rbuf,
            &mut pbuf,
        );
        assert!(rn.err == COUNT_RANGE_FALLBACK && rn.out.is_empty());
        assert_eq!(used_u.into_inner(), 0);
        let pk_u = peak_u.into_inner();
        assert!(pk_u > 0 && pk_u <= 8192);
        // 2. Two >= 16 MiB files with dense hits (> 64 KiB total) under tight hard_cap = 8192.
        let mut hit_blk = Vec::with_capacity(65_536);
        for _ in 0..1024 {
            hit_blk.extend_from_slice(
                b"DENSE_HIT payload=0123456789abcdef0123456789abcdef0123456789ab\n",
            );
        }
        let da = sys::Fs::open(&path::join(&ddir, "a.txt"), sys::OpenHow::Truncate).unwrap();

        sys::Fs::write_all(&da, &hit_blk[..]).unwrap();
        for _ in 0..33 {
            sys::Fs::write_all(&da, &pad_blk[..]).unwrap();
        }
        sys::Fs::write_all(&da, &hit_blk[..]).unwrap();
        for _ in 0..33 {
            sys::Fs::write_all(&da, &pad_blk[..]).unwrap();
        }
        let db = sys::Fs::open(&path::join(&ddir, "b.txt"), sys::OpenHow::Truncate).unwrap();

        sys::Fs::write_all(&db, b"DENSE_HIT single sparse stripe 0\n").unwrap();
        for _ in 0..33 {
            sys::Fs::write_all(&db, &pad_blk[..]).unwrap();
        }
        sys::Fs::write_all(&db, &hit_blk[..]).unwrap();
        for _ in 0..33 {
            sys::Fs::write_all(&db, &pad_blk[..]).unwrap();
        }
        let opts_d = argv_opts(&[
            "-H".to_string(),
            "-N".to_string(),
            "--sort".to_string(),
            "path".to_string(),
            "-F".to_string(),
            "DENSE_HIT".to_string(),
        ])
        .unwrap();
        let (_, _, t_seq, out_seq) = run_seq_dir(&ddir, &opts_d, false).unwrap();
        assert!(out_seq.len() > 65_536);
        let tight = ReorderCaps {
            soft_cap: 4096,
            hard_cap: 8192,
            flush_bytes: 4096,
        };
        let mut t_par = Totals::default();
        let mut sink_par = Vec::new();
        let mut ctx_par = Ctx::new(0, 0);
        let res = par_search_dir_with_caps(
            ddir.as_bytes(),
            RootPrefix::Keep,
            None,
            &[],
            &opts_d,
            &Engine::new(&opts_d).unwrap(),
            false,
            4,
            tight,
            SinkMode::Buffer,
            &mut t_par,
            &mut sink_par,
            &mut ctx_par,
        )
        .unwrap();
        assert!(res.matched && !res.had_error);
        assert!(res.peak_buffered_bytes <= 8192);
        assert!(totals_eq(t_par, t_seq));
        assert_eq!(to_str(&sink_par).unwrap(), out_seq);
    };
}

#[test]
fn w4_try_search_walked_mapped_guards_copy_options_and_walked_mmap_vs_no_mmap_parity() {
    if os::windows() || os::target_os() == 3 {
        return;
    }
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_w4wm").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let wdir = path::join(&root, "walk");
        sys::Fs::make_dir_all(&wdir).unwrap();
        // Genuine >= HUGE (2 MiB + 142 B) regular file with planted matches at lines 1, 16386, 32772
        // (including a NUL byte on line 16386 and no trailing newline on line 32772).
        let hpath = path::join(&wdir, "blob.bin");
        let filler =
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde\n".to_string();
        assert_eq!(filler.len(), 64);
        let mut hbuf = Vec::with_capacity(HUGE + 256);
        hbuf.extend_from_slice(b"top NEEDLE_MMAP_W4 line\n");
        for _ in 0..16_384 {
            hbuf.extend_from_slice(filler.as_bytes());
        }
        hbuf.extend_from_slice(b"mid\x00NEEDLE_MMAP_W4 after nul\n");
        for _ in 0..16_385 {
            hbuf.extend_from_slice(filler.as_bytes());
        }
        hbuf.extend_from_slice(b"tail NEEDLE_MMAP_W4 no nl");
        let hlen = hbuf.len();
        assert_eq!(hlen, HUGE + 142);
        {
            let hf_w = sys::Fs::open(&hpath, sys::OpenHow::Truncate).unwrap();

            sys::Fs::write_all(&hf_w, &hbuf[..]).unwrap();
        }
        // Sub-HUGE companion file in the same walked directory.
        let spath = path::join(&wdir, "small.txt");
        {
            let sf_w = sys::Fs::open(&spath, sys::OpenHow::Truncate).unwrap();

            sys::Fs::write_all(&sf_w, b"companion NEEDLE_MMAP_W4 line\n").unwrap();
        }
        let hfd = sys::Fs::open(&hpath, sys::OpenHow::Read).unwrap();

        let sfd = sys::Fs::open(&spath, sys::OpenHow::Read).unwrap();

        let mut base_o = argv_opts(&[
            "-a".to_string(),
            "-c".to_string(),
            "-F".to_string(),
            "NEEDLE_MMAP_W4".to_string(),
        ])
        .unwrap();
        base_o.walk_mmap = true;
        assert!(matches!(base_o.encoding, Encoding::Auto));
        let cloned_t = copy_options(&base_o);
        assert!(cloned_t.walk_mmap);
        let mut base_f = copy_options(&base_o);
        base_f.walk_mmap = false;
        assert!(!copy_options(&base_f).walk_mmap);
        let mut base_h = argv_opts(&[
            "-a".to_string(),
            "-n".to_string(),
            "-F".to_string(),
            "NEEDLE_MMAP_W4".to_string(),
        ])
        .unwrap();
        base_h.walk_mmap = true;
        let e = Engine::new(&base_o).unwrap();
        let e_h = Engine::new(&base_h).unwrap();
        let hp_v = hpath.as_bytes().to_vec();
        let hp = &hp_v[..];
        let sp_v = spath.as_bytes().to_vec();
        let sp = &sp_v[..];
        let mut carry = Vec::new();
        let mut sink = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        let sh = file_shape(&base_o);
        let paint = make_paint(hp, &base_o, false, sh);
        let sh_h = file_shape(&base_h);
        let paint_h = make_paint(hp, &base_h, false, sh_h);
        let paint_h_color = make_paint(hp, &base_h, true, sh_h);
        let on_linux = os::linux();
        let mut exp_c3 = Vec::new();
        exp_c3.extend_from_slice(hpath.as_bytes());
        exp_c3.extend_from_slice(b":3\n");
        let mut exp_c2 = Vec::new();
        exp_c2.extend_from_slice(hpath.as_bytes());
        exp_c2.extend_from_slice(b":2\n");
        let mut exp_h = Vec::new();
        exp_h.extend_from_slice(hpath.as_bytes());
        exp_h.extend_from_slice(b":1:top NEEDLE_MMAP_W4 line\n");
        exp_h.extend_from_slice(hpath.as_bytes());
        exp_h.extend_from_slice(b":16386:mid\x00NEEDLE_MMAP_W4 after nul\n");
        exp_h.extend_from_slice(hpath.as_bytes());
        exp_h.extend_from_slice(b":32772:tail NEEDLE_MMAP_W4 no nl\n");
        // Positive controls on the >= HUGE fd: .Some on Linux with exact output, .None elsewhere.
        carry.clear();
        sink.clear();
        assert_eq!(hfd.lseek(0, os::SEEK_SET).unwrap(), 0);
        let pos_c: Option<FileHit> = try_search_walked_mapped(
            hp,
            &base_o,
            &e,
            &hfd,
            hlen,
            &mut carry,
            &mut sink,
            &mut ctx,
            &paint,
            sh,
            SinkMode::Buffer,
        )
        .unwrap();
        if on_linux {
            match pos_c {
                Some(hit) => {
                    assert!(hit.matched && hit.matched_lines == 3 && hit.searched == hlen);
                }
                None => {
                    unreachable!();
                }
            }
            assert!(sink[..] == exp_c3[..]);
        } else {
            assert!(pos_c.is_none() && sink.is_empty() && carry.is_empty());
        }
        let mut o_enc_none = copy_options(&base_o);
        o_enc_none.encoding = Encoding::None;
        carry.clear();
        sink.clear();
        assert_eq!(hfd.lseek(0, os::SEEK_SET).unwrap(), 0);
        let pos_en: Option<FileHit> = try_search_walked_mapped(
            hp,
            &o_enc_none,
            &e,
            &hfd,
            hlen,
            &mut carry,
            &mut sink,
            &mut ctx,
            &paint,
            sh,
            SinkMode::Buffer,
        )
        .unwrap();
        if on_linux {
            match pos_en {
                Some(hit) => {
                    assert!(hit.matched && hit.matched_lines == 3 && hit.searched == hlen);
                }
                None => {
                    unreachable!();
                }
            }
            assert!(sink[..] == exp_c3[..]);
        } else {
            assert!(pos_en.is_none() && sink.is_empty() && carry.is_empty());
        }
        carry.clear();
        sink.clear();
        assert_eq!(hfd.lseek(0, os::SEEK_SET).unwrap(), 0);
        let pos_h: Option<FileHit> = try_search_walked_mapped(
            hp,
            &base_h,
            &e_h,
            &hfd,
            hlen,
            &mut carry,
            &mut sink,
            &mut ctx,
            &paint_h,
            sh_h,
            SinkMode::Buffer,
        )
        .unwrap();
        if on_linux {
            match pos_h {
                Some(hit) => {
                    assert!(hit.matched && hit.matched_lines == 3 && hit.searched == hlen);
                }
                None => {
                    unreachable!();
                }
            }
            assert!(sink[..] == exp_h[..]);
        } else {
            assert!(pos_h.is_none() && sink.is_empty() && carry.is_empty());
        }
        // Exact lower boundary size = HUGE maps prefix [0..HUGE], covering lines 1 and 16386 (line 32772 starts at 2_097_269 > HUGE).
        carry.clear();
        sink.clear();
        assert_eq!(hfd.lseek(0, os::SEEK_SET).unwrap(), 0);
        let pos_lo: Option<FileHit> = try_search_walked_mapped(
            hp,
            &base_o,
            &e,
            &hfd,
            HUGE,
            &mut carry,
            &mut sink,
            &mut ctx,
            &paint,
            sh,
            SinkMode::Buffer,
        )
        .unwrap();
        if on_linux {
            match pos_lo {
                Some(hit) => {
                    assert!(hit.matched && hit.matched_lines == 2 && hit.searched == HUGE);
                }
                None => {
                    unreachable!();
                }
            }
            assert!(sink[..] == exp_c2[..]);
        } else {
            assert!(pos_lo.is_none() && sink.is_empty() && carry.is_empty());
        }
        // Direct search_mapped_lines_inner positive controls against the same >= HUGE fd.
        carry.clear();
        sink.clear();
        assert_eq!(hfd.lseek(0, os::SEEK_SET).unwrap(), 0);
        let pos_iw: Option<FileHit> = search_mapped_lines_inner(
            hp,
            &base_o,
            &e,
            &hfd,
            hlen,
            PathOrigin::Walked,
            &mut carry,
            &mut sink,
            &mut ctx,
            &paint,
            sh,
            SinkMode::Buffer,
        )
        .unwrap();
        if on_linux {
            match pos_iw {
                Some(hit) => {
                    assert!(hit.matched && hit.matched_lines == 3 && hit.searched == hlen);
                }
                None => {
                    unreachable!();
                }
            }
            assert!(sink[..] == exp_c3[..]);
        } else {
            assert!(pos_iw.is_none() && sink.is_empty() && carry.is_empty());
        }
        let mut o_exp_mm = copy_options(&base_o);
        o_exp_mm.mmap = MmapMode::Always;
        carry.clear();
        sink.clear();
        assert_eq!(hfd.lseek(0, os::SEEK_SET).unwrap(), 0);
        let pos_ie: Option<FileHit> = search_mapped_lines_inner(
            hp,
            &o_exp_mm,
            &e,
            &hfd,
            hlen,
            PathOrigin::Explicit,
            &mut carry,
            &mut sink,
            &mut ctx,
            &paint,
            sh,
            SinkMode::Buffer,
        )
        .unwrap();
        match pos_ie {
            Some(hit) => {
                assert!(hit.matched && hit.matched_lines == 3 && hit.searched == hlen);
            }
            None => {
                unreachable!();
            }
        }
        assert!(sink[..] == exp_c3[..]);
        // Every rejected try_search_walked_mapped guard against the exact same >= HUGE fd
        // (verified .None with untouched sink, carry, and fd offset).
        let mut o_notext = copy_options(&base_o);
        o_notext.text = false;
        let mut o_h_notext = copy_options(&base_h);
        o_h_notext.text = false;
        let mut o_bin = copy_options(&base_o);
        o_bin.binary = true;
        let mut o_ml = copy_options(&base_o);
        o_ml.multiline = true;
        let mut o_nd = copy_options(&base_o);
        o_nd.null_data = true;
        let mut o_js = copy_options(&base_o);
        o_js.json = true;
        let mut o_st = copy_options(&base_o);
        o_st.stats = true;
        let mut o_h_om = copy_options(&base_h);
        o_h_om.only_matching = true;
        let mut o_h_crlf = copy_options(&base_h);
        o_h_crlf.crlf = true;
        let empty_req = TrigramReq {
            desc: 0,
            bit: 0,
            slot: 0,
        };
        let empty_plan = FragmentPlan {
            is_and: true,
            count: 0,
            reqs: [empty_req; 8],
        };
        let mut o_frag = copy_options(&base_o);
        o_frag.fragments = Some(FragmentCache {
            path: String::new(),
            root: DevIno { dev: 1, ino: 1 },
            plan: empty_plan,
            before: 100,
            written: 0,
            header_before: 0,
            row_count: 0,
            table_len: 0,
            table_mask: 0,
            rows_off: 0,
            dir_section_off: 0,
            dir_snap_ok: false,
            dir_filter_sig: 0,
            dir_has_loaded: false,
            dir_count: 0,
            dir_table_len: 0,
            dir_table_mask: 0,
            dir_blob_off: 0,
            dir_blob_end: 0,
            active_slot_count: 0,
            active_descs: [0; 8],
            evicted_mask: 0,
            has_loaded: false,
        });
        let mut o_enc_utf8 = copy_options(&base_o);
        o_enc_utf8.encoding = Encoding::Utf8;
        let mut o_enc_u16 = copy_options(&base_o);
        o_enc_u16.encoding = Encoding::Utf16;
        let mut o_enc_u16le = copy_options(&base_o);
        o_enc_u16le.encoding = Encoding::Utf16Le;
        let mut o_enc_u16be = copy_options(&base_o);
        o_enc_u16be.encoding = Encoding::Utf16Be;
        let mut o_enc_lat1 = copy_options(&base_o);
        o_enc_lat1.encoding = Encoding::Latin1;
        let mut o_enc_w1252 = copy_options(&base_o);
        o_enc_w1252.encoding = Encoding::Windows1252;
        let umax = usize::MAX;
        carry.clear();
        sink.clear();
        assert_eq!(hfd.lseek(0, os::SEEK_SET).unwrap(), 0);
        assert!(
            try_search_walked_mapped(
                hp,
                &base_f,
                &e,
                &hfd,
                hlen,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
                && hfd.lseek(0, os::SEEK_CUR).unwrap() == 0
        );
        assert!(
            try_search_walked_mapped(
                hp,
                &o_notext,
                &e,
                &hfd,
                hlen,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
                && hfd.lseek(0, os::SEEK_CUR).unwrap() == 0
        );
        assert!(
            try_search_walked_mapped(
                hp,
                &o_h_notext,
                &e_h,
                &hfd,
                hlen,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint_h,
                sh_h,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
                && hfd.lseek(0, os::SEEK_CUR).unwrap() == 0
        );
        assert!(
            try_search_walked_mapped(
                hp,
                &o_bin,
                &e,
                &hfd,
                hlen,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
                && hfd.lseek(0, os::SEEK_CUR).unwrap() == 0
        );
        assert!(
            try_search_walked_mapped(
                hp,
                &o_ml,
                &e,
                &hfd,
                hlen,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
                && hfd.lseek(0, os::SEEK_CUR).unwrap() == 0
        );
        assert!(
            try_search_walked_mapped(
                hp,
                &o_nd,
                &e,
                &hfd,
                hlen,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
                && hfd.lseek(0, os::SEEK_CUR).unwrap() == 0
        );
        assert!(
            try_search_walked_mapped(
                hp,
                &o_js,
                &e,
                &hfd,
                hlen,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
                && hfd.lseek(0, os::SEEK_CUR).unwrap() == 0
        );
        assert!(
            try_search_walked_mapped(
                hp,
                &o_st,
                &e,
                &hfd,
                hlen,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
                && hfd.lseek(0, os::SEEK_CUR).unwrap() == 0
        );
        assert!(
            try_search_walked_mapped(
                hp,
                &base_o,
                &e,
                &hfd,
                hlen,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::LineFlush
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
                && hfd.lseek(0, os::SEEK_CUR).unwrap() == 0
        );
        assert!(
            try_search_walked_mapped(
                hp,
                &o_frag,
                &e,
                &hfd,
                hlen,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
                && hfd.lseek(0, os::SEEK_CUR).unwrap() == 0
        );
        assert!(
            try_search_walked_mapped(
                hp,
                &o_enc_utf8,
                &e,
                &hfd,
                hlen,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
                && hfd.lseek(0, os::SEEK_CUR).unwrap() == 0
        );
        assert!(
            try_search_walked_mapped(
                hp,
                &o_enc_u16,
                &e,
                &hfd,
                hlen,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
                && hfd.lseek(0, os::SEEK_CUR).unwrap() == 0
        );
        assert!(
            try_search_walked_mapped(
                hp,
                &o_enc_u16le,
                &e,
                &hfd,
                hlen,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
                && hfd.lseek(0, os::SEEK_CUR).unwrap() == 0
        );
        assert!(
            try_search_walked_mapped(
                hp,
                &o_enc_u16be,
                &e,
                &hfd,
                hlen,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
                && hfd.lseek(0, os::SEEK_CUR).unwrap() == 0
        );
        assert!(
            try_search_walked_mapped(
                hp,
                &o_enc_lat1,
                &e,
                &hfd,
                hlen,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
                && hfd.lseek(0, os::SEEK_CUR).unwrap() == 0
        );
        assert!(
            try_search_walked_mapped(
                hp,
                &o_enc_w1252,
                &e,
                &hfd,
                hlen,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
                && hfd.lseek(0, os::SEEK_CUR).unwrap() == 0
        );
        assert!(
            try_search_walked_mapped(
                hp,
                &base_o,
                &e,
                &hfd,
                0,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
                && hfd.lseek(0, os::SEEK_CUR).unwrap() == 0
        );
        assert!(
            try_search_walked_mapped(
                hp,
                &base_o,
                &e,
                &hfd,
                HUGE - 1,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
                && hfd.lseek(0, os::SEEK_CUR).unwrap() == 0
        );
        // Overflow-safety check on u64::MAX (no POSIX regular file can exceed i64::MAX; exact
        // WALK_MMAP_MAX + 1 bound is verified below on a sparse file whose actual st_size >=
        // requested length so mmap_ro_fd's size < bytes check cannot mask it).
        assert!(
            try_search_walked_mapped(
                hp,
                &base_o,
                &e,
                &hfd,
                WALK_MMAP_MAX + 1,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
                && hfd.lseek(0, os::SEEK_CUR).unwrap() == 0
        );
        assert!(
            try_search_walked_mapped(
                hp,
                &base_o,
                &e,
                &hfd,
                umax,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
                && hfd.lseek(0, os::SEEK_CUR).unwrap() == 0
        );
        // Pre-map shrunk file (claimed size > actual file_len) returns .None without mutating sink, carry, or fd offset.
        assert!(
            try_search_walked_mapped(
                hp,
                &base_o,
                &e,
                &hfd,
                hlen + 1,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
                && hfd.lseek(0, os::SEEK_CUR).unwrap() == 0
        );
        assert!(
            try_search_walked_mapped(
                hp,
                &base_o,
                &e,
                &hfd,
                hlen + 4096,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
                && hfd.lseek(0, os::SEEK_CUR).unwrap() == 0
        );
        assert!(
            try_search_walked_mapped(
                sp,
                &base_o,
                &e,
                &sfd,
                HUGE,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
                && sfd.lseek(0, os::SEEK_CUR).unwrap() == 0
        );
        // Unsupported inner output modes (neither count-only nor direct-human).
        assert!(
            try_search_walked_mapped(
                hp,
                &o_h_om,
                &e_h,
                &hfd,
                hlen,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint_h,
                sh_h,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
                && hfd.lseek(0, os::SEEK_CUR).unwrap() == 0
        );
        assert!(
            try_search_walked_mapped(
                hp,
                &o_h_crlf,
                &e_h,
                &hfd,
                hlen,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint_h,
                sh_h,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
                && hfd.lseek(0, os::SEEK_CUR).unwrap() == 0
        );
        assert!(
            try_search_walked_mapped(
                hp,
                &base_h,
                &e_h,
                &hfd,
                hlen,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint_h_color,
                sh_h,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
                && hfd.lseek(0, os::SEEK_CUR).unwrap() == 0
        );
        // Direct search_mapped_lines_inner guards against the same >= HUGE fd for both origins.
        assert!(
            search_mapped_lines_inner(
                hp,
                &base_o,
                &e,
                &hfd,
                0,
                PathOrigin::Walked,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
        );
        assert!(
            search_mapped_lines_inner(
                hp,
                &base_o,
                &e,
                &hfd,
                HUGE - 1,
                PathOrigin::Walked,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
        );
        assert!(
            search_mapped_lines_inner(
                hp,
                &base_o,
                &e,
                &hfd,
                WALK_MMAP_MAX + 1,
                PathOrigin::Walked,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
        );
        assert!(
            search_mapped_lines_inner(
                hp,
                &base_f,
                &e,
                &hfd,
                hlen,
                PathOrigin::Walked,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
        );
        assert!(
            search_mapped_lines_inner(
                hp,
                &o_notext,
                &e,
                &hfd,
                hlen,
                PathOrigin::Walked,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
        );
        assert!(
            search_mapped_lines_inner(
                hp,
                &o_h_notext,
                &e_h,
                &hfd,
                hlen,
                PathOrigin::Walked,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint_h,
                sh_h,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
        );
        assert!(
            search_mapped_lines_inner(
                hp,
                &o_frag,
                &e,
                &hfd,
                hlen,
                PathOrigin::Walked,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
        );
        assert!(
            search_mapped_lines_inner(
                hp,
                &o_bin,
                &e,
                &hfd,
                hlen,
                PathOrigin::Walked,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
        );
        assert!(
            search_mapped_lines_inner(
                hp,
                &o_ml,
                &e,
                &hfd,
                hlen,
                PathOrigin::Walked,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
        );
        assert!(
            search_mapped_lines_inner(
                hp,
                &o_nd,
                &e,
                &hfd,
                hlen,
                PathOrigin::Walked,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
        );
        assert!(
            search_mapped_lines_inner(
                hp,
                &o_js,
                &e,
                &hfd,
                hlen,
                PathOrigin::Walked,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
        );
        assert!(
            search_mapped_lines_inner(
                hp,
                &o_st,
                &e,
                &hfd,
                hlen,
                PathOrigin::Walked,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
        );
        assert!(
            search_mapped_lines_inner(
                hp,
                &base_o,
                &e,
                &hfd,
                hlen,
                PathOrigin::Walked,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::LineFlush
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
        );
        assert!(
            search_mapped_lines_inner(
                hp,
                &o_enc_u16le,
                &e,
                &hfd,
                hlen,
                PathOrigin::Walked,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
        );
        assert!(
            search_mapped_lines_inner(
                hp,
                &o_h_om,
                &e_h,
                &hfd,
                hlen,
                PathOrigin::Walked,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint_h,
                sh_h,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
        );
        assert!(
            search_mapped_lines_inner(
                hp,
                &base_o,
                &e,
                &hfd,
                hlen + 4096,
                PathOrigin::Walked,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
                && hfd.lseek(0, os::SEEK_CUR).unwrap() == 0
        );
        let mut o_exp_nm = copy_options(&base_o);
        o_exp_nm.mmap = MmapMode::Never;
        let mut o_exp_auto = copy_options(&base_o);
        o_exp_auto.mmap = MmapMode::Auto;
        assert!(
            search_mapped_lines_inner(
                hp,
                &o_exp_nm,
                &e,
                &hfd,
                hlen,
                PathOrigin::Explicit,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
        );
        assert!(
            search_mapped_lines_inner(
                hp,
                &o_exp_auto,
                &e,
                &hfd,
                hlen,
                PathOrigin::Explicit,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
        );
        assert!(
            search_mapped_lines_inner(
                hp,
                &o_exp_mm,
                &e,
                &hfd,
                umax,
                PathOrigin::Explicit,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
        );
        // Unmasked boundary checks on sparse regular files stored outside wdir (cleaned by defer t_cleanup(root)).
        // Each file writes a 24-byte needle line at offset 0, seeks to target_len - 1, and writes '\n' so
        // actual fstat size and SEEK_END equal target_len with zero intermediate blocks allocated.
        // Actual st_size equals requested_len, so std.os.mmap_ro_fd's `size < bytes` check cannot mask the WALK_MMAP_MAX guard.
        {
            let sw_max_len = WALK_MMAP_MAX;
            let sw_over_len = WALK_MMAP_MAX + 1;
            let large_len: usize = 1_073_741_824;
            let sp_line = b"top NEEDLE_MMAP_W4 line\n";
            assert_eq!(sp_line.len(), 24);
            let sw_max_path = path::join(&root, "sparse_walk_max.bin");
            {
                let wf = sys::Fs::open(&sw_max_path, sys::OpenHow::Truncate).unwrap();

                sys::Fs::write_all(&wf, sp_line).unwrap();
                assert_eq!(
                    wf.lseek((sw_max_len - 1) as i64, os::SEEK_SET).unwrap(),
                    sw_max_len - 1
                );
                sys::Fs::write_all(&wf, b"\n").unwrap();
            }
            let sw_over_path = path::join(&root, "sparse_walk_over.bin");
            {
                let wf = sys::Fs::open(&sw_over_path, sys::OpenHow::Truncate).unwrap();

                sys::Fs::write_all(&wf, sp_line).unwrap();
                assert_eq!(
                    wf.lseek((sw_over_len - 1) as i64, os::SEEK_SET).unwrap(),
                    sw_over_len - 1
                );
                sys::Fs::write_all(&wf, b"\n").unwrap();
            }
            let large_path = path::join(&root, "sparse_explicit_large.bin");
            {
                let wf = sys::Fs::open(&large_path, sys::OpenHow::Truncate).unwrap();

                sys::Fs::write_all(&wf, sp_line).unwrap();
                assert_eq!(
                    wf.lseek((large_len - 1) as i64, os::SEEK_SET).unwrap(),
                    large_len - 1
                );
                sys::Fs::write_all(&wf, b"\n").unwrap();
            }
            let sw_max_fd = sys::Fs::open(&sw_max_path, sys::OpenHow::Read).unwrap();

            let sw_over_fd = sys::Fs::open(&sw_over_path, sys::OpenHow::Read).unwrap();

            let large_fd = sys::Fs::open(&large_path, sys::OpenHow::Read).unwrap();

            assert_eq!(
                sys::stat_size(sw_max_fd.fstat().unwrap()),
                sw_max_len as i64
            );
            assert_eq!(sw_max_fd.lseek(0, os::SEEK_END).unwrap(), sw_max_len);
            assert_eq!(sw_max_fd.lseek(0, os::SEEK_SET).unwrap(), 0);
            assert_eq!(
                sys::stat_size(sw_over_fd.fstat().unwrap()),
                sw_over_len as i64
            );
            assert_eq!(sw_over_fd.lseek(0, os::SEEK_END).unwrap(), sw_over_len);
            assert_eq!(sw_over_fd.lseek(0, os::SEEK_SET).unwrap(), 0);
            assert_eq!(sys::stat_size(large_fd.fstat().unwrap()), large_len as i64);
            assert_eq!(large_fd.lseek(0, os::SEEK_END).unwrap(), large_len);
            assert_eq!(large_fd.lseek(0, os::SEEK_SET).unwrap(), 0);
            // Prove mmap_ro_fd itself accepts the exact +1 length without touching the fd cursor.
            {
                let probe_w = os::mmap_ro_fd(sw_over_fd.borrow(), sw_over_len).unwrap();

                assert_eq!(probe_w.view_of().len(), sw_over_len);
            }
            assert_eq!(sw_over_fd.lseek(0, os::SEEK_CUR).unwrap(), 0);
            let swm_v = sw_max_path.as_bytes().to_vec();
            let swm_p = &swm_v[..];
            let swo_v = sw_over_path.as_bytes().to_vec();
            let swo_p = &swo_v[..];
            let large_v = large_path.as_bytes().to_vec();
            let large_p = &large_v[..];
            let mut exp_swm_c = Vec::new();
            exp_swm_c.extend_from_slice(sw_max_path.as_bytes());
            exp_swm_c.extend_from_slice(b":1\n");
            let mut exp_swm_h = Vec::new();
            exp_swm_h.extend_from_slice(sw_max_path.as_bytes());
            exp_swm_h.extend_from_slice(b":1:top NEEDLE_MMAP_W4 line\n");
            let mut exp_swo_c = Vec::new();
            exp_swo_c.extend_from_slice(sw_over_path.as_bytes());
            exp_swo_c.extend_from_slice(b":1\n");
            let mut exp_large_c = Vec::new();
            exp_large_c.extend_from_slice(large_path.as_bytes());
            exp_large_c.extend_from_slice(b":1\n");
            let mut o_m1 = copy_options(&base_o);
            o_m1.limit = Some(1);
            let mut o_h_m1 = copy_options(&base_h);
            o_h_m1.limit = Some(1);
            let mut o_exp_m1 = copy_options(&o_exp_mm);
            o_exp_m1.limit = Some(1);
            // Accepted boundary controls at exact WALK_MMAP_MAX (128 MiB):
            // try_search_walked_mapped (full unlimited count, -m 1 count, -m 1 human) and search_mapped_lines_inner (Walked).
            carry.clear();
            sink.clear();
            assert_eq!(sw_max_fd.lseek(0, os::SEEK_SET).unwrap(), 0);
            let pos_swm_full: Option<FileHit> = try_search_walked_mapped(
                swm_p,
                &base_o,
                &e,
                &sw_max_fd,
                sw_max_len,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer,
            )
            .unwrap();
            if on_linux {
                match pos_swm_full {
                    Some(hit) => {
                        assert!(
                            hit.matched && hit.matched_lines == 1 && hit.searched == sw_max_len
                        );
                    }
                    None => {
                        unreachable!();
                    }
                }
                assert!(sink[..] == exp_swm_c[..]);
            } else {
                assert!(pos_swm_full.is_none() && sink.is_empty() && carry.is_empty());
            }
            assert_eq!(sw_max_fd.lseek(0, os::SEEK_CUR).unwrap(), 0);
            carry.clear();
            sink.clear();
            assert_eq!(sw_max_fd.lseek(0, os::SEEK_SET).unwrap(), 0);
            let pos_swm_m1: Option<FileHit> = try_search_walked_mapped(
                swm_p,
                &o_m1,
                &e,
                &sw_max_fd,
                sw_max_len,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer,
            )
            .unwrap();
            if on_linux {
                match pos_swm_m1 {
                    Some(hit) => {
                        assert!(
                            hit.matched && hit.matched_lines == 1 && hit.searched == sw_max_len
                        );
                    }
                    None => {
                        unreachable!();
                    }
                }
                assert!(sink[..] == exp_swm_c[..]);
            } else {
                assert!(pos_swm_m1.is_none() && sink.is_empty() && carry.is_empty());
            }
            assert_eq!(sw_max_fd.lseek(0, os::SEEK_CUR).unwrap(), 0);
            carry.clear();
            sink.clear();
            assert_eq!(sw_max_fd.lseek(0, os::SEEK_SET).unwrap(), 0);
            let pos_swm_h: Option<FileHit> = try_search_walked_mapped(
                swm_p,
                &o_h_m1,
                &e_h,
                &sw_max_fd,
                sw_max_len,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint_h,
                sh_h,
                SinkMode::Buffer,
            )
            .unwrap();
            if on_linux {
                match pos_swm_h {
                    Some(hit) => {
                        assert!(
                            hit.matched && hit.matched_lines == 1 && hit.searched == sp_line.len()
                        );
                    }
                    None => {
                        unreachable!();
                    }
                }
                assert!(sink[..] == exp_swm_h[..]);
            } else {
                assert!(pos_swm_h.is_none() && sink.is_empty() && carry.is_empty());
            }
            assert_eq!(sw_max_fd.lseek(0, os::SEEK_CUR).unwrap(), 0);
            carry.clear();
            sink.clear();
            assert_eq!(sw_max_fd.lseek(0, os::SEEK_SET).unwrap(), 0);
            let pos_swm_iw: Option<FileHit> = search_mapped_lines_inner(
                swm_p,
                &o_m1,
                &e,
                &sw_max_fd,
                sw_max_len,
                PathOrigin::Walked,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer,
            )
            .unwrap();
            if on_linux {
                match pos_swm_iw {
                    Some(hit) => {
                        assert!(
                            hit.matched && hit.matched_lines == 1 && hit.searched == sw_max_len
                        );
                    }
                    None => {
                        unreachable!();
                    }
                }
                assert!(sink[..] == exp_swm_c[..]);
            } else {
                assert!(pos_swm_iw.is_none() && sink.is_empty() && carry.is_empty());
            }
            assert_eq!(sw_max_fd.lseek(0, os::SEEK_CUR).unwrap(), 0);
            // Rejected WALK_MMAP_MAX + 1 on sparse_walk_over.bin (actual st_size == WALK_MMAP_MAX + 1).
            carry.clear();
            sink.clear();
            assert_eq!(sw_over_fd.lseek(0, os::SEEK_SET).unwrap(), 0);
            assert!(
                try_search_walked_mapped(
                    swo_p,
                    &base_o,
                    &e,
                    &sw_over_fd,
                    sw_over_len,
                    &mut carry,
                    &mut sink,
                    &mut ctx,
                    &paint,
                    sh,
                    SinkMode::Buffer
                )
                .unwrap()
                .is_none()
                    && sink.is_empty()
                    && carry.is_empty()
                    && sw_over_fd.lseek(0, os::SEEK_CUR).unwrap() == 0
            );
            assert!(
                try_search_walked_mapped(
                    swo_p,
                    &o_m1,
                    &e,
                    &sw_over_fd,
                    sw_over_len,
                    &mut carry,
                    &mut sink,
                    &mut ctx,
                    &paint,
                    sh,
                    SinkMode::Buffer
                )
                .unwrap()
                .is_none()
                    && sink.is_empty()
                    && carry.is_empty()
                    && sw_over_fd.lseek(0, os::SEEK_CUR).unwrap() == 0
            );
            assert!(
                try_search_walked_mapped(
                    swo_p,
                    &base_h,
                    &e_h,
                    &sw_over_fd,
                    sw_over_len,
                    &mut carry,
                    &mut sink,
                    &mut ctx,
                    &paint_h,
                    sh_h,
                    SinkMode::Buffer
                )
                .unwrap()
                .is_none()
                    && sink.is_empty()
                    && carry.is_empty()
                    && sw_over_fd.lseek(0, os::SEEK_CUR).unwrap() == 0
            );
            assert!(
                try_search_walked_mapped(
                    swo_p,
                    &o_h_m1,
                    &e_h,
                    &sw_over_fd,
                    sw_over_len,
                    &mut carry,
                    &mut sink,
                    &mut ctx,
                    &paint_h,
                    sh_h,
                    SinkMode::Buffer
                )
                .unwrap()
                .is_none()
                    && sink.is_empty()
                    && carry.is_empty()
                    && sw_over_fd.lseek(0, os::SEEK_CUR).unwrap() == 0
            );
            assert!(
                search_mapped_lines_inner(
                    swo_p,
                    &base_o,
                    &e,
                    &sw_over_fd,
                    sw_over_len,
                    PathOrigin::Walked,
                    &mut carry,
                    &mut sink,
                    &mut ctx,
                    &paint,
                    sh,
                    SinkMode::Buffer
                )
                .unwrap()
                .is_none()
                    && sink.is_empty()
                    && carry.is_empty()
                    && sw_over_fd.lseek(0, os::SEEK_CUR).unwrap() == 0
            );
            assert!(
                search_mapped_lines_inner(
                    swo_p,
                    &o_m1,
                    &e,
                    &sw_over_fd,
                    sw_over_len,
                    PathOrigin::Walked,
                    &mut carry,
                    &mut sink,
                    &mut ctx,
                    &paint,
                    sh,
                    SinkMode::Buffer
                )
                .unwrap()
                .is_none()
                    && sink.is_empty()
                    && carry.is_empty()
                    && sw_over_fd.lseek(0, os::SEEK_CUR).unwrap() == 0
            );
            // Same sw_over_fd at WALK_MMAP_MAX + 1 succeeds for PathOrigin.Explicit.
            let pos_swo_exp: Option<FileHit> = search_mapped_lines_inner(
                swo_p,
                &o_exp_m1,
                &e,
                &sw_over_fd,
                sw_over_len,
                PathOrigin::Explicit,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer,
            )
            .unwrap();
            match pos_swo_exp {
                Some(hit) => {
                    assert!(hit.matched && hit.matched_lines == 1 && hit.searched == sw_over_len);
                }
                None => {
                    unreachable!();
                }
            }
            assert!(sink[..] == exp_swo_c[..] && sw_over_fd.lseek(0, os::SEEK_CUR).unwrap() == 0);
            // Explicit 1 GiB sparse file maps without a streaming cap on both entry points.
            carry.clear();
            sink.clear();
            assert_eq!(large_fd.lseek(0, os::SEEK_SET).unwrap(), 0);
            let pos_large_ie: Option<FileHit> = search_mapped_lines_inner(
                large_p,
                &o_exp_m1,
                &e,
                &large_fd,
                large_len,
                PathOrigin::Explicit,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer,
            )
            .unwrap();
            match pos_large_ie {
                Some(hit) => {
                    assert!(hit.matched && hit.matched_lines == 1 && hit.searched == large_len);
                }
                None => {
                    unreachable!();
                }
            }
            assert!(sink[..] == exp_large_c[..] && large_fd.lseek(0, os::SEEK_CUR).unwrap() == 0);
            carry.clear();
            sink.clear();
            assert_eq!(large_fd.lseek(0, os::SEEK_SET).unwrap(), 0);
            let pos_large_he: Option<FileHit> = try_search_huge_mapped_lines(
                large_p,
                &o_exp_m1,
                &e,
                &large_fd,
                large_len,
                PathOrigin::Explicit,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer,
            )
            .unwrap();
            match pos_large_he {
                Some(hit) => {
                    assert!(hit.matched && hit.matched_lines == 1 && hit.searched == large_len);
                }
                None => {
                    unreachable!();
                }
            }
            assert!(sink[..] == exp_large_c[..] && large_fd.lseek(0, os::SEEK_CUR).unwrap() == 0);
            // PathOrigin.Walked still rejects the 1 GiB file at WALK_MMAP_MAX.
            carry.clear();
            sink.clear();
            assert_eq!(large_fd.lseek(0, os::SEEK_SET).unwrap(), 0);
            assert!(
                try_search_walked_mapped(
                    large_p,
                    &base_o,
                    &e,
                    &large_fd,
                    large_len,
                    &mut carry,
                    &mut sink,
                    &mut ctx,
                    &paint,
                    sh,
                    SinkMode::Buffer
                )
                .unwrap()
                .is_none()
                    && sink.is_empty()
                    && carry.is_empty()
                    && large_fd.lseek(0, os::SEEK_CUR).unwrap() == 0
            );
            assert!(
                search_mapped_lines_inner(
                    large_p,
                    &base_o,
                    &e,
                    &large_fd,
                    large_len,
                    PathOrigin::Walked,
                    &mut carry,
                    &mut sink,
                    &mut ctx,
                    &paint,
                    sh,
                    SinkMode::Buffer
                )
                .unwrap()
                .is_none()
                    && sink.is_empty()
                    && carry.is_empty()
                    && large_fd.lseek(0, os::SEEK_CUR).unwrap() == 0
            );
            assert!(
                search_mapped_lines_inner(
                    large_p,
                    &o_m1,
                    &e,
                    &large_fd,
                    large_len,
                    PathOrigin::Walked,
                    &mut carry,
                    &mut sink,
                    &mut ctx,
                    &paint,
                    sh,
                    SinkMode::Buffer
                )
                .unwrap()
                .is_none()
                    && sink.is_empty()
                    && carry.is_empty()
                    && large_fd.lseek(0, os::SEEK_CUR).unwrap() == 0
            );
            carry.clear();
            sink.clear();
        }
        // Directory fd (non-regular) returns .None cleanly without failing or mutating sink/carry.
        let dfd = sys::Fs::open(&wdir, sys::OpenHow::Read).unwrap();

        let rp_v = wdir.as_bytes().to_vec();
        assert!(
            try_search_walked_mapped(
                &rp_v[..],
                &base_o,
                &e,
                &dfd,
                hlen,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
        );
        assert!(
            search_mapped_lines_inner(
                &rp_v[..],
                &base_o,
                &e,
                &dfd,
                HUGE,
                PathOrigin::Walked,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                sh,
                SinkMode::Buffer
            )
            .unwrap()
            .is_none()
                && sink.is_empty()
                && carry.is_empty()
        );
        // Production 1-worker directory traversal via par_search_dir(..., 1u64, ...), which routes
        // unconditionally to seq_search_dir_fd (plan.workers <= 1) with WalkFileCfg.allow_mmap = opts.walk_mmap,
        // exercising both search_walked_direct_reuse mapped branches (-a -c via search_walked_in_dir,
        // -a -n via direct-human) across blob.bin (>= HUGE) and small.txt (< HUGE).
        let mut exp_wc = Vec::new();
        exp_wc.extend_from_slice(hpath.as_bytes());
        exp_wc.extend_from_slice(b":3\n");
        exp_wc.extend_from_slice(spath.as_bytes());
        exp_wc.extend_from_slice(b":1\n");
        let mut oc_on = argv_opts(&[
            "-H".to_string(),
            "--no-ignore".to_string(),
            "--sort".to_string(),
            "path".to_string(),
            "-a".to_string(),
            "-c".to_string(),
            "-F".to_string(),
            "NEEDLE_MMAP_W4".to_string(),
        ])
        .unwrap();
        oc_on.walk_mmap = true;
        let mut oc_off = argv_opts(&[
            "-H".to_string(),
            "--no-ignore".to_string(),
            "--sort".to_string(),
            "path".to_string(),
            "-a".to_string(),
            "-c".to_string(),
            "-F".to_string(),
            "NEEDLE_MMAP_W4".to_string(),
        ])
        .unwrap();
        oc_off.walk_mmap = false;
        let mut tc1 = Totals::default();
        let mut sc1 = Vec::new();
        let mut cc1 = Ctx::new(0, 0);
        let mut tc2 = Totals::default();
        let mut sc2 = Vec::new();
        let mut cc2 = Ctx::new(0, 0);
        let rc1 = par_search_dir(
            wdir.as_bytes(),
            RootPrefix::Keep,
            None,
            &[],
            &oc_on,
            &Engine::new(&oc_on).unwrap(),
            false,
            1,
            SinkMode::Buffer,
            &mut tc1,
            &mut sc1,
            &mut cc1,
        )
        .unwrap();
        let rc2 = par_search_dir(
            wdir.as_bytes(),
            RootPrefix::Keep,
            None,
            &[],
            &oc_off,
            &Engine::new(&oc_off).unwrap(),
            false,
            1,
            SinkMode::Buffer,
            &mut tc2,
            &mut sc2,
            &mut cc2,
        )
        .unwrap();
        assert!(rc1.matched && rc2.matched && !rc1.had_error && !rc2.had_error);
        assert!(
            totals_eq(tc1, tc2) && tc1.searches == 2 && tc1.matched_files == 2 && tc1.lines == 4
        );
        assert!(sc1[..] == sc2[..] && sc1[..] == exp_wc[..]);
        let mut exp_wn = Vec::new();
        exp_wn.extend_from_slice(hpath.as_bytes());
        exp_wn.extend_from_slice(b":1:top NEEDLE_MMAP_W4 line\n");
        exp_wn.extend_from_slice(hpath.as_bytes());
        exp_wn.extend_from_slice(b":16386:mid\x00NEEDLE_MMAP_W4 after nul\n");
        exp_wn.extend_from_slice(hpath.as_bytes());
        exp_wn.extend_from_slice(b":32772:tail NEEDLE_MMAP_W4 no nl\n");
        exp_wn.extend_from_slice(spath.as_bytes());
        exp_wn.extend_from_slice(b":1:companion NEEDLE_MMAP_W4 line\n");
        let mut on_on = argv_opts(&[
            "-H".to_string(),
            "--no-ignore".to_string(),
            "--sort".to_string(),
            "path".to_string(),
            "-a".to_string(),
            "-n".to_string(),
            "-F".to_string(),
            "NEEDLE_MMAP_W4".to_string(),
        ])
        .unwrap();
        on_on.walk_mmap = true;
        let mut on_off = argv_opts(&[
            "-H".to_string(),
            "--no-ignore".to_string(),
            "--sort".to_string(),
            "path".to_string(),
            "-a".to_string(),
            "-n".to_string(),
            "-F".to_string(),
            "NEEDLE_MMAP_W4".to_string(),
        ])
        .unwrap();
        on_off.walk_mmap = false;
        let mut tn1 = Totals::default();
        let mut sn1 = Vec::new();
        let mut cn1 = Ctx::new(0, 0);
        let mut tn2 = Totals::default();
        let mut sn2 = Vec::new();
        let mut cn2 = Ctx::new(0, 0);
        let rn1 = par_search_dir(
            wdir.as_bytes(),
            RootPrefix::Keep,
            None,
            &[],
            &on_on,
            &Engine::new(&on_on).unwrap(),
            false,
            1,
            SinkMode::Buffer,
            &mut tn1,
            &mut sn1,
            &mut cn1,
        )
        .unwrap();
        let rn2 = par_search_dir(
            wdir.as_bytes(),
            RootPrefix::Keep,
            None,
            &[],
            &on_off,
            &Engine::new(&on_off).unwrap(),
            false,
            1,
            SinkMode::Buffer,
            &mut tn2,
            &mut sn2,
            &mut cn2,
        )
        .unwrap();
        assert!(rn1.matched && rn2.matched && !rn1.had_error && !rn2.had_error);
        assert!(
            totals_eq(tn1, tn2) && tn1.searches == 2 && tn1.matched_files == 2 && tn1.lines == 4
        );
        assert!(sn1[..] == sn2[..] && sn1[..] == exp_wn[..]);
    };
}

pub fn make_files_reopen_batch(
    entries: &[String],
    kinds: &[sys::FileKind],
) -> (Vec<u8>, Vec<walker::RawDirItem>) {
    assert_eq!(entries.len(), kinds.len());
    let mut names = Vec::new();
    let mut spans: Vec<walker::RawDirItem> = Vec::new();
    let mut i: usize = 0;
    while i < entries.len() {
        let name = &entries[i];
        let nb = name.as_bytes();
        let off = names.len() as u32;
        names.extend_from_slice(nb);
        names.push(0);
        spans.push(walker::RawDirItem {
            off,
            len: nb.len() as u32,
            kind: kinds[i],
            ino: 0,
            meta: walker::BulkMeta::default(),
        });
        i += 1;
    }
    (names, spans)
}

pub fn run_sorted_files_once(
    root: &str,
    sub_rel: &str,
    entries: &[String],
    kinds: &[sys::FileKind],
    args: &[String],
) -> Result<(bool, bool, usize, String), Failure> {
    let opts = argv_opts(args)?;
    let engine = Engine::new(&opts)?;
    let root_b = root.as_bytes();
    let root_cstr = make_cstr_bytes(root_b);
    let root_dir = open_dir_cstr(&root_cstr, true)?;

    let sub_b = sub_rel.as_bytes();
    let sub_path = t_host_join(root, sub_rel);
    let sub_cstr = make_cstr_bytes(sub_path.as_bytes());
    let rel_off = (root_b.len()
        + (if needs_path_sep_in(path::host_flavor(), root_b) {
            1
        } else {
            0
        })) as u32;
    let (names, spans) = make_files_reopen_batch(entries, kinds);
    let mut slot = new_dir_slot(0, 0, 0, ROOT_DFS_HI);
    slot.listed = true;
    slot.plan = vec![PlanStep::Files { batch_idx: 0 }];
    slot.batches = vec![None];
    slot.batch_done = vec![false];
    let init_st = WalkState {
        dirs: vec![slot],
        dig_bank: walker::DigBank::new(),
        work_heap: Vec::new(),
        frontier: vec![FrontierFrame {
            dir_id: 0,
            step_idx: 0,
        }],
        coalesce_out: Vec::new(),
        spare_out: Vec::new(),
        free_bufs: Vec::new(),
        coalesce_err: Vec::new(),
        in_flight_reserved: 64,
        pending_units: 1,
        buffered_bytes: 0,
        active_flush_bytes: 0,
        peak_buffered_bytes: 0,
        parked_waiters: 0,
        flushing: false,
        printed_any: false,
        totals: Totals::default(),
        matched: false,
        had_error: false,
        epipe: false,
        write_errno: 0,
        flushes_done: 0,
        heap_scan_queue: Vec::new(),
    };
    let cfg = WalkRunCfg {
        color: false,
        sink_mode: SinkMode::Buffer,
        caps: ReorderCaps {
            soft_cap: 65536,
            hard_cap: 131072,
            flush_bytes: 65536,
        },
        sub_batch_cap: 65536,
        unit_reserve: 64,
        max_free_bufs: 1,
    };
    let run = SortedRun {
        shown_prefix: make_shown_prefix_bytes(root_b, RootPrefix::Keep),
        glob_prefix: Vec::new(),
        opts: &opts,
        engine: &engine,
    };
    let pool = SortedPool {
        mutex: sync::Mutex::new(init_st),
        wake: sync::Channel::unbounded(),
        captured: sync::Mutex::new(Vec::new()),
        cfg,
    };
    let mut worker = SortedWorker {
        list: SortedListBufs {
            dent: Vec::new(),
            names: Vec::new(),
            spans: Vec::new(),
        },
        scratch: Vec::new(),
        ctx: Ctx::new(0, 0),
        log: FragmentLog::default(),
    };
    let ft = FileTask {
        dir_id: 0,
        dfs_key: 0,
        step_idx: 0,
        batch_idx: 0,
        at: 0,
        names,
        spans,
        reserved: 64,
        deferred_huge: false,
    };
    let dref = SortedDirRef {
        rel: path_bytes(sub_b),
        cstr: sub_cstr,
        off: rel_off,
    };
    {
        let tok = tasks::scope_token();
        process_sorted_files(
            ft,
            Vec::new(),
            &dref,
            &root_dir,
            &run,
            &pool,
            tok,
            &mut worker,
        )
    };
    let SortedPool {
        mutex: wm,
        wake: wc,
        captured: cap,
        cfg: _c,
    } = pool;
    wc.close();
    let _ = wc.into_vec();
    let mut cap_bytes = cap.into_inner();
    let mut final_st = wm.into_inner();
    drain_frontier_into_coalesce(&mut final_st, &opts, usize::MAX, cfg.max_free_bufs);
    for msg in &final_st.coalesce_err {
        sys::Stdio::eprintln(msg);
    }
    cap_bytes.extend_from_slice(&final_st.coalesce_out[..]);
    let out_s = from_utf8_lossy(&cap_bytes[..]);
    Ok((
        final_st.matched,
        final_st.had_error,
        final_st.in_flight_reserved + final_st.pending_units,
        out_s,
    ))
}

#[test]
fn process_sorted_files_in_files_max_filesize_mode_reports_dir_reopen_failure_instead_of_emitting_unfiltered_paths()
 {
    if os::target_os() == 3 {
        return;
    }
    {
        let _layers = layers(&["Tasks.Deterministic", "Stdio.Capture"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_c194").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let sub = t_host_join(&root, "sub");
        sys::Fs::make_dir_all(&sub).unwrap();
        sys::Fs::write(&t_host_join(&sub, "small.txt"), &text("ok")).unwrap();
        sys::Fs::write(&t_host_join(&sub, "big.txt"), &text("0123456789abcdef")).unwrap();
        // Positive control: readable subdir filters out big.txt (> 8 bytes) and keeps small.txt.
        sys::StdioCapture::clear_stderr();
        let (ok_m, ok_e, ok_rem, ok_out) = run_sorted_files_once(
            &root,
            "sub",
            &["big.txt".to_string(), "small.txt".to_string()],
            &[sys::FileKind::File, sys::FileKind::File],
            &[
                "--files".to_string(),
                "--max-filesize".to_string(),
                "8".to_string(),
                "--sort=path".to_string(),
            ],
        )
        .unwrap();
        assert!(ok_m && !ok_e && ok_rem == 0 && sys::StdioCapture::stderr_text().unwrap() == "");
        assert!(ok_out.contains("small.txt") && !ok_out.contains("big.txt"));
        // Missing subdir (ENOENT, all OSes and root): sets had_error, records diagnostic, emits nothing.
        sys::StdioCapture::clear_stderr();
        let (miss_m, miss_e, miss_rem, miss_out) = run_sorted_files_once(
            &root,
            "gone",
            &["big.txt".to_string()],
            &[sys::FileKind::File],
            &[
                "--files".to_string(),
                "--max-filesize".to_string(),
                "8".to_string(),
                "--sort=path".to_string(),
            ],
        )
        .unwrap();
        let miss_err = sys::StdioCapture::stderr_text().unwrap();
        assert!(!miss_m && miss_e && miss_rem == 0 && miss_out.is_empty());
        assert!(miss_err.contains("big.txt") && miss_err.contains("hgrep: "));
        // --no-messages suppresses stderr while still failing closed with had_error=true and no stdout.
        sys::StdioCapture::clear_stderr();
        let (nm_m, nm_e, nm_rem, nm_out) = run_sorted_files_once(
            &root,
            "gone",
            &["big.txt".to_string()],
            &[sys::FileKind::File],
            &[
                "--files".to_string(),
                "--max-filesize".to_string(),
                "8".to_string(),
                "--sort=path".to_string(),
                "--no-messages".to_string(),
            ],
        )
        .unwrap();
        assert!(
            !nm_m
                && nm_e
                && nm_rem == 0
                && nm_out.is_empty()
                && sys::StdioCapture::stderr_text().unwrap() == ""
        );
        // Unreadable subdir (chmod 000 -> EACCES on POSIX non-root): restore mode via defer.
        if os::current_euid().unwrap_or(0) != 0 {
            let sfd = os::open(&sub, os::O_RDONLY, 0).unwrap();

            os::fchmod(sfd.borrow().raw_fd(), 0).unwrap();
            sys::StdioCapture::clear_stderr();
            let (acc_m, acc_e, acc_rem, acc_out) = run_sorted_files_once(
                &root,
                "sub",
                &["big.txt".to_string()],
                &[sys::FileKind::File],
                &[
                    "--files".to_string(),
                    "--max-filesize".to_string(),
                    "8".to_string(),
                    "--sort=path".to_string(),
                ],
            )
            .unwrap();
            let acc_err = sys::StdioCapture::stderr_text().unwrap();
            assert!(!acc_m && acc_e && acc_rem == 0 && acc_out.is_empty());
            assert!(acc_err.contains("big.txt") && acc_err.contains("hgrep: "));
        }
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PruneItemId {
    pub is_dir: bool,
    pub dir_id: u32,
    pub step_idx: u32,
    pub batch_idx: u32,
    pub dfs_key: usize,
    pub deferred_huge: bool,
}

pub fn prune_item_id(item: &WorkItem) -> PruneItemId {
    match item {
        WorkItem::Dir(dt) => PruneItemId {
            is_dir: true,
            dir_id: dt.dir_id,
            step_idx: 0,
            batch_idx: 0,
            dfs_key: dt.dfs_key,
            deferred_huge: false,
        },
        WorkItem::Files(ft) => PruneItemId {
            is_dir: false,
            dir_id: ft.dir_id,
            step_idx: ft.step_idx,
            batch_idx: ft.batch_idx,
            dfs_key: ft.dfs_key,
            deferred_huge: ft.deferred_huge,
        },
    }
}

pub fn prune_item_eq(a: PruneItemId, b: PruneItemId) -> bool {
    a.is_dir == b.is_dir
        && a.dir_id == b.dir_id
        && a.step_idx == b.step_idx
        && a.batch_idx == b.batch_idx
        && a.dfs_key == b.dfs_key
        && a.deferred_huge == b.deferred_huge
}

pub fn make_prune_cfg(soft_cap: usize, hard_cap: usize, unit_reserve: usize) -> WalkRunCfg {
    WalkRunCfg {
        color: false,
        sink_mode: SinkMode::Buffer,
        caps: ReorderCaps {
            soft_cap,
            hard_cap,
            flush_bytes: 16,
        },
        sub_batch_cap: 16,
        unit_reserve,
        max_free_bufs: 4,
    }
}

pub fn make_prune_state(root_hi: usize) -> WalkState {
    WalkState {
        dirs: vec![new_dir_slot(0, 0, 0, root_hi)],
        dig_bank: walker::DigBank::new(),
        work_heap: Vec::new(),
        frontier: vec![FrontierFrame {
            dir_id: 0,
            step_idx: 0,
        }],
        coalesce_out: Vec::new(),
        spare_out: Vec::new(),
        free_bufs: Vec::new(),
        coalesce_err: Vec::new(),
        buffered_bytes: 0,
        in_flight_reserved: 0,
        active_flush_bytes: 0,
        peak_buffered_bytes: 0,
        pending_units: 0,
        parked_waiters: 0,
        flushing: false,
        printed_any: false,
        totals: Totals::default(),
        matched: false,
        had_error: false,
        epipe: false,
        write_errno: 0,
        flushes_done: 0,
        heap_scan_queue: Vec::new(),
    }
}

pub fn make_prune_child_dir(order_pos: u32) -> PendingChildDir {
    PendingChildDir {
        rel: Vec::new(),
        path_cstr: Vec::new(),
        rel_off: 0,
        order_pos,
    }
}

pub fn make_prune_file_batch(order_pos: u32) -> FileBatch {
    FileBatch {
        names: Vec::new(),
        spans: Vec::new(),
        order_pos,
    }
}

pub fn make_prune_dir_task(dir_id: u32, dfs_key: usize) -> WorkItem {
    WorkItem::Dir(DirTask {
        dir_id,
        dfs_key,
        rel: Vec::new(),
        path_cstr: Vec::new(),
        rel_off: 0,
        dig_id: 0,
        inline_ok: false,
        depth: 0,
        ancestors: Vec::new(),
    })
}

pub fn make_prune_file_task(
    dir_id: u32,
    dfs_key: usize,
    step_idx: u32,
    batch_idx: u32,
    deferred_huge: bool,
) -> WorkItem {
    WorkItem::Files(FileTask {
        dir_id,
        dfs_key,
        step_idx,
        batch_idx,
        at: 0,
        names: Vec::new(),
        spans: Vec::new(),
        reserved: 0,
        deferred_huge,
    })
}

pub fn publish_prune_dir(
    st: &mut WalkState,
    dir_id: u32,
    depth: u32,
    subdirs: Vec<PendingChildDir>,
    batches: Vec<FileBatch>,
    total_steps: u32,
    consume_self: bool,
    opts: &Options,
) {
    publish_dir_plan(
        st,
        dir_id,
        depth,
        Vec::new(),
        Vec::new(),
        0,
        walker::DirIgnore::root(false),
        Vec::new(),
        Vec::new(),
        subdirs,
        batches,
        total_steps,
        None,
        consume_self,
        opts,
        4,
    );
}

pub fn assert_prune_min_heap(st: &WalkState) {
    let n = st.work_heap.len();
    if n <= 1 {
        return;
    }
    for i in 1..n {
        let p = (i - 1) / 2;
        let ki: usize = match &st.work_heap[i] {
            WorkItem::Dir(d) => d.dfs_key,
            WorkItem::Files(f) => f.dfs_key,
        };
        let kp: usize = match &st.work_heap[p] {
            WorkItem::Dir(d) => d.dfs_key,
            WorkItem::Files(f) => f.dfs_key,
        };
        assert!(kp <= ki);
    }
}

pub fn oracle_is_exact(st: &WalkState, item: &WorkItem) -> bool {
    if st.frontier.is_empty() {
        return false;
    }
    let f = st.frontier[st.frontier.len() - 1];
    let fd = f.dir_id as usize;
    if fd >= st.dirs.len() {
        return false;
    }
    match item {
        WorkItem::Dir(dt) => {
            if !st.dirs[fd].listed {
                dt.dir_id == f.dir_id
            } else {
                let step = f.step_idx as usize;
                step < st.dirs[fd].plan.len()
                    && (if let PlanStep::SubDir { child_dir_id } = st.dirs[fd].plan[step]
                        && child_dir_id == dt.dir_id
                    {
                        true
                    } else {
                        false
                    })
            }
        }
        WorkItem::Files(ft) => {
            st.dirs[fd].listed && ft.dir_id == f.dir_id && ft.step_idx == f.step_idx
        }
    }
}

pub fn oracle_is_under(st: &WalkState, item: &WorkItem) -> bool {
    if st.frontier.is_empty() {
        return false;
    }
    let f = st.frontier[st.frontier.len() - 1];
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
    let mut guard = st.dirs.len() + 1;
    while cur != 0 && guard > 0 {
        guard -= 1;
        let idx = cur as usize;
        if idx >= st.dirs.len() {
            return false;
        }
        let p = st.dirs[idx].parent_dir_id;
        if p == f.dir_id {
            return st.dirs[idx].parent_step_idx >= f.step_idx;
        }
        cur = p;
    }
    false
}

pub fn oracle_is_deferred(st: &WalkState, item: &WorkItem, live: usize, soft_cap: usize) -> bool {
    match item {
        WorkItem::Files(ft) => {
            ft.deferred_huge
                && live >= soft_cap
                && !is_exact_frontier_step(st, ft.dir_id, ft.step_idx)
        }
        WorkItem::Dir(_) => false,
    }
}

pub fn oracle_find_admissible(st: &WalkState, cfg: WalkRunCfg) -> Option<(usize, bool)> {
    let len = st.work_heap.len();
    if len == 0 {
        return None;
    }
    let live = live_reorder_bytes(st);
    if live + st.in_flight_reserved < cfg.caps.soft_cap {
        return Some((0, oracle_is_exact(st, &st.work_heap[0])));
    }
    if st.flushing && live >= cfg.caps.hard_cap {
        return None;
    }
    if oracle_is_exact(st, &st.work_heap[0]) {
        return Some((0, true));
    }
    let allow_under = live + st.in_flight_reserved < cfg.caps.hard_cap;
    let mut under_idx: Option<usize> = None;
    let mut best_key = usize::MAX;
    for i in 0..len {
        if oracle_is_exact(st, &st.work_heap[i]) {
            return Some((i, true));
        }
        if allow_under
            && !oracle_is_deferred(st, &st.work_heap[i], live, cfg.caps.soft_cap)
            && oracle_is_under(st, &st.work_heap[i])
        {
            let k: usize = match &st.work_heap[i] {
                WorkItem::Dir(d) => d.dfs_key,
                WorkItem::Files(f) => f.dfs_key,
            };
            if under_idx.is_none() || k < best_key {
                under_idx = Some(i);
                best_key = k;
            }
        }
    }
    under_idx.map(|j| (j, false))
}

pub fn oracle_wake_budget(st: &WalkState, cfg: WalkRunCfg, has_any: bool) -> usize {
    let qlen = st.work_heap.len();
    if qlen == 0 || st.parked_waiters == 0 || !has_any {
        return 0;
    }
    let used = live_reorder_bytes(st) + st.in_flight_reserved;
    if used >= cfg.caps.hard_cap {
        return 1;
    }
    let ceiling: usize = if used >= cfg.caps.soft_cap {
        cfg.caps.hard_cap
    } else {
        cfg.caps.soft_cap
    };
    let room = ceiling - used;
    let by_mem: usize = room.checked_div(cfg.unit_reserve).map_or(qlen, |n| n + 1);
    let mut cap: usize = if qlen < by_mem { qlen } else { by_mem };
    if st.parked_waiters < cap {
        cap = st.parked_waiters;
    }
    if cap == 0 { 1 } else { cap }
}

pub fn assert_admissible_parity(
    st: &mut WalkState,
    cfg: WalkRunCfg,
    do_pop: bool,
) -> Option<(PruneItemId, bool)> {
    assert_prune_min_heap(st);
    let want: Option<(usize, bool)> = oracle_find_admissible(st, cfg);
    let prev_len = st.work_heap.len();
    let prev_parked = st.parked_waiters;
    let want_wake = oracle_wake_budget(st, cfg, want.is_some());
    assert_eq!(admissible_wake_budget(st, cfg), want_wake);
    assert!(st.work_heap.len() == prev_len && st.parked_waiters == prev_parked);
    let got: Option<(usize, bool)> = find_admissible_index(st, cfg, false);
    let same_idx = match got {
        Some(gp) => match want {
            Some(wp) => {
                let (gi, ge) = gp;
                let (wi, we) = wp;
                gi == wi && ge == we
            }
            None => false,
        },
        None => want.is_none(),
    };
    assert!(same_idx);
    if !do_pop {
        return match want {
            Some(wp) => {
                let (wi, we) = wp;
                Some((prune_item_id(&st.work_heap[wi]), we))
            }
            None => None,
        };
    }
    let prev_resv = st.in_flight_reserved;
    match want {
        Some(wp) => {
            let (wi, we) = wp;
            let want_id = prune_item_id(&st.work_heap[wi]);
            match pop_work_item(
                st,
                cfg,
                PopCfg {
                    cancelled: false,
                    quiet: true,
                },
            ) {
                PopOutcome::Work { item, .. } => {
                    let got_id = prune_item_id(&item);
                    assert!(prune_item_eq(got_id, want_id));
                    let want_resv: usize = if !want_id.is_dir && !we {
                        cfg.unit_reserve
                    } else {
                        0
                    };
                    assert_eq!(st.in_flight_reserved, prev_resv + want_resv);
                    assert_eq!(st.parked_waiters, prev_parked);
                    assert_eq!(st.work_heap.len(), prev_len - 1);
                    Some((got_id, we))
                }
                _ => {
                    unreachable!();
                }
            }
        }
        None => {
            match pop_work_item(
                st,
                cfg,
                PopCfg {
                    cancelled: false,
                    quiet: true,
                },
            ) {
                PopOutcome::Wait => {
                    assert_eq!(st.in_flight_reserved, prev_resv);
                    assert_eq!(st.parked_waiters, prev_parked + 1);
                    assert_eq!(st.work_heap.len(), prev_len);
                }
                _ => {
                    unreachable!();
                }
            }
            None
        }
    }
}

pub fn assert_pop_some(
    res: Option<(PruneItemId, bool)>,
    is_dir: bool,
    dir_id: u32,
    step_idx: u32,
    batch_idx: u32,
    is_exact: bool,
) {
    match res {
        Some(pair) => {
            let (id, exact) = pair;
            assert!(
                id.is_dir == is_dir
                    && id.dir_id == dir_id
                    && id.step_idx == step_idx
                    && id.batch_idx == batch_idx
                    && exact == is_exact
            );
        }
        None => {
            unreachable!();
        }
    }
}

#[test]
fn reorder_sink_heap_pruned_admission_and_wake_budget_match_linear_scan_oracle() {
    let mut opts = Options::new();
    opts.sort_mode = SortMode::Path;
    let cfg = make_prune_cfg(100, 200, 10);
    // (a) Wide tree with 1,200 sibling directories after the active frontier.
    let mut wide = make_prune_state(ROOT_DFS_HI);
    let mut wide_subs = Vec::with_capacity(1201);
    for i in 0..1201 {
        wide_subs.push(make_prune_child_dir(i));
    }
    publish_prune_dir(&mut wide, 0, 0, wide_subs, Vec::new(), 1201, false, &opts);
    wide.parked_waiters = 4;
    assert_pop_some(
        assert_admissible_parity(&mut wide, cfg, true),
        true,
        1,
        0,
        0,
        true,
    );
    assert_eq!(wide.work_heap.len(), 1200);
    wide.frontier = vec![
        FrontierFrame {
            dir_id: 0,
            step_idx: 1,
        },
        FrontierFrame {
            dir_id: 1,
            step_idx: 0,
        },
    ];
    wide.buffered_bytes = 100;
    assert!(assert_admissible_parity(&mut wide, cfg, true).is_none());
    publish_prune_dir(
        &mut wide,
        1,
        1,
        Vec::new(),
        vec![make_prune_file_batch(0), make_prune_file_batch(1)],
        2,
        true,
        &opts,
    );
    assert_pop_some(
        assert_admissible_parity(&mut wide, cfg, true),
        false,
        1,
        0,
        0,
        true,
    );
    wide.buffered_bytes = 200;
    assert!(assert_admissible_parity(&mut wide, cfg, false).is_none());
    wide.buffered_bytes = 100;
    assert_pop_some(
        assert_admissible_parity(&mut wide, cfg, true),
        false,
        1,
        1,
        1,
        false,
    );
    assert!(assert_admissible_parity(&mut wide, cfg, true).is_none());
    // (a2) Wide root frontier mid-plan and earlier-step subtree exclusion (`parent_step_idx < f.step_idx`).
    let mut mid = make_prune_state(ROOT_DFS_HI);
    let mut mid_batches = Vec::with_capacity(1200);
    for i in 0..1200 {
        mid_batches.push(make_prune_file_batch(i));
    }
    publish_prune_dir(&mut mid, 0, 0, Vec::new(), mid_batches, 1200, false, &opts);
    mid.frontier = vec![FrontierFrame {
        dir_id: 0,
        step_idx: 600,
    }];
    mid.buffered_bytes = 100;
    mid.parked_waiters = 3;
    assert_pop_some(
        assert_admissible_parity(&mut mid, cfg, true),
        false,
        0,
        600,
        600,
        true,
    );
    mid.buffered_bytes = 200;
    assert!(assert_admissible_parity(&mut mid, cfg, false).is_none());
    mid.buffered_bytes = 100;
    assert_pop_some(
        assert_admissible_parity(&mut mid, cfg, true),
        false,
        0,
        601,
        601,
        false,
    );
    let mut sib = make_prune_state(ROOT_DFS_HI);
    publish_prune_dir(
        &mut sib,
        0,
        0,
        vec![
            make_prune_child_dir(0),
            make_prune_child_dir(1),
            make_prune_child_dir(2),
        ],
        Vec::new(),
        3,
        false,
        &opts,
    );
    publish_prune_dir(
        &mut sib,
        1,
        1,
        Vec::new(),
        vec![make_prune_file_batch(0)],
        1,
        false,
        &opts,
    );
    sib.frontier = vec![FrontierFrame {
        dir_id: 0,
        step_idx: 1,
    }];
    sib.buffered_bytes = 100;
    sib.parked_waiters = 2;
    assert_pop_some(
        assert_admissible_parity(&mut sib, cfg, true),
        true,
        2,
        0,
        0,
        true,
    );
    assert_pop_some(
        assert_admissible_parity(&mut sib, cfg, true),
        true,
        3,
        0,
        0,
        false,
    );
    assert!(assert_admissible_parity(&mut sib, cfg, true).is_none());
    // (b) Deep tree where `stride == 0` under a narrow root (`[0, 16]`) and degenerate `[0, 0]`.
    let mut deep = make_prune_state(16);
    for d in 0..40 {
        publish_prune_dir(
            &mut deep,
            d,
            d,
            vec![make_prune_child_dir(0)],
            vec![make_prune_file_batch(1)],
            2,
            false,
            &opts,
        );
    }
    publish_prune_dir(
        &mut deep,
        40,
        40,
        Vec::new(),
        vec![make_prune_file_batch(0), make_prune_file_batch(1)],
        2,
        false,
        &opts,
    );
    deep.work_heap.clear();
    for d in 30..40 {
        work_heap_push(&mut deep.work_heap, make_prune_file_task(d, 0, 1, 0, false));
    }
    work_heap_push(
        &mut deep.work_heap,
        make_prune_file_task(40, 0, 1, 1, false),
    );
    work_heap_push(
        &mut deep.work_heap,
        make_prune_file_task(40, 0, 0, 0, false),
    );
    work_heap_push(&mut deep.work_heap, make_prune_file_task(1, 1, 1, 0, false));
    work_heap_push(&mut deep.work_heap, make_prune_file_task(0, 5, 1, 0, false));
    deep.frontier = vec![FrontierFrame {
        dir_id: 40,
        step_idx: 0,
    }];
    deep.pending_units = 200;
    deep.parked_waiters = 4;
    deep.buffered_bytes = 200;
    assert_pop_some(
        assert_admissible_parity(&mut deep, cfg, false),
        false,
        40,
        0,
        0,
        true,
    );
    deep.buffered_bytes = 100;
    assert_pop_some(
        assert_admissible_parity(&mut deep, cfg, true),
        false,
        40,
        0,
        0,
        true,
    );
    deep.buffered_bytes = 200;
    assert!(assert_admissible_parity(&mut deep, cfg, false).is_none());
    deep.buffered_bytes = 100;
    assert_pop_some(
        assert_admissible_parity(&mut deep, cfg, true),
        false,
        40,
        1,
        1,
        false,
    );
    assert!(assert_admissible_parity(&mut deep, cfg, true).is_none());
    let mut zero = make_prune_state(0);
    publish_prune_dir(
        &mut zero,
        0,
        0,
        vec![make_prune_child_dir(0)],
        vec![make_prune_file_batch(1)],
        2,
        false,
        &opts,
    );
    publish_prune_dir(
        &mut zero,
        1,
        1,
        Vec::new(),
        vec![make_prune_file_batch(0), make_prune_file_batch(1)],
        2,
        false,
        &opts,
    );
    zero.work_heap.clear();
    work_heap_push(&mut zero.work_heap, make_prune_file_task(0, 0, 1, 0, false));
    work_heap_push(&mut zero.work_heap, make_prune_file_task(1, 0, 1, 1, false));
    work_heap_push(&mut zero.work_heap, make_prune_file_task(1, 0, 0, 0, false));
    zero.frontier = vec![FrontierFrame {
        dir_id: 1,
        step_idx: 0,
    }];
    zero.pending_units = 10;
    zero.parked_waiters = 2;
    zero.buffered_bytes = 100;
    assert_pop_some(
        assert_admissible_parity(&mut zero, cfg, true),
        false,
        1,
        0,
        0,
        true,
    );
    assert_pop_some(
        assert_admissible_parity(&mut zero, cfg, true),
        false,
        1,
        1,
        1,
        false,
    );
    assert!(assert_admissible_parity(&mut zero, cfg, true).is_none());
    // (c) Tied `dfs_key` values: duplicate exact items (`i = 2` vs `i = 3`) and earliest-index under-frontier tie-break.
    let mut dup = make_prune_state(0);
    let mut dup_batches: Vec<FileBatch> = Vec::new();
    for i in 0..4 {
        dup_batches.push(make_prune_file_batch(i));
    }
    publish_prune_dir(&mut dup, 0, 0, Vec::new(), dup_batches, 4, false, &opts);
    dup.work_heap.clear();
    work_heap_push(&mut dup.work_heap, make_prune_file_task(0, 0, 1, 1, false));
    work_heap_push(&mut dup.work_heap, make_prune_file_task(0, 0, 2, 2, false));
    work_heap_push(&mut dup.work_heap, make_prune_file_task(0, 0, 0, 0, false));
    work_heap_push(&mut dup.work_heap, make_prune_file_task(0, 0, 0, 9, false));
    dup.frontier = vec![FrontierFrame {
        dir_id: 0,
        step_idx: 0,
    }];
    dup.pending_units = 10;
    dup.parked_waiters = 2;
    dup.buffered_bytes = 100;
    assert_pop_some(
        assert_admissible_parity(&mut dup, cfg, true),
        false,
        0,
        0,
        0,
        true,
    );
    let mut tied = make_prune_state(1000);
    let mut tied_batches: Vec<FileBatch> = Vec::new();
    for i in 0..9 {
        tied_batches.push(make_prune_file_batch(i));
    }
    publish_prune_dir(&mut tied, 0, 0, Vec::new(), tied_batches, 9, false, &opts);
    tied.work_heap.clear();
    work_heap_push(
        &mut tied.work_heap,
        make_prune_file_task(0, 100, 1, 1, true),
    );
    work_heap_push(
        &mut tied.work_heap,
        make_prune_file_task(0, 300, 3, 30, false),
    );
    work_heap_push(
        &mut tied.work_heap,
        make_prune_file_task(0, 200, 2, 20, false),
    );
    work_heap_push(
        &mut tied.work_heap,
        make_prune_file_task(0, 300, 3, 31, false),
    );
    work_heap_push(
        &mut tied.work_heap,
        make_prune_file_task(0, 300, 3, 32, false),
    );
    work_heap_push(
        &mut tied.work_heap,
        make_prune_file_task(0, 200, 2, 21, false),
    );
    tied.frontier = vec![FrontierFrame {
        dir_id: 0,
        step_idx: 0,
    }];
    tied.pending_units = 10;
    tied.parked_waiters = 3;
    tied.buffered_bytes = 100;
    assert_pop_some(
        assert_admissible_parity(&mut tied, cfg, true),
        false,
        0,
        2,
        20,
        false,
    );
    assert_pop_some(
        assert_admissible_parity(&mut tied, cfg, true),
        false,
        0,
        2,
        21,
        false,
    );
    let _ = assert_admissible_parity(&mut tied, cfg, true);
    // (d) `deferred_huge`: descend past blocked `i = 2` to unblocked `i = 5`, allow when `live < soft_cap`, and allow exact.
    let mut def_st = make_prune_state(1000);
    let mut def_batches: Vec<FileBatch> = Vec::new();
    for i in 0..9 {
        def_batches.push(make_prune_file_batch(i));
    }
    publish_prune_dir(&mut def_st, 0, 0, Vec::new(), def_batches, 9, false, &opts);
    def_st.work_heap.clear();
    work_heap_push(
        &mut def_st.work_heap,
        make_prune_file_task(0, 100, 1, 1, true),
    );
    work_heap_push(
        &mut def_st.work_heap,
        make_prune_file_task(0, 300, 3, 3, false),
    );
    work_heap_push(
        &mut def_st.work_heap,
        make_prune_file_task(0, 200, 2, 2, true),
    );
    work_heap_push(
        &mut def_st.work_heap,
        make_prune_file_task(0, 300, 3, 4, false),
    );
    work_heap_push(
        &mut def_st.work_heap,
        make_prune_file_task(0, 300, 3, 5, false),
    );
    work_heap_push(
        &mut def_st.work_heap,
        make_prune_file_task(0, 200, 2, 6, false),
    );
    def_st.frontier = vec![FrontierFrame {
        dir_id: 0,
        step_idx: 0,
    }];
    def_st.pending_units = 10;
    def_st.parked_waiters = 3;
    def_st.buffered_bytes = 100;
    assert_pop_some(
        assert_admissible_parity(&mut def_st, cfg, true),
        false,
        0,
        2,
        6,
        false,
    );
    def_st.buffered_bytes = 50;
    def_st.in_flight_reserved = 60;
    assert_pop_some(
        assert_admissible_parity(&mut def_st, cfg, true),
        false,
        0,
        1,
        1,
        false,
    );
    work_heap_push(
        &mut def_st.work_heap,
        make_prune_file_task(0, 0, 0, 0, true),
    );
    def_st.buffered_bytes = 250;
    def_st.in_flight_reserved = 0;
    assert_pop_some(
        assert_admissible_parity(&mut def_st, cfg, true),
        false,
        0,
        0,
        0,
        true,
    );
    // (e) `allow_under == false`, `flushing`, unlisted frontier, sibling at exact `f_hi` with `stride == 0`, empty frontier, and zero waiters.
    let mut edge = make_prune_state(10);
    publish_prune_dir(
        &mut edge,
        0,
        0,
        vec![make_prune_child_dir(0), make_prune_child_dir(1)],
        Vec::new(),
        2,
        false,
        &opts,
    );
    publish_prune_dir(
        &mut edge,
        2,
        1,
        Vec::new(),
        vec![
            make_prune_file_batch(0),
            make_prune_file_batch(1),
            make_prune_file_batch(2),
        ],
        3,
        false,
        &opts,
    );
    edge.parked_waiters = 2;
    assert_pop_some(
        assert_admissible_parity(&mut edge, cfg, true),
        true,
        1,
        0,
        0,
        true,
    );
    edge.frontier = vec![
        FrontierFrame {
            dir_id: 0,
            step_idx: 1,
        },
        FrontierFrame {
            dir_id: 1,
            step_idx: 0,
        },
    ];
    edge.buffered_bytes = 100;
    assert!(assert_admissible_parity(&mut edge, cfg, false).is_none());
    work_heap_push(&mut edge.work_heap, make_prune_dir_task(1, 0));
    edge.buffered_bytes = 150;
    edge.in_flight_reserved = 60;
    edge.flushing = true;
    assert_pop_some(
        assert_admissible_parity(&mut edge, cfg, false),
        true,
        1,
        0,
        0,
        true,
    );
    edge.buffered_bytes = 200;
    edge.in_flight_reserved = 0;
    assert!(assert_admissible_parity(&mut edge, cfg, false).is_none());
    edge.flushing = false;
    assert_pop_some(
        assert_admissible_parity(&mut edge, cfg, false),
        true,
        1,
        0,
        0,
        true,
    );
    edge.parked_waiters = 0;
    assert_pop_some(
        assert_admissible_parity(&mut edge, cfg, false),
        true,
        1,
        0,
        0,
        true,
    );
    edge.parked_waiters = 2;
    edge.frontier = vec![FrontierFrame {
        dir_id: 0,
        step_idx: 1,
    }];
    assert_pop_some(
        assert_admissible_parity(&mut edge, cfg, false),
        true,
        2,
        0,
        0,
        true,
    );
    edge.frontier = Vec::new();
    edge.buffered_bytes = 0;
    assert_pop_some(
        assert_admissible_parity(&mut edge, cfg, false),
        true,
        1,
        0,
        0,
        false,
    );
    edge.buffered_bytes = 100;
    assert!(assert_admissible_parity(&mut edge, cfg, false).is_none());
}

pub fn unwrap_walk_done(step: WalkFileStep) -> Result<FileHit, i32> {
    match step {
        WalkFileStep::Done { res } => res,
        WalkFileStep::Huge { fd, .. } => {
            os::close_quiet(fd);
            Err(os::EINVAL)
        }
    }
}

pub fn assert_par_step_matches_seq(
    dir: &os::DirFd,
    name: &str,
    shown_str: &str,
    args: &[String],
    trust_short: bool,
) -> Result<(FileHit, String), Malformed> {
    let opts = match argv_opts(args) {
        Ok(v) => v,
        Err(_) => {
            unreachable!();
        }
    };
    let engine = match Engine::new(&opts) {
        Ok(v) => v,
        Err(_) => {
            unreachable!();
        }
    };
    let shape = file_shape(&opts);
    let fcfg = WalkFileCfg {
        color: false,
        shape,
        early_64k: is_early_stream(&opts, shape),
        sink_mode: SinkMode::Buffer,
        expect_reg: false,
        trust_short: false,
        allow_mmap: false,
    };
    assert!(
        !opts.search_zip
            && !opts.null_data
            && !fcfg.early_64k
            && is_direct_human(&opts, fcfg.color, fcfg.shape)
    );
    let mut names = Vec::with_capacity(name.len() + 1);
    names.extend_from_slice(name.as_bytes());
    names.push(0);
    let mut shown_buf = Vec::with_capacity(shown_str.len());
    shown_buf.extend_from_slice(shown_str.as_bytes());
    let mut p_scratch = Vec::new();
    let mut p_out = Vec::new();
    let mut p_ctx = Ctx::new(0, 0);
    let mut p_log = FragmentLog::default();
    let p_res = unwrap_walk_done(par_walked_step(
        dir,
        &names,
        0,
        name.len(),
        &mut shown_buf,
        &opts,
        &engine,
        fcfg,
        trust_short,
        b"",
        &mut p_scratch,
        &mut p_out,
        &mut p_ctx,
        &mut p_log,
    ));
    let mut s_scratch = Vec::new();
    let mut s_out = Vec::new();
    let mut s_ctx = Ctx::new(0, 0);
    let mut s_log = FragmentLog::default();
    let s_res = unwrap_walk_done(search_walked_in_dir(
        dir,
        &names,
        0,
        name.len(),
        &shown_buf[..],
        &opts,
        &engine,
        fcfg,
        b"",
        &mut s_scratch,
        &mut s_out,
        &mut s_ctx,
        &mut s_log,
    ));
    match (p_res, s_res) {
        (Ok(ph), Ok(sh)) => {
            assert_eq!(ph.matched, sh.matched);
            assert_eq!(ph.matched_lines, sh.matched_lines);
            assert_eq!(ph.matches, sh.matches);
            assert_eq!(ph.searched, sh.searched);
            assert!(p_out[..] == s_out[..]);
            Ok((ph, to_str(&p_out)?))
        }
        _ => {
            unreachable!();
        }
    }
}

#[test]
fn par_walked_step_matches_search_walked_in_dir_on_all_binary_layouts() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_par_bin").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        // 1. NUL on line 1 (line_begin == 0): skipped outright even when needle sits on that line.
        sys::Fs::write(&path::join(&root, "line1.bin"), b"foo\x00bar\n").unwrap();
        // 2. Matching line ending inside the 3-byte BOM_PEEK: emits match + stopped-after-match notice.
        sys::Fs::write(&path::join(&root, "pre_hit.bin"), b"fo\n\x00bar\n").unwrap();
        // 3. Complete non-matching line before NUL, needle only after NUL.
        sys::Fs::write(&path::join(&root, "pre_miss.bin"), b"zzz\n\x00foo\n").unwrap();
        // 4. NUL in the first READ_BLOCK with no line inside BOM_PEEK: skipped outright without reopening.
        let mut mid = Vec::with_capacity(9200);
        mid.extend_from_slice(b"foo\n");
        for _i in 0..9000 {
            mid.push(b'x');
        }
        mid.push(0);
        sys::Fs::write(&path::join(&root, "mid.bin"), &mid).unwrap();
        // 5. NUL >= READ_BLOCK: streams 64 KiB block and reports match before NUL.
        let mut late = Vec::with_capacity(70100);
        late.extend_from_slice(b"foo\n");
        for _i in 0..70000 {
            late.push(b'x');
        }
        late.push(b'\n');
        late.push(0);
        sys::Fs::write(&path::join(&root, "late.bin"), &late).unwrap();
        let dir = os::DirFd::open_dir_bytes(root.as_bytes()).unwrap();

        let flags: [bool; 2] = [false, true];
        for fi in 0..2 {
            let ts = flags[fi];
            let (h1, o1) = assert_par_step_matches_seq(
                &dir,
                "line1.bin",
                "line1.bin",
                &["--no-line-number".to_string(), "foo".to_string()],
                ts,
            )
            .unwrap();
            assert!(!h1.matched && o1.is_empty());
            let (h2, o2) = assert_par_step_matches_seq(
                &dir,
                "pre_hit.bin",
                "pre_hit.bin",
                &["--no-line-number".to_string(), "fo".to_string()],
                ts,
            )
            .unwrap();
            assert!(h2.matched && o2.contains("fo") && o2.contains("binary"));
            let (h3, o3) = assert_par_step_matches_seq(
                &dir,
                "pre_miss.bin",
                "pre_miss.bin",
                &["--no-line-number".to_string(), "foo".to_string()],
                ts,
            )
            .unwrap();
            assert!(!h3.matched && o3.is_empty());
            let (h4, o4) = assert_par_step_matches_seq(
                &dir,
                "mid.bin",
                "mid.bin",
                &["--no-line-number".to_string(), "foo".to_string()],
                ts,
            )
            .unwrap();
            assert!(!h4.matched && o4.is_empty());
            let (h5, o5) = assert_par_step_matches_seq(
                &dir,
                "late.bin",
                "late.bin",
                &["--no-line-number".to_string(), "foo".to_string()],
                ts,
            )
            .unwrap();
            assert!(h5.matched && o5.contains("foo"));
            // `--binary` searches past NUL and reports `binary file matches`.
            let (hb1, ob1) = assert_par_step_matches_seq(
                &dir,
                "line1.bin",
                "line1.bin",
                &[
                    "--binary".to_string(),
                    "--no-line-number".to_string(),
                    "foo".to_string(),
                ],
                ts,
            )
            .unwrap();
            assert!(hb1.matched && ob1.contains("binary"));
            let (hb3, ob3) = assert_par_step_matches_seq(
                &dir,
                "pre_miss.bin",
                "pre_miss.bin",
                &[
                    "--binary".to_string(),
                    "--no-line-number".to_string(),
                    "foo".to_string(),
                ],
                ts,
            )
            .unwrap();
            assert!(hb3.matched && ob3.contains("binary"));
            // `-v` stays aligned with `search_walked_in_dir`.
            let _ = assert_par_step_matches_seq(
                &dir,
                "line1.bin",
                "line1.bin",
                &[
                    "-v".to_string(),
                    "--no-line-number".to_string(),
                    "foo".to_string(),
                ],
                ts,
            )
            .unwrap();
            let _ = assert_par_step_matches_seq(
                &dir,
                "pre_miss.bin",
                "pre_miss.bin",
                &[
                    "-v".to_string(),
                    "--no-line-number".to_string(),
                    "foo".to_string(),
                ],
                ts,
            )
            .unwrap();
        }
    };
}

pub fn run_stream_huge_zero(
    carry_bytes: &[u8],
    args: &[String],
    sub_batch_cap: usize,
    cancel_before: bool,
) -> Result<(bool, usize, String, String), Failure> {
    let opts = argv_opts(args)?;
    let engine = Engine::new(&opts)?;
    let run = SortedRun {
        shown_prefix: Vec::new(),
        glob_prefix: Vec::new(),
        opts: &opts,
        engine: &engine,
    };
    let cfg = WalkRunCfg {
        color: false,
        sink_mode: SinkMode::Buffer,
        caps: ReorderCaps {
            soft_cap: 65536,
            hard_cap: 131072,
            flush_bytes: 65536,
        },
        sub_batch_cap,
        unit_reserve: 64,
        max_free_bufs: 1,
    };
    let mut slot = new_dir_slot(0, 0, 0, ROOT_DFS_HI);
    slot.listed = true;
    slot.plan = vec![PlanStep::Files { batch_idx: 0 }];
    slot.batches = vec![None];
    slot.batch_done = vec![false];
    let init_st = WalkState {
        dirs: vec![slot],
        dig_bank: walker::DigBank::new(),
        work_heap: Vec::new(),
        frontier: vec![FrontierFrame {
            dir_id: 0,
            step_idx: 0,
        }],
        coalesce_out: Vec::new(),
        spare_out: Vec::new(),
        free_bufs: Vec::new(),
        coalesce_err: Vec::new(),
        in_flight_reserved: 64,
        pending_units: 1,
        buffered_bytes: 0,
        active_flush_bytes: 0,
        peak_buffered_bytes: 0,
        parked_waiters: 0,
        flushing: false,
        printed_any: false,
        totals: Totals::default(),
        matched: false,
        had_error: false,
        epipe: false,
        write_errno: 0,
        flushes_done: 0,
        heap_scan_queue: Vec::new(),
    };
    let fd = os::open("/dev/null", os::O_RDONLY, 0)?;
    let pool = SortedPool {
        mutex: sync::Mutex::new(init_st),
        wake: sync::Channel::unbounded(),
        captured: sync::Mutex::new(Vec::new()),
        cfg,
    };
    let mut scratch = Vec::new();
    scratch.extend_from_slice(carry_bytes);
    let mut w = SortedWorker {
        list: SortedListBufs {
            dent: Vec::new(),
            names: Vec::new(),
            spans: Vec::new(),
        },
        scratch,
        ctx: Ctx::new(0, 0),
        log: FragmentLog::default(),
    };
    let mut out = Vec::new();
    let mut prog = SortedStreamProg {
        first_seen: false,
        starts_sep: false,
    };
    let mut matched = false;
    let mut out_len: usize = 0;
    let mut out_s = String::new();
    let mut err_code: i32 = 0;
    {
        let tok = tasks::scope_token();
        if cancel_before {
            tok.cancel();
        }
        let res = match (|| -> Result<Result<FileHit, i32>, SearchError> {
            Ok(Ok(stream_walked_huge_sorted(
                b"zero",
                SortedHugeJob {
                    fd,
                    size: 0,
                    dir_id: 0,
                    batch_idx: 0,
                },
                &run,
                &pool,
                tok,
                &mut w,
                &mut out,
                &mut prog,
                false,
            )?))
        })() {
            Ok(v) => v,
            Err(SearchError::Errno(os::Errno { code })) => Err(code),
            Err(SearchError::NotFound(NotFound)) => Err(os::EINVAL),
        };
        match &res {
            Ok(hit) => {
                matched = hit.matched;
                out_len = out.len();
                out_s = from_utf8_lossy(&out[..]);
            }
            Err(code) => {
                err_code = *code;
            }
        }
    };
    let SortedPool {
        mutex: wm,
        wake: wc,
        captured: cap,
        cfg: _c,
    } = pool;
    wc.close();
    let _ = wc.into_vec();
    let mut cap_bytes = cap.into_inner();
    let mut final_st = wm.into_inner();
    drain_frontier_into_coalesce(&mut final_st, &opts, usize::MAX, cfg.max_free_bufs);
    for msg in &final_st.coalesce_err {
        sys::Stdio::eprintln(msg);
    }
    cap_bytes.extend_from_slice(&final_st.coalesce_out[..]);
    let pub_s = from_utf8_lossy(&cap_bytes[..]);
    assert_eq!(err_code, 0);
    Ok((matched, out_len, out_s, pub_s))
}

pub fn par_spawn_fifo_writer(
    root: &str,
    fifo_name: &str,
    src_name: &str,
) -> Result<(), sys::IoError> {
    let fifo = path::join(root, fifo_name);
    let src = path::join(root, src_name);
    let mut mk = sys::command("/usr/bin/env");
    sys::arg(&mut mk, "sh");
    sys::arg(&mut mk, "-c");
    sys::arg(
        &mut mk,
        &format!("mkfifo '{fifo}' && ( ( cat '{src}' > '{fifo}' ) </dev/null >/dev/null 2>&1 & )"),
    );
    let out = sys::Process::run_status(&mk)?;
    assert!(matches!(out.status, sys::Exit::Code { code: 0 }));
    Ok(())
}

pub fn run_try_inline_batch_once(
    root: &str,
    fifo_name: &str,
    reg_name: &str,
    kinds: &[sys::FileKind],
    args: &[String],
    sub_batch_cap: usize,
) -> Result<InlineBatch, Failure> {
    let opts = argv_opts(args)?;
    let engine = Engine::new(&opts)?;
    let root_dir = os::DirFd::open_dir_bytes(root.as_bytes())?;

    let (names, spans) =
        make_files_reopen_batch(&[fifo_name.to_string(), reg_name.to_string()], kinds);
    let fb = FileBatch {
        names,
        spans,
        order_pos: 0,
    };
    let init_st = WalkState {
        dirs: Vec::new(),
        dig_bank: walker::DigBank::new(),
        work_heap: Vec::new(),
        frontier: Vec::new(),
        coalesce_out: Vec::new(),
        spare_out: Vec::new(),
        free_bufs: Vec::new(),
        coalesce_err: Vec::new(),
        buffered_bytes: 0,
        in_flight_reserved: 0,
        active_flush_bytes: 0,
        peak_buffered_bytes: 0,
        pending_units: 0,
        parked_waiters: 0,
        flushing: false,
        printed_any: false,
        totals: Totals::default(),
        matched: false,
        had_error: false,
        epipe: false,
        write_errno: 0,
        flushes_done: 0,
        heap_scan_queue: Vec::new(),
    };
    let cfg = WalkRunCfg {
        color: false,
        sink_mode: SinkMode::Buffer,
        caps: ReorderCaps {
            soft_cap: 65536,
            hard_cap: 131072,
            flush_bytes: 65536,
        },
        sub_batch_cap,
        unit_reserve: 64,
        max_free_bufs: 1,
    };
    let run = SortedRun {
        shown_prefix: Vec::new(),
        glob_prefix: Vec::new(),
        opts: &opts,
        engine: &engine,
    };
    let pool = SortedPool {
        mutex: sync::Mutex::new(init_st),
        wake: sync::Channel::unbounded(),
        captured: sync::Mutex::new(Vec::new()),
        cfg,
    };
    let mut worker = SortedWorker {
        list: SortedListBufs {
            dent: Vec::new(),
            names: Vec::new(),
            spans: Vec::new(),
        },
        scratch: Vec::new(),
        ctx: Ctx::new(0, 0),
        log: FragmentLog::default(),
    };
    let result;
    {
        let tok = tasks::scope_token();
        result = try_inline_batch(
            &root_dir,
            b"",
            &fb,
            Vec::new(),
            &run,
            &pool,
            tok,
            &mut worker,
        );
    };
    let SortedPool {
        mutex: wm,
        wake: wc,
        captured: cap,
        cfg: _c,
    } = pool;
    wc.close();
    let _ = wc.into_vec();
    let _ = wm.into_inner();
    let _ = cap.into_inner();
    Ok(result)
}

#[test]
fn par_walked_step_inlines_load_hugebom_for_a_utf_16le_bom_regular_file() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_par_hugebom").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let mut raw = Vec::with_capacity(620_000);
        raw.push(0xFF);
        raw.push(0xFE);
        let mut i: usize = 0;
        while i < 300_000 {
            raw.push(b'x');
            raw.push(0);
            if i % 63 == 62 {
                raw.push(b'\n');
                raw.push(0);
            }
            i += 1;
        }
        raw.push(b'\n');
        raw.push(0);
        raw.extend_from_slice(b"f\x00o\x00o\x00\n\x00");
        sys::Fs::write(&path::join(&root, "bom16.txt"), &raw).unwrap();
        let dir = os::DirFd::open_dir_bytes(root.as_bytes()).unwrap();

        let flags: [bool; 2] = [false, true];
        for fi in 0..2 {
            let ts = flags[fi];
            let (hit, out) = assert_par_step_matches_seq(
                &dir,
                "bom16.txt",
                "bom16.txt",
                &["--no-line-number".to_string(), "foo".to_string()],
                ts,
            )
            .unwrap();
            assert!(hit.matched && out.contains("foo"));
        }
    };
}

#[test]
fn stream_walked_huge_sorted_handles_size_0_pre_read_raw_prefixes_with_binary_and_encoding_parity()
{
    if os::windows() || os::target_os() == 3 {
        return;
    }
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let (m1, l1, o1, _p1) = run_stream_huge_zero(
            b"foo\x00bar\n",
            &["--no-line-number".to_string(), "foo".to_string()],
            1_048_576,
            false,
        )
        .unwrap();
        assert!(!m1 && l1 == 0 && o1.is_empty());
        let (m2, _l2, o2, _p2) = run_stream_huge_zero(
            b"fo\n\x00bar\n",
            &["--no-line-number".to_string(), "fo".to_string()],
            1_048_576,
            false,
        )
        .unwrap();
        assert!(m2 && o2.contains("fo") && o2.contains("binary") && !o2.contains("bar"));
        let u16_foo: &[u8] = &[0xFF, 0xFE, 0x66, 0, 0x6F, 0, 0x6F, 0, 0x0A, 0];
        let (m3, _l3, o3, _p3) = run_stream_huge_zero(
            u16_foo,
            &["--no-line-number".to_string(), "foo".to_string()],
            1_048_576,
            false,
        )
        .unwrap();
        assert!(m3 && o3.contains("foo"));
        let u16_multi: &[u8] = &[
            0xFF, 0xFE, 0x66, 0, 0x6F, 0, 0x6F, 0, 0x0A, 0, 0x62, 0, 0x61, 0, 0x72, 0, 0x0A, 0,
        ];
        let (m4, _l4, o4, _p4) = run_stream_huge_zero(
            u16_multi,
            &[
                "-U".to_string(),
                "--no-line-number".to_string(),
                "foo\nbar".to_string(),
            ],
            1_048_576,
            false,
        )
        .unwrap();
        assert!(m4 && o4.contains("foo") && o4.contains("bar"));
    };
}

#[test]
fn try_inline_batch_and_search_sorted_batch_never_close_and_requeue_size_0_fifos() {
    if os::windows() || os::target_os() == 3 {
        return;
    }
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_fifo_sorted").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let mut fifo_data = Vec::with_capacity(85_000);
        let mut i: usize = 0;
        while i < 80_000 {
            fifo_data.push(b'x');
            if i % 63 == 62 {
                fifo_data.push(b'\n');
            }
            i += 1;
        }
        fifo_data.extend_from_slice(b"\nneedle\ntail\n");
        sys::Fs::write(&path::join(&root, "a.src"), &fifo_data).unwrap();
        sys::Fs::write(&path::join(&root, "z.txt"), "after\n".as_bytes()).unwrap();
        par_spawn_fifo_writer(&root, "a.fifo", "a.src").unwrap();
        let res_opt = run_try_inline_batch_once(
            &root,
            "a.fifo",
            "z.txt",
            &[sys::FileKind::Other, sys::FileKind::File],
            &["--no-line-number".to_string(), "needle|after".to_string()],
            1,
        )
        .unwrap();
        match res_opt {
            InlineBatch::Partial { res, next_idx } => {
                assert_eq!(next_idx, 1);
                assert!(res.matched);
                let out_s = from_utf8_lossy(&res.out[..]);
                assert!(out_s.contains("needle") && !out_s.contains("after"));
            }
            InlineBatch::Done { .. } => {
                unreachable!();
            }
            InlineBatch::Bail => {
                unreachable!();
            }
        }
        par_spawn_fifo_writer(&root, "a2.fifo", "a.src").unwrap();
        let res2 = run_try_inline_batch_once(
            &root,
            "a2.fifo",
            "z.txt",
            &[sys::FileKind::Other, sys::FileKind::File],
            &["--no-line-number".to_string(), "needle|after".to_string()],
            1_048_576,
        )
        .unwrap();
        match res2 {
            InlineBatch::Done { res } => {
                assert!(res.matched);
                let out_s2 = from_utf8_lossy(&res.out[..]);
                assert!(out_s2.contains("needle") && out_s2.contains("after"));
            }
            InlineBatch::Bail => {
                unreachable!();
            }
            InlineBatch::Partial { .. } => {
                unreachable!();
            }
        }
        // search_sorted_batch: regular file at i=0, then a size == 0 FIFO at i=1 > start_i.
        let mut fifo2 = Vec::with_capacity(85_000);
        let mut j: usize = 0;
        while j < 80_000 {
            fifo2.push(b'y');
            if j % 63 == 62 {
                fifo2.push(b'\n');
            }
            j += 1;
        }
        fifo2.extend_from_slice(b"\nneedle\n");
        sys::Fs::write(&path::join(&root, "b.src"), &fifo2).unwrap();
        sys::Fs::write(&path::join(&root, "a.txt"), "before\n".as_bytes()).unwrap();
        par_spawn_fifo_writer(&root, "b.fifo", "b.src").unwrap();
        let (m, had_err, rem, out) = run_sorted_files_once(
            &root,
            "",
            &["a.txt".to_string(), "b.fifo".to_string()],
            &[sys::FileKind::File, sys::FileKind::Other],
            &[
                "--no-line-number".to_string(),
                "before|needle".to_string(),
                "--sort=path".to_string(),
            ],
        )
        .unwrap();
        assert!(m && !had_err && rem == 0 && out.contains("before") && out.contains("needle"));
    };
}

pub fn bom_fifo_source(needle: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity(85_000);
    raw.push(0xEF);
    raw.push(0xBB);
    raw.push(0xBF);
    let mut i: usize = 0;
    while i < 80_000 {
        raw.push(b'x');
        if i % 63 == 62 {
            raw.push(b'\n');
        }
        i += 1;
    }
    raw.extend_from_slice(b"\n");
    raw.extend_from_slice(needle);
    raw.extend_from_slice(b"\n");
    raw
}

#[test]
fn par_walked_step_and_try_inline_batch_keep_one_shot_utf_8_bom_fifos_inline() {
    if os::windows() || os::target_os() == 3 {
        return;
    }
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_bom_fifo").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        sys::Fs::write(&path::join(&root, "c.src"), &bom_fifo_source(b"bom_needle")).unwrap();
        par_spawn_fifo_writer(&root, "c.fifo", "c.src").unwrap();
        let opts = argv_opts(&["--no-line-number".to_string(), "bom_needle".to_string()]).unwrap();
        let engine = Engine::new(&opts).unwrap();
        let shape = file_shape(&opts);
        let fcfg = WalkFileCfg {
            color: false,
            shape,
            early_64k: is_early_stream(&opts, shape),
            sink_mode: SinkMode::Buffer,
            expect_reg: false,
            trust_short: false,
            allow_mmap: false,
        };
        let dir = os::DirFd::open_dir_bytes(root.as_bytes()).unwrap();

        let nm = "c.fifo".to_string();
        let mut names = Vec::with_capacity(nm.len() + 1);
        names.extend_from_slice(nm.as_bytes());
        names.push(0);
        let mut shown_buf = Vec::with_capacity(nm.len());
        shown_buf.extend_from_slice(nm.as_bytes());
        let mut scratch = Vec::new();
        let mut out = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        let mut log = FragmentLog::default();
        let mut nr = false;
        let step = par_walked_step_in(
            &dir,
            &names,
            0,
            nm.len(),
            &mut shown_buf,
            &opts,
            &engine,
            fcfg,
            true,
            b"",
            &mut scratch,
            &mut out,
            &mut ctx,
            &mut log,
            &mut nr,
        );
        let res = unwrap_walk_done(step);
        assert!(nr);
        match &res {
            Ok(hit) => {
                assert!(hit.matched);
            }
            Err(_) => {
                unreachable!();
            }
        }
        let out_s = from_utf8_lossy(&out[..]);
        assert!(out_s.contains("bom_needle"));
        sys::Fs::write(&path::join(&root, "d.src"), &bom_fifo_source(b"bom_needle")).unwrap();
        sys::Fs::write(&path::join(&root, "z.txt"), "after\n".as_bytes()).unwrap();
        par_spawn_fifo_writer(&root, "d.fifo", "d.src").unwrap();
        let res_opt = run_try_inline_batch_once(
            &root,
            "d.fifo",
            "z.txt",
            &[sys::FileKind::File, sys::FileKind::File],
            &[
                "--no-line-number".to_string(),
                "bom_needle|after".to_string(),
            ],
            1,
        )
        .unwrap();
        match res_opt {
            InlineBatch::Partial { res, next_idx } => {
                assert_eq!(next_idx, 1);
                assert!(res.matched);
                let out_s2 = from_utf8_lossy(&res.out[..]);
                assert!(out_s2.contains("bom_needle") && !out_s2.contains("after"));
            }
            InlineBatch::Done { .. } => {
                unreachable!();
            }
            InlineBatch::Bail => {
                unreachable!();
            }
        }
        sys::Fs::write(&path::join(&root, "e.src"), &bom_fifo_source(b"bom_needle")).unwrap();
        sys::Fs::write(&path::join(&root, "z.txt"), "after\n".as_bytes()).unwrap();
        par_spawn_fifo_writer(&root, "e.fifo", "e.src").unwrap();
        let res_nd = run_try_inline_batch_once(
            &root,
            "e.fifo",
            "z.txt",
            &[sys::FileKind::File, sys::FileKind::File],
            &[
                "--no-line-number".to_string(),
                "--stats".to_string(),
                "bom_needle|after".to_string(),
            ],
            1,
        )
        .unwrap();
        match res_nd {
            InlineBatch::Bail => {}
            InlineBatch::Done { .. } => {
                unreachable!();
            }
            InlineBatch::Partial { .. } => {
                unreachable!();
            }
        }
        let eopts = argv_opts(&[
            "--no-line-number".to_string(),
            "--stats".to_string(),
            "bom_needle".to_string(),
        ])
        .unwrap();
        let eengine = Engine::new(&eopts).unwrap();
        let eshape = file_shape(&eopts);
        let efcfg = WalkFileCfg {
            color: false,
            shape: eshape,
            early_64k: is_early_stream(&eopts, eshape),
            sink_mode: SinkMode::Buffer,
            expect_reg: false,
            trust_short: false,
            allow_mmap: false,
        };
        let enm = "e.fifo".to_string();
        let mut enames = Vec::with_capacity(enm.len() + 1);
        enames.extend_from_slice(enm.as_bytes());
        enames.push(0);
        let mut eshown_buf = Vec::with_capacity(enm.len());
        eshown_buf.extend_from_slice(enm.as_bytes());
        let mut escratch = Vec::new();
        let mut eout = Vec::new();
        let mut ectx = Ctx::new(0, 0);
        let mut elog = FragmentLog::default();
        let mut enr = false;
        let estep = par_walked_step_in(
            &dir,
            &enames,
            0,
            enm.len(),
            &mut eshown_buf,
            &eopts,
            &eengine,
            efcfg,
            true,
            b"",
            &mut escratch,
            &mut eout,
            &mut ectx,
            &mut elog,
            &mut enr,
        );
        let eres = unwrap_walk_done(estep);
        assert!(enr);
        match &eres {
            Ok(hit) => {
                assert!(hit.matched);
            }
            Err(_) => {
                unreachable!();
            }
        }
        let eout_s = from_utf8_lossy(&eout[..]);
        assert!(eout_s.contains("bom_needle"));
    };
}

#[test]
fn try_inline_batch_preserves_utf_16le_prefix_and_splits_huge_regular_file_into_queued_tail() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_inline_tail").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let mut raw = Vec::with_capacity(640_000);
        raw.push(0xFF);
        raw.push(0xFE);
        let mut i: usize = 0;
        while i < 310_000 {
            raw.push(b'a');
            raw.push(0);
            if i % 63 == 62 {
                raw.push(b'\n');
                raw.push(0);
            }
            i += 1;
        }
        raw.push(b'\n');
        raw.push(0);
        sys::Fs::write(&path::join(&root, "a_u16.txt"), &raw).unwrap();
        let mut huge = Vec::with_capacity(320_000);
        let mut h: usize = 0;
        while h < 26_000 {
            huge.extend_from_slice(b"huge_needle\n");
            h += 1;
        }
        sys::Fs::write(&path::join(&root, "b_huge.txt"), &huge).unwrap();
        let ib0 = run_try_inline_batch_once(
            &root,
            "a_u16.txt",
            "b_huge.txt",
            &[sys::FileKind::File, sys::FileKind::File],
            &["--no-line-number".to_string(), "huge_needle".to_string()],
            1_048_576,
        )
        .unwrap();
        match ib0 {
            InlineBatch::Partial { res, next_idx } => {
                assert_eq!(next_idx, 1);
                assert!(!res.matched);
                assert_eq!(res.out.len(), 0);
            }
            InlineBatch::Done { .. } => {
                unreachable!();
            }
            InlineBatch::Bail => {
                unreachable!();
            }
        }
        let mut hit = Vec::with_capacity(640_016);
        hit.push(0xFF);
        hit.push(0xFE);
        let mut j: usize = 0;
        while j < 310_000 {
            hit.push(b'a');
            hit.push(0);
            if j % 63 == 62 {
                hit.push(b'\n');
                hit.push(0);
            }
            j += 1;
        }
        hit.push(b'\n');
        hit.push(0);
        hit.extend_from_slice(b"b\x00o\x00m\x00_\x00h\x00i\x00t\x00\n\x00");
        sys::Fs::write(&path::join(&root, "a_u16.txt"), &hit).unwrap();
        let ib1 = run_try_inline_batch_once(
            &root,
            "a_u16.txt",
            "b_huge.txt",
            &[sys::FileKind::File, sys::FileKind::File],
            &[
                "--no-line-number".to_string(),
                "bom_hit|huge_needle".to_string(),
            ],
            1_048_576,
        )
        .unwrap();
        match ib1 {
            InlineBatch::Partial { res, next_idx } => {
                assert_eq!(next_idx, 1);
                assert!(res.matched);
                let out_s = from_utf8_lossy(&res.out[..]);
                assert!(out_s.contains("bom_hit") && !out_s.contains("huge_needle"));
            }
            InlineBatch::Done { .. } => {
                unreachable!();
            }
            InlineBatch::Bail => {
                unreachable!();
            }
        }
        let mut split_subs: Vec<PendingChildDir> = Vec::new();
        split_subs.push(PendingChildDir {
            rel: Vec::new(),
            path_cstr: Vec::new(),
            rel_off: 0,
            order_pos: 0,
        });
        split_subs.push(PendingChildDir {
            rel: Vec::new(),
            path_cstr: Vec::new(),
            rel_off: 0,
            order_pos: 2,
        });
        let mut b0_names = Vec::new();
        b0_names.extend_from_slice(b"aa");
        b0_names.push(0);
        b0_names.extend_from_slice(b"bb");
        b0_names.push(0);
        b0_names.extend_from_slice(b"cc");
        b0_names.push(0);
        let s0 = walker::RawDirItem {
            off: 0,
            len: 2,
            kind: sys::FileKind::File,
            ino: 0,
            meta: walker::BulkMeta::default(),
        };
        let s1 = walker::RawDirItem {
            off: 3,
            len: 2,
            kind: sys::FileKind::File,
            ino: 0,
            meta: walker::BulkMeta::default(),
        };
        let s2 = walker::RawDirItem {
            off: 6,
            len: 2,
            kind: sys::FileKind::File,
            ino: 0,
            meta: walker::BulkMeta::default(),
        };
        let b0_spans: Vec<walker::RawDirItem> = vec![s0, s1, s2];
        let mut split_batches: Vec<FileBatch> = Vec::new();
        split_batches.push(FileBatch {
            names: b0_names,
            spans: b0_spans,
            order_pos: 1,
        });
        split_batches.push(FileBatch {
            names: Vec::new(),
            spans: Vec::new(),
            order_pos: 3,
        });
        let (new_batches, new_steps) =
            split_inline_batch_head(&mut split_subs, split_batches, 4, 1);
        assert_eq!(new_steps, 5);
        assert_eq!(new_batches.len(), 3);
        assert_eq!(new_batches[0].order_pos, 1);
        assert_eq!(new_batches[0].spans.len(), 0);
        assert_eq!(new_batches[1].order_pos, 2);
        assert_eq!(new_batches[1].spans.len(), 2);
        assert!(new_batches[1].spans[0].off == 3 && new_batches[1].spans[0].len == 2);
        assert!(new_batches[1].spans[1].off == 6 && new_batches[1].spans[1].len == 2);
        assert!(&new_batches[1].names[..] == b"aa\x00bb\x00cc\x00");
        assert_eq!(new_batches[2].order_pos, 4);
        assert_eq!(split_subs[0].order_pos, 0);
        assert_eq!(split_subs[1].order_pos, 3);
    };
}

#[test]
fn stream_walked_huge_sorted_flushes_bounded_chunks_and_stops_on_cancellation_for_size_0() {
    if os::windows() || os::target_os() == 3 {
        return;
    }
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let (mf, lf, of, pf) = run_stream_huge_zero(
            b"alpha\nbeta\n",
            &["--no-line-number".to_string(), "alpha|beta".to_string()],
            8,
            false,
        )
        .unwrap();
        assert!(mf && lf == 0 && of.is_empty() && pf.contains("alpha") && pf.contains("beta"));
        let (mc, lc, oc, pc) = run_stream_huge_zero(
            b"alpha\n",
            &["--no-line-number".to_string(), "alpha".to_string()],
            1_048_576,
            true,
        )
        .unwrap();
        assert!(!mc && lc == 0 && oc.is_empty() && pc.is_empty());
        let (mh, lh, oh, ph) = run_stream_huge_zero(
            b"foo\n\x00bar\n",
            &["--no-line-number".to_string(), "foo".to_string()],
            1_048_576,
            true,
        )
        .unwrap();
        assert!(!mh && lh == 0 && oh.is_empty() && ph.is_empty());
        let (mb, lb, ob, pb) = run_stream_huge_zero(
            b"foo\n\x00bar\n",
            &[
                "--no-line-number".to_string(),
                "--binary".to_string(),
                "foo".to_string(),
            ],
            1_048_576,
            true,
        )
        .unwrap();
        assert!(!mb && lb == 0 && ob.is_empty() && pb.is_empty());
        let (mu, lu, ou, pu) = run_stream_huge_zero(
            b"alpha\n",
            &[
                "--no-line-number".to_string(),
                "-U".to_string(),
                "alpha".to_string(),
            ],
            1_048_576,
            true,
        )
        .unwrap();
        assert!(!mu && lu == 0 && ou.is_empty() && pu.is_empty());
        let root = os::temp_dir("/tmp", "b2_hgrep_stream_nul").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let nul_path = path::join(&root, "nul.bin");
        let mut nraw = Vec::with_capacity(145_600);
        nraw.extend_from_slice(b"\nneedle\n");
        let mut xni: usize = 0;
        while xni < 65_500 {
            nraw.push(b'x');
            xni += 1;
        }
        nraw.push(0);
        nraw.extend_from_slice(b"tail\n");
        let mut yni: usize = 0;
        while yni < 80_000 {
            nraw.push(b'y');
            yni += 1;
        }
        sys::Fs::write(&nul_path, &nraw).unwrap();
        let nopts = argv_opts(&["--no-line-number".to_string(), "needle".to_string()]).unwrap();
        let nengine = Engine::new(&nopts).unwrap();
        let nrun = SortedRun {
            shown_prefix: Vec::new(),
            glob_prefix: Vec::new(),
            opts: &nopts,
            engine: &nengine,
        };
        let ncfg = WalkRunCfg {
            color: false,
            sink_mode: SinkMode::Buffer,
            caps: ReorderCaps {
                soft_cap: 65536,
                hard_cap: 131072,
                flush_bytes: 65536,
            },
            sub_batch_cap: 1_048_576,
            unit_reserve: 64,
            max_free_bufs: 1,
        };
        let mut nslot = new_dir_slot(0, 0, 0, ROOT_DFS_HI);
        nslot.listed = true;
        nslot.plan = vec![PlanStep::Files { batch_idx: 0 }];
        nslot.batches = vec![None];
        nslot.batch_done = vec![false];
        let ninit_st = WalkState {
            dirs: vec![nslot],
            dig_bank: walker::DigBank::new(),
            work_heap: Vec::new(),
            frontier: vec![FrontierFrame {
                dir_id: 0,
                step_idx: 0,
            }],
            coalesce_out: Vec::new(),
            spare_out: Vec::new(),
            free_bufs: Vec::new(),
            coalesce_err: Vec::new(),
            in_flight_reserved: 64,
            pending_units: 1,
            buffered_bytes: 0,
            active_flush_bytes: 0,
            peak_buffered_bytes: 0,
            parked_waiters: 0,
            flushing: false,
            printed_any: false,
            totals: Totals::default(),
            matched: false,
            had_error: false,
            epipe: false,
            write_errno: 0,
            flushes_done: 0,
            heap_scan_queue: Vec::new(),
        };
        let nfd = os::open(&nul_path, os::O_RDONLY, 0).unwrap();
        let npool = SortedPool {
            mutex: sync::Mutex::new(ninit_st),
            wake: sync::Channel::unbounded(),
            captured: sync::Mutex::new(Vec::new()),
            cfg: ncfg,
        };
        let mut nscratch = Vec::with_capacity(262_144);
        let mut ali: usize = 0;
        while ali < 1086 {
            let mut aci: usize = 0;
            while aci < 63 {
                nscratch.push(b'a');
                aci += 1;
            }
            nscratch.push(b'\n');
            ali += 1;
        }
        let mut aei: usize = 0;
        while aei < 28 {
            nscratch.push(b'a');
            aei += 1;
        }
        nscratch.push(b'\n');
        nscratch.extend_from_slice(b"xxx");
        let mut nw = SortedWorker {
            list: SortedListBufs {
                dent: Vec::new(),
                names: Vec::new(),
                spans: Vec::new(),
            },
            scratch: nscratch,
            ctx: Ctx::new(0, 0),
            log: FragmentLog::default(),
        };
        let mut nout = Vec::new();
        let mut nprog = SortedStreamProg {
            first_seen: false,
            starts_sep: false,
        };
        let mut nmatched = false;
        let mut nout_len: usize = 0;
        let mut nout_s = String::new();
        let mut nerr_code: i32 = 0;
        let npub_s: String;
        {
            let tok = tasks::scope_token();
            let res = match (|| -> Result<Result<FileHit, i32>, SearchError> {
                Ok(Ok(stream_walked_huge_sorted(
                    b"zero",
                    SortedHugeJob {
                        fd: nfd,
                        size: 0,
                        dir_id: 0,
                        batch_idx: 0,
                    },
                    &nrun,
                    &npool,
                    tok,
                    &mut nw,
                    &mut nout,
                    &mut nprog,
                    false,
                )?))
            })() {
                Ok(v) => v,
                Err(SearchError::Errno(os::Errno { code })) => Err(code),
                Err(SearchError::NotFound(NotFound)) => Err(os::EINVAL),
            };
            match &res {
                Ok(hit) => {
                    nmatched = hit.matched;
                    nout_len = nout.len();
                    nout_s = from_utf8_lossy(&nout[..]);
                }
                Err(code) => {
                    nerr_code = *code;
                }
            }
        };
        let SortedPool {
            mutex: nwm,
            wake: nwc,
            captured: ncap,
            cfg: _nc,
        } = npool;
        nwc.close();
        let _ = nwc.into_vec();
        let mut ncap_bytes = ncap.into_inner();
        let mut nfinal_st = nwm.into_inner();
        drain_frontier_into_coalesce(&mut nfinal_st, &nopts, usize::MAX, ncfg.max_free_bufs);
        for msg in &nfinal_st.coalesce_err {
            sys::Stdio::eprintln(msg);
        }
        ncap_bytes.extend_from_slice(&nfinal_st.coalesce_out[..]);
        npub_s = from_utf8_lossy(&ncap_bytes[..]);
        assert_eq!(nerr_code, 0);
        assert!(!nmatched && nout_len == 0 && nout_s.is_empty() && npub_s.is_empty());
        let cap_path = path::join(&root, "cap.bin");
        let mut craw = Vec::with_capacity(100_000);
        let mut cri: usize = 0;
        while cri < 100_000 {
            craw.push(b'z');
            cri += 1;
        }
        sys::Fs::write(&cap_path, &craw).unwrap();
        let cfd = os::open(&cap_path, os::O_RDONLY, 0).unwrap();

        let mut cbuf = Vec::with_capacity(262_144);
        cbuf.extend_from_slice(b"xxx");
        let cgot = read_stream_step(&cfd, &mut cbuf, READ_BLOCK).unwrap();
        assert!(cgot > 0 && cgot <= READ_BLOCK && cbuf.len() == 3 + cgot);
    };
}

/// The name of a worker's phase in the diagram.
fn phase_name(p: WorkerPhase) -> String {
    let shown = format!("{p:?}");
    shown.split(' ').next().unwrap_or_default().to_string()
}

#[test]
fn bgrep_par_protocol_exhaustive_unfolded_bfs_safety_deadlock_freedom_ltl_liveness_genuine_walkstate_sut_refinement_and_statechart_proof()
 {
    let par = BgrepParSpec {
        sort_mode: None,
        fault: ParFault::None,
        allow_epipe: false,
    };
    let found = verify::explore(&par);
    assert_eq!(found.broken, None);
    assert!(found.states.len() >= 200 && found.edges() >= 400 && found.depth >= 10);

    verify::liveness(&par, &found);

    let folded = verify::explore_folded(&par);
    assert_eq!(folded.broken, None);
    assert!(folded.folded > 0);

    let sorted_spec = BgrepParSpec {
        sort_mode: Some(true),
        ..par
    };
    let sorted_found = verify::explore(&sorted_spec);
    assert_eq!(sorted_found.broken, None);

    // Genuine refinement proof against the real production `WalkState` (`walk/reorder_sink.rs`).
    let sink_found = verify::explore(&ReorderSinkSpec {});
    assert_eq!(sink_found.broken, None);
    assert!(sink_found.states.len() >= 80 && sink_found.edges() >= 150);
    let mut sut = ReorderSinkSut::fresh();
    verify::refine(&sink_found, &mut sut);

    let phase = |s: ParState| phase_name(s.w0);
    let chart = verify::statechart("bgrep_par_sorted", &sorted_found, phase, "Exited");
    assert!(chart.contains("%% verdict: PROVED bgrep_par_sorted"));
    assert!(chart.contains("[*] --> Idle\n"));
    assert!(chart.contains("Exited --> [*]"));
}

#[test]
fn bgrep_par_fail_first_mutation_gate_all_6_protocol_mutants_flush_0_sort_none_errors_sort_none_pipe_flood_hard_cap_frontier_gate_fd_across_wait_lost_wake_are_caught()
 {
    use verify::FailureKind::{Custom, Deadlock};
    let breaks = |sorted, fault, op, kind| {
        let spec = BgrepParSpec {
            sort_mode: Some(sorted),
            fault,
            allow_epipe: false,
        };
        let broken = verify::explore(&spec).broken;
        assert_eq!(broken, Some(verify::FailureId { op, kind }));
    };
    breaks(true, ParFault::FlushBytesZero, "state", Deadlock);
    let errors = Custom("exit_code_2");
    breaks(false, ParFault::SortNoneDropWalkErrors, "errors", errors);
    let memory = Custom("hard_memory_bound");
    breaks(false, ParFault::SortNoneUnboundedPipe, "reorder", memory);
    breaks(
        true,
        ParFault::GateExactFrontierOnHardCap,
        "state",
        Deadlock,
    );
    breaks(true, ParFault::HoldFdAcrossReorderWait, "state", Deadlock);
    let wake = Custom("no_lost_wake");
    breaks(true, ParFault::DropWakeTokenOnSteal, "wake", wake);
}

/// Blood's runner gives this test the seeds 0 to 7.
#[test]
fn bgrep_par_seeded_schedule_campaign_preserves_safety_and_dfs_order_on_every_seed() {
    let spec = BgrepParSpec {
        sort_mode: None,
        fault: ParFault::None,
        allow_epipe: false,
    };
    let trials = 16;
    for seed in 0..8usize {
        verify::campaign(&spec, seed.wrapping_mul(trials).wrapping_add(1), trials, 24);
    }
}

#[test]
fn bgrep_par_epipe_cancellation_under_sort_path_exhaustive_bfs_deadlock_freedom_ltl_liveness_and_fail_first_mutant()
 {
    let epipe = BgrepParSpec {
        sort_mode: Some(true),
        fault: ParFault::None,
        allow_epipe: true,
    };
    let found = verify::explore(&epipe);
    assert_eq!(found.broken, None);
    assert!(found.states.len() >= 200 && found.edges() >= 400);
    verify::liveness(&epipe, &found);
    let mutant = BgrepParSpec {
        fault: ParFault::EpipeForgetWakeClose,
        ..epipe
    };
    let deadlock = verify::FailureId {
        op: "state",
        kind: verify::FailureKind::Deadlock,
    };
    assert_eq!(verify::explore(&mutant).broken, Some(deadlock));
}
