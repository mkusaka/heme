//! `apps/bjq/eval/limited.blood`.
use crate::*;

// ---------------------------------------------------------------- the limited evaluator
/// One slot of the limited walker's continuation: the node that runs next, the lexical frame it
/// was written in, and — for an `as` binding — the arena slot holding the input its body sees.
/// All three are plain data, so a streamed `as` can splice a prefix in front of the tail without
/// cloning a pattern or a value.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cont {
    pub(crate) id: NodeId,
    pub(crate) env: u64,
    pub(crate) kind: ContKind,
}

/// No-op `Stdio` layer for buffer-only `EvalSink` runs (`limit`/`first`/`nth`/`isempty` called
/// from `eval_into`), which never touch stdout and keep `eval_into` free of `Stdio`.
pub struct DiscardStdio;
impl DiscardStdio {
    pub fn provide() -> rt::service::Provided {
        rt::sys::STDIO.provide_fixed(&(&Self as &dyn rt::sys::Stdio))
    }
}
impl rt::sys::Stdio for DiscardStdio {
    fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
        let _ = into.len() as u64;
        Ok(0)
    }
    fn write_out(&self, bytes: &[u8]) -> Result<(), IoError> {
        let _ = bytes.len() as u64;
        Ok(())
    }
    fn write_err_bytes(&self, bytes: &[u8]) -> Result<(), IoError> {
        let _ = bytes.len() as u64;
        Ok(())
    }
    fn eprintln(&self, s: &str) {
        let _ = s.len() as u64;
    }
    fn is_tty(&self, fd: i32) -> bool {
        let _ = fd;
        false
    }
}

/// The continuation decides when to stop. The sink decides what to keep:
/// whole values, just a count, nothing (discard), or a bounded buffer of output bytes.
#[derive(Clone, Copy, Debug)]
pub(crate) enum SinkMode {
    Collect,
    Last,
    Count,
    Discard,
    Truthy,
    Add,
    Stdout,
}

#[derive(Debug)]
pub(crate) struct EvalSink {
    pub(crate) mode: SinkMode,
    pub(crate) items: Vec<Value>,
    pub(crate) fmt: Format,
    pub(crate) style: EmitStyle,
    pub(crate) unbuffered: bool,
    pub(crate) produced: bool,
    pub(crate) last_truthy: bool,
    pub(crate) count: u64,
    pub(crate) track_count_depth: bool,
    pub(crate) max_count_depth: u64,
    pub(crate) add_folds: Vec<AddFold>,
    pub(crate) out: Bytes,
}

