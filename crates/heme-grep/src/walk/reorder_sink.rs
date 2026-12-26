//! Bounded DFS-ordered reorder buffer, admission control, and progressive stdout flusher for
//! `--sort=path` parallel walks (formally proved deadlock-free & live in
//! `apps/bgrep/parallel_tests.blood`).
use crate::*;

/// Configurable reorder-buffer watermarks (`192 KiB` soft, `384 KiB` hard, `32 KiB` stdout writes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReorderCaps {
    pub soft_cap: usize,
    pub hard_cap: usize,
    pub flush_bytes: usize,
}

pub fn default_reorder_caps() -> ReorderCaps {
    ReorderCaps {
        soft_cap: REORDER_SOFT_CAP,
        hard_cap: REORDER_HARD_CAP,
        flush_bytes: FLUSH_COALESCE_BYTES,
    }
}

pub fn sanitize_caps(caps: ReorderCaps) -> ReorderCaps {
    let eff_flush: usize = if caps.flush_bytes == 0 {
        4096
    } else {
        caps.flush_bytes
    };
    let eff_soft: usize = if caps.soft_cap == 0 {
        eff_flush
    } else {
        caps.soft_cap
    };
    let eff_hard: usize = if caps.hard_cap < eff_soft {
        eff_soft
    } else {
        caps.hard_cap
    };
    ReorderCaps {
        soft_cap: eff_soft,
        hard_cap: eff_hard,
        flush_bytes: eff_flush,
    }
}

