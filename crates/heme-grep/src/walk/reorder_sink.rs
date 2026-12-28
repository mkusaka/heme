//! `apps/bgrep/walk/reorder_sink.blood`.
use crate::*;

/// Configurable reorder-buffer watermarks (`192 KiB` soft, `384 KiB` hard, `32 KiB` stdout writes).
#[derive(Clone, Copy, Debug)]
pub struct ReorderCaps {
pub soft_cap: u64,
pub hard_cap: u64,
pub flush_bytes: u64,
}

pub fn default_reorder_caps() -> ReorderCaps {
ReorderCaps { soft_cap: REORDER_SOFT_CAP, hard_cap: REORDER_HARD_CAP, flush_bytes: FLUSH_COALESCE_BYTES }
}

pub fn sanitize_caps(caps: ReorderCaps) -> ReorderCaps {
let eff_flush: u64 = if caps.flush_bytes == 0 {
4096
} else {
caps.flush_bytes
};
let eff_soft: u64 = if caps.soft_cap == 0 {
eff_flush
} else {
caps.soft_cap
};
let eff_hard: u64 = if caps.hard_cap < eff_soft {
eff_soft
} else {
caps.hard_cap
};
ReorderCaps { soft_cap: eff_soft, hard_cap: eff_hard, flush_bytes: eff_flush }
}