#[inline]
pub(crate) fn sink_buf(items: Vec<Value>) -> EvalSink {
    EvalSink {
        mode: SinkMode::Collect,
        items,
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

#[inline]
pub(crate) fn sink_len(s: &EvalSink) -> u64 {
    if matches!(s.mode, SinkMode::Collect) {
        s.items.len() as u64
    } else {
        s.count
    }
}

#[inline]
pub(crate) fn limit_reached(count: u64, stop: Option<u64>) -> bool {
    matches!(stop, Some(limit) if count >= limit)
}

#[inline]
pub(crate) fn sink_reached(s: &EvalSink, stop: Option<u64>) -> bool {
    matches!(stop, Some(limit) if sink_len(s) >= limit)
}

#[inline]
pub(crate) fn checked_count_add(a: u64, b: u64) -> Result<u64, Fault> {
    Ok(a.checked_add(b)
        .ok_or(Overflow {})
        .map_err(|_| runtime("array length overflow"))?)
}

/// Adds `n` to a `.Count` sink, saturating `s.count` at `std.u64.MAX` before failing so an
/// enclosing `try ... catch empty` keeps the pre-overflow prefix count.
#[inline]
pub(crate) fn sink_add_count(s: &mut EvalSink, n: u64) -> Result<(), Fault> {
    if n > u64::MAX - s.count {
        s.count = u64::MAX;
        return Err(runtime("array length overflow"));
    }
    s.count += n;
    Ok(())
}

pub(crate) fn record_count_depth_owned(s: &mut EvalSink, v: Value) -> Result<(), Fault> {
    let (cv, d) = check_owned_depth_measured(v, MAX_TREE_DEPTH)?;
    if d > s.max_count_depth {
        s.max_count_depth = d;
    }
    drop_value_iter(cv);
    Ok(())
}

#[inline]
pub(crate) fn record_count_depth_shallow(s: &mut EvalSink) {
    if s.track_count_depth && FAST_WALK_DEPTH - 1 > s.max_count_depth {
        s.max_count_depth = FAST_WALK_DEPTH - 1;
    }
}

/// Records one borrowed value in a `.Count` sink without cloning shallow values.
#[inline]
pub(crate) fn sink_count_borrowed(s: &mut EvalSink, v: &Value) -> Result<(), Fault> {
    if s.track_count_depth
        && matches!(v, Value::List(_) | Value::Object(_))
        && has_depth_at_least(v, FAST_WALK_DEPTH)
    {
        record_count_depth_owned(s, clone_value(v))?;
    } else {
        record_count_depth_shallow(s);
    }
    s.count = checked_count_add(s.count, 1)?;
    Ok(())
}

#[inline]
pub(crate) fn has_take_cont(conts: &Vec<Cont>, at: u64) -> bool {
    for i in at..conts.len() as u64 {
        if matches!(conts[i as usize].kind, ContKind::Take(_)) {
            return true;
        }
    }
    false
}

/// Monotonic progress across `sink` and only the enclosing `.Take` / finite `.Skip` continuations
/// in `conts[at..]`, so an inner `limit`/`skip` inside a generator body (such as
/// `limit(1; repeat(limit(1; 1) | empty))`) cannot reset the outer runaway-loop guard.
#[inline]
pub(crate) fn outer_bound_progress(ast: &Ast, conts: &Vec<Cont>, at: u64, sink: &EvalSink) -> u64 {
    let mut p = sink_len(sink);
    for i in at..conts.len() as u64 {
        match conts[i as usize].kind {
            ContKind::Take(slot) => {
                p = p.wrapping_sub(ast.counters[slot as usize]);
            }
            ContKind::Skip {
                slot,
                want: Some(w),
            } => {
                let seen = ast.counters[slot as usize];
                p = p.wrapping_add(if seen < w { seen } else { w });
            }
            _ => {}
        }
    }
    p
}

pub(crate) fn sink_push(s: &mut EvalSink, v: Value) -> Result<(), Fault> {
    match s.mode {
        SinkMode::Collect => {
            s.items.push_grown(v);
            return Ok(());
        }
        SinkMode::Last => {
            if !s.items.is_empty() {
                drop_value_iter(s.items.pop().expect("pop of an empty buffer"));
            }
            s.items.push_grown(v);
            s.count = s.count.saturating_add(1);
            return Ok(());
        }
        SinkMode::Count => {
            if s.track_count_depth
                && matches!(v, Value::List(_) | Value::Object(_))
                && has_depth_at_least(&v, FAST_WALK_DEPTH)
            {
                record_count_depth_owned(s, v)?;
            } else {
                record_count_depth_shallow(s);
                drop_value_iter(v);
            }
            s.count = checked_count_add(s.count, 1)?;
            return Ok(());
        }
        SinkMode::Discard => {
            drop_value_iter(v);
            s.count = s.count.saturating_add(1);
            return Ok(());
        }
        SinkMode::Truthy => {
            let ok = truthy(&v);
            drop_value_iter(v);
            if ok {
                s.count += 1;
            }
            return Ok(());
        }
        SinkMode::Add => {
            add_fold_push(&mut s.add_folds[0], v)?;
            s.count = s.count.saturating_add(1);
            return Ok(());
        }
        SinkMode::Stdout => {}
    }
    let is_true = {
        let f = s.fmt;
        let style = s.style;
        write_result_owned(&mut s.out, v, f, style)
    }?;
    s.produced = true;
    s.last_truthy = is_true;
    s.count = s.count + 1;
    if s.out.len() as u64 >= rt::io::STDOUT_BUFFER_BYTES || s.unbuffered {
        if !s.out.is_empty() {
            write_stdout(&s.out)?;
            s.out.clear();
        }
    };
    Ok(())
}

/// Runs `eval_limited` into a plain `buf<Value>` without requiring `Stdio` at callers.
pub(crate) fn eval_limited_buf(
    ast: &mut Ast,
    id: NodeId,
    v: &Value,
    stop: Option<u64>,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let taken: Vec<Value> = std::mem::take(out);
    *out = Vec::new();
    let mut sink: EvalSink = sink_buf(taken);
    let failed: Option<Fault> = {
        let _layer_4 = DiscardStdio::provide();

        match 'try_3: {
            match eval_limited(ast, id, v, stop, &mut sink) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(Fault { kind, msg, path }) => Some(Fault { kind, msg, path }),
        }
    };
    *out = sink.items;
    if let Some(err) = &failed {
        return Err(err.clone());
    };
    Ok(())
}

/// Runs a streamed quantifier: every value `gen` makes (`.[]` of the input when absent)
/// runs through `cond`, and the walk stops at the first output `mode` keeps. The one-slot sink
/// is the stopping rule: a kept value fills it, so `any(repeat(true); .)` and
/// `any(recurse(.+1); . > 3)` answer at once instead of running the generator out.
pub(crate) fn quantifier_limited(
    ast: &mut Ast,
    gen_: Option<NodeId>,
    cond: Option<NodeId>,
    mode: ProbeMode,
    slot: u64,
    v: &Value,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let mut conts: Vec<Cont> = Vec::with_capacity(2);
    if let Some(c) = cond {
        conts.push_grown(Cont {
            id: c,
            env: ast.cur,
            kind: ContKind::Step,
        });
    }
    conts.push_grown(Cont {
        id: NodeId { raw: 0 },
        env: ast.cur,
        kind: ContKind::Probe { mode, slot },
    });
    match gen_ {
        Some(g) => eval_stage_limited(ast, g, &conts, 0, v, Some(1), sink),
        None => iterate_limited(ast, v, false, &conts, 0, 0, Some(1), sink),
    }
}

/// The quantifier's answer where the caller has no `Stdio` of its own (`eval_into`'s builtin
/// dispatch): a buffer sink under the same `DiscardStdio` layer `eval_limited_buf` uses.
pub(crate) fn quantifier_answer(
    ast: &mut Ast,
    gen_: Option<NodeId>,
    cond: Option<NodeId>,
    mode: ProbeMode,
    slot: u64,
    v: &Value,
) -> Result<bool, Fault> {
    let prev: u64 = ast.cur;
    let mut sink: EvalSink = sink_buf(Vec::new());
    let failed: Option<Fault> = {
        let _layer_6 = DiscardStdio::provide();

        match 'try_5: {
            match quantifier_limited(ast, gen_, cond, mode, slot, v, &mut sink) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(Fault { kind, msg, path }) => Some(Fault { kind, msg, path }),
        }
    };
    ast.cur = prev;
    let found: bool = sink_len(&sink) > 0;
    if let Some(err) = &failed {
        return Err(err.clone());
    }
    Ok(found)
}

/// `IN(s)`: one value of `s` equal to the input, stopping at the first match.
pub(crate) fn in_one_answer(ast: &mut Ast, s: NodeId, v: &Value) -> Result<bool, Fault> {
    let slot: u64 = ast.binds.len() as u64;
    ast.binds.push_grown(clone_value(v));
    let end_7__ = { quantifier_answer(ast, Some(s), None, ProbeMode::Equals, slot, v) };
    truncate_vec_values_iter(&mut ast.binds, slot);
    end_7__
}

