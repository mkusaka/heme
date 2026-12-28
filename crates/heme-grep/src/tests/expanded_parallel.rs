//! `apps/bgrep/expanded/parallel_tests.blood`.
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
use crate::tests_parallel::*;
#[allow(unused_imports)]
use crate::tests_test_helpers::*;
#[allow(unused_imports)]
use crate::tests_types::*;
#[allow(unused_imports)]
use crate::tests_walk::*;

// Defined in apps/bgrep/parallel_tests.blood:16 as
//     @derive(std.Eq, std.Ord, std.Hash, std.Show, verify.Statechart, Copy)
//     pub enum WorkerPhase {
//         @verify.Statechart(initial: true, label: "Idle")
//         Idle,
//         @verify.Statechart(label: "Parked on Reorder Gate")
//         ParkedReorder,
//         @verify.Statechart(label: "Parked Holding FD (Bug Mutant)")
//         ParkedHoldFd,
//         @verify.Statechart(label: "Waiting on FD Permit")
//         WaitFd { unit: u8, reserved: u8 },
//         @verify.Statechart(label: "Executing Dir/Batch (1 FD Held)")
//         ExecUnit { unit: u8, reserved: u8 },
//         @verify.Statechart(label: "Flushing Coalesced Stdout")
//         Flushing { chunk_cost: u8 },
//         @verify.Statechart(terminal: true, label: "Exited")
//         Exited,
//     }
impl crate::verify::Statechart for WorkerPhase {
fn chart_detail(&self) -> Str {
match *self {
WorkerPhase::Idle => Str::new(),
WorkerPhase::ParkedReorder => Str::new(),
WorkerPhase::ParkedHoldFd => Str::new(),
WorkerPhase::WaitFd { unit: v1, reserved: v2 } => {
let mut v3: Str = {
let mut v3: Str = Str::new();
Piece::put("unit=", &mut v3);
Piece::put(&v1, &mut v3);
v3
};
Piece::put(", reserved=", &mut v3);
Piece::put(&v2, &mut v3);
v3
},
WorkerPhase::ExecUnit { unit: v1, reserved: v2 } => {
let mut v3: Str = {
let mut v3: Str = Str::new();
Piece::put("unit=", &mut v3);
Piece::put(&v1, &mut v3);
v3
};
Piece::put(", reserved=", &mut v3);
Piece::put(&v2, &mut v3);
v3
},
WorkerPhase::Flushing(v1) => {
let mut v2: Str = Str::new();
Piece::put("chunk_cost=", &mut v2);
Piece::put(&v1, &mut v2);
v2
},
WorkerPhase::Exited => Str::new(),
}
}
fn chart_id(&self) -> Str {
match *self {
WorkerPhase::Idle => Str::lit("Idle"),
WorkerPhase::ParkedReorder => Str::lit("ParkedReorder"),
WorkerPhase::ParkedHoldFd => Str::lit("ParkedHoldFd"),
WorkerPhase::WaitFd { .. } => Str::lit("WaitFd"),
WorkerPhase::ExecUnit { .. } => Str::lit("ExecUnit"),
WorkerPhase::Flushing(_) => Str::lit("Flushing"),
WorkerPhase::Exited => Str::lit("Exited"),
}
}
fn chart_nodes() -> Vec<crate::verify::ChartNode> {
vec![crate::verify::chart_node("Idle", "Idle", verify::ChartMark::Initial, &[], &None), crate::verify::chart_node("ParkedReorder", "Parked on Reorder Gate", verify::ChartMark::Plain, &[], &None), crate::verify::chart_node("ParkedHoldFd", "Parked Holding FD (Bug Mutant)", verify::ChartMark::Plain, &[], &None), crate::verify::chart_node("WaitFd", "Waiting on FD Permit", verify::ChartMark::Plain, &[], &None), crate::verify::chart_node("ExecUnit", "Executing Dir/Batch (1 FD Held)", verify::ChartMark::Plain, &[], &None), crate::verify::chart_node("Flushing", "Flushing Coalesced Stdout", verify::ChartMark::Plain, &[], &None), crate::verify::chart_node("Exited", "Exited", verify::ChartMark::Terminal, &[], &None)]
}
}