/// Summary returned by `par_search_dir_with_caps` (including `peak_buffered_bytes` for cap proofs).
#[derive(Clone, Copy, Debug)]
pub struct ParDirOutcome {
pub matched: bool,
pub had_error: bool,
pub peak_buffered_bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanStep {
Files(u32),
SubDir(u32),
}

#[derive(Debug)]
pub struct BatchResult {
pub out: Bytes,
pub errs: Vec<Str>,
pub totals: Totals,
pub matched: bool,
pub had_error: bool,
pub starts_with_sep: bool,
pub set_printed_any: bool,
}

pub const ROOT_DFS_HI: u64 = 4_611_686_018_427_387_904;

#[derive(Debug)]
pub struct DirSlot {
pub dir_rel: Bytes,
pub dir_cstr: Bytes,
pub rel_off: u32,
pub parent_dir_id: u32,
pub parent_step_idx: u32,
pub dfs_lo: u64,
pub dfs_hi: u64,
pub listed: bool,
pub errors_emitted: bool,
pub walk_errors: Vec<Str>,
pub plan: Vec<PlanStep>,
pub batches: Vec<Option<BatchResult>>,
pub batch_done: Vec<bool>,
}

#[derive(Debug)]
pub struct DirTask {
pub dir_id: u32,
pub dfs_key: u64,
pub depth: u32,
pub rel: Bytes,
pub path_cstr: Bytes,
pub rel_off: u32,
/// Refcounted ignore snapshot (`dig_bank`, `0` = no inherited rules).
pub dig_id: u64,
pub ancestors: Vec<DevIno>,
pub inline_ok: bool,
}

#[derive(Debug)]
pub struct FileBatch {
pub names: Bytes,
pub spans: Vec<heme_walk::RawDirItem>,
pub order_pos: u32,
}

#[derive(Debug)]
pub struct FileTask {
pub dir_id: u32,
pub dfs_key: u64,
pub step_idx: u32,
pub batch_idx: u32,
pub at: u32,
pub names: Bytes,
pub spans: Vec<heme_walk::RawDirItem>,
pub reserved: u64,
pub deferred_huge: bool,
}

#[derive(Debug)]
pub enum WorkItem {
Dir(DirTask),
Files(FileTask),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrontierFrame {
pub dir_id: u32,
pub step_idx: u32,
}

#[derive(Debug)]
pub struct PendingChildDir {
pub rel: Bytes,
pub path_cstr: Bytes,
pub rel_off: u32,
pub order_pos: u32,
}

#[derive(Debug)]
pub struct WalkState {
pub dirs: Vec<DirSlot>,
pub dig_bank: heme_walk::DigBank,
pub work_heap: Vec<WorkItem>,
pub frontier: Vec<FrontierFrame>,
pub coalesce_out: Bytes,
pub spare_out: Bytes,
pub free_bufs: Vec<Bytes>,
pub coalesce_err: Vec<Str>,
pub buffered_bytes: u64,
pub in_flight_reserved: u64,
pub active_flush_bytes: u64,
pub peak_buffered_bytes: u64,
pub pending_units: u64,
pub parked_waiters: u64,
pub flushing: bool,
pub printed_any: bool,
pub totals: Totals,
pub matched: bool,
pub had_error: bool,
pub epipe: bool,
pub write_errno: i32,
pub flushes_done: u64,
pub(crate) heap_scan_queue: Vec<u64>,
}

#[derive(Clone, Copy, Debug)]
pub struct PopCfg {
pub cancelled: bool,
pub quiet: bool,
}

#[derive(Debug)]
pub enum PopOutcome {
Work { item: WorkItem, out_buf: Bytes, dir_rel: Bytes, dir_cstr: Bytes, rel_off: u32 },
Wait,
Done,
}

#[derive(Clone, Copy, Debug)]
pub struct WalkRunCfg {
pub color: bool,
pub sink_mode: SinkMode,
pub caps: ReorderCaps,
pub sub_batch_cap: u64,
pub unit_reserve: u64,
pub max_free_bufs: u64,
}

#[derive(Debug)]
pub struct FlushLease {
pub took: bool,
pub out_chunk: Bytes,
pub err_chunk: Vec<Str>,
pub wake_n: u64,
pub close_wake: bool,
}

pub fn new_dir_slot(parent_dir_id: u32, parent_step_idx: u32, dfs_lo: u64, dfs_hi: u64) -> DirSlot {
DirSlot { dir_rel: Bytes::new(), dir_cstr: Bytes::new(), rel_off: 0, parent_dir_id, parent_step_idx, dfs_lo, dfs_hi, listed: false, errors_emitted: false, walk_errors: Vec::new(), plan: Vec::new(), batches: Vec::new(), batch_done: Vec::new() }
}

#[inline]
pub fn live_reorder_bytes(st: &WalkState) -> u64 {
st.buffered_bytes + st.coalesce_out.len() as u64 + st.active_flush_bytes
}

pub fn is_exact_frontier_step(st: &WalkState, dir_id: u32, step_idx: u32) -> bool {
if st.frontier.is_empty() {
return false;
}
let f: FrontierFrame = st.frontier[st.frontier.len() - 1];
let fd: u64 = f.dir_id as u64;
fd < st.dirs.len() as u64 && st.dirs[fd as usize].listed && f.dir_id == dir_id && f.step_idx == step_idx
}

pub(crate) fn is_exact_frontier_item(st: &WalkState, item: &WorkItem) -> bool {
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

/// Precomputed DFS-key pruning bounds for the active frontier frame.
/// Relies on `publish_dir_plan` keeping each child `DirSlot` nested in its parent's `[dfs_lo, dfs_hi]`
/// (half-open `[dfs_lo, dfs_hi)` for `WorkItem.dfs_key` when `dfs_hi > dfs_lo`, else `dfs_lo`),
/// and `work_heap` remaining a binary min-heap ordered by `work_item_key`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FrontierBounds {
pub(crate) dir_id: u32,
pub(crate) step_idx: u32,
pub(crate) has_slot: bool,
pub(crate) f_step_lo: u64,
pub(crate) f_hi: u64,
pub(crate) f_hi_key: u64,
pub(crate) has_exact: bool,
pub(crate) exact_hi: u64,
}

pub(crate) fn frontier_bounds(st: &WalkState) -> FrontierBounds {
let f: FrontierFrame = st.frontier[st.frontier.len() - 1];
let fd: u64 = f.dir_id as u64;
if fd >= st.dirs.len() as u64 {
return FrontierBounds { dir_id: f.dir_id, step_idx: f.step_idx, has_slot: false, f_step_lo: 0, f_hi: u64::MAX, f_hi_key: u64::MAX, has_exact: false, exact_hi: 0 };
}
let f_lo: u64 = st.dirs[fd as usize].dfs_lo;
let f_hi: u64 = st.dirs[fd as usize].dfs_hi;
let f_hi_key: u64 = if f_hi > f_lo {
f_hi - 1
} else {
f_hi
};
if !st.dirs[fd as usize].listed {
return FrontierBounds { dir_id: f.dir_id, step_idx: f.step_idx, has_slot: true, f_step_lo: f_lo, f_hi, f_hi_key, has_exact: true, exact_hi: f_lo };
}
let n_steps: u64 = st.dirs[fd as usize].plan.len() as u64;
let step: u64 = f.step_idx as u64;
let span: u64 = if f_hi > f_lo {
f_hi - f_lo
} else {
0
};
let stride: u64 = if n_steps > 0 && n_steps < u64::MAX && span >= n_steps + 1 {
span / (n_steps + 1)
} else {
0
};
let f_step_lo: u64 = if stride > 0 {
if step <= n_steps {
f_lo + stride * step
} else {
f_hi
}
} else {
f_lo
};
let has_exact: bool = true;
let exact_hi: u64 = if step < n_steps {
match st.dirs[fd as usize].plan[step as usize] {
PlanStep::SubDir(child_dir_id) => {
let cid: u64 = child_dir_id as u64;
if cid < st.dirs.len() as u64 {
st.dirs[cid as usize].dfs_lo
} else {
f_hi_key
}
},
PlanStep::Files(..) => f_step_lo,
}
} else {
// Keep exact-match search conservative when `step_idx >= plan.len()` so parity with
// `is_exact_frontier_item` (which does not check `plan.len()` for `.Files`) holds even
// on synthetic out-of-plan heaps.
f_hi_key
};
FrontierBounds { dir_id: f.dir_id, step_idx: f.step_idx, has_slot: true, f_step_lo, f_hi, f_hi_key, has_exact, exact_hi }
}

pub(crate) fn is_under_frontier(st: &WalkState, item: &WorkItem, fb: FrontierBounds) -> bool {
let mut cur: u32 = match item {
WorkItem::Dir(dt) => dt.dir_id,
WorkItem::Files(ft) => ft.dir_id,
};
if cur == fb.dir_id {
return match item {
WorkItem::Dir(_) => true,
WorkItem::Files(ft) => ft.step_idx >= fb.step_idx,
};
}
if cur == 0 {
return false;
}
let cur_idx: u64 = cur as u64;
if cur_idx >= st.dirs.len() as u64 {
return false;
}
if fb.has_slot && (st.dirs[cur_idx as usize].dfs_lo < fb.f_step_lo || st.dirs[cur_idx as usize].dfs_hi > fb.f_hi) {
return false;
}
let mut guard: u64 = st.dirs.len() as u64 + 1;
while cur != 0 && guard > 0 {
guard -= 1;
let idx: u64 = cur as u64;
if idx >= st.dirs.len() as u64 {
return false;
}
let p: u32 = st.dirs[idx as usize].parent_dir_id;
if p == fb.dir_id {
return st.dirs[idx as usize].parent_step_idx >= fb.step_idx;
}
cur = p;
}
false
}

#[inline]
pub(crate) fn work_item_key(w: &WorkItem) -> u64 {
match w {
WorkItem::Dir(d) => d.dfs_key,
WorkItem::Files(f) => f.dfs_key,
}
}

pub(crate) fn heap_sift_up(heap: &mut Vec<WorkItem>, start: u64) {
let mut i: u64 = start;
while i > 0 {
let p: u64 = (i - 1) / 2;
if work_item_key(&heap[i as usize]) >= work_item_key(&heap[p as usize]) {
break;
}
heap.swap(i as usize, p as usize);
i = p;
}
}

pub fn work_heap_push(heap: &mut Vec<WorkItem>, item: WorkItem) {
let i: u64 = heap.len() as u64;
heap.push(item);
heap_sift_up(heap, i);
}

pub(crate) fn work_heap_remove_at(heap: &mut Vec<WorkItem>, idx: u64) -> Option<WorkItem> {
let n: u64 = heap.len() as u64;
if idx >= n {
return None;
}
let last: u64 = n - 1;
if idx != last {
heap.swap(idx as usize, last as usize);
}
let out: WorkItem = match heap.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => return None, };
let m: u64 = heap.len() as u64;
if idx < m {
if idx > 0 && work_item_key(&heap[idx as usize]) < work_item_key(&heap[((idx - 1) / 2) as usize]) {
heap_sift_up(heap, idx);
} else {
let mut i: u64 = idx;
loop {
let l: u64 = i * 2 + 1;
if l >= m {
break;
}
let r: u64 = l + 1;
let s: u64 = if r < m && work_item_key(&heap[r as usize]) < work_item_key(&heap[l as usize]) {
r
} else {
l
};
if work_item_key(&heap[i as usize]) <= work_item_key(&heap[s as usize]) {
break;
}
heap.swap(i as usize, s as usize);
i = s;
}
}
}
Some(out)
}

pub(crate) fn is_deferred_blocked(st: &WalkState, item: &WorkItem, live: u64, soft_cap: u64) -> bool {
match item {
WorkItem::Files(ft) => ft.deferred_huge && live >= soft_cap && !is_exact_frontier_step(st, ft.dir_id, ft.step_idx),
WorkItem::Dir(_) => false,
}
}

#[inline]
pub(crate) fn heap_key_admissible_branch(k: u64, fb: FrontierBounds, allow_under: bool, has_under: bool, best_key: u64) -> bool {
(fb.has_exact && k <= fb.exact_hi) || (allow_under && k <= fb.f_hi_key && (!has_under || k < best_key))
}

pub(crate) fn find_admissible_index(st: &mut WalkState, cfg: WalkRunCfg, stop_on_first: bool) -> Option<(u64, bool)> {
let len: u64 = st.work_heap.len() as u64;
if len == 0 {
return None;
}
let live: u64 = live_reorder_bytes(st);
if live + st.in_flight_reserved < cfg.caps.soft_cap {
return Some((0, is_exact_frontier_item(st, &st.work_heap[0])));
}
if st.flushing && live >= cfg.caps.hard_cap {
return None;
}
if is_exact_frontier_item(st, &st.work_heap[0]) {
return Some((0, true));
}
if st.frontier.is_empty() {
return None;
}
let allow_under: bool = live + st.in_flight_reserved < cfg.caps.hard_cap;
let fb: FrontierBounds = frontier_bounds(st);
let mut under_idx: Option<u64> = None;
let mut best_key: u64 = u64::MAX;
let k0: u64 = work_item_key(&st.work_heap[0]);
let can_exact0: bool = fb.has_exact && k0 <= fb.exact_hi;
let can_under0: bool = allow_under && k0 <= fb.f_hi_key;
if !can_exact0 && !can_under0 {
return None;
}
if can_under0 && !is_deferred_blocked(st, &st.work_heap[0], live, cfg.caps.soft_cap) && is_under_frontier(st, &st.work_heap[0], fb) {
if stop_on_first {
return Some((0, false));
}
under_idx = Some(0);
best_key = k0;
}
let mut has_under: bool = matches!(under_idx, Some(_));
if len == 1 || (!can_exact0 && has_under) {
return match under_idx {
Some(j) => Some((j, false)),
None => None,
};
}
let push1: bool = heap_key_admissible_branch(work_item_key(&st.work_heap[1]), fb, allow_under, has_under, best_key);
let push2: bool = len > 2 && heap_key_admissible_branch(work_item_key(&st.work_heap[2]), fb, allow_under, has_under, best_key);
if !push1 && !push2 {
return match under_idx {
Some(j) => Some((j, false)),
None => None,
};
}
// BFS over the binary min-heap visits surviving nodes in strictly ascending array-index order,
// so the first exact hit and earliest minimum-key under-frontier hit match a `0..len` scan.
st.heap_scan_queue.clear();
if push1 {
st.heap_scan_queue.push(1);
}
if push2 {
st.heap_scan_queue.push(2);
}
let mut head: u64 = 0;
while head < st.heap_scan_queue.len() as u64 {
let i: u64 = st.heap_scan_queue[head as usize];
head += 1;
let k: u64 = work_item_key(&st.work_heap[i as usize]);
let can_exact: bool = fb.has_exact && k <= fb.exact_hi;
let can_under: bool = allow_under && k <= fb.f_hi_key && (!has_under || k < best_key);
if !can_exact && !can_under {
continue;
}
if can_exact && is_exact_frontier_item(st, &st.work_heap[i as usize]) {
return Some((i, true));
}
if can_under && !is_deferred_blocked(st, &st.work_heap[i as usize], live, cfg.caps.soft_cap) && is_under_frontier(st, &st.work_heap[i as usize], fb) {
if stop_on_first {
return Some((i, false));
}
under_idx = Some(i);
best_key = k;
has_under = true;
if !can_exact {
continue;
}
}
let l: u64 = i * 2 + 1;
if l < len {
if heap_key_admissible_branch(work_item_key(&st.work_heap[l as usize]), fb, allow_under, has_under, best_key) {
st.heap_scan_queue.push(l);
}
let r: u64 = l + 1;
if r < len && heap_key_admissible_branch(work_item_key(&st.work_heap[r as usize]), fb, allow_under, has_under, best_key) {
st.heap_scan_queue.push(r);
}
}
}
match under_idx {
Some(j) => Some((j, false)),
None => None,
}
}

pub(crate) fn wake_budget_for(qlen: u64, parked: u64, room: u64, unit_res: u64) -> u64 {
let by_mem: u64 = if unit_res > 0 {
(room / unit_res) + 1
} else {
qlen
};
let mut cap: u64 = if qlen < by_mem {
qlen
} else {
by_mem
};
if parked < cap {
cap = parked;
}
if cap == 0 {
1
} else {
cap
}
}

pub(crate) fn admissible_wake_budget(st: &mut WalkState, cfg: WalkRunCfg) -> u64 {
let qlen: u64 = st.work_heap.len() as u64;
if qlen == 0 || st.parked_waiters == 0 {
return 0;
}
if matches!(find_admissible_index(st, cfg, true), None) {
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
wake_budget_for(qlen, st.parked_waiters, ceiling - used, cfg.unit_reserve)
}

pub fn pop_work_item(st: &mut WalkState, cfg: WalkRunCfg, pcfg: PopCfg) -> PopOutcome {
if pcfg.cancelled || st.epipe || st.write_errno != 0 {
let dropped: u64 = st.work_heap.len() as u64;
release_heap_digs(st);
st.work_heap.clear();
st.pending_units = if st.pending_units >= dropped {
st.pending_units - dropped
} else {
0
};
return PopOutcome::Done;
}
if st.pending_units == 0 {
return PopOutcome::Done;
}
if let Some((idx, is_exact)) = find_admissible_index(st, cfg, false) {
if let Some(item) = work_heap_remove_at(&mut st.work_heap, idx) {
return match item {
WorkItem::Dir(dt) => {
let inl: bool = cfg.caps.soft_cap >= 131_072 && live_reorder_bytes(st) + st.in_flight_reserved < cfg.caps.soft_cap;
let dob: Bytes = if inl && !pcfg.quiet {
match st.free_bufs.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => Bytes::new(), }
} else {
Bytes::new()
};
PopOutcome::Work { item: WorkItem::Dir(DirTask { inline_ok: inl, ..dt }), out_buf: dob, dir_rel: Bytes::new(), dir_cstr: Bytes::new(), rel_off: 0 }
},
WorkItem::Files(ft) => {
let resv: u64 = if is_exact {
0
} else {
cfg.unit_reserve
};
st.in_flight_reserved += resv;
let ob: Bytes = if pcfg.quiet {
Bytes::new()
} else {
match st.free_bufs.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => Bytes::new(), }
};
let ds_i: u64 = ft.dir_id as u64;
PopOutcome::Work { item: WorkItem::Files(FileTask { reserved: resv, ..ft }), out_buf: ob, dir_rel: rt::clone_vec(&st.dirs[ds_i as usize].dir_rel), dir_cstr: rt::clone_vec(&st.dirs[ds_i as usize].dir_cstr), rel_off: st.dirs[ds_i as usize].rel_off }
},
};
}
}
st.parked_waiters += 1;
PopOutcome::Wait
}