/// `IN(src; s)`: jq's `any(src == s; .)`, which asks the second filter first and the source
/// again for each of its values, stopping at the first equal pair. That order is why
/// `IN(1/0; empty)` is `false` rather than a division error.
pub(crate) fn in_two_answer(
    ast: &mut Ast,
    src: NodeId,
    s: NodeId,
    v: &Value,
) -> Result<bool, Fault> {
    let prev: u64 = ast.cur;
    let slot: u64 = ast.binds.len() as u64;
    ast.binds.push_grown(clone_value(v));
    let mut conts: Vec<Cont> = Vec::with_capacity(1);
    conts.push_grown(Cont {
        id: src,
        env: ast.cur,
        kind: ContKind::ProbeAgainst(slot),
    });
    let mut sink: EvalSink = sink_buf(Vec::new());
    let failed: Option<Fault> = {
        let _layer_9 = DiscardStdio::provide();

        match 'try_8: {
            match eval_stage_limited(ast, s, &conts, 0, v, Some(1), &mut sink) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(Fault { kind, msg, path }) => Some(Fault { kind, msg, path }),
        }
    };
    ast.cur = prev;
    truncate_vec_values_iter(&mut ast.binds, slot);
    let found: bool = sink_len(&sink) > 0;
    if let Some(err) = &failed {
        return Err(err.clone());
    }
    Ok(found)
}

/// What a streamed quantifier keeps: the first truthy condition output (`any`), the first
/// falsey one (`all`), or the first output equal to `ast.binds[slot]` (`IN`).
#[derive(Clone, Copy, Debug)]
pub(crate) enum ProbeMode {
    Truthy,
    Falsey,
    Equals,
}

/// What a continuation slot does with a value that reaches it.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ContKind {
    Step,
    Bind(u64),
    /// One initial value of a streamed `foreach`; the original input lives in `ast.binds[slot]`.
    ForeachInit(u64),
    /// One item of a streamed `foreach`: the carried state lives in `ast.folds[fold]`.
    Foreach(u64),
    /// One update value of a streamed `foreach`: stores the new state and runs `extract`.
    ForeachExtract {
        fold: u64,
        extract: Option<NodeId>,
    },
    /// One initial value of a streamed `reduce`; the original input lives in `ast.binds[slot]`.
    ReduceInit(u64),
    Reduce(u64),
    Add(u64),
    Event(u64),
    Parameter {
        slot: u64,
        func: u64,
        frame: u64,
        next: u64,
    },
    Argument(u64),
    Second {
        slot: u64,
        first: u64,
    },
    Third {
        first: u64,
        second: u64,
    },
    Combine {
        slot: u64,
        rhs: u64,
    },
    RecordKey {
        slot: u64,
        entry: u64,
    },
    RecordValue {
        slot: u64,
        entry: u64,
        key: u64,
    },
    Truth,
    Debug,
    Assign {
        path: NodeId,
        op: AssignOp,
        slot: u64,
    },
    /// Marks exit from a `try`/`?` body so errors from downstream pipe stages escape `try`.
    TryExit(u64),
    /// Filters truthy values from the left side of streamed `a // b`, latching `ast.alt_seen[flag]`.
    Alt(u64),
    /// Keeps a value that decides a streamed `any`/`all`/`IN` (see `quantifier_limited`); the
    /// first kept value fills the one-slot sink and stops the generator.
    Probe {
        mode: ProbeMode,
        slot: u64,
    },
    /// Tests the values `id` makes from `ast.binds[slot]` (the original input) against the
    /// value that reaches this slot: `IN/2` asks `s` first and re-evaluates `src` for each of
    /// its values, exactly jq's `any(src == s; .)`.
    ProbeAgainst(u64),
    /// Forward the captured path for each truthy output of the path predicate.
    KeepBound(u64),
    /// Drops the first `want` values of a streamed `skip(n; f)`, counting in `ast.counters[slot]`.
    Skip {
        slot: u64,
        want: Option<u64>,
    },
    Take(u64),
    /// One row of a streamed `JOIN`: pairs it with `ast.binds[slot]` (the index object) and runs
    /// `join_expr` (or emits the pair) into the rest of the pipe.
    JoinRow {
        slot: u64,
        idx_expr: NodeId,
        join_expr: Option<NodeId>,
    },
    /// Resumes a suspended path generator sub-operand for one yielded value.
    PathOperand(u64),
    /// One yielded key of a streamed computed object pattern key in `ast.pat_keys[slot]`.
    PatternKey(u64),
}

/// Every step of a pipe chain paired with the lexical frame it is written in.
pub(crate) fn conts_of(ast: &Ast, ids: &Vec<NodeId>) -> Vec<Cont> {
    let mut out: Vec<Cont> = Vec::with_capacity(ids.len());
    for i in 0..ids.len() as u64 {
        out.push_grown(Cont {
            id: ids[i as usize],
            env: ast.cur,
            kind: ContKind::Step,
        });
    }
    out
}

/// `pre` spliced in front of `tail[at..]`: the continuation a streamed `as` expression hands
/// each of its values to.
pub(crate) fn conts_prefix(pre: Cont, tail: &Vec<Cont>, at: u64) -> Vec<Cont> {
    let mut out: Vec<Cont> = Vec::with_capacity((1 + tail.len() as u64 - at) as usize);
    out.push_grown(pre);
    for i in at..tail.len() as u64 {
        out.push_grown(tail[i as usize]);
    }
    out
}

/// The empty continuation: a stage whose values go straight onto its own output buffer.
pub(crate) fn no_conts() -> Vec<Cont> {
    Vec::new()
}

/// The one stopping rule behind `limit`/`first`/`nth`/`isempty`: evaluate `id` against `v` and
/// stop once `sink_len` reaches `stop` (`None` leaves the sink unbounded). `stop` is a target count
/// in the sink itself, and
/// only the pipe stages of this one evaluation ever see `out`, so a `[...]`, `{...}`, `reduce` or
/// a call's arguments — buffers of their own, always filled by the plain [[eval_into]] — can
/// never be cut short, and a fault caught by `try` can never be mistaken for a full sink.
pub(crate) fn eval_limited(
    ast: &mut Ast,
    id: NodeId,
    v: &Value,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    observe_value_depth(ast, v);
    let empty: Vec<Cont> = no_conts();
    eval_stage_limited(ast, id, &empty, 0, v, stop, sink)
}

