//! `apps/bjq/paths.blood`.
use crate::*;

/// One step of an assignment path: an object member, an array index (negative counting from the
/// end, kept as written), a slice of an array, or the `nan` index a path array may spell. jq
/// reads a NaN index as "no such element" and refuses to write one; keeping it distinct is what
/// lets `getpath([nan])` answer null without turning a real index into 0.
#[derive(Clone, Debug)]
pub(crate) enum PathStep {
    Key(Str),
    Idx {
        at: i64,
        spelling: Option<Str>,
    },
    Range {
        start: Option<SliceBound>,
        end: Option<SliceBound>,
        raw: Option<Value>,
    },
    NaN,
    Raw(Value),
}

pub(crate) fn array_step(at: i64) -> PathStep {
    PathStep::Idx { at, spelling: None }
}

pub(crate) fn range_step(start: Option<SliceBound>, end: Option<SliceBound>) -> PathStep {
    PathStep::Range {
        start,
        end,
        raw: None,
    }
}

/// jq uses the integer part to index but path(.[1.5]) emits the original number.
pub(crate) fn number_step(text: &str) -> PathStep {
    if is_nan_text(text) {
        return PathStep::NaN;
    }
    PathStep::Idx {
        at: index_int_of(text),
        spelling: Some(rt::owned(&text)),
    }
}

#[derive(Debug)]
pub(crate) struct Path {
    pub steps: Vec<PathStep>,
}

/// The largest array index any writer will materialize, jq's own headroom: an index past it is
/// `Array index too large`, refused before a single null is padded. jq 1.7.1 itself tries to
/// allocate here and dies; both array writers share this one check so neither can drift.
pub(crate) const MAX_ARRAY_INDEX: i64 = 536_870_911;

/// Refuses a negative index past the start of an array, and any index a writer would have to pad
/// to. Read-only paths keep answering `null`, as jq does.
pub(crate) fn check_array_index(index: i64) -> Result<(), Fault> {
    if index < 0 {
        return Err(runtime("Out of bounds negative array index"));
    }
    if index > MAX_ARRAY_INDEX {
        return Err(runtime("Array index too large"));
    };
    Ok(())
}

pub(crate) fn simple_step(ast: &Ast, stage: NodeId) -> Option<(PathStep, bool)> {
    match &ast.nodes[stage.raw as usize] {
        Node::Field { name, optional } => Some((PathStep::Key(rt::owned(&name)), *optional)),
        Node::Index { index, optional } => Some((array_step(*index), *optional)),
        Node::Slice { from, to, optional } => Some((range_step(*from, *to), *optional)),
        _ => None,
    }
}

#[derive(Debug)]
pub(crate) enum PathTargetMode {
    Collect,
    Stream { conts: Vec<Cont>, at: u64 },
}

#[derive(Debug)]
pub(crate) struct PathTarget {
    pub mode: PathTargetMode,
    pub stop: Option<u64>,
    pub escaped: bool,
    pub paths: Vec<Path>,
    pub projections: Vec<Vec<Projection>>,
    pub sink: Vec<EvalSink>,
}

#[inline]
pub(crate) fn path_target_len(t: &PathTarget) -> u64 {
    if matches!(t.mode, PathTargetMode::Collect) {
        t.paths.len() as u64
    } else if !t.sink.is_empty() {
        sink_len(&t.sink[0])
    } else {
        0
    }
}

#[inline]
pub(crate) fn path_target_done(ast: &Ast, t_idx: u64) -> bool {
    let t = &ast.path_targets[t_idx as usize];
    if !matches!(t.mode, PathTargetMode::Collect) && t.sink.is_empty() {
        return true;
    }
    limit_reached(path_target_len(t), t.stop)
}

pub(crate) fn path_target_emit(
    ast: &mut Ast,
    prefix: &Vec<PathStep>,
    t_idx: u64,
) -> Result<(), Fault> {
    if path_target_done(ast, t_idx) {
        return Ok(());
    }
    let stop = ast.path_targets[t_idx as usize].stop;
    let (cs, stream_at) = match ast.path_targets[t_idx as usize].mode {
        PathTargetMode::Collect => {
            ast.path_targets[t_idx as usize].paths.push_grown(Path {
                steps: rt::clone_vec(prefix),
            });
            return Ok(());
        }
        PathTargetMode::Stream { ref conts, at } => (rt::clone_vec(conts), at),
    };
    let val = path_value_of(prefix);
    let mut s = ast.path_targets[t_idx as usize]
        .sink
        .pop()
        .expect("pop of an empty buffer");
    let err_opt: Option<Fault> = match 'try_1: {
        // Delta 2 covers a dynamic slice's synthesized `{start, end}` object plus the path array.
        let guarded = match guard_container_depth(ast, val, 2) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        match eval_pipe_owned_limited(ast, &cs, stream_at, guarded, stop, &mut s) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(err) => Some(err.clone()),
    };
    ast.path_targets[t_idx as usize].sink.push_grown(s);
    if let Some(err) = &err_opt {
        ast.path_targets[t_idx as usize].escaped = true;
        return Err(err.clone());
    };
    Ok(())
}