pub(crate) fn push_group_sep_if_needed(dst: &mut Bytes, opts: &Options) -> u64 {
// An inter-file gap is a printed record, so `--null-data` ends it with NUL, never a stray `\n`.
if use_heading(opts) {
rt::push_byte(dst, record_term(opts));
1
} else if matches!(file_shape(opts), Shape::Context) && !opts.json {
match &opts.context_separator {
Some(sep) => {
rt::push_bytes(dst, sep.as_bytes());
if opts.crlf {
rt::push_bytes(dst, "\r\n".as_bytes());
} else {
rt::push_byte(dst, record_term(opts));
}
sep.len() as u64 + (if opts.crlf {
2
} else {
1
})
},
None => 0,
}
} else {
0
}
}

pub(crate) fn recycle_buf(st: &mut WalkState, buf: Bytes, max_free: u64) {
if buf.capacity() > 0 && (buf.capacity() as u64) <= SUB_BATCH_MAX && (st.free_bufs.len() as u64) < max_free {
let mut b: Bytes = buf;
b.clear();
st.free_bufs.push(b);
}
}

pub(crate) fn take_batch_slot(slots: &mut Vec<Option<BatchResult>>, idx: u64) -> Option<BatchResult> {
let tail: u64 = slots.len() as u64;
slots.push(None);
slots.swap(idx as usize, tail as usize);
match slots.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => None, }
}