/// Runs `conts[at]`, `conts[at + 1]`, ... against one value, restoring each slot's lexical frame
/// before it runs. A step that makes exactly one value stays in this loop, so a 50,000-term
/// `.a.b.c...` chain never grows the call stack.
/// Owned .field step: extracts or nulls without a temporary output buffer.
pub(crate) fn field_pure_owned(
    mut input: Value,
    name: &str,
    optional: bool,
) -> Result<Option<Value>, Fault> {
    match &mut input {
        Value::Object(obj) => {
            let obj = rt::deep::take(obj);
            let ks = obj.keys;
            let mut vs = obj.values;
            let idx = obj.index;
            match obj_parts_find_idx(&ks, &idx, name) {
                Some(i) => {
                    let got: Value = take_slot(&mut vs, i);
                    drop_value_iter(list_of(vs));
                    Ok(Some(got))
                }
                None => {
                    drop_value_iter(list_of(vs));
                    Ok(Some(Value::Null))
                }
            }
        }
        Value::Null => Ok(Some(Value::Null)),
        Value::List(items) => {
            let items = rt::deep::take(items);
            drop_value_iter(list_of(items));
            if !optional {
                fail_field_type("array", name)?;
            }
            Ok(None)
        }
        Value::Bool(..) => {
            if !optional {
                fail_field_type("boolean", name)?;
            }
            Ok(None)
        }
        Value::Number(..) => {
            if !optional {
                fail_field_type("number", name)?;
            }
            Ok(None)
        }
        Value::Str(..) => {
            if !optional {
                fail_field_type("string", name)?;
            }
            Ok(None)
        }
    }
}

/// Owned .[i] step: extracts or nulls without a temporary output buffer.
pub(crate) fn index_pure_owned(
    mut input: Value,
    index: i64,
    optional: bool,
) -> Result<Option<Value>, Fault> {
    match &mut input {
        Value::List(items) => {
            let items = rt::deep::take(items);
            let mut b = items;
            match resolve_index(b.len() as u64, index) {
                Some(at) => {
                    let got: Value = take_slot(&mut b, at);
                    drop_value_iter(list_of(b));
                    Ok(Some(got))
                }
                None => {
                    drop_value_iter(list_of(b));
                    Ok(Some(Value::Null))
                }
            }
        }
        Value::Null => Ok(Some(Value::Null)),
        Value::Object(obj) => {
            let obj = rt::deep::take(obj);
            let ks = obj.keys;
            let vs = obj.values;
            drop_object_buffers(ks, vs);
            if !optional {
                fail_index_i64_type("object", index)?;
            }
            Ok(None)
        }
        Value::Bool(..) => {
            if !optional {
                fail_index_i64_type("boolean", index)?;
            }
            Ok(None)
        }
        Value::Number(..) => {
            if !optional {
                fail_index_i64_type("number", index)?;
            }
            Ok(None)
        }
        Value::Str(..) => {
            if !optional {
                fail_index_i64_type("string", index)?;
            }
            Ok(None)
        }
    }
}

/// Evaluates one pure pipe step on an owned value with no output buffer allocation.
pub(crate) fn pure_step_owned(
    ast: &mut Ast,
    id: NodeId,
    cur: Value,
) -> Result<Option<Value>, Fault> {
    match &ast.nodes[id.raw as usize] {
        Node::Identity => Ok(Some(cur)),
        Node::Literal(value) => {
            drop_value_iter(cur);
            Ok(Some(clone_value(value)))
        }
        Node::Var(index) => {
            drop_value_iter(cur);
            Ok(Some(clone_value(&ast.vars[*index as usize].value)))
        }
        Node::EnvVar { levels, slot } => {
            drop_value_iter(cur);
            let fr = frame_at(ast, *levels);
            if *slot >= ast.frames[fr as usize].vars.len() as u64 {
                return Err(runtime("internal: unbound variable"));
            }
            Ok(Some(clone_value(
                &ast.frames[fr as usize].vars[*slot as usize],
            )))
        }
        Node::Field { name, optional } => field_pure_owned(cur, name, *optional),
        Node::Index { index, optional } => index_pure_owned(cur, *index, *optional),
        Node::Slice { from, to, optional } => {
            let res: Result<Option<Value>, Fault> = match 'try_12: {
                Ok(Ok(
                    match slice_one_raw(&cur, *from, *to, &None, *optional) {
                        Ok(v) => v,
                        Err(e) => break 'try_12 Err(e),
                    },
                ))
            } {
                Ok(v) => v,
                Err(err) => Err(err.clone()),
            };
            drop_value_iter(cur);
            match res {
                Ok(v) => Ok(v),
                Err(err) => Err(err),
            }
        }
        _ => Ok(None),
    }
}