/// jq 1.8.2 raises `Invalid path expression ...` only at `INDEX`/`INDEX_OPT`,
/// `EACH`/`EACH_OPT`, or `PATH_END` (`src/execute.c:646,685,732`), formatting both
/// key and target previews through `char[30]` (`limit = 29`).
pub(crate) fn fail_invalid_path_result(v: &Value) -> Result<(), Fault> {
    let text = preview_json(v, 29);
    Err(runtime(&rt::text(&[
        &"Invalid path expression with result ",
        &text,
    ])))
}

pub(crate) fn fail_invalid_path_iterate(v: &Value) -> Result<(), Fault> {
    let text = preview_json(v, 29);
    Err(runtime(&rt::text(&[
        &"Invalid path expression near attempt to iterate through ",
        &text,
    ])))
}

pub(crate) fn fail_invalid_path_access(step: &PathStep, v: &Value) -> Result<(), Fault> {
    let key = preview_json(&path_step_value(step), 29);
    let text = preview_json(v, 29);
    Err(runtime(&rt::text(&[
        &"Invalid path expression near attempt to access element ",
        &key,
        &" of ",
        &text,
    ])))
}

/// Updates `det_box` (`len == 0` when `path_intact`, `len == 1` when detached)
/// with a newly produced spine value `v`. In jq 1.8.2 (`jv_identical`), unallocated
/// immediates (`null`, `true`, `false`) equal to `at_path` preserve `path_intact`.
pub(crate) fn set_detached_box(at_path: &Value, v: Value, det_box: &mut Vec<Value>) {
    drain_buf_iter(det_box);
    if matches!(v, Value::Null | Value::Bool(_)) && value_eq(&v, at_path) {
        drop_value_iter(v);
    } else {
        det_box.push_grown(v);
    }
}