pub(crate) fn append_batch_to_coalesce(st: &mut WalkState, batch: &mut BatchResult, opts: &Options, max_free: u64) {
st.totals.add(batch.totals);
if batch.matched {
st.matched = true;
}
if batch.had_error {
st.had_error = true;
}
rt::append_move(&mut st.coalesce_err, std::mem::take(&mut batch.errs));
if !opts.quiet && !batch.out.is_empty() {
let sep: bool = st.printed_any && batch.starts_with_sep && (use_heading(opts) || (matches!(file_shape(opts), Shape::Context) && !opts.json));
if st.coalesce_out.is_empty() && !sep {
std::mem::swap(&mut st.coalesce_out, &mut batch.out);
} else {
if sep {
let _ = push_group_sep_if_needed(&mut st.coalesce_out, opts);
}
rt::push_bytes(&mut st.coalesce_out, &batch.out);
}
}
if batch.set_printed_any {
st.printed_any = true;
}
let swapped: Bytes = std::mem::take(&mut batch.out);
batch.out = Bytes::new();
recycle_buf(st, swapped, max_free);
}

pub(crate) fn store_or_merge_dir_batch(st: &mut WalkState, d_idx: u64, b_idx: u64, incoming: BatchResult, is_done: bool, opts: &Options, max_free: u64) {
if d_idx >= st.dirs.len() as u64 || b_idx >= st.dirs[d_idx as usize].batches.len() as u64 {
return;
}
let mut batch: BatchResult = incoming;
if opts.stop_on_match() && batch.matched {
st.matched = true;
release_heap_digs(st);
st.work_heap.clear();
st.pending_units = 0;
}
st.buffered_bytes += batch.out.len() as u64;
let merged: BatchResult = match take_batch_slot(&mut st.dirs[d_idx as usize].batches, b_idx) {
None => batch,
Some(prev_in) => {
let mut prev: BatchResult = prev_in;
prev.totals.add(batch.totals);
if batch.matched {
prev.matched = true;
}
if batch.had_error {
prev.had_error = true;
}
rt::append_move(&mut prev.errs, std::mem::take(&mut batch.errs));
if !opts.quiet && !batch.out.is_empty() {
if prev.set_printed_any && batch.starts_with_sep {
st.buffered_bytes += push_group_sep_if_needed(&mut prev.out, opts);
}
rt::push_bytes(&mut prev.out, &batch.out);
}
if !prev.set_printed_any {
prev.starts_with_sep = batch.starts_with_sep;
}
if batch.set_printed_any {
prev.set_printed_any = true;
}
recycle_buf(st, batch.out, max_free);
prev
},
};
st.dirs[d_idx as usize].batches[b_idx as usize] = Some(merged);
if is_done {
st.dirs[d_idx as usize].batch_done[b_idx as usize] = true;
}
let peak: u64 = live_reorder_bytes(st);
if peak > st.peak_buffered_bytes {
st.peak_buffered_bytes = peak;
}
}