pub(crate) fn eval_pipe_owned_limited(
    ast: &mut Ast,
    conts: &Vec<Cont>,
    at: u64,
    init: Value,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let mut cur_at: u64 = at;
    if cur_at < conts.len() as u64 && matches!(conts[cur_at as usize].kind, ContKind::Step) {
        if let Node::Call { op, arg: None } = &ast.nodes[conts[cur_at as usize].id.raw as usize]
            && let Some(which) = type_pick_of_builtin(*op)
        {
            if !type_pick_holds(which, &init) {
                return Ok(());
            }
            cur_at += 1;
        }
    }
    let mut cur: Value = init;
    loop {
        if sink_reached(sink, stop) {
            return Ok(());
        }
        if cur_at >= conts.len() as u64 {
            sink_push(sink, cur)?;
            return Ok(());
        }
        let cont: Cont = conts[cur_at as usize];
        let prev: u64 = ast.cur;
        ast.cur = cont.env;
        match cont.kind {
            ContKind::Bind(bind_input) => {
                let failed: Option<Fault> = match 'try_14: {
                    match run_bind_limited(
                        ast,
                        cont,
                        bind_input,
                        conts,
                        cur_at + 1,
                        &cur,
                        stop,
                        sink,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_14 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(Fault { kind, msg, path }) => Some(Fault {
                        kind,
                        msg: msg.clone(),
                        path: path.clone(),
                    }),
                };
                ast.cur = prev;
                if let Some(err) = &failed {
                    return Err(err.clone());
                }
                return Ok(());
            }
            ContKind::Assign { path, op, slot } => {
                let end_15__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_15: {
                    rt::Flow::Value({
                        let original =
                            std::mem::replace(&mut ast.binds[slot as usize], Value::Null);
                        let res: Result<Value, Fault> = match 'try_16: {
                            Ok(Ok(match assign_value(ast, path, op, &original, &cur) {
                                Ok(v) => v,
                                Err(e) => break 'try_16 Err(e),
                            }))
                        } {
                            Ok(v) => v,
                            Err(err) => Err(err.clone()),
                        };
                        ast.binds[slot as usize] = original;
                        match res {
                            Ok(next_v) => {
                                cur = next_v;
                            }
                            Err(err) => break 'defer_15 rt::Flow::Return(Err(err)),
                        }
                        observe_value_depth(ast, &cur);
                        cur_at += 1;
                    })
                };
                ast.cur = prev;
                match end_15__ {
                    rt::Flow::Value(()) => {}
                    rt::Flow::Return(v) => return v,
                }
            }
            ContKind::Parameter {
                slot,
                func,
                frame,
                next,
            } => {
                let saved = ast.frames[frame as usize].vars.len() as u64;
                ast.frames[frame as usize].vars.push_grown(cur);
                let end_17__: rt::Flow<
                    std::convert::Infallible,
                    _,
                    std::convert::Infallible,
                    std::convert::Infallible,
                > = 'defer_17: {
                    let input = std::mem::replace(&mut ast.binds[slot as usize], Value::Null);
                    let failed: Option<Fault> = match 'try_18: {
                        match call_arguments(
                            ast,
                            func,
                            frame,
                            next,
                            &input,
                            conts,
                            cur_at + 1,
                            stop,
                            sink,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'try_18 Err(e),
                        };
                        Ok(None)
                    } {
                        Ok(v) => v,
                        Err(err) => Some(err.clone()),
                    };
                    ast.binds[slot as usize] = input;
                    if let Some(err) = &failed {
                        break 'defer_17 rt::Flow::Return(Err(err.clone()));
                    }
                    break 'defer_17 rt::Flow::Return(Ok(()));
                };
                {
                    ast.cur = prev;
                    truncate_vec_values_iter(&mut ast.frames[frame as usize].vars, saved);
                }
                match end_17__ {
                    rt::Flow::Return(v) => return v,
                }
            }
            ContKind::Argument(slot) => {
                let end_19__: rt::Flow<
                    std::convert::Infallible,
                    _,
                    std::convert::Infallible,
                    std::convert::Infallible,
                > = 'defer_19: {
                    match apply_argument(ast, cont.id, slot, cur, conts, cur_at + 1, stop, sink) {
                        Ok(v) => v,
                        Err(e) => break 'defer_19 rt::Flow::Return(Err(e)),
                    };
                    break 'defer_19 rt::Flow::Return(Ok(()));
                };
                ast.cur = prev;
                match end_19__ {
                    rt::Flow::Return(v) => return v,
                }
            }
            ContKind::Second { slot, first } => {
                let end_20__: rt::Flow<
                    std::convert::Infallible,
                    _,
                    std::convert::Infallible,
                    std::convert::Infallible,
                > = 'defer_20: {
                    match second_argument(
                        ast,
                        cont.id,
                        slot,
                        first,
                        cur,
                        conts,
                        cur_at + 1,
                        stop,
                        sink,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_20 rt::Flow::Return(Err(e)),
                    };
                    break 'defer_20 rt::Flow::Return(Ok(()));
                };
                ast.cur = prev;
                match end_20__ {
                    rt::Flow::Return(v) => return v,
                }
            }
            ContKind::Third { first, second } => {
                if matches!(
                    ast.nodes[cont.id.raw as usize],
                    Node::Call3 {
                        op: Builtin::Range,
                        ..
                    }
                ) {
                    let end_21__: rt::Flow<
                        std::convert::Infallible,
                        _,
                        std::convert::Infallible,
                        std::convert::Infallible,
                    > = 'defer_21: {
                        let low = clone_value(&ast.binds[first as usize]);
                        let high = clone_value(&ast.binds[second as usize]);
                        match emit_range(ast, &low, &high, &cur, conts, cur_at + 1, stop, sink) {
                            Ok(v) => v,
                            Err(e) => break 'defer_21 rt::Flow::Return(Err(e)),
                        };
                        break 'defer_21 rt::Flow::Return(Ok(()));
                    };
                    ast.cur = prev;
                    match end_21__ {
                        rt::Flow::Return(v) => return v,
                    }
                }
                ast.cur = prev;
                cur = fma_value(
                    &cur,
                    &ast.binds[second as usize],
                    &ast.binds[first as usize],
                )?;
                cur_at += 1;
            }
            ContKind::Combine { slot, rhs } => {
                ast.cur = prev;
                cur = combine_value(ast, cont.id, slot, &cur, rhs)?;
                cur_at += 1;
            }
            ContKind::RecordKey { slot, entry } => {
                let end_22__: rt::Flow<
                    std::convert::Infallible,
                    _,
                    std::convert::Infallible,
                    std::convert::Infallible,
                > = 'defer_22: {
                    match record_key(
                        ast,
                        cont.id,
                        slot,
                        entry,
                        cur,
                        conts,
                        cur_at + 1,
                        stop,
                        sink,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_22 rt::Flow::Return(Err(e)),
                    };
                    break 'defer_22 rt::Flow::Return(Ok(()));
                };
                ast.cur = prev;
                match end_22__ {
                    rt::Flow::Return(v) => return v,
                }
            }
            ContKind::RecordValue { slot, entry, key } => {
                let end_23__: rt::Flow<
                    std::convert::Infallible,
                    _,
                    std::convert::Infallible,
                    std::convert::Infallible,
                > = 'defer_23: {
                    let mut row = ObjAccum::from_value(&ast.binds[(slot + 1) as usize]);
                    match insert_field(&mut row, &ast.binds[key as usize], cur) {
                        Ok(v) => v,
                        Err(e) => break 'defer_23 rt::Flow::Return(Err(e)),
                    };
                    let input = std::mem::replace(&mut ast.binds[slot as usize], Value::Null);
                    let failed: Option<Fault> = match 'try_24: {
                        match record_stage(
                            ast,
                            cont.id,
                            entry + 1,
                            row,
                            &input,
                            conts,
                            cur_at + 1,
                            stop,
                            sink,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'try_24 Err(e),
                        };
                        Ok(None)
                    } {
                        Ok(v) => v,
                        Err(err) => Some(err.clone()),
                    };
                    ast.binds[slot as usize] = input;
                    if let Some(err) = &failed {
                        break 'defer_23 rt::Flow::Return(Err(err.clone()));
                    }
                    break 'defer_23 rt::Flow::Return(Ok(()));
                };
                ast.cur = prev;
                match end_23__ {
                    rt::Flow::Return(v) => return v,
                }
            }
            ContKind::Truth => {
                ast.cur = prev;
                cur = Value::Bool(truthy(&cur));
                cur_at += 1;
            }
            ContKind::Debug => {
                ast.cur = prev;
                debug_line(ast, &cur);
                return Ok(());
            }
            ContKind::Event(slot) => {
                ast.cur = prev;
                let Some(value) = event_step(&mut ast.events[slot as usize], &cur)? else {
                    return Ok(());
                };
                observe_value_depth(ast, &value);
                cur = value;
                cur_at += 1;
            }
            ContKind::ReduceInit(slot) => {
                let end_25__: rt::Flow<
                    std::convert::Infallible,
                    _,
                    std::convert::Infallible,
                    std::convert::Infallible,
                > = 'defer_25: {
                    match run_reduce_init_limited(
                        ast,
                        cont,
                        slot,
                        conts,
                        cur_at + 1,
                        cur,
                        stop,
                        sink,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_25 rt::Flow::Return(Err(e)),
                    };
                    break 'defer_25 rt::Flow::Return(Ok(()));
                };
                ast.cur = prev;
                match end_25__ {
                    rt::Flow::Return(v) => return v,
                }
            }
            ContKind::Reduce(fold) => {
                let end_26__: rt::Flow<
                    std::convert::Infallible,
                    _,
                    std::convert::Infallible,
                    std::convert::Infallible,
                > = 'defer_26: {
                    match reduce_row(ast, cont.id, fold, cur) {
                        Ok(v) => v,
                        Err(e) => break 'defer_26 rt::Flow::Return(Err(e)),
                    };
                    break 'defer_26 rt::Flow::Return(Ok(()));
                };
                ast.cur = prev;
                match end_26__ {
                    rt::Flow::Return(v) => return v,
                }
            }
            ContKind::Add(fold) => {
                ast.cur = prev;
                let acc = Fold::take_value(&mut ast.folds[fold as usize]);
                let next = match value_add_owned(acc, cur) {
                    Ok(v) => v,
                    Err(err) => {
                        Fold::put_value(&mut ast.folds[fold as usize], Value::Null);
                        return Err(err);
                    }
                };
                if ast.max_depth_ub > ast.folds[fold as usize].acc_ub {
                    ast.folds[fold as usize].acc_ub = ast.max_depth_ub;
                }
                Fold::put_value(&mut ast.folds[fold as usize], next);
                return Ok(());
            }
            ContKind::ForeachInit(slot) => {
                let end_27__: rt::Flow<
                    std::convert::Infallible,
                    _,
                    std::convert::Infallible,
                    std::convert::Infallible,
                > = 'defer_27: {
                    match run_foreach_init_limited(
                        ast,
                        cont,
                        slot,
                        conts,
                        cur_at + 1,
                        cur,
                        stop,
                        sink,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_27 rt::Flow::Return(Err(e)),
                    };
                    break 'defer_27 rt::Flow::Return(Ok(()));
                };
                ast.cur = prev;
                match end_27__ {
                    rt::Flow::Return(v) => return v,
                }
            }
            ContKind::Foreach(fold) => {
                let failed: Option<Fault> = match 'try_28: {
                    match run_foreach_limited(ast, cont, fold, conts, cur_at + 1, cur, stop, sink) {
                        Ok(v) => v,
                        Err(e) => break 'try_28 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(Fault { kind, msg, path }) => Some(Fault {
                        kind,
                        msg: msg.clone(),
                        path: path.clone(),
                    }),
                };
                ast.cur = prev;
                if let Some(err) = &failed {
                    return Err(err.clone());
                }
                return Ok(());
            }
            ContKind::ForeachExtract { fold, extract } => {
                let end_29__: rt::Flow<
                    std::convert::Infallible,
                    _,
                    std::convert::Infallible,
                    std::convert::Infallible,
                > = 'defer_29: {
                    match run_foreach_extract(
                        ast,
                        fold,
                        extract,
                        conts,
                        cur_at + 1,
                        cur,
                        stop,
                        sink,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_29 rt::Flow::Return(Err(e)),
                    };
                    break 'defer_29 rt::Flow::Return(Ok(()));
                };
                ast.cur = prev;
                match end_29__ {
                    rt::Flow::Return(v) => return v,
                }
            }
            ContKind::TryExit(token) => {
                let step_in = cur;
                cur = Value::Null;
                let failed: Option<Fault> = match 'try_30: {
                    match eval_pipe_owned_limited(ast, conts, cur_at + 1, step_in, stop, sink) {
                        Ok(v) => v,
                        Err(e) => break 'try_30 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(Fault { kind, msg, path }) => Some(Fault {
                        kind,
                        msg: msg.clone(),
                        path: path.clone(),
                    }),
                };
                ast.cur = prev;
                if let Some(err) = &failed {
                    if matches!(err.kind, FaultKind::Runtime) {
                        match ast.try_escape {
                            Some(e) => {
                                if token < e {
                                    ast.try_escape = Some(token);
                                }
                            }
                            None => {
                                ast.try_escape = Some(token);
                            }
                        }
                    }
                    return Err(err.clone());
                }
                return Ok(());
            }
            ContKind::Alt(flag) => {
                ast.cur = prev;
                if truthy(&cur) {
                    ast.alt_seen[flag as usize] = true;
                    cur_at = cur_at + 1;
                } else {
                    return Ok(());
                }
            }
            ContKind::Probe { mode, slot } => {
                ast.cur = prev;
                let keep: bool = match mode {
                    ProbeMode::Truthy => truthy(&cur),
                    ProbeMode::Falsey => !truthy(&cur),
                    ProbeMode::Equals => value_eq(&cur, &ast.binds[slot as usize]),
                };
                if !keep {
                    return Ok(());
                }
                cur_at = cur_at + 1;
            }
            ContKind::ProbeAgainst(slot) => {
                // IN(src; s) is any(src == s; .). Both s and src can be infinite.
                let input = std::mem::replace(&mut ast.binds[slot as usize], Value::Null);
                let probe = ast.binds.len() as u64;
                ast.binds.push_grown(clone_value(&cur));
                let res: Result<bool, Fault> = match 'try_31: {
                    Ok(Ok(
                        match quantifier_answer(
                            ast,
                            Some(cont.id),
                            None,
                            ProbeMode::Equals,
                            probe,
                            &input,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'try_31 Err(e),
                        },
                    ))
                } {
                    Ok(v) => v,
                    Err(err) => Err(err.clone()),
                };
                truncate_vec_values_iter(&mut ast.binds, probe);
                ast.binds[slot as usize] = input;
                ast.cur = prev;
                match res {
                    Ok(matched) => {
                        if !matched {
                            return Ok(());
                        }
                    }
                    Err(err) => return Err(err),
                }
                cur_at += 1;
            }
            ContKind::KeepBound(slot) => {
                ast.cur = prev;
                if !truthy(&cur) {
                    return Ok(());
                }
                cur = clone_value(&ast.binds[slot as usize]);
                cur_at += 1;
            }
            ContKind::Take(slot) => {
                ast.cur = prev;
                ast.counters[slot as usize] -= 1;
                if ast.counters[slot as usize] == 0 {
                    let step_in = cur;
                    cur = Value::Null;
                    if let Err(err) =
                        eval_pipe_owned_limited(ast, conts, cur_at + 1, step_in, stop, sink)
                    {
                        if !matches!(err.kind, FaultKind::Cut(_)) {
                            ast.counters[slot as usize] = 1;
                        }
                        return Err(err);
                    }
                    return Err(cut(slot));
                }
                cur_at += 1;
            }
            ContKind::Skip { slot, want } => {
                ast.cur = prev;
                let seen: u64 = ast.counters[slot as usize];
                ast.counters[slot as usize] = seen + 1;
                if !limit_reached(seen, want) {
                    return Ok(());
                }
                cur_at = cur_at + 1;
            }
            ContKind::JoinRow {
                slot,
                idx_expr,
                join_expr,
            } => {
                let failed: Option<Fault> = match 'try_32: {
                    match run_join_row(
                        ast,
                        slot,
                        idx_expr,
                        join_expr,
                        conts,
                        cur_at + 1,
                        cur,
                        stop,
                        sink,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_32 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(Fault { kind, msg, path }) => Some(Fault {
                        kind,
                        msg: msg.clone(),
                        path: path.clone(),
                    }),
                };
                ast.cur = prev;
                if let Some(err) = &failed {
                    return Err(err.clone());
                }
                return Ok(());
            }
            ContKind::PathOperand(slot) => {
                let end_33__: rt::Flow<
                    std::convert::Infallible,
                    _,
                    std::convert::Infallible,
                    std::convert::Infallible,
                > = 'defer_33: {
                    match run_path_operand(ast, slot, cur) {
                        Ok(v) => v,
                        Err(e) => break 'defer_33 rt::Flow::Return(Err(e)),
                    };
                    if path_operand_done(ast, slot) {
                        match sink_push(sink, Value::Null) {
                            Ok(v) => v,
                            Err(e) => break 'defer_33 rt::Flow::Return(Err(e)),
                        };
                    }
                    break 'defer_33 rt::Flow::Return(Ok(()));
                };
                ast.cur = prev;
                match end_33__ {
                    rt::Flow::Return(v) => return v,
                }
            }
            ContKind::PatternKey(slot) => {
                let end_34__: rt::Flow<
                    std::convert::Infallible,
                    _,
                    std::convert::Infallible,
                    std::convert::Infallible,
                > = 'defer_34: {
                    match run_pat_key_limited(ast, slot, cur, conts, cur_at + 1, stop, sink) {
                        Ok(v) => v,
                        Err(e) => break 'defer_34 rt::Flow::Return(Err(e)),
                    };
                    break 'defer_34 rt::Flow::Return(Ok(()));
                };
                ast.cur = prev;
                match end_34__ {
                    rt::Flow::Return(v) => return v,
                }
            }
            ContKind::Step => {
                if !is_pure_step(ast, cont.id) {
                    if !ast.effects
                        && cur_at + 1 < conts.len() as u64
                        && matches!(conts[(cur_at + 1) as usize].kind, ContKind::Step)
                        && is_fused_array_add(ast, cont.id, conts[(cur_at + 1) as usize].id)
                    {
                        let body = array_body_of(ast, cont.id);
                        let summed = match eval_array_add(ast, body, &cur) {
                            Ok(v) => v,
                            Err(err) => {
                                ast.cur = prev;
                                drop_value_iter(cur);
                                return Err(err);
                            }
                        };
                        ast.cur = prev;
                        drop_value_iter(cur);
                        cur = summed;
                        cur_at += 2;
                        continue;
                    }
                    if !ast.effects
                        && cur_at + 1 >= conts.len() as u64
                        && matches!(sink.mode, SinkMode::Add)
                    {
                        let handled = match try_eval_into_add_sink(ast, cont.id, &cur, sink) {
                            Ok(v) => v,
                            Err(err) => {
                                ast.cur = prev;
                                drop_value_iter(cur);
                                return Err(err);
                            }
                        };
                        if handled {
                            ast.cur = prev;
                            drop_value_iter(cur);
                            return Ok(());
                        }
                    }
                    if !ast.effects
                        && cur_at + 1 >= conts.len() as u64
                        && matches!(stop, None)
                        && matches!(sink.mode, SinkMode::Collect)
                        && matches!(ast.flow[cont.id.raw as usize], Flow::Single)
                    {
                        let step_in = cur;
                        cur = Value::Null;
                        if !can_eval_one_stage(ast, cont.id) {
                            let mut step_in_scope = Scoped::new(step_in, drop_value_iter);
                            let step_in = &mut *step_in_scope;
                            run_cont_limited(
                                ast,
                                cont,
                                prev,
                                conts,
                                cur_at + 1,
                                step_in,
                                stop,
                                sink,
                            )?;
                            return Ok(());
                        }
                        if let Err(err) = eval_owned_into(ast, cont.id, step_in, &mut sink.items) {
                            ast.cur = prev;
                            return Err(err);
                        }
                        ast.cur = prev;
                        return Ok(());
                    }
                    if !ast.effects
                        && matches!(ast.flow[cont.id.raw as usize], Flow::Single)
                        && is_cheap_value(&cur)
                        && can_eval_one_stage(ast, cont.id)
                        && !(cur_at + 1 < conts.len() as u64
                            && matches!(conts[(cur_at + 1) as usize].kind, ContKind::Step)
                            && is_fused_count_step(ast, cont.id))
                    {
                        let got = match eval_one(ast, cont.id, &cur) {
                            Ok(v) => v,
                            Err(err) => {
                                ast.cur = prev;
                                drop_value_iter(cur);
                                return Err(err);
                            }
                        };
                        ast.cur = prev;
                        drop_value_iter(cur);
                        let Some(nv) = got else {
                            return Ok(());
                        };
                        cur = nv;
                        cur_at += 1;
                        continue;
                    }
                    run_cont_limited(ast, cont, prev, conts, cur_at + 1, &cur, stop, sink)?;
                    return Ok(());
                }
                if cur_at + 1 < conts.len() as u64
                    && matches!(conts[(cur_at + 1) as usize].kind, ContKind::Step)
                    && matches!(
                        ast.nodes[cont.id.raw as usize],
                        Node::Var(_) | Node::EnvVar { .. }
                    )
                {
                    let step_in = cur;
                    cur = Value::Null;
                    drop_value_iter(step_in);
                    let (next_at, got) = match eval_var_conts(ast, cont.id, conts, cur_at + 1, 0) {
                        Ok(v) => v,
                        Err(err) => {
                            ast.cur = prev;
                            return Err(err);
                        }
                    };
                    ast.cur = prev;
                    let Some(val) = got else {
                        return Ok(());
                    };
                    cur = val;
                    cur_at = next_at;
                    continue;
                }
                let step_in = cur;
                cur = Value::Null;
                let got: Option<Value> = match pure_step_owned(ast, cont.id, step_in) {
                    Ok(v) => v,
                    Err(Fault { kind, msg, path }) => {
                        ast.cur = prev;
                        return Err(Fault {
                            kind,
                            msg: msg.clone(),
                            path: path.clone(),
                        });
                    }
                };
                ast.cur = prev;
                match got {
                    Some(v) => {
                        cur = v;
                        cur_at = cur_at + 1;
                    }
                    None => return Ok(()),
                }
            }
        }
    }
}