pub(crate) fn path_subexpr_into(
    ast: &mut Ast,
    id: NodeId,
    at_path: &Value,
    detached: &[Value],
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if !detached.is_empty() {
        eval_into(ast, id, &detached[0], out)
    } else {
        eval_into(ast, id, at_path, out)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PathContKind {
    Step,
    TryExit(u64),
    Alt(u64),
    Take(u64),
    Skip { slot: u64, want: Option<u64> },
    BadCount(u64),
    Project { proj_id: u64, rev_at: u64 },
    WhileNext { cond: NodeId, update: NodeId },
    UntilNext { cond: NodeId, next: NodeId },
    RecurseNext { step: NodeId, cond: Option<NodeId> },
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PathCont {
    pub id: NodeId,
    pub env: u64,
    pub kind: PathContKind,
}

pub(crate) fn pconts_of(ast: &Ast, ids: &Vec<NodeId>) -> Vec<PathCont> {
    let mut out = Vec::with_capacity(ids.len());
    for &id in ids.iter() {
        out.push_grown(PathCont {
            id,
            env: ast.cur,
            kind: PathContKind::Step,
        });
    }
    out
}

pub(crate) fn pconts_prefix(head: PathCont, tail: &Vec<PathCont>, at: u64) -> Vec<PathCont> {
    let mut out = Vec::with_capacity((1 + tail.len() as u64 - at) as usize);
    out.push_grown(head);
    for i in at..tail.len() as u64 {
        out.push_grown(tail[i as usize]);
    }
    out
}

/// Suspended continuation frame for a multi-output sub-operand inside `path(...)`,
/// `del(...)`, `pick(...)`, or `|=` / `=` / `op=`. Single-output (`Flow.Single`)
/// sub-operands bypass this path with zero allocations.
#[derive(Clone, Copy, Debug)]
pub(crate) enum PathOpKind {
    BracketKey {
        next: NodeId,
        optional: bool,
    },
    SliceStart {
        next: NodeId,
        to: Option<NodeId>,
        optional: bool,
    },
    SliceEnd {
        next: NodeId,
        start_slot: u64,
        optional: bool,
    },
    NthKey,
    GetpathArg,
    SelectCond,
    IfCond {
        then: NodeId,
        els: NodeId,
    },
    BindVal,
    CallArg {
        func: u64,
        call_frame: u64,
        next: u64,
    },
    CountArg {
        op: Builtin,
        expr: NodeId,
    },
    WhileCond {
        cond: NodeId,
        update: NodeId,
    },
    UntilCond {
        cond: NodeId,
        next: NodeId,
    },
    RecurseCond {
        step: NodeId,
        cond: NodeId,
    },
    DetachedVal,
}

#[derive(Debug)]
pub(crate) struct PathOpFrame {
    pub id: NodeId,
    pub(crate) kind: Option<PathOpKind>,
    pub t_idx: u64,
    pub pconts: Vec<PathCont>,
    pub at: u64,
    pub base_prefix: u64,
    pub base_rev: u64,
    pub escaped_try: Option<u64>,
    pub prefix: Vec<Vec<PathStep>>,
    pub rev: Vec<Vec<Projection>>,
    pub at_holder: Vec<Value>,
    pub det_holder: Vec<Value>,
}

#[derive(Debug)]
pub(crate) struct PathOpState {
    pub(crate) id: NodeId,
    pub(crate) kind: Option<PathOpKind>,
    pub(crate) t_idx: u64,
    pub(crate) at: u64,
    pub(crate) base_prefix: u64,
    pub(crate) base_rev: u64,
    pub(crate) pconts: Vec<PathCont>,
    pub(crate) prefix: Vec<PathStep>,
    pub(crate) rev: Vec<Vec<Projection>>,
    pub(crate) at_holder: Vec<Value>,
    pub(crate) det_holder: Vec<Value>,
    pub(crate) saved_try_escape: Option<u64>,
}

#[inline]
pub(crate) fn path_operand_done(ast: &Ast, slot: u64) -> bool {
    path_target_done(ast, ast.path_ops[slot as usize].t_idx)
}

pub(crate) fn merge_try_escape(dst: &mut Option<u64>, src: Option<u64>) {
    if let Some(e) = src {
        match *dst {
            Some(prev) => {
                if e < prev {
                    *dst = Some(e);
                }
            }
            None => {
                *dst = Some(e);
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PathEscape {
    Open,
    Escaped,
}

pub(crate) fn path_op_escape(ast: &Ast, slot: u64) -> PathEscape {
    if ast.path_targets[ast.path_ops[slot as usize].t_idx as usize].escaped {
        PathEscape::Escaped
    } else {
        PathEscape::Open
    }
}

pub(crate) fn path_op_restore_escape(ast: &mut Ast, slot: u64, state: PathEscape) {
    ast.path_targets[ast.path_ops[slot as usize].t_idx as usize].escaped =
        matches!(state, PathEscape::Escaped);
    ast.path_ops[slot as usize].escaped_try = None;
}

pub(crate) fn push_path_op_frame(
    ast: &mut Ast,
    id: NodeId,
    kind: Option<PathOpKind>,
    t_idx: u64,
    pconts: &Vec<PathCont>,
    at: u64,
    prefix: &mut Vec<PathStep>,
    rev_opt: Option<Vec<Projection>>,
    owned_at: Value,
    detached: &[Value],
) -> u64 {
    let base_prefix = prefix.len() as u64;
    let taken_prefix = std::mem::take(prefix);
    *prefix = Vec::new();
    let mut base_rev: u64 = 0;
    let mut rev_buf = Vec::new();
    if let Some(r) = rev_opt {
        base_rev = r.len() as u64;
        rev_buf.push_grown(r);
    }
    let mut det_holder = Vec::new();
    if !detached.is_empty() {
        det_holder.push_grown(clone_value(&detached[0]));
    }
    let slot = ast.path_ops.len() as u64;
    ast.path_ops.push_grown(PathOpFrame {
        id,
        kind,
        t_idx,
        pconts: rt::clone_vec(pconts),
        at,
        base_prefix,
        base_rev,
        prefix: vec![taken_prefix],
        rev: rev_buf,
        at_holder: vec![owned_at],
        det_holder,
        escaped_try: None,
    });
    slot
}

pub(crate) fn pop_path_op_frame(
    ast: &mut Ast,
    prefix: &mut Vec<PathStep>,
) -> (Option<Vec<Projection>>, Option<u64>) {
    let mut finished = ast.path_ops.pop().expect("pop of an empty buffer");
    drain_buf_iter(&mut finished.at_holder);
    drain_buf_iter(&mut finished.det_holder);
    let mut restored_prefix = finished.prefix.pop().expect("pop of an empty buffer");
    restored_prefix.truncate(finished.base_prefix as usize);
    *prefix = restored_prefix;
    let restored_rev: Option<Vec<Projection>> = if !finished.rev.is_empty() {
        let mut r = finished.rev.pop().expect("pop of an empty buffer");
        r.truncate(finished.base_rev as usize);
        Some(r)
    } else {
        None
    };
    (restored_rev, finished.escaped_try)
}

pub(crate) fn checkout_path_op(ast: &mut Ast, slot: u64) -> PathOpState {
    ast.path_ops[slot as usize].escaped_try = None;
    let mut rev = Vec::new();
    if !ast.path_ops[slot as usize].rev.is_empty() {
        rev.push_grown(
            ast.path_ops[slot as usize]
                .rev
                .pop()
                .expect("pop of an empty buffer"),
        );
    }
    let mut det_holder = Vec::new();
    if !ast.path_ops[slot as usize].det_holder.is_empty() {
        det_holder.push_grown(
            ast.path_ops[slot as usize]
                .det_holder
                .pop()
                .expect("pop of an empty buffer"),
        );
    }
    let saved_try_escape = ast.try_escape;
    ast.try_escape = None;
    PathOpState {
        id: ast.path_ops[slot as usize].id,
        kind: ast.path_ops[slot as usize].kind,
        t_idx: ast.path_ops[slot as usize].t_idx,
        at: ast.path_ops[slot as usize].at,
        base_prefix: ast.path_ops[slot as usize].base_prefix,
        base_rev: ast.path_ops[slot as usize].base_rev,
        pconts: rt::clone_vec(&ast.path_ops[slot as usize].pconts),
        prefix: ast.path_ops[slot as usize]
            .prefix
            .pop()
            .expect("pop of an empty buffer"),
        rev,
        at_holder: vec![
            ast.path_ops[slot as usize]
                .at_holder
                .pop()
                .expect("pop of an empty buffer"),
        ],
        det_holder,
        saved_try_escape,
    }
}

pub(crate) fn restore_path_op(
    ast: &mut Ast,
    slot: u64,
    st: PathOpState,
    err_opt: Option<Fault>,
) -> Result<(), Fault> {
    let PathOpState {
        base_prefix,
        base_rev,
        mut prefix,
        mut rev,
        mut at_holder,
        mut det_holder,
        saved_try_escape,
        ..
    } = st;
    prefix.truncate(base_prefix as usize);
    ast.path_ops[slot as usize].prefix.push_grown(prefix);
    if !rev.is_empty() {
        let mut loc_rev = rev.pop().expect("pop of an empty buffer");
        loc_rev.truncate(base_rev as usize);
        ast.path_ops[slot as usize].rev.push_grown(loc_rev);
    }
    ast.path_ops[slot as usize]
        .at_holder
        .push_grown(at_holder.pop().expect("pop of an empty buffer"));
    if !det_holder.is_empty() {
        ast.path_ops[slot as usize]
            .det_holder
            .push_grown(det_holder.pop().expect("pop of an empty buffer"));
    }
    let inner_esc = ast.try_escape;
    ast.try_escape = saved_try_escape;
    if let Some(err) = err_opt {
        merge_try_escape(&mut ast.path_ops[slot as usize].escaped_try, inner_esc);
        return Err(err);
    };
    Ok(())
}

pub(crate) fn empty_object_standin() -> Value {
    Value::Object(JsonObj {
        keys: Vec::new(),
        values: Vec::new(),
        index: Vec::new(),
    })
}

pub(crate) fn sink_one_stop() -> EvalSink {
    EvalSink {
        mode: SinkMode::Count,
        items: Vec::new(),
        fmt: Format {
            compact: true,
            sorted: false,
            zero: false,
            indent: 2,
            tab: false,
            ascii: false,
            color: false,
            seq: false,
        },
        style: EmitStyle::Json,
        unbuffered: false,
        produced: false,
        last_truthy: false,
        count: 0,
        out: Bytes::new(),
        track_count_depth: false,
        max_count_depth: 0,
        add_folds: Vec::new(),
    }
}

pub(crate) fn path_stream_subexpr_with_rev(
    ast: &mut Ast,
    node_id: NodeId,
    subexpr: NodeId,
    kind: PathOpKind,
    rev: &mut Vec<Projection>,
    pconts: &Vec<PathCont>,
    at: u64,
    prefix: &mut Vec<PathStep>,
    at_path: &Value,
    detached: &[Value],
    t_idx: u64,
) -> Result<(), Fault> {
    if path_target_done(ast, t_idx) {
        return Ok(());
    }
    if ast.products >= ast.max_depth {
        return Err(runtime("recursion limit exceeded"));
    }
    ast.products += 1;
    let end_4__ = 'defer_4: {
        let base_rev = rev.len() as u64;
        let taken_rev = std::mem::take(rev);
        *rev = Vec::new();
        let leaf_obj_only = detached.is_empty()
            && at >= pconts.len() as u64
            && matches!(at_path, Value::Object(_))
            && (matches!(kind, PathOpKind::NthKey)
                || matches!(kind, PathOpKind::BracketKey { next, .. } if matches!(ast.nodes[next.raw as usize], Node::Identity) && base_rev == 0));
        let owned_at = if leaf_obj_only {
            empty_object_standin()
        } else {
            clone_value(at_path)
        };
        let slot = push_path_op_frame(
            ast,
            node_id,
            Some(kind),
            t_idx,
            pconts,
            at,
            prefix,
            Some(taken_rev),
            owned_at,
            detached,
        );
        let conts: Vec<Cont> = vec![Cont {
            id: node_id,
            env: ast.cur,
            kind: ContKind::PathOperand(slot),
        }];
        let mut sub_sink = sink_one_stop();
        let err_opt: Option<Fault> = match 'try_5: {
            if !detached.is_empty() {
                match eval_stage_limited(
                    ast,
                    subexpr,
                    &conts,
                    0,
                    &detached[0],
                    Some(1),
                    &mut sub_sink,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
            } else {
                match eval_stage_limited(ast, subexpr, &conts, 0, at_path, Some(1), &mut sub_sink) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
            }
            Ok(None)
        } {
            Ok(v) => v,
            Err(err) => Some(err.clone()),
        };
        let (restored_rev, escaped_try) = pop_path_op_frame(ast, prefix);
        if let Some(r) = restored_rev {
            *rev = r;
        }
        if let Some(err) = &err_opt {
            merge_try_escape(&mut ast.try_escape, escaped_try);
            break 'defer_4 Err(err.clone());
        };
        Ok(())
    };
    ast.products -= 1;
    end_4__
}

pub(crate) fn path_stream_subexpr(
    ast: &mut Ast,
    node_id: NodeId,
    subexpr: NodeId,
    kind: PathOpKind,
    pconts: &Vec<PathCont>,
    at: u64,
    prefix: &mut Vec<PathStep>,
    at_path: &Value,
    detached: &[Value],
    t_idx: u64,
) -> Result<(), Fault> {
    let mut empty_rev: Vec<Projection> = Vec::new();
    path_stream_subexpr_with_rev(
        ast,
        node_id,
        subexpr,
        kind,
        &mut empty_rev,
        pconts,
        at,
        prefix,
        at_path,
        detached,
        t_idx,
    )
}

pub(crate) fn run_path_bind_body(
    ast: &mut Ast,
    op_slot: u64,
    body_id: NodeId,
    env: u64,
    mut vars: Vec<Value>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    if path_operand_done(ast, op_slot) {
        truncate_vec_values_iter(&mut vars, 0);
        sink_push(sink, Value::Null)?;
        return Ok(());
    }
    let PathOpState {
        id,
        kind,
        t_idx,
        at,
        base_prefix,
        base_rev,
        pconts,
        mut prefix,
        rev,
        at_holder,
        det_holder,
        saved_try_escape,
    } = checkout_path_op(ast, op_slot);
    let prev = ast.cur;
    let frame = push_frame(ast, env, vars, Vec::new());
    let err_opt: Option<Fault> = match 'try_6: {
        match path_stage_at(
            ast,
            body_id,
            &pconts,
            at,
            &mut prefix,
            &at_holder[0],
            &det_holder,
            t_idx,
        ) {
            Ok(v) => v,
            Err(e) => break 'try_6 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(err) => Some(err),
    };
    pop_frame(ast, frame, prev);
    restore_path_op(
        ast,
        op_slot,
        PathOpState {
            id,
            kind,
            t_idx,
            at,
            base_prefix,
            base_rev,
            pconts,
            prefix,
            rev,
            at_holder,
            det_holder,
            saved_try_escape,
        },
        err_opt,
    )?;
    if path_operand_done(ast, op_slot) {
        sink_push(sink, Value::Null)?;
    };
    Ok(())
}

pub(crate) fn run_path_operand(ast: &mut Ast, slot: u64, cur: Value) -> Result<(), Fault> {
    if path_operand_done(ast, slot) {
        drop_value_iter(cur);
        return Ok(());
    }
    let PathOpState {
        id,
        kind,
        t_idx,
        at,
        base_prefix,
        base_rev,
        pconts,
        prefix: mut loc_prefix,
        rev: mut rev_box,
        at_holder: loc_at,
        det_holder: loc_det,
        saved_try_escape,
    } = checkout_path_op(ast, slot);
    let Some(op_kind) = kind else {
        drop_value_iter(cur);
        restore_path_op(
            ast,
            slot,
            PathOpState {
                id,
                kind,
                t_idx,
                at,
                base_prefix,
                base_rev,
                pconts,
                prefix: loc_prefix,
                rev: rev_box,
                at_holder: loc_at,
                det_holder: loc_det,
                saved_try_escape,
            },
            Some(runtime("internal: missing path operand kind")),
        )?;
        return Ok(());
    };
    let mut loc_rev = rev_box.pop().expect("pop of an empty buffer");
    let mut item_box = vec![cur];
    let err_opt: Option<Fault> = match 'try_7: {
        let v_at = &loc_at[0];
        let v_det = &loc_det[..];
        match op_kind {
            PathOpKind::BracketKey { next, optional } => {
                loc_rev.push_grown(Projection::At {
                    step: dynamic_step(&item_box[0]),
                    optional,
                });
                match path_peel_brackets(
                    ast,
                    next,
                    &mut loc_rev,
                    &pconts,
                    at,
                    &mut loc_prefix,
                    v_at,
                    v_det,
                    t_idx,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
            }
            PathOpKind::SliceStart { next, to, optional } => {
                match path_slice_after_start(
                    ast,
                    id,
                    next,
                    item_box.pop().expect("pop of an empty buffer"),
                    to,
                    optional,
                    &mut loc_rev,
                    &pconts,
                    at,
                    &mut loc_prefix,
                    v_at,
                    v_det,
                    t_idx,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
            }
            PathOpKind::SliceEnd {
                next,
                start_slot,
                optional,
            } => {
                let start_v = clone_value(&ast.binds[start_slot as usize]);
                loc_rev.push_grown(slice_projection(
                    start_v,
                    item_box.pop().expect("pop of an empty buffer"),
                    optional,
                ));
                match path_peel_brackets(
                    ast,
                    next,
                    &mut loc_rev,
                    &pconts,
                    at,
                    &mut loc_prefix,
                    v_at,
                    v_det,
                    t_idx,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
            }
            PathOpKind::NthKey => {
                let step = dynamic_step(&item_box[0]);
                match path_step_single(
                    ast,
                    &step,
                    false,
                    &pconts,
                    at,
                    &mut loc_prefix,
                    v_at,
                    v_det,
                    t_idx,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
            }
            PathOpKind::GetpathArg => {
                match path_getpath_one(
                    ast,
                    &item_box[0],
                    &pconts,
                    at,
                    &mut loc_prefix,
                    v_at,
                    v_det,
                    t_idx,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
            }
            PathOpKind::SelectCond => {
                if truthy(&item_box[0]) {
                    match path_continue(ast, &pconts, at, &mut loc_prefix, v_at, v_det, t_idx) {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    };
                }
            }
            PathOpKind::IfCond { then, els } => {
                let chosen = if truthy(&item_box[0]) { then } else { els };
                match path_stage_at(
                    ast,
                    chosen,
                    &pconts,
                    at,
                    &mut loc_prefix,
                    v_at,
                    v_det,
                    t_idx,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
            }
            PathOpKind::BindVal => {
                match paths_bind_one(
                    ast,
                    id,
                    item_box.pop().expect("pop of an empty buffer"),
                    &pconts,
                    at,
                    &mut loc_prefix,
                    v_at,
                    v_det,
                    t_idx,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
            }
            PathOpKind::CallArg {
                func,
                call_frame,
                next,
            } => {
                let bound = ast.frames[call_frame as usize].vars.len() as u64;
                ast.frames[call_frame as usize]
                    .vars
                    .push_grown(item_box.pop().expect("pop of an empty buffer"));
                let end_8__: rt::Flow<_, std::convert::Infallible, _, std::convert::Infallible> = 'defer_8: {
                    rt::Flow::Value({
                        match paths_call_arguments(
                            ast,
                            func,
                            call_frame,
                            next,
                            &pconts,
                            at,
                            &mut loc_prefix,
                            v_at,
                            v_det,
                            t_idx,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_8 rt::Flow::Fail(e),
                        };
                    })
                };
                truncate_vec_values_iter(&mut ast.frames[call_frame as usize].vars, bound);
                match end_8__ {
                    rt::Flow::Value(()) => {}
                    rt::Flow::Fail(e) => break 'try_7 Err(e),
                }
            }
            PathOpKind::CountArg { op, expr } => {
                match path_counted_one(
                    ast,
                    id,
                    op,
                    &item_box[0],
                    expr,
                    &pconts,
                    at,
                    &mut loc_prefix,
                    v_at,
                    v_det,
                    t_idx,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
            }
            PathOpKind::WhileCond { cond, update } => {
                match path_while_branch(
                    ast,
                    id,
                    cond,
                    update,
                    &item_box[0],
                    &pconts,
                    at,
                    &mut loc_prefix,
                    v_at,
                    v_det,
                    t_idx,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
            }
            PathOpKind::UntilCond { cond, next } => {
                match path_until_branch(
                    ast,
                    id,
                    cond,
                    next,
                    &item_box[0],
                    &pconts,
                    at,
                    &mut loc_prefix,
                    v_at,
                    v_det,
                    t_idx,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
            }
            PathOpKind::RecurseCond { step, cond } => {
                if truthy(&item_box[0]) {
                    match path_recurse_custom(
                        ast,
                        id,
                        step,
                        Some(cond),
                        &pconts,
                        at,
                        &mut loc_prefix,
                        v_at,
                        v_det,
                        t_idx,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    };
                }
            }
            PathOpKind::DetachedVal => {
                let mut det_box = Vec::new();
                let end_9__: rt::Flow<_, std::convert::Infallible, _, std::convert::Infallible> = 'defer_9: {
                    rt::Flow::Value({
                        set_detached_box(
                            v_at,
                            item_box.pop().expect("pop of an empty buffer"),
                            &mut det_box,
                        );
                        match path_continue(
                            ast,
                            &pconts,
                            at,
                            &mut loc_prefix,
                            v_at,
                            &det_box,
                            t_idx,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_9 rt::Flow::Fail(e),
                        };
                    })
                };
                drain_buf_iter(&mut det_box);
                match end_9__ {
                    rt::Flow::Value(()) => {}
                    rt::Flow::Fail(e) => break 'try_7 Err(e),
                }
            }
        }
        Ok(None)
    } {
        Ok(v) => v,
        Err(err) => Some(err),
    };
    drain_buf_iter(&mut item_box);
    rev_box.push_grown(loc_rev);
    restore_path_op(
        ast,
        slot,
        PathOpState {
            id,
            kind,
            t_idx,
            at,
            base_prefix,
            base_rev,
            pconts,
            prefix: loc_prefix,
            rev: rev_box,
            at_holder: loc_at,
            det_holder: loc_det,
            saved_try_escape,
        },
        err_opt,
    )
}

/// Extracts a single child from a borrowed `cur` without ever cloning the parent container.
pub(crate) fn read_child_borrowed(
    cur: &Value,
    step: &PathStep,
    optional: bool,
) -> Result<Option<Value>, Fault> {
    match step {
        PathStep::Key(name) => match cur {
            Value::Object(obj) => match json_obj_find_idx(obj, name) {
                Some(pos) => Ok(Some(clone_value(&obj.values[pos as usize]))),
                None => Ok(Some(Value::Null)),
            },
            Value::Null => Ok(Some(Value::Null)),
            _ => {
                if optional {
                    Ok(None)
                } else {
                    fail_field(cur, name)?;
                    Ok(None)
                }
            }
        },
        PathStep::Idx { at: idx, .. } => match cur {
            Value::List(items) => match resolve_index(items.len() as u64, *idx) {
                Some(pos) => Ok(Some(clone_value(&items[pos as usize]))),
                None => Ok(Some(Value::Null)),
            },
            Value::Null => Ok(Some(Value::Null)),
            _ => {
                if optional {
                    Ok(None)
                } else {
                    fail_index_step(cur, step)?;
                    Ok(None)
                }
            }
        },
        PathStep::NaN => {
            if matches!(cur, Value::List(_) | Value::Null) {
                Ok(Some(Value::Null))
            } else if optional {
                Ok(None)
            } else {
                fail_index_nan(cur)?;
                Ok(None)
            }
        }
        PathStep::Range { start, end, raw } => {
            let mut sliced = Vec::new();
            let end_10__ = 'defer_10: {
                match slice_into_raw(cur, *start, *end, raw, optional, &mut sliced) {
                    Ok(v) => v,
                    Err(e) => break 'defer_10 Err(e),
                };
                if sliced.is_empty() {
                    Ok(None)
                } else {
                    Ok(Some(sliced.pop().expect("pop of an empty buffer")))
                }
            };
            drain_buf_iter(&mut sliced);
            end_10__
        }
        PathStep::Raw(key) => Ok(
            match 'try_11: {
                Ok(Some(match raw_subscript(cur, key) {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                }))
            } {
                Ok(v) => v,
                Err(err) => {
                    if optional {
                        None
                    } else {
                        return Err(err);
                    }
                }
            },
        ),
    }
}

pub(crate) fn step_owned_box(
    at_path: &Value,
    cur_box: &mut Vec<Value>,
    step: &PathStep,
    optional: bool,
) -> Result<bool, Fault> {
    if cur_box.is_empty() {
        let Some(next_v) = read_child_borrowed(at_path, step, optional)? else {
            return Ok(false);
        };
        cur_box.push_grown(next_v);
        return Ok(true);
    }
    let cur_v = cur_box.pop().expect("pop of an empty buffer");
    let next_opt: Option<Value> = match 'try_12: {
        Ok(Some(match read_child(cur_v, step) {
            Ok(v) => v,
            Err(e) => break 'try_12 Err(e),
        }))
    } {
        Ok(v) => v,
        Err(err) => {
            if optional {
                None
            } else {
                return Err(err);
            }
        }
    };
    let Some(next_v) = next_opt else {
        return Ok(false);
    };
    cur_box.push_grown(next_v);
    Ok(true)
}

/// The paths `id` names in `input`, in the order a traversal makes them.
pub(crate) fn paths_into(
    ast: &mut Ast,
    id: NodeId,
    input: &Value,
    prefix: &mut Vec<PathStep>,
    out: &mut Vec<Path>,
) -> Result<(), Fault> {
    let taken = std::mem::take(out);
    *out = Vec::new();
    let t_idx = ast.path_targets.len() as u64;
    ast.path_targets.push_grown(PathTarget {
        mode: PathTargetMode::Collect,
        stop: None,
        paths: taken,
        projections: Vec::new(),
        sink: Vec::new(),
        escaped: false,
    });
    let empty_conts: Vec<PathCont> = Vec::new();
    let empty_det: [Value; 0] = [];
    let failed: Option<Fault> = {
        let _layer_14 = DiscardStdio::provide();

        match 'try_13: {
            match path_stage_at(
                ast,
                id,
                &empty_conts,
                0,
                prefix,
                input,
                &empty_det[..0],
                t_idx,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(err) => Some(err),
        }
    };
    let finished = ast.path_targets.pop().expect("pop of an empty buffer");
    *out = finished.paths;
    if let Some(err) = &failed {
        return Err(err.clone());
    };
    Ok(())
}

pub(crate) fn named_paths_limited(
    ast: &mut Ast,
    filter: NodeId,
    input: &Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    if sink_reached(sink, stop) {
        return Ok(());
    }
    let taken_sink = std::mem::replace(sink, sink_buf(Vec::new()));
    let t_idx = ast.path_targets.len() as u64;
    ast.path_targets.push_grown(PathTarget {
        mode: PathTargetMode::Stream {
            conts: rt::clone_vec(conts),
            at,
        },
        stop,
        paths: Vec::new(),
        projections: Vec::new(),
        sink: vec![taken_sink],
        escaped: false,
    });
    let mut prefix: Vec<PathStep> = Vec::new();
    let empty_conts: Vec<PathCont> = Vec::new();
    let empty_det: [Value; 0] = [];
    let failed: Option<Fault> = match 'try_15: {
        match path_stage_at(
            ast,
            filter,
            &empty_conts,
            0,
            &mut prefix,
            input,
            &empty_det[..0],
            t_idx,
        ) {
            Ok(v) => v,
            Err(e) => break 'try_15 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(err) => Some(err.clone()),
    };
    let mut finished = ast.path_targets.pop().expect("pop of an empty buffer");
    *sink = finished.sink.pop().expect("pop of an empty buffer");
    if let Some(err) = &failed {
        return Err(err.clone());
    };
    Ok(())
}

pub(crate) fn named_paths_into(
    ast: &mut Ast,
    filter: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let taken = std::mem::take(out);
    *out = Vec::new();
    let mut sink = sink_buf(taken);
    let empty_conts: Vec<Cont> = Vec::new();
    let failed: Option<Fault> = {
        let _layer_17 = DiscardStdio::provide();

        match 'try_16: {
            match named_paths_limited(ast, filter, input, &empty_conts, 0, None, &mut sink) {
                Ok(v) => v,
                Err(e) => break 'try_16 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(err) => Some(err),
        }
    };
    *out = sink.items;
    if let Some(err) = &failed {
        return Err(err.clone());
    };
    Ok(())
}