pub fn drain_frontier_into_coalesce(st: &mut WalkState, opts: &Options, max_coalesce: u64, max_free: u64) {
while !st.frontier.is_empty() {
let top: u64 = st.frontier.len() as u64 - 1;
let dir_id: u64 = st.frontier[top as usize].dir_id as u64;
let step: u64 = st.frontier[top as usize].step_idx as u64;
if dir_id >= st.dirs.len() as u64 || !st.dirs[dir_id as usize].listed {
break;
}
if !st.dirs[dir_id as usize].errors_emitted {
st.dirs[dir_id as usize].errors_emitted = true;
if !st.dirs[dir_id as usize].walk_errors.is_empty() {
st.had_error = true;
if !opts.no_messages {
for bad in st.dirs[dir_id as usize].walk_errors.iter() {
st.coalesce_err.push(fmt_walk_err(bad));
}
}
st.dirs[dir_id as usize].walk_errors.clear();
}
}
if step >= st.dirs[dir_id as usize].plan.len() as u64 {
// Drop, don't `clear()`: a finished directory's plan, batch slots and path buffers are
// dead, and `clear()` kept their capacity for the whole run (a kernel tree retains
// every listed directory's batch slots that way).
st.dirs[dir_id as usize].plan = Vec::new();
st.dirs[dir_id as usize].batches = Vec::new();
st.dirs[dir_id as usize].batch_done = Vec::new();
st.dirs[dir_id as usize].dir_rel = Bytes::new();
st.dirs[dir_id as usize].dir_cstr = Bytes::new();
st.frontier.truncate(top as usize);
continue;
}
match st.dirs[dir_id as usize].plan[step as usize] {
PlanStep::SubDir(child_dir_id) => {
st.frontier[top as usize].step_idx = (step + 1) as u32;
st.frontier.push(FrontierFrame { dir_id: child_dir_id, step_idx: 0 });
},
PlanStep::Files(batch_idx) => {
let b_idx: u64 = batch_idx as u64;
let has_chunk: bool = matches!(st.dirs[dir_id as usize].batches[b_idx as usize], Some(_));
let is_done: bool = st.dirs[dir_id as usize].batch_done[b_idx as usize];
if (!has_chunk && !is_done) || (has_chunk && st.coalesce_out.len() as u64 >= max_coalesce) {
break;
}
if has_chunk {
if let Some(res) = take_batch_slot(&mut st.dirs[dir_id as usize].batches, b_idx) {
let mut bres: BatchResult = res;
let ol: u64 = bres.out.len() as u64;
st.buffered_bytes = if st.buffered_bytes >= ol {
st.buffered_bytes - ol
} else {
0
};
append_batch_to_coalesce(st, &mut bres, opts, max_free);
}
}
if is_done {
st.frontier[top as usize].step_idx = (step + 1) as u32;
} else {
break;
}
},
}
}
}