/// Summary returned by `par_search_dir_with_caps` (including `peak_buffered_bytes` for cap proofs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParDirOutcome {
    pub matched: bool,
    pub had_error: bool,
    pub peak_buffered_bytes: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanStep {
    Files { batch_idx: u32 },
    SubDir { child_dir_id: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchResult {
    pub out: Vec<u8>,
    pub errs: Vec<String>,
    pub totals: Totals,
    pub matched: bool,
    pub had_error: bool,
    pub starts_with_sep: bool,
    pub set_printed_any: bool,
}

pub const ROOT_DFS_HI: usize = 4_611_686_018_427_387_904;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirSlot {
    pub dir_rel: Vec<u8>,
    pub dir_cstr: Vec<u8>,
    pub rel_off: u32,
    pub parent_dir_id: u32,
    pub parent_step_idx: u32,
    pub dfs_lo: usize,
    pub dfs_hi: usize,
    pub listed: bool,
    pub errors_emitted: bool,
    pub walk_errors: Vec<String>,
    pub plan: Vec<PlanStep>,
    pub batches: Vec<Option<BatchResult>>,
    pub batch_done: Vec<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirTask {
    pub dir_id: u32,
    pub dfs_key: usize,
    pub depth: u32,
    pub rel: Vec<u8>,
    pub path_cstr: Vec<u8>,
    pub rel_off: u32,
    /// Refcounted ignore snapshot (`dig_bank`, `0` = no inherited rules).
    pub dig_id: usize,
    pub ancestors: Vec<DevIno>,
    pub inline_ok: bool,
}

#[derive(Clone, Debug)]
pub struct FileBatch {
    pub names: Vec<u8>,
    pub spans: Vec<walker::RawDirItem>,
    pub order_pos: u32,
}

#[derive(Clone, Debug)]
pub struct FileTask {
    pub dir_id: u32,
    pub dfs_key: usize,
    pub step_idx: u32,
    pub batch_idx: u32,
    pub at: u32,
    pub names: Vec<u8>,
    pub spans: Vec<walker::RawDirItem>,
    pub reserved: usize,
    pub deferred_huge: bool,
}

#[derive(Clone, Debug)]
pub enum WorkItem {
    Dir(DirTask),
    Files(FileTask),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrontierFrame {
    pub dir_id: u32,
    pub step_idx: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingChildDir {
    pub rel: Vec<u8>,
    pub path_cstr: Vec<u8>,
    pub rel_off: u32,
    pub order_pos: u32,
}

#[derive()]
pub struct WalkState {
    pub dirs: Vec<DirSlot>,
    pub dig_bank: walker::DigBank,
    pub work_heap: Vec<WorkItem>,
    pub frontier: Vec<FrontierFrame>,
    pub coalesce_out: Vec<u8>,
    pub spare_out: Vec<u8>,
    pub free_bufs: Vec<Vec<u8>>,
    pub coalesce_err: Vec<String>,
    pub buffered_bytes: usize,
    pub in_flight_reserved: usize,
    pub active_flush_bytes: usize,
    pub peak_buffered_bytes: usize,
    pub pending_units: usize,
    pub parked_waiters: usize,
    pub flushing: bool,
    pub printed_any: bool,
    pub totals: Totals,
    pub matched: bool,
    pub had_error: bool,
    pub epipe: bool,
    pub write_errno: i32,
    pub flushes_done: usize,
    pub heap_scan_queue: Vec<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PopCfg {
    pub cancelled: bool,
    pub quiet: bool,
}

#[derive(Clone, Debug)]
pub enum PopOutcome {
    Work {
        item: WorkItem,
        out_buf: Vec<u8>,
        dir_rel: Vec<u8>,
        dir_cstr: Vec<u8>,
        rel_off: u32,
    },
    Wait,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WalkRunCfg {
    pub color: bool,
    pub sink_mode: SinkMode,
    pub caps: ReorderCaps,
    pub sub_batch_cap: usize,
    pub unit_reserve: usize,
    pub max_free_bufs: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlushLease {
    pub took: bool,
    pub out_chunk: Vec<u8>,
    pub err_chunk: Vec<String>,
    pub wake_n: usize,
    pub close_wake: bool,
}

pub fn new_dir_slot(
    parent_dir_id: u32,
    parent_step_idx: u32,
    dfs_lo: usize,
    dfs_hi: usize,
) -> DirSlot {
    DirSlot {
        dir_rel: Vec::new(),
        dir_cstr: Vec::new(),
        rel_off: 0,
        parent_dir_id,
        parent_step_idx,
        dfs_lo,
        dfs_hi,
        listed: false,
        errors_emitted: false,
        walk_errors: Vec::new(),
        plan: Vec::new(),
        batches: Vec::new(),
        batch_done: Vec::new(),
    }
}

#[inline]
pub fn live_reorder_bytes(st: &WalkState) -> usize {
    st.buffered_bytes + st.coalesce_out.len() + st.active_flush_bytes
}

pub fn is_exact_frontier_step(st: &WalkState, dir_id: u32, step_idx: u32) -> bool {
    if st.frontier.is_empty() {
        return false;
    }
    let f = st.frontier[st.frontier.len() - 1];
    let fd = f.dir_id as usize;
    fd < st.dirs.len() && st.dirs[fd].listed && f.dir_id == dir_id && f.step_idx == step_idx
}

pub fn is_exact_frontier_item(st: &WalkState, item: &WorkItem) -> bool {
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

/// Precomputed DFS-key pruning bounds for the active frontier frame.
/// Relies on `publish_dir_plan` keeping each child `DirSlot` nested in its parent's `[dfs_lo, dfs_hi]`
/// (half-open `[dfs_lo, dfs_hi)` for `WorkItem.dfs_key` when `dfs_hi > dfs_lo`, else `dfs_lo`),
/// and `work_heap` remaining a binary min-heap ordered by `work_item_key`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrontierBounds {
    pub dir_id: u32,
    pub step_idx: u32,
    pub has_slot: bool,
    pub f_step_lo: usize,
    pub f_hi: usize,
    pub f_hi_key: usize,
    pub has_exact: bool,
    pub exact_hi: usize,
}

pub fn frontier_bounds(st: &WalkState) -> FrontierBounds {
    let f = st.frontier[st.frontier.len() - 1];
    let fd = f.dir_id as usize;
    if fd >= st.dirs.len() {
        return FrontierBounds {
            dir_id: f.dir_id,
            step_idx: f.step_idx,
            has_slot: false,
            f_step_lo: 0,
            f_hi: usize::MAX,
            f_hi_key: usize::MAX,
            has_exact: false,
            exact_hi: 0,
        };
    }
    let f_lo = st.dirs[fd].dfs_lo;
    let f_hi = st.dirs[fd].dfs_hi;
    let f_hi_key: usize = if f_hi > f_lo { f_hi - 1 } else { f_hi };
    if !st.dirs[fd].listed {
        return FrontierBounds {
            dir_id: f.dir_id,
            step_idx: f.step_idx,
            has_slot: true,
            f_step_lo: f_lo,
            f_hi,
            f_hi_key,
            has_exact: true,
            exact_hi: f_lo,
        };
    }
    let n_steps = st.dirs[fd].plan.len();
    let step = f.step_idx as usize;
    let span: usize = f_hi.saturating_sub(f_lo);
    let stride: usize = if n_steps > 0 && n_steps < usize::MAX && span > n_steps {
        span / (n_steps + 1)
    } else {
        0
    };
    let f_step_lo: usize = if stride > 0 {
        if step <= n_steps {
            f_lo + stride * step
        } else {
            f_hi
        }
    } else {
        f_lo
    };
    let has_exact = true;
    let exact_hi: usize = if step < n_steps {
        match st.dirs[fd].plan[step] {
            PlanStep::SubDir { child_dir_id } => {
                let cid = child_dir_id as usize;
                if cid < st.dirs.len() {
                    st.dirs[cid].dfs_lo
                } else {
                    f_hi_key
                }
            }
            PlanStep::Files { .. } => f_step_lo,
        }
    } else {
        // Keep exact-match search conservative when `step_idx >= plan.len()` so parity with
        // `is_exact_frontier_item` (which does not check `plan.len()` for `.Files`) holds even
        // on synthetic out-of-plan heaps.
        f_hi_key
    };
    FrontierBounds {
        dir_id: f.dir_id,
        step_idx: f.step_idx,
        has_slot: true,
        f_step_lo,
        f_hi,
        f_hi_key,
        has_exact,
        exact_hi,
    }
}

pub fn is_under_frontier(st: &WalkState, item: &WorkItem, fb: FrontierBounds) -> bool {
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
    let cur_idx = cur as usize;
    if cur_idx >= st.dirs.len() {
        return false;
    }
    if fb.has_slot && (st.dirs[cur_idx].dfs_lo < fb.f_step_lo || st.dirs[cur_idx].dfs_hi > fb.f_hi)
    {
        return false;
    }
    let mut guard = st.dirs.len() + 1;
    while cur != 0 && guard > 0 {
        guard -= 1;
        let idx = cur as usize;
        if idx >= st.dirs.len() {
            return false;
        }
        let p = st.dirs[idx].parent_dir_id;
        if p == fb.dir_id {
            return st.dirs[idx].parent_step_idx >= fb.step_idx;
        }
        cur = p;
    }
    false
}

#[inline]
pub fn work_item_key(w: &WorkItem) -> usize {
    match w {
        WorkItem::Dir(d) => d.dfs_key,
        WorkItem::Files(f) => f.dfs_key,
    }
}

pub fn heap_sift_up(heap: &mut [WorkItem], start: usize) {
    let mut i = start;
    while i > 0 {
        let p = (i - 1) / 2;
        if work_item_key(&heap[i]) >= work_item_key(&heap[p]) {
            break;
        }
        heap.swap(i, p);
        i = p;
    }
}

pub fn work_heap_push(heap: &mut Vec<WorkItem>, item: WorkItem) {
    let i = heap.len();
    heap.push(item);
    heap_sift_up(heap, i);
}

pub fn work_heap_remove_at(heap: &mut Vec<WorkItem>, idx: usize) -> Option<WorkItem> {
    let n = heap.len();
    if idx >= n {
        return None;
    }
    let last = n - 1;
    if idx != last {
        heap.swap(idx, last);
    }
    let out = match heap.pop() {
        Some(v) => v,
        None => {
            return None;
        }
    };
    let m = heap.len();
    if idx < m {
        if idx > 0 && work_item_key(&heap[idx]) < work_item_key(&heap[(idx - 1) / 2]) {
            heap_sift_up(heap, idx);
        } else {
            let mut i = idx;
            loop {
                let l = i * 2 + 1;
                if l >= m {
                    break;
                }
                let r = l + 1;
                let s: usize = if r < m && work_item_key(&heap[r]) < work_item_key(&heap[l]) {
                    r
                } else {
                    l
                };
                if work_item_key(&heap[i]) <= work_item_key(&heap[s]) {
                    break;
                }
                heap.swap(i, s);
                i = s;
            }
        }
    }
    Some(out)
}

pub fn is_deferred_blocked(st: &WalkState, item: &WorkItem, live: usize, soft_cap: usize) -> bool {
    match item {
        WorkItem::Files(ft) => {
            ft.deferred_huge
                && live >= soft_cap
                && !is_exact_frontier_step(st, ft.dir_id, ft.step_idx)
        }
        WorkItem::Dir(_) => false,
    }
}

#[inline]
pub fn heap_key_admissible_branch(
    k: usize,
    fb: FrontierBounds,
    allow_under: bool,
    has_under: bool,
    best_key: usize,
) -> bool {
    (fb.has_exact && k <= fb.exact_hi)
        || (allow_under && k <= fb.f_hi_key && (!has_under || k < best_key))
}

pub fn find_admissible_index(
    st: &mut WalkState,
    cfg: WalkRunCfg,
    stop_on_first: bool,
) -> Option<(usize, bool)> {
    let len = st.work_heap.len();
    if len == 0 {
        return None;
    }
    let live = live_reorder_bytes(st);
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
    let allow_under = live + st.in_flight_reserved < cfg.caps.hard_cap;
    let fb = frontier_bounds(st);
    let mut under_idx: Option<usize> = None;
    let mut best_key = usize::MAX;
    let k0 = work_item_key(&st.work_heap[0]);
    let can_exact0 = fb.has_exact && k0 <= fb.exact_hi;
    let can_under0 = allow_under && k0 <= fb.f_hi_key;
    if !can_exact0 && !can_under0 {
        return None;
    }
    if can_under0
        && !is_deferred_blocked(st, &st.work_heap[0], live, cfg.caps.soft_cap)
        && is_under_frontier(st, &st.work_heap[0], fb)
    {
        if stop_on_first {
            return Some((0, false));
        }
        under_idx = Some(0);
        best_key = k0;
    }
    let mut has_under = under_idx.is_some();
    if len == 1 || (!can_exact0 && has_under) {
        return under_idx.map(|j| (j, false));
    }
    let push1 = heap_key_admissible_branch(
        work_item_key(&st.work_heap[1]),
        fb,
        allow_under,
        has_under,
        best_key,
    );
    let push2 = len > 2
        && heap_key_admissible_branch(
            work_item_key(&st.work_heap[2]),
            fb,
            allow_under,
            has_under,
            best_key,
        );
    if !push1 && !push2 {
        return under_idx.map(|j| (j, false));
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
    let mut head: usize = 0;
    while head < st.heap_scan_queue.len() {
        let i = st.heap_scan_queue[head];
        head += 1;
        let k = work_item_key(&st.work_heap[i]);
        let can_exact = fb.has_exact && k <= fb.exact_hi;
        let can_under = allow_under && k <= fb.f_hi_key && (!has_under || k < best_key);
        if !can_exact && !can_under {
            continue;
        }
        if can_exact && is_exact_frontier_item(st, &st.work_heap[i]) {
            return Some((i, true));
        }
        if can_under
            && !is_deferred_blocked(st, &st.work_heap[i], live, cfg.caps.soft_cap)
            && is_under_frontier(st, &st.work_heap[i], fb)
        {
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
        let l = i * 2 + 1;
        if l < len {
            if heap_key_admissible_branch(
                work_item_key(&st.work_heap[l]),
                fb,
                allow_under,
                has_under,
                best_key,
            ) {
                st.heap_scan_queue.push(l);
            }
            let r = l + 1;
            if r < len
                && heap_key_admissible_branch(
                    work_item_key(&st.work_heap[r]),
                    fb,
                    allow_under,
                    has_under,
                    best_key,
                )
            {
                st.heap_scan_queue.push(r);
            }
        }
    }
    under_idx.map(|j| (j, false))
}

pub fn wake_budget_for(qlen: usize, parked: usize, room: usize, unit_res: usize) -> usize {
    let by_mem: usize = room.checked_div(unit_res).map_or(qlen, |n| n + 1);
    let mut cap: usize = if qlen < by_mem { qlen } else { by_mem };
    if parked < cap {
        cap = parked;
    }
    if cap == 0 { 1 } else { cap }
}

pub fn admissible_wake_budget(st: &mut WalkState, cfg: WalkRunCfg) -> usize {
    let qlen = st.work_heap.len();
    if qlen == 0 || st.parked_waiters == 0 {
        return 0;
    }
    if find_admissible_index(st, cfg, true).is_none() {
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
    wake_budget_for(qlen, st.parked_waiters, ceiling - used, cfg.unit_reserve)
}

pub fn pop_work_item(st: &mut WalkState, cfg: WalkRunCfg, pcfg: PopCfg) -> PopOutcome {
    if pcfg.cancelled || st.epipe || st.write_errno != 0 {
        let dropped = st.work_heap.len();
        release_heap_digs(st);
        st.work_heap.clear();
        st.pending_units = st.pending_units.saturating_sub(dropped);
        return PopOutcome::Done;
    }
    if st.pending_units == 0 {
        return PopOutcome::Done;
    }
    if let Some((idx, is_exact)) = find_admissible_index(st, cfg, false)
        && let Some(item) = work_heap_remove_at(&mut st.work_heap, idx)
    {
        return match item {
            WorkItem::Dir(dt) => {
                let inl = cfg.caps.soft_cap >= 131_072
                    && live_reorder_bytes(st) + st.in_flight_reserved < cfg.caps.soft_cap;
                let dob = if inl && !pcfg.quiet {
                    st.free_bufs.pop().unwrap_or_default()
                } else {
                    Vec::new()
                };
                PopOutcome::Work {
                    item: WorkItem::Dir(DirTask {
                        inline_ok: inl,
                        ..dt
                    }),
                    out_buf: dob,
                    dir_rel: Vec::new(),
                    dir_cstr: Vec::new(),
                    rel_off: 0,
                }
            }
            WorkItem::Files(ft) => {
                let resv: usize = if is_exact { 0 } else { cfg.unit_reserve };
                st.in_flight_reserved += resv;
                let ob = if pcfg.quiet {
                    Vec::new()
                } else {
                    st.free_bufs.pop().unwrap_or_default()
                };
                let ds_i = ft.dir_id as usize;
                PopOutcome::Work {
                    item: WorkItem::Files(FileTask {
                        reserved: resv,
                        ..ft
                    }),
                    out_buf: ob,
                    dir_rel: st.dirs[ds_i].dir_rel.clone(),
                    dir_cstr: st.dirs[ds_i].dir_cstr.clone(),
                    rel_off: st.dirs[ds_i].rel_off,
                }
            }
        };
    }
    st.parked_waiters += 1;
    PopOutcome::Wait
}

pub fn push_group_sep_if_needed(dst: &mut Vec<u8>, opts: &Options) -> usize {
    // An inter-file gap is a printed record, so `--null-data` ends it with NUL, never a stray `\n`.
    if use_heading(opts) {
        dst.push(record_term(opts));
        1
    } else if matches!(file_shape(opts), Shape::Context) && !opts.json {
        match &opts.context_separator {
            Some(sep) => {
                dst.extend_from_slice(sep.as_bytes());
                if opts.crlf {
                    dst.extend_from_slice("\r\n".as_bytes());
                } else {
                    dst.push(record_term(opts));
                }
                sep.len() + (if opts.crlf { 2 } else { 1 })
            }
            None => 0,
        }
    } else {
        0
    }
}

pub fn recycle_buf(st: &mut WalkState, buf: Vec<u8>, max_free: usize) {
    if buf.capacity() > 0 && buf.capacity() <= SUB_BATCH_MAX && st.free_bufs.len() < max_free {
        let mut b = buf;
        b.clear();
        st.free_bufs.push(b);
    }
}

pub fn take_batch_slot(slots: &mut Vec<Option<BatchResult>>, idx: usize) -> Option<BatchResult> {
    let tail = slots.len();
    slots.push(None);
    slots.swap(idx, tail);
    slots.pop().unwrap_or_default()
}

pub fn append_batch_to_coalesce(
    st: &mut WalkState,
    batch: &mut BatchResult,
    opts: &Options,
    max_free: usize,
) {
    st.totals.add(batch.totals);
    if batch.matched {
        st.matched = true;
    }
    if batch.had_error {
        st.had_error = true;
    }
    st.coalesce_err.append(&mut std::mem::take(&mut batch.errs));
    if !opts.quiet && !batch.out.is_empty() {
        let sep = st.printed_any
            && batch.starts_with_sep
            && (use_heading(opts) || (matches!(file_shape(opts), Shape::Context) && !opts.json));
        if st.coalesce_out.is_empty() && !sep {
            let old = std::mem::take(&mut st.coalesce_out);
            st.coalesce_out = std::mem::take(&mut batch.out);
            batch.out = old;
        } else {
            if sep {
                let _ = push_group_sep_if_needed(&mut st.coalesce_out, opts);
            }
            st.coalesce_out.extend_from_slice(&batch.out[..]);
        }
    }
    if batch.set_printed_any {
        st.printed_any = true;
    }
    let swapped = std::mem::take(&mut batch.out);
    batch.out = Vec::new();
    recycle_buf(st, swapped, max_free);
}

pub fn store_or_merge_dir_batch(
    st: &mut WalkState,
    d_idx: usize,
    b_idx: usize,
    incoming: BatchResult,
    is_done: bool,
    opts: &Options,
    max_free: usize,
) {
    if d_idx >= st.dirs.len() || b_idx >= st.dirs[d_idx].batches.len() {
        return;
    }
    let mut batch = incoming;
    if opts.stop_on_match() && batch.matched {
        st.matched = true;
        release_heap_digs(st);
        st.work_heap.clear();
        st.pending_units = 0;
    }
    st.buffered_bytes += batch.out.len();
    let merged = match take_batch_slot(&mut st.dirs[d_idx].batches, b_idx) {
        None => batch,
        Some(prev_in) => {
            let mut prev = prev_in;
            prev.totals.add(batch.totals);
            if batch.matched {
                prev.matched = true;
            }
            if batch.had_error {
                prev.had_error = true;
            }
            prev.errs.append(&mut std::mem::take(&mut batch.errs));
            if !opts.quiet && !batch.out.is_empty() {
                if prev.set_printed_any && batch.starts_with_sep {
                    st.buffered_bytes += push_group_sep_if_needed(&mut prev.out, opts);
                }
                prev.out.extend_from_slice(&batch.out[..]);
            }
            if !prev.set_printed_any {
                prev.starts_with_sep = batch.starts_with_sep;
            }
            if batch.set_printed_any {
                prev.set_printed_any = true;
            }
            recycle_buf(st, batch.out, max_free);
            prev
        }
    };
    st.dirs[d_idx].batches[b_idx] = Some(merged);
    if is_done {
        st.dirs[d_idx].batch_done[b_idx] = true;
    }
    let peak = live_reorder_bytes(st);
    if peak > st.peak_buffered_bytes {
        st.peak_buffered_bytes = peak;
    }
}

pub fn drain_frontier_into_coalesce(
    st: &mut WalkState,
    opts: &Options,
    max_coalesce: usize,
    max_free: usize,
) {
    while !st.frontier.is_empty() {
        let top = st.frontier.len() - 1;
        let dir_id = st.frontier[top].dir_id as usize;
        let step = st.frontier[top].step_idx as usize;
        if dir_id >= st.dirs.len() || !st.dirs[dir_id].listed {
            break;
        }
        if !st.dirs[dir_id].errors_emitted {
            st.dirs[dir_id].errors_emitted = true;
            if !st.dirs[dir_id].walk_errors.is_empty() {
                st.had_error = true;
                if !opts.no_messages {
                    for bad in &st.dirs[dir_id].walk_errors {
                        st.coalesce_err.push(fmt_walk_err(bad));
                    }
                }
                st.dirs[dir_id].walk_errors.clear();
            }
        }
        if step >= st.dirs[dir_id].plan.len() {
            // Drop, don't `clear()`: a finished directory's plan, batch slots and path buffers are
            // dead, and `clear()` kept their capacity for the whole run (a kernel tree retains
            // every listed directory's batch slots that way).
            st.dirs[dir_id].plan = Vec::new();
            st.dirs[dir_id].batches = Vec::new();
            st.dirs[dir_id].batch_done = Vec::new();
            st.dirs[dir_id].dir_rel = Vec::new();
            st.dirs[dir_id].dir_cstr = Vec::new();
            st.frontier.truncate(top);
            continue;
        }
        match st.dirs[dir_id].plan[step] {
            PlanStep::SubDir { child_dir_id } => {
                st.frontier[top].step_idx = (step + 1) as u32;
                st.frontier.push(FrontierFrame {
                    dir_id: child_dir_id,
                    step_idx: 0,
                });
            }
            PlanStep::Files { batch_idx } => {
                let b_idx = batch_idx as usize;
                let has_chunk = st.dirs[dir_id].batches[b_idx].is_some();
                let is_done = st.dirs[dir_id].batch_done[b_idx];
                if (!has_chunk && !is_done) || (has_chunk && st.coalesce_out.len() >= max_coalesce)
                {
                    break;
                }
                if has_chunk && let Some(res) = take_batch_slot(&mut st.dirs[dir_id].batches, b_idx)
                {
                    let mut bres = res;
                    let ol = bres.out.len();
                    st.buffered_bytes = st.buffered_bytes.saturating_sub(ol);
                    append_batch_to_coalesce(st, &mut bres, opts, max_free);
                }
                if is_done {
                    st.frontier[top].step_idx = (step + 1) as u32;
                } else {
                    break;
                }
            }
        }
    }
}

/// Progressive live flush threshold (`1K -> 1K -> 8K -> 64K -> cap`) so `head -n 5` hits `EPIPE`
/// immediately while full-tree runs coalesce into `cap` steady-state writes.
#[inline]
pub fn progressive_flush_threshold(flushes_done: usize, cap: usize, sink_mode: SinkMode) -> usize {
    if matches!(sink_mode, SinkMode::Buffer) {
        return cap;
    }
    let step: usize = if flushes_done < 2 {
        1024
    } else if flushes_done == 2 {
        8192
    } else if flushes_done == 3 {
        65536
    } else {
        cap
    };
    if step < cap { step } else { cap }
}

pub fn should_take_flush(st: &WalkState, cfg: WalkRunCfg) -> bool {
    if st.flushing || st.epipe || st.write_errno != 0 {
        return false;
    }
    if !st.coalesce_err.is_empty() {
        return true;
    }
    let out_len = st.coalesce_out.len();
    out_len > 0
        && (st.pending_units == 0
            || matches!(cfg.sink_mode, SinkMode::LineFlush)
            || out_len
                >= progressive_flush_threshold(
                    st.flushes_done,
                    cfg.caps.flush_bytes,
                    cfg.sink_mode,
                )
            || live_reorder_bytes(st) >= cfg.caps.soft_cap)
}

pub fn claim_flush_and_wakes(st: &mut WalkState, opts: &Options, cfg: WalkRunCfg) -> FlushLease {
    if st.epipe || st.write_errno != 0 {
        release_heap_digs(st);
        st.work_heap.clear();
        st.pending_units = 0;
        return FlushLease {
            took: false,
            out_chunk: Vec::new(),
            err_chunk: Vec::new(),
            wake_n: 0,
            close_wake: true,
        };
    }
    drain_frontier_into_coalesce(st, opts, cfg.caps.flush_bytes * 2, cfg.max_free_bufs);
    let mut took = false;
    let mut out_chunk = Vec::new();
    let mut err_chunk: Vec<String> = Vec::new();
    if should_take_flush(st, cfg) {
        st.flushing = true;
        st.flushes_done += 1;
        took = true;
        st.active_flush_bytes = st.coalesce_out.len();
        let next_coal = if st.spare_out.capacity() > 0 {
            let mut sp = std::mem::take(&mut st.spare_out);
            st.spare_out = Vec::new();
            sp.clear();
            sp
        } else {
            Vec::with_capacity(cfg.caps.flush_bytes)
        };
        out_chunk = std::mem::take(&mut st.coalesce_out);
        st.coalesce_out = next_coal;
        err_chunk = std::mem::take(&mut st.coalesce_err);
        st.coalesce_err = Vec::new();
    }
    let close_wake = st.pending_units == 0 || st.epipe || st.write_errno != 0;
    let mut wake_n: usize = 0;
    if !close_wake && st.parked_waiters > 0 {
        let budget = admissible_wake_budget(st, cfg);
        if budget > 0 {
            wake_n = budget;
            st.parked_waiters -= budget;
        }
    }
    FlushLease {
        took,
        out_chunk,
        err_chunk,
        wake_n,
        close_wake,
    }
}

pub fn run_flush_lease(
    initial: FlushLease,
    walk_mutex: &sync::Mutex<WalkState>,
    wake_ch: &sync::Channel<()>,
    captured_out: &sync::Mutex<Vec<u8>>,
    tok: tasks::CancelToken,
    opts: &Options,
    cfg: WalkRunCfg,
) {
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
    let mut cur_out = initial.out_chunk;
    let mut cur_err = initial.err_chunk;
    loop {
        for msg in &cur_err {
            sys::Stdio::eprintln(msg);
        }
        cur_err.clear();
        if !cur_out.is_empty() {
            if matches!(cfg.sink_mode, SinkMode::Buffer) {
                let sl = &cur_out[..];
                captured_out.with(|dst: &mut Vec<u8>| {
                    dst.extend_from_slice(sl);
                });
            } else {
                let werr = match (|| -> Result<i32, os::Errno> {
                    os::write_raw_all(1, &cur_out[..])?;
                    Ok(0)
                })() {
                    Ok(v) => v,
                    Err(os::Errno { code }) => code,
                };
                if werr != 0 {
                    walk_mutex.with(|st: &mut WalkState| {
                        if werr == os::EPIPE {
                            st.epipe = true;
                        } else {
                            st.write_errno = werr;
                        }
                        st.flushing = false;
                        st.active_flush_bytes = 0;
                        release_heap_digs(st);
                        st.work_heap.clear();
                        st.pending_units = 0;
                    });
                    tok.cancel();
                    wake_ch.close();
                    return;
                }
            }
        }
        cur_out.clear();
        let mut ret_hold: Vec<Vec<u8>> = vec![cur_out];
        let next = walk_mutex.with(|st: &mut WalkState| {
            let rb = ret_hold.pop().unwrap_or_default();
            finish_flush_step_state(st, opts, cfg, rb)
        });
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

pub fn publish_dir_plan(
    st: &mut WalkState,
    dir_id: u32,
    dir_depth: u32,
    dir_rel: Vec<u8>,
    dir_cstr: Vec<u8>,
    rel_off: u32,
    ig: walker::DirIgnore,
    dir_ancestors: Vec<DevIno>,
    walk_errors: Vec<String>,
    subdirs: Vec<PendingChildDir>,
    batches: Vec<FileBatch>,
    total_steps: u32,
    inline_b0: Option<BatchResult>,
    consume_self: bool,
    opts: &Options,
    max_free: usize,
) {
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
    let d_idx = dir_id as usize;
    let n_steps = total_steps as usize;
    let mut s_vec = subdirs;
    let mut b_vec = batches;
    let has_inline_b0 = inline_b0.is_some();
    // One snapshot for every child directory instead of one accumulated clone per queued child.
    let dig_id: usize = if !s_vec.is_empty() {
        bank_publish(&mut st.dig_bank, ig, s_vec.len())
    } else {
        let _ = ig;
        0
    };
    let mut plan = vec![PlanStep::Files { batch_idx: 0 }; n_steps];
    let mut batch_slots = Vec::with_capacity(b_vec.len());
    let mut batch_done = Vec::with_capacity(b_vec.len());
    for _bi in 0..b_vec.len() {
        batch_slots.push(None);
        batch_done.push(false);
    }
    let p_lo = st.dirs[d_idx].dfs_lo;
    let p_hi = st.dirs[d_idx].dfs_hi;
    let p_span: usize = p_hi.saturating_sub(p_lo);
    let stride: usize = if n_steps > 0 && p_span > n_steps {
        p_span / (n_steps + 1)
    } else {
        0
    };
    let mut child_ids = Vec::with_capacity(s_vec.len());
    for si in 0..s_vec.len() {
        let cid = st.dirs.len() as u32;
        let sp = s_vec[si].order_pos;
        let c_lo: usize = if stride > 0 {
            p_lo + stride * sp as usize
        } else {
            p_lo
        };
        let c_hi: usize = if stride > 0 { c_lo + stride } else { p_hi };
        st.dirs.push(new_dir_slot(dir_id, sp, c_lo, c_hi));
        plan[sp as usize] = PlanStep::SubDir { child_dir_id: cid };
        child_ids.push(cid);
    }
    for bi in 0..b_vec.len() {
        plan[b_vec[bi].order_pos as usize] = PlanStep::Files {
            batch_idx: bi as u32,
        };
    }
    st.dirs[d_idx].dir_rel = dir_rel;
    st.dirs[d_idx].dir_cstr = dir_cstr;
    st.dirs[d_idx].rel_off = rel_off;
    st.dirs[d_idx].walk_errors = walk_errors;
    st.dirs[d_idx].plan = plan;
    st.dirs[d_idx].batches = batch_slots;
    st.dirs[d_idx].batch_done = batch_done;
    st.dirs[d_idx].listed = true;
    if let Some(ib) = inline_b0 {
        store_or_merge_dir_batch(st, d_idx, 0, ib, true, opts, max_free);
    }
    let queued_batches: usize = if has_inline_b0 && !b_vec.is_empty() {
        b_vec.len() - 1
    } else {
        b_vec.len()
    };
    st.pending_units += s_vec.len() + queued_batches;
    if consume_self && st.pending_units > 0 {
        st.pending_units -= 1;
    }
    let mut pos = total_steps;
    while pos > 0 {
        pos -= 1;
        let sr = s_vec.len();
        let br = b_vec.len();
        let key: usize = if stride > 0 {
            p_lo + stride * pos as usize
        } else {
            p_lo
        };
        if sr > 0 && s_vec[sr - 1].order_pos == pos {
            let cid = child_ids[sr - 1];
            if let Some(sd) = s_vec.pop() {
                work_heap_push(
                    &mut st.work_heap,
                    WorkItem::Dir(DirTask {
                        dir_id: cid,
                        dfs_key: key,
                        depth: dir_depth + 1,
                        rel: sd.rel,
                        path_cstr: sd.path_cstr,
                        rel_off: sd.rel_off,
                        inline_ok: false,
                        dig_id,
                        ancestors: clone_dev_inos(&dir_ancestors[..]),
                    }),
                );
            }
        } else if br > 0 && b_vec[br - 1].order_pos == pos {
            let b_idx = (br - 1) as u32;
            if let Some(pb) = b_vec.pop()
                && !(has_inline_b0 && b_idx == 0)
            {
                work_heap_push(
                    &mut st.work_heap,
                    WorkItem::Files(FileTask {
                        dir_id,
                        dfs_key: key,
                        step_idx: pos,
                        batch_idx: b_idx,
                        at: 0,
                        names: pb.names,
                        spans: pb.spans,
                        reserved: 0,
                        deferred_huge: false,
                    }),
                );
            }
        }
    }
}

pub fn take_worker_out_buf(walk_mutex: &sync::Mutex<WalkState>, quiet: bool) -> Vec<u8> {
    if quiet {
        return Vec::new();
    }
    walk_mutex.with(|st: &mut WalkState| st.free_bufs.pop().unwrap_or_default())
}

/// Pure state transition completing one stdout flush step and claiming any chained flush or wakes.
pub fn finish_flush_step_state(
    st: &mut WalkState,
    opts: &Options,
    cfg: WalkRunCfg,
    recycled_out: Vec<u8>,
) -> FlushLease {
    st.flushing = false;
    st.active_flush_bytes = 0;
    if st.spare_out.capacity() == 0 && recycled_out.capacity() <= cfg.caps.flush_bytes * 4 {
        st.spare_out = recycled_out;
    }
    claim_flush_and_wakes(st, opts, cfg)
}

/// Pure state transition posting a completed (or partial) `BatchResult` into `st` and claiming
/// any resulting flush lease and worker wake budget.
pub fn finish_batch_chunk_state(
    st: &mut WalkState,
    opts: &Options,
    cfg: WalkRunCfg,
    dir_id: u32,
    batch_idx: u32,
    batch: BatchResult,
    is_done: bool,
    release_resv: usize,
    continuation: Option<FileTask>,
) -> FlushLease {
    if release_resv > 0 {
        st.in_flight_reserved = st.in_flight_reserved.saturating_sub(release_resv);
    }
    if st.epipe || st.write_errno != 0 {
        let _ = batch;
        let _ = continuation;
        release_heap_digs(st);
        st.work_heap.clear();
        st.pending_units = 0;
        return FlushLease {
            took: false,
            out_chunk: Vec::new(),
            err_chunk: Vec::new(),
            wake_n: 0,
            close_wake: true,
        };
    }
    if is_done {
        if st.pending_units > 0 {
            st.pending_units -= 1;
        }
        let _ = continuation;
    } else if let Some(next_ft) = continuation {
        work_heap_push(&mut st.work_heap, WorkItem::Files(next_ft));
    }
    if is_done
        || !batch.out.is_empty()
        || !batch.errs.is_empty()
        || batch.totals.searches > 0
        || batch.matched
        || batch.had_error
    {
        store_or_merge_dir_batch(
            st,
            dir_id as usize,
            batch_idx as usize,
            batch,
            is_done,
            opts,
            cfg.max_free_bufs,
        );
    }
    claim_flush_and_wakes(st, opts, cfg)
}

pub fn post_batch_chunk(
    walk_mutex: &sync::Mutex<WalkState>,
    wake_ch: &sync::Channel<()>,
    captured_out: &sync::Mutex<Vec<u8>>,
    tok: tasks::CancelToken,
    opts: &Options,
    cfg: WalkRunCfg,
    dir_id: u32,
    batch_idx: u32,
    batch: BatchResult,
    is_done: bool,
    release_resv: usize,
    continuation: Option<FileTask>,
) {
    let mut b_hold: Vec<BatchResult> = vec![batch];
    let mut c_hold: Vec<FileTask> = Vec::new();
    if let Some(cont) = continuation {
        c_hold.push(cont);
    }
    let lease = walk_mutex.with(|st: &mut WalkState| {
        let cont_opt: Option<FileTask> =
            (|| -> Result<Option<FileTask>, NotFound> { Ok(Some(c_hold.pop().ok_or(NotFound)?)) })(
            )
            .unwrap_or(None);
        let Some(bres) = b_hold.pop() else {
            return claim_flush_and_wakes(st, opts, cfg);
        };
        finish_batch_chunk_state(
            st,
            opts,
            cfg,
            dir_id,
            batch_idx,
            bres,
            is_done,
            release_resv,
            cont_opt,
        )
    });
    run_flush_lease(lease, walk_mutex, wake_ch, captured_out, tok, opts, cfg);
}