// Defined in apps/bgrep/parallel_tests.blood:39 as
//     @derive(std.Eq, std.Hash, std.Show, verify.Statechart, Copy)
//     pub struct ParState {
//         @verify.Statechart(phase: true)
//         w0: WorkerPhase,
//         w1: WorkerPhase,
//         sort_paths: bool,
//         fd_avail: u8,
//         fd_in_flight: u8,
//         fd_waiters: u8,
//         fd_wake_tokens: u8,
//         stack_bits: u16,
//         stack_len: u8,
//         dir1_listed: bool,
//         dir1_err_pending: bool,
//         batch_ready_mask: u8,
//         frontier_step: u8,
//         buffered_cost: u8,
//         in_flight_reserved: u8,
//         coalesce_cost: u8,
//         coalesce_errs: u8,
//         flushing: bool,
//         pending_units: u8,
//         parked_waiters: u8,
//         wake_tokens: u8,
//         wake_closed: bool,
//         had_error: bool,
//         emitted_count: u8,
//         order_violated: bool,
//         epipe: bool = false,
//     }
impl crate::verify::Statechart for ParState {
fn chart_detail(&self) -> Str {
let mut v1: Str = {
let mut v1: Str = {
let mut v1: Str = {
let mut v1: Str = {
let mut v1: Str = {
let mut v1: Str = {
let mut v1: Str = {
let mut v1: Str = {
let mut v1: Str = {
let mut v1: Str = {
let mut v1: Str = {
let mut v1: Str = {
let mut v1: Str = {
let mut v1: Str = {
let mut v1: Str = {
let mut v1: Str = {
let mut v1: Str = {
let mut v1: Str = {
let mut v1: Str = {
let mut v1: Str = {
let mut v1: Str = {
let mut v1: Str = {
let mut v1: Str = {
let mut v1: Str = {
let mut v1: Str = {
let mut v1: Str = crate::verify::Statechart::chart_detail(&self.w0);
if v1 != "" {
Piece::put(", ", &mut v1);
}
v1
};
crate::verify::chart_push_nested(&mut v1, "w1=", &crate::verify::Statechart::chart_id(&self.w1), &crate::verify::Statechart::chart_detail(&self.w1));
v1
};
Piece::put(", sort_paths=", &mut v1);
Piece::put(&self.sort_paths, &mut v1);
v1
};
Piece::put(", fd_avail=", &mut v1);
Piece::put(&self.fd_avail, &mut v1);
v1
};
Piece::put(", fd_in_flight=", &mut v1);
Piece::put(&self.fd_in_flight, &mut v1);
v1
};
Piece::put(", fd_waiters=", &mut v1);
Piece::put(&self.fd_waiters, &mut v1);
v1
};
Piece::put(", fd_wake_tokens=", &mut v1);
Piece::put(&self.fd_wake_tokens, &mut v1);
v1
};
Piece::put(", stack_bits=", &mut v1);
Piece::put(&self.stack_bits, &mut v1);
v1
};
Piece::put(", stack_len=", &mut v1);
Piece::put(&self.stack_len, &mut v1);
v1
};
Piece::put(", dir1_listed=", &mut v1);
Piece::put(&self.dir1_listed, &mut v1);
v1
};
Piece::put(", dir1_err_pending=", &mut v1);
Piece::put(&self.dir1_err_pending, &mut v1);
v1
};
Piece::put(", batch_ready_mask=", &mut v1);
Piece::put(&self.batch_ready_mask, &mut v1);
v1
};
Piece::put(", frontier_step=", &mut v1);
Piece::put(&self.frontier_step, &mut v1);
v1
};
Piece::put(", buffered_cost=", &mut v1);
Piece::put(&self.buffered_cost, &mut v1);
v1
};
Piece::put(", in_flight_reserved=", &mut v1);
Piece::put(&self.in_flight_reserved, &mut v1);
v1
};
Piece::put(", coalesce_cost=", &mut v1);
Piece::put(&self.coalesce_cost, &mut v1);
v1
};
Piece::put(", coalesce_errs=", &mut v1);
Piece::put(&self.coalesce_errs, &mut v1);
v1
};
Piece::put(", flushing=", &mut v1);
Piece::put(&self.flushing, &mut v1);
v1
};
Piece::put(", pending_units=", &mut v1);
Piece::put(&self.pending_units, &mut v1);
v1
};
Piece::put(", parked_waiters=", &mut v1);
Piece::put(&self.parked_waiters, &mut v1);
v1
};
Piece::put(", wake_tokens=", &mut v1);
Piece::put(&self.wake_tokens, &mut v1);
v1
};
Piece::put(", wake_closed=", &mut v1);
Piece::put(&self.wake_closed, &mut v1);
v1
};
Piece::put(", had_error=", &mut v1);
Piece::put(&self.had_error, &mut v1);
v1
};
Piece::put(", emitted_count=", &mut v1);
Piece::put(&self.emitted_count, &mut v1);
v1
};
Piece::put(", order_violated=", &mut v1);
Piece::put(&self.order_violated, &mut v1);
v1
};
Piece::put(", epipe=", &mut v1);
Piece::put(&self.epipe, &mut v1);
v1
}
fn chart_id(&self) -> Str {
crate::verify::Statechart::chart_id(&self.w0)
}
fn chart_nodes() -> Vec<crate::verify::ChartNode> {
<WorkerPhase as crate::verify::Statechart>::chart_nodes()
}
}