/// Progressive live flush threshold (`1K -> 1K -> 8K -> 64K -> cap`) so `head -n 5` hits `EPIPE`
/// immediately while full-tree runs coalesce into `cap` steady-state writes.
#[inline]
pub fn progressive_flush_threshold(flushes_done: u64, cap: u64, sink_mode: SinkMode) -> u64 {
if matches!(sink_mode, SinkMode::Buffer) {
return cap;
}
let step: u64 = if flushes_done < 2 {
1024
} else if flushes_done == 2 {
8192
} else if flushes_done == 3 {
65536
} else {
cap
};
if step < cap {
step
} else {
cap
}
}

pub(crate) fn should_take_flush(st: &WalkState, cfg: WalkRunCfg) -> bool {
if st.flushing || st.epipe || st.write_errno != 0 {
return false;
}
if !st.coalesce_err.is_empty() {
return true;
}
let out_len: u64 = st.coalesce_out.len() as u64;
out_len > 0 && (st.pending_units == 0 || matches!(cfg.sink_mode, SinkMode::LineFlush) || out_len >= progressive_flush_threshold(st.flushes_done, cfg.caps.flush_bytes, cfg.sink_mode) || live_reorder_bytes(st) >= cfg.caps.soft_cap)
}

pub fn claim_flush_and_wakes(st: &mut WalkState, opts: &Options, cfg: WalkRunCfg) -> FlushLease {
if st.epipe || st.write_errno != 0 {
release_heap_digs(st);
st.work_heap.clear();
st.pending_units = 0;
return FlushLease { took: false, out_chunk: Bytes::new(), err_chunk: Vec::new(), wake_n: 0, close_wake: true };
}
drain_frontier_into_coalesce(st, opts, cfg.caps.flush_bytes * 2, cfg.max_free_bufs);
let mut took: bool = false;
let mut out_chunk: Bytes = Bytes::new();
let mut err_chunk: Vec<Str> = Vec::new();
if should_take_flush(st, cfg) {
st.flushing = true;
st.flushes_done += 1;
took = true;
st.active_flush_bytes = st.coalesce_out.len() as u64;
let next_coal: Bytes = if st.spare_out.capacity() > 0 {
let mut sp: Bytes = std::mem::take(&mut st.spare_out);
st.spare_out = Bytes::new();
sp.clear();
sp
} else {
Bytes::with_capacity(cfg.caps.flush_bytes as usize)
};
out_chunk = std::mem::take(&mut st.coalesce_out);
st.coalesce_out = next_coal;
err_chunk = std::mem::take(&mut st.coalesce_err);
st.coalesce_err = Vec::new();
}
let close_wake: bool = st.pending_units == 0 || st.epipe || st.write_errno != 0;
let mut wake_n: u64 = 0;
if !close_wake && st.parked_waiters > 0 {
let budget: u64 = admissible_wake_budget(st, cfg);
if budget > 0 {
wake_n = budget;
st.parked_waiters -= budget;
}
}
FlushLease { took, out_chunk, err_chunk, wake_n, close_wake }
}