/// Borrowed-input entry point: clones once then runs the owned pipeline walker.
pub(crate) fn eval_pipe_limited(
    ast: &mut Ast,
    conts: &Vec<Cont>,
    at: u64,
    v: &Value,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    if at >= conts.len() as u64 && matches!(sink.mode, SinkMode::Count) {
        if sink_reached(sink, stop) {
            return Ok(());
        }
        sink_count_borrowed(sink, v)?;
        return Ok(());
    }
    if at >= conts.len() as u64 && matches!(sink.mode, SinkMode::Discard) {
        if sink_reached(sink, stop) {
            return Ok(());
        }
        sink.count = sink.count.saturating_add(1);
        return Ok(());
    }
    if at >= conts.len() as u64 && matches!(sink.mode, SinkMode::Add) {
        if sink_reached(sink, stop) {
            return Ok(());
        }
        add_fold_push_borrowed(&mut sink.add_folds[0], v)?;
        sink.count = sink.count.saturating_add(1);
        return Ok(());
    }
    if at >= conts.len() as u64 && matches!(sink.mode, SinkMode::Stdout) {
        if sink_reached(sink, stop) {
            return Ok(());
        }
        {
            let f = sink.fmt;
            let style = sink.style;
            write_result(&mut sink.out, v, f, style)
        }?;
        sink.produced = true;
        sink.last_truthy = truthy(v);
        sink.count += 1;
        if (sink.out.len() as u64 >= rt::io::STDOUT_BUFFER_BYTES || sink.unbuffered)
            && !sink.out.is_empty()
        {
            write_stdout(&sink.out)?;
            sink.out.clear();
        }
        return Ok(());
    }
    let cur_at: u64 = at;
    if cur_at < conts.len() as u64 && matches!(conts[cur_at as usize].kind, ContKind::Step) {
        if let Node::Call { op, arg: None } = &ast.nodes[conts[cur_at as usize].id.raw as usize]
            && let Some(which) = type_pick_of_builtin(*op)
        {
            if !type_pick_holds(which, v) {
                return Ok(());
            }
        }
    }
    let owned: Value = clone_value(v);
    eval_pipe_owned_limited(ast, conts, at, owned, stop, sink)
}

/// `true` for the steps that make exactly one value from one value (a `.`-style reference), the
/// only ones [[eval_pipe_limited]] may fuse into its own loop.
pub(crate) fn is_pure_step(ast: &Ast, id: NodeId) -> bool {
    match ast.nodes[id.raw as usize] {
        Node::Identity => true,
        Node::Literal(..) => true,
        Node::Var(..) => true,
        Node::EnvVar { .. } => true,
        Node::Field { .. } => true,
        Node::Index { .. } => true,
        Node::Slice { .. } => true,
        _ => false,
    }
}