pub fn run_flush_lease(initial: FlushLease, walk_mutex: &Mutex<WalkState>, wake_ch: &Channel<()>, captured_out: &Mutex<Bytes>, tok: &CancelToken, opts: &Options, cfg: WalkRunCfg) {
if initial.close_wake {
wake_ch.close();
} else if initial.wake_n > 0 {
for _i in 0..initial.wake_n {
let _ = wake_ch.try_send(());
}
}
if !initial.took {
return;
}
let mut cur_out: Bytes = initial.out_chunk;
let mut cur_err: Vec<Str> = initial.err_chunk;
loop {
for msg in cur_err.iter() {
rt::sys::stdio::eprintln(msg);
}
cur_err.clear();
if !cur_out.is_empty() {
if matches!(cfg.sink_mode, SinkMode::Buffer) {
let sl = &cur_out[..];
rt::sure(captured_out.with(|dst: &mut Bytes| -> Result<_, std::convert::Infallible> { { rt::push_bytes(dst, sl); Ok(()) } }));
} else {
let werr: i32 = match 'try_10: {
match rt::os::write_raw_all(1, &cur_out) { Ok(v) => v, Err(e) => break 'try_10 Err(e) };
Ok(0)
} { Ok(v) => v, Err(Errno { code }) => code, };
if werr != 0 {
rt::sure(walk_mutex.with(|st: &mut WalkState| -> Result<_, std::convert::Infallible> {
if werr == libc::EPIPE {
st.epipe = true;
} else {
st.write_errno = werr;
}
st.flushing = false;
st.active_flush_bytes = 0;
release_heap_digs(st);
st.work_heap.clear();
st.pending_units = 0;
Ok(())
}));
tok.cancel();
wake_ch.close();
return;
}
}
}
cur_out.clear();
let mut ret_hold: Vec<Bytes> = vec![cur_out];
let next: FlushLease = rt::sure(walk_mutex.with(|st: &mut WalkState| -> Result<_, std::convert::Infallible> {
let rb: Bytes = match ret_hold.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => Bytes::new(), };
Ok(finish_flush_step_state(st, opts, cfg, rb))
}));
if next.close_wake {
wake_ch.close();
} else if next.wake_n > 0 {
for _i in 0..next.wake_n {
let _ = wake_ch.try_send(());
}
}
if !next.took {
return;
}
cur_out = next.out_chunk;
cur_err = next.err_chunk;
}
}

pub fn publish_dir_plan(st: &mut WalkState, dir_id: u32, dir_depth: u32, dir_rel: Bytes, dir_cstr: Bytes, rel_off: u32, ig: heme_walk::DirIgnore, dir_ancestors: Vec<DevIno>, walk_errors: Vec<Str>, subdirs: Vec<PendingChildDir>, batches: Vec<FileBatch>, total_steps: u32, inline_b0: Option<BatchResult>, consume_self: bool, opts: &Options, max_free: u64) {
if st.epipe || st.write_errno != 0 {
let _ = dir_rel;
let _ = dir_cstr;
let _ = ig;
let _ = dir_ancestors;
let _ = walk_errors;
let _ = subdirs;
let _ = batches;
let _ = inline_b0;
release_heap_digs(st);
st.work_heap.clear();
st.pending_units = 0;
return;
}
let d_idx: u64 = dir_id as u64;
let n_steps: u64 = total_steps as u64;
let mut s_vec: Vec<PendingChildDir> = subdirs;
let mut b_vec: Vec<FileBatch> = batches;
let has_inline_b0: bool = matches!(inline_b0, Some(_));
// One snapshot for every child directory instead of one accumulated clone per queued child.
let dig_id: u64 = if !s_vec.is_empty() {
bank_publish(&mut st.dig_bank, ig, s_vec.len() as u64)
} else {
let _ = ig;
0
};
let mut plan: Vec<PlanStep> = vec![PlanStep::Files(0); n_steps as usize];
let mut batch_slots: Vec<Option<BatchResult>> = Vec::with_capacity(b_vec.len());
let mut batch_done: Vec<bool> = Vec::with_capacity(b_vec.len());
for _bi in 0..b_vec.len() as u64 {
batch_slots.push(None);
batch_done.push(false);
}
let p_lo: u64 = st.dirs[d_idx as usize].dfs_lo;
let p_hi: u64 = st.dirs[d_idx as usize].dfs_hi;
let p_span: u64 = if p_hi > p_lo {
p_hi - p_lo
} else {
0
};
let stride: u64 = if n_steps > 0 && p_span >= n_steps + 1 {
p_span / (n_steps + 1)
} else {
0
};
let mut child_ids: Vec<u32> = Vec::with_capacity(s_vec.len());
for si in 0..s_vec.len() as u64 {
let cid: u32 = st.dirs.len() as u64 as u32;
let sp: u32 = s_vec[si as usize].order_pos;
let c_lo: u64 = if stride > 0 {
p_lo + stride * sp as u64
} else {
p_lo
};
let c_hi: u64 = if stride > 0 {
c_lo + stride
} else {
p_hi
};
st.dirs.push(new_dir_slot(dir_id, sp, c_lo, c_hi));
plan[sp as u64 as usize] = PlanStep::SubDir(cid);
child_ids.push(cid);
}
for bi in 0..b_vec.len() as u64 {
plan[b_vec[bi as usize].order_pos as u64 as usize] = PlanStep::Files(bi as u32);
}
st.dirs[d_idx as usize].dir_rel = dir_rel;
st.dirs[d_idx as usize].dir_cstr = dir_cstr;
st.dirs[d_idx as usize].rel_off = rel_off;
st.dirs[d_idx as usize].walk_errors = walk_errors;
st.dirs[d_idx as usize].plan = plan;
st.dirs[d_idx as usize].batches = batch_slots;
st.dirs[d_idx as usize].batch_done = batch_done;
st.dirs[d_idx as usize].listed = true;
if let Some(ib) = inline_b0 {
store_or_merge_dir_batch(st, d_idx, 0, ib, true, opts, max_free);
}
let queued_batches: u64 = if has_inline_b0 && !b_vec.is_empty() {
b_vec.len() as u64 - 1
} else {
b_vec.len() as u64
};
st.pending_units += s_vec.len() as u64 + queued_batches;
if consume_self && st.pending_units > 0 {
st.pending_units -= 1;
}
let mut pos: u32 = total_steps;
while pos > 0 {
pos -= 1;
let sr: u64 = s_vec.len() as u64;
let br: u64 = b_vec.len() as u64;
let key: u64 = if stride > 0 {
p_lo + stride * pos as u64
} else {
p_lo
};
if sr > 0 && s_vec[(sr - 1) as usize].order_pos == pos {
let cid: u32 = child_ids[(sr - 1) as usize];
if let Ok(sd) = s_vec.pop().ok_or(NotFound {}) {
work_heap_push(&mut st.work_heap, WorkItem::Dir(DirTask { dir_id: cid, dfs_key: key, depth: dir_depth + 1, rel: sd.rel, path_cstr: sd.path_cstr, rel_off: sd.rel_off, inline_ok: false, dig_id, ancestors: clone_dev_inos(&dir_ancestors) }));
}
} else if br > 0 && b_vec[(br - 1) as usize].order_pos == pos {
let b_idx: u32 = (br - 1) as u32;
if let Ok(pb) = b_vec.pop().ok_or(NotFound {}) {
if !(has_inline_b0 && b_idx == 0) {
work_heap_push(&mut st.work_heap, WorkItem::Files(FileTask { dir_id, dfs_key: key, step_idx: pos, batch_idx: b_idx, at: 0, names: pb.names, spans: pb.spans, reserved: 0, deferred_huge: false }));
}
}
}
}
}

pub fn take_worker_out_buf(walk_mutex: &Mutex<WalkState>, quiet: bool) -> Bytes {
if quiet {
return Bytes::new();
}
rt::sure(walk_mutex.with(|st: &mut WalkState| -> Result<_, std::convert::Infallible> { Ok(match st.free_bufs.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => Bytes::new(), }) }))
}

/// Pure state transition completing one stdout flush step and claiming any chained flush or wakes.
pub fn finish_flush_step_state(st: &mut WalkState, opts: &Options, cfg: WalkRunCfg, recycled_out: Bytes) -> FlushLease {
st.flushing = false;
st.active_flush_bytes = 0;
if st.spare_out.capacity() == 0 && (recycled_out.capacity() as u64) <= cfg.caps.flush_bytes * 4 {
st.spare_out = recycled_out;
}
claim_flush_and_wakes(st, opts, cfg)
}

/// Pure state transition posting a completed (or partial) `BatchResult` into `st` and claiming
/// any resulting flush lease and worker wake budget.
pub fn finish_batch_chunk_state(st: &mut WalkState, opts: &Options, cfg: WalkRunCfg, dir_id: u32, batch_idx: u32, batch: BatchResult, is_done: bool, release_resv: u64, continuation: Option<FileTask>) -> FlushLease {
if release_resv > 0 {
st.in_flight_reserved = if st.in_flight_reserved >= release_resv {
st.in_flight_reserved - release_resv
} else {
0
};
}
if st.epipe || st.write_errno != 0 {
let _ = batch;
let _ = continuation;
release_heap_digs(st);
st.work_heap.clear();
st.pending_units = 0;
return FlushLease { took: false, out_chunk: Bytes::new(), err_chunk: Vec::new(), wake_n: 0, close_wake: true };
}
if is_done {
if st.pending_units > 0 {
st.pending_units -= 1;
}
let _ = continuation;
} else if let Some(next_ft) = continuation {
work_heap_push(&mut st.work_heap, WorkItem::Files(next_ft));
}
if is_done || !batch.out.is_empty() || !batch.errs.is_empty() || batch.totals.searches > 0 || batch.matched || batch.had_error {
store_or_merge_dir_batch(st, dir_id as u64, batch_idx as u64, batch, is_done, opts, cfg.max_free_bufs);
}
claim_flush_and_wakes(st, opts, cfg)
}

pub fn post_batch_chunk(walk_mutex: &Mutex<WalkState>, wake_ch: &Channel<()>, captured_out: &Mutex<Bytes>, tok: &CancelToken, opts: &Options, cfg: WalkRunCfg, dir_id: u32, batch_idx: u32, batch: BatchResult, is_done: bool, release_resv: u64, continuation: Option<FileTask>) {
let mut b_hold: Vec<BatchResult> = vec![batch];
let mut c_hold: Vec<FileTask> = Vec::new();
if let Some(cont) = continuation {
c_hold.push(cont);
}
let lease: FlushLease = rt::sure(walk_mutex.with(|st: &mut WalkState| -> Result<_, std::convert::Infallible> {
let cont_opt: Option<FileTask> = c_hold.pop().ok_or(NotFound {}).ok();
let Some(bres) = b_hold.pop().ok_or(NotFound {}).ok() else {
return Ok(claim_flush_and_wakes(st, opts, cfg));
};
Ok(finish_batch_chunk_state(st, opts, cfg, dir_id, batch_idx, bres, is_done, release_resv, cont_opt))
}));
run_flush_lease(lease, walk_mutex, wake_ch, captured_out, tok, opts, cfg);
}
