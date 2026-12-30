//! `apps/bjq/stdlib/generators.blood`.
use crate::*;

// ---------------------------------------------------------------- generator builtins
pub(crate) fn try_range_int_fast(
    ast: &Ast,
    x0: i64,
    end: i64,
    delta: i64,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<bool, Fault> {
    let is_out: bool = matches!(sink.mode, SinkMode::Stdout)
        && !sink.fmt.seq
        && !sink.fmt.color
        && !sink.unbuffered;
    if !is_out && !matches!(sink.mode, SinkMode::Count) {
        return Ok(false);
    }
    let lim: i64 = 999_999_999_999_999;
    if x0 < -lim || x0 > lim || end < -lim || end > lim || delta < -lim || delta > lim {
        return Ok(false);
    }
    let mut mod_m: i64 = 0;
    let mut mod_r: i64 = 0;
    let mut mod_eq: bool = true;
    let mut has_op: bool = false;
    let mut bin_op: BinOp = BinOp::Add;
    let mut bin_c: i64 = 0;
    for ci in at..conts.len() as u64 {
        if !matches!(conts[ci as usize].kind, ContKind::Step) {
            return Ok(false);
        }
        let nid: NodeId = conts[ci as usize].id;
        if matches!(ast.nodes[nid.raw as usize], Node::Identity) {
            continue;
        }
        if !has_op
            && mod_m == 0
            && let Node::Call {
                op: Builtin::Select,
                arg: Some(cond),
            } = &ast.nodes[nid.raw as usize]
        {
            let Node::Binary {
                op: cop,
                left: cl,
                right: cr,
            } = &ast.nodes[cond.raw as usize]
            else {
                return Ok(false);
            };
            let Node::Binary {
                op: BinOp::Mod,
                left: ml,
                right: mr,
            } = &ast.nodes[cl.raw as usize]
            else {
                return Ok(false);
            };
            if !matches!(*cop, BinOp::Eq | BinOp::Ne)
                || !matches!(ast.nodes[ml.raw as usize], Node::Identity)
            {
                return Ok(false);
            }
            let (Some((_, mv, true, _)), Some((_, rv, true, _))) = (
                num_rhs_of(ast, *mr, BinOp::Mod),
                num_rhs_of(ast, *cr, BinOp::Mod),
            ) else {
                return Ok(false);
            };
            if mv <= 0 {
                return Ok(false);
            }
            mod_m = mv;
            mod_r = rv;
            mod_eq = matches!(*cop, BinOp::Eq);
        } else if !has_op
            && let Node::Binary {
                op: bop,
                left: bl,
                right: br,
            } = &ast.nodes[nid.raw as usize]
        {
            if !matches!(*bop, BinOp::Add | BinOp::Sub | BinOp::Mul)
                || !matches!(ast.nodes[bl.raw as usize], Node::Identity)
            {
                return Ok(false);
            }
            let Some((_, cv, true, _)) = num_rhs_of(ast, *br, BinOp::Sub) else {
                return Ok(false);
            };
            let lo: i64 = if x0 < end { x0 } else { end };
            let hi: i64 = if x0 > end { x0 } else { end };
            if (matches!(*bop, BinOp::Add) && (lo + cv < -lim || hi + cv > lim))
                || (matches!(*bop, BinOp::Sub) && (lo - cv < -lim || hi - cv > lim))
                || (matches!(*bop, BinOp::Mul)
                    && (cv < 0
                        || (cv == 0 && lo < 0)
                        || lo < -31_622_776
                        || hi > 31_622_776
                        || cv > 31_622_776))
            {
                return Ok(false);
            }
            has_op = true;
            bin_op = *bop;
            bin_c = cv;
        } else {
            return Ok(false);
        }
    }
    let sep: u8 = if sink.fmt.zero {
        0
    } else if matches!(sink.style, EmitStyle::Join) {
        1
    } else {
        10
    };
    let mut x: i64 = x0;
    let up: bool = delta > 0;
    let has_stop: bool = matches!(stop, Some(_));
    let stop_at: u64 = match stop {
        Some(v) => v,
        None => 0,
    };
    while (if up { x < end } else { x > end }) && (!has_stop || sink.count < stop_at) {
        if !is_out {
            let cur: i64 = x;
            x += delta;
            if mod_m == 0 || ((cur % mod_m == mod_r) == mod_eq) {
                sink.count = checked_count_add(sink.count, 1)?;
            }
            continue;
        }
        let mut emitted: u64 = 0;
        let _ = write_spare(&mut sink.out, 16384, |w: &mut SpareWriter| {
            while w.remaining() >= 24
                && (if up { x < end } else { x > end })
                && (!has_stop || sink.count + emitted < stop_at)
            {
                let cur: i64 = x;
                x += delta;
                if mod_m != 0 && ((cur % mod_m == mod_r) != mod_eq) {
                    continue;
                }
                let v: i64 = if !has_op {
                    cur
                } else {
                    match bin_op {
                        BinOp::Add => cur + bin_c,
                        BinOp::Sub => cur - bin_c,
                        _ => cur * bin_c,
                    }
                };
                spare_push_i64(w, v);
                if sep != 1 {
                    w.push(sep);
                }
                emitted += 1;
            }
        });
        if emitted > 0 {
            sink.produced = true;
            sink.last_truthy = true;
            sink.count += emitted;
        }
        if sink.out.len() as u64 >= rt::io::STDOUT_BUFFER_BYTES {
            write_stdout(&sink.out)?;
            sink.out.clear();
        }
    }
    Ok(true)
}

/// The two-bound opcode requires numbers. jq defines the three-argument
/// version in terms of comparisons and `+`, including for mixed operands.
/// Keep the first bound's original decimal digits until the first addition.
pub(crate) fn emit_range(
    ast: &mut Ast,
    from: &Value,
    upto: &Value,
    step: &Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    if let Value::Number(fnv) = from
        && let Value::Number(unv) = upto
        && let Value::Number(snv) = step
    {
        if let Some(x0) = exact_int_key(&fnv.text)
            && let Some(e0) = exact_int_key(&unv.text)
            && let Some(d0) = exact_int_key(&snv.text)
            && ((d0 > 0 && x0 < e0) || (d0 < 0 && x0 > e0))
        {
            let lim: i64 = 999_999_999_999_999;
            let in_lim =
                x0 >= -lim && x0 <= lim && e0 >= -lim && e0 <= lim && d0 >= -lim && d0 <= lim;
            if in_lim && at >= conts.len() as u64 {
                if sink_reached(sink, stop) {
                    return Ok(());
                }
                let up = d0 > 0;
                let span: u64 = if up {
                    ((e0 - 1 - x0) / d0) as u64
                } else {
                    ((x0 - 1 - e0) / (0 - d0)) as u64
                };
                let total: u64 = span + 1;
                let seen = sink_len(sink);
                let take: u64 = match stop {
                    Some(cap) => {
                        if total > cap - seen {
                            cap - seen
                        } else {
                            total
                        }
                    }
                    None => total,
                };
                if take == 0 {
                    return Ok(());
                }
                if matches!(sink.mode, SinkMode::Count) {
                    sink_add_count(sink, take)?;
                    return Ok(());
                }
                if matches!(sink.mode, SinkMode::Discard) {
                    sink.count = sink.count.saturating_add(take);
                    return Ok(());
                }
                if matches!(sink.mode, SinkMode::Last) {
                    let last_v = if take == 1 {
                        clone_value(from)
                    } else {
                        let lv = x0 + (take - 1) as i64 * d0;
                        Value::Number(Number {
                            text: computed_i64_text(lv),
                        })
                    };
                    if !sink.items.is_empty() {
                        drop_value_iter(sink.items.pop().expect("pop of an empty buffer"));
                    }
                    sink.items.push_grown(last_v);
                    sink.count = sink.count.saturating_add(take);
                    return Ok(());
                }
                if matches!(sink.mode, SinkMode::Collect) {
                    if take <= 16_777_216 {
                        buf_reserve(&mut sink.items, take);
                    }
                    sink.items.push_grown(clone_value(from));
                    let mut x = x0;
                    for _ in 1..take {
                        x += d0;
                        sink.items.push_grown(Value::Number(Number {
                            text: computed_i64_text(x),
                        }));
                    }
                    return Ok(());
                }
            }
            if try_range_int_fast(ast, x0, e0, d0, conts, at, stop, sink)? {
                return Ok(());
            }
            if in_lim {
                if sink_reached(sink, stop) {
                    return Ok(());
                }
                eval_pipe_limited(ast, conts, at, from, stop, sink)?;
                let up = d0 > 0;
                let mut x = x0 + d0;
                while (if up { x < e0 } else { x > e0 }) && !sink_reached(sink, stop) {
                    eval_pipe_owned_limited(
                        ast,
                        conts,
                        at,
                        Value::Number(Number {
                            text: computed_i64_text(x),
                        }),
                        stop,
                        sink,
                    )?;
                    x += d0;
                }
                return Ok(());
            }
        }
    }
    if matches!(from, Value::Number(_))
        && matches!(upto, Value::Number(_))
        && matches!(step, Value::Number(_))
    {
        let mut x = as_f64(from);
        let end = as_f64(upto);
        let delta = as_f64(step);
        if (delta > 0.0 && x < end) || (delta < 0.0 && x > end) {
            if sink_reached(sink, stop) {
                return Ok(());
            }
            eval_pipe_limited(ast, conts, at, from, stop, sink)?;
            x += delta;
            while (delta > 0.0 && x < end) || (delta < 0.0 && x > end) {
                if sink_reached(sink, stop) {
                    return Ok(());
                }
                eval_pipe_owned_limited(ast, conts, at, number_of(x), stop, sink)?;
                x += delta;
            }
        }
        return Ok(());
    }
    let order = value_cmp(step, &num_value(0));
    let mut value = from.clone();
    let mut n = 0u64;
    while !sink_reached(sink, stop) {
        let c = value_cmp(&value, upto);
        if !((matches!(order, Ordering::Greater) && matches!(c, Ordering::Less))
            || (matches!(order, Ordering::Less) && matches!(c, Ordering::Greater)))
        {
            return Ok(());
        }
        if n >= MAX_LOOP_STEPS {
            return Err(runtime("range ran too long"));
        }
        eval_pipe_limited(ast, conts, at, &value, stop, sink)?;
        if sink_reached(sink, stop) {
            return Ok(());
        }
        value = value_add(&value, step)?;
        n += 1;
    }
    Ok(())
}

pub(crate) fn finish_loop_state(state: Value, steps: u64) -> Result<(), Fault> {
    if steps > 1 {
        let ok = check_owned_depth(state, MAX_TREE_DEPTH)?;
        drop_value_iter(ok);
        Ok(())
    } else {
        drop_value_iter(state);
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum LoopKind {
    While,
    Until,
}

/// Deferred branches still waiting on one owned loop state so large states are never cloned
/// upfront for unvisited condition outputs.
#[derive(Debug)]
pub(crate) enum LoopBranches {
    /// `cond` has not been evaluated for `state` yet (1 pending unit).
    Eval,
    /// `while`: further truthy condition branches waiting on `state` (always >= 1).
    WhileRest(u64),
    /// `until`: remaining condition truthiness flags in reverse order (pop yields next; non-empty).
    UntilRest(Vec<bool>),
}

#[derive(Debug)]
pub(crate) struct LoopFrame {
    pub(crate) state: Value,
    pub(crate) branches: LoopBranches,
}

#[derive(Debug)]
pub(crate) struct LoopWork {
    pub(crate) stack: Vec<LoopFrame>,
    pub(crate) steps: u64,
    pub(crate) pending: u64,
    pub(crate) held: Option<HeldFault>,
}

impl LoopWork {
    /// Holds a fault until the branches made before it have run. Every frame still waiting comes
    /// after the fault, so none of them is ever reached.
    pub(crate) fn hold(&mut self, held: HeldFault) {
        drain_loop_frames(&mut self.stack);
        drop_held_fault(&mut self.held);
        self.pending = 0;
        self.held = Some(held);
    }
}

pub(crate) fn drain_loop_frames(stack: &mut Vec<LoopFrame>) {
    while !stack.is_empty() {
        let frame: LoopFrame = stack.pop().expect("pop of an empty buffer");
        drop_value_iter(frame.state);
    }
}

pub(crate) fn loop_too_long(kind: LoopKind) -> Fault {
    runtime(match kind {
        LoopKind::While => "while ran too long",
        LoopKind::Until => "until ran too long",
    })
}

pub(crate) fn reserve_loop_pending(work: &mut LoopWork, extra: u64) -> bool {
    if extra == 0 {
        return true;
    }
    let used: u64 = work.steps + work.pending;
    if used >= MAX_LOOP_STEPS || extra > MAX_LOOP_STEPS - used {
        return false;
    }
    work.pending = work.pending + extra;
    true
}

pub(crate) fn push_next_loop_states(
    nexts: &mut Vec<Value>,
    work: &mut LoopWork,
    kind: LoopKind,
) -> Result<(), Fault> {
    let n: u64 = nexts.len() as u64;
    if n == 0 {
        return Ok(());
    }
    if !reserve_loop_pending(work, n) {
        return Err(loop_too_long(kind));
    }
    while !nexts.is_empty() {
        work.stack.push_grown(LoopFrame {
            state: nexts.pop().expect("pop of an empty buffer"),
            branches: LoopBranches::Eval,
        });
    }
    Ok(())
}

pub(crate) fn drain_while_truthy_count(conds: &mut Vec<Value>) -> u64 {
    let mut count: u64 = 0;
    while !conds.is_empty() {
        let c: Value = conds.pop().expect("pop of an empty buffer");
        if truthy(&c) {
            count = count + 1;
        }
        drop_value_iter(c);
    }
    count
}

/// Drains `conds` iteratively into reverse-order truthiness flags for `conds[1..]`, returning
/// `conds[0]`'s truthiness. Caller ensures `conds.len() > 0`.
pub(crate) fn drain_until_flags(conds: &mut Vec<Value>) -> (bool, Vec<bool>) {
    let mut tail: Vec<bool> = Vec::new();
    while conds.len() > 1 {
        let c: Value = conds.pop().expect("pop of an empty buffer");
        let b: bool = truthy(&c);
        drop_value_iter(c);
        tail.push_grown(b);
    }
    let first_v: Value = conds.pop().expect("pop of an empty buffer");
    let first: bool = truthy(&first_v);
    drop_value_iter(first_v);
    (first, tail)
}

pub(crate) fn check_last_sink_item_depth(
    sink: &mut EvalSink,
    at: u64,
    conts_len: u64,
    start_len: u64,
) -> Result<(), Fault> {
    if at >= conts_len
        && (sink_len(sink) > start_len
            || (matches!(sink.mode, SinkMode::Last) && start_len == u64::MAX))
        && !sink.items.is_empty()
    {
        let last: Value = sink.items.pop().expect("pop of an empty buffer");
        sink.items
            .push_grown(check_owned_depth(last, MAX_TREE_DEPTH)?);
    };
    Ok(())
}

pub(crate) fn step_while_branch(
    ast: &mut Ast,
    step: NodeId,
    state: Value,
    rem: u64,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
    work: &mut LoopWork,
    start_len: u64,
) -> Result<bool, Fault> {
    if let Err(err) = eval_pipe_limited(ast, conts, at, &state, stop, sink) {
        drop_value_iter(state);
        return Err(err);
    }
    if sink_reached(sink, stop) {
        finish_loop_state(state, work.steps)?;
        return Ok(true);
    }
    let mut nexts: Vec<Value> = Vec::new();
    let end_12__ = 'defer_12: {
        if rem > 0 {
            let held = eval_held(ast, step, &state, &mut nexts);
            if let Some(fault) = held {
                drop_value_iter(state);
                work.hold(fault);
            } else {
                work.stack.push_grown(LoopFrame {
                    state,
                    branches: LoopBranches::WhileRest(rem),
                });
            }
        } else {
            let held = eval_owned_held(ast, step, state, &mut nexts);
            if let Some(fault) = held {
                work.hold(fault);
            }
        }
        if nexts.is_empty() {
            match check_last_sink_item_depth(sink, at, conts.len() as u64, start_len) {
                Ok(v) => v,
                Err(e) => break 'defer_12 Err(e),
            };
            break 'defer_12 Ok(false);
        }
        match push_next_loop_states(&mut nexts, work, LoopKind::While) {
            Ok(v) => v,
            Err(e) => break 'defer_12 Err(e),
        };
        Ok(false)
    };
    drain_buf_iter(&mut nexts);
    end_12__
}

pub(crate) fn step_until_branch(
    ast: &mut Ast,
    step: NodeId,
    state: Value,
    emit: bool,
    tail: Vec<bool>,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
    work: &mut LoopWork,
) -> Result<bool, Fault> {
    if emit {
        let checked: Value = check_owned_depth(state, MAX_TREE_DEPTH)?;
        if !tail.is_empty() {
            if let Err(err) = eval_pipe_limited(ast, conts, at, &checked, stop, sink) {
                drop_value_iter(checked);
                return Err(err);
            }
            if sink_reached(sink, stop) {
                drop_value_iter(checked);
                return Ok(true);
            }
            work.stack.push_grown(LoopFrame {
                state: checked,
                branches: LoopBranches::UntilRest(tail),
            });
        } else {
            eval_pipe_owned_limited(ast, conts, at, checked, stop, sink)?;
            if sink_reached(sink, stop) {
                return Ok(true);
            }
        }
        return Ok(false);
    }
    let mut nexts: Vec<Value> = Vec::new();
    let end_13__ = 'defer_13: {
        if !tail.is_empty() {
            let held = eval_held(ast, step, &state, &mut nexts);
            if let Some(fault) = held {
                drop_value_iter(state);
                work.hold(fault);
            } else {
                work.stack.push_grown(LoopFrame {
                    state,
                    branches: LoopBranches::UntilRest(tail),
                });
            }
        } else {
            let held = eval_owned_held(ast, step, state, &mut nexts);
            if let Some(fault) = held {
                work.hold(fault);
            }
        }
        match push_next_loop_states(&mut nexts, work, LoopKind::Until) {
            Ok(v) => v,
            Err(e) => break 'defer_13 Err(e),
        };
        Ok(false)
    };
    drain_buf_iter(&mut nexts);
    end_13__
}

pub(crate) fn loop_limited(
    ast: &mut Ast,
    kind: LoopKind,
    cond: NodeId,
    step: NodeId,
    v: &Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    if sink_reached(sink, stop) {
        return Ok(());
    }
    let start_len: u64 = sink_len(sink);
    let mut work = LoopWork {
        stack: vec![LoopFrame {
            state: clone_value(v),
            branches: LoopBranches::Eval,
        }],
        steps: 0,
        pending: 1,
        held: None,
    };
    let end_14__ = 'defer_14: {
        while !work.stack.is_empty() {
            let frame: LoopFrame = work.stack.pop().expect("pop of an empty buffer");
            let state: Value = frame.state;
            let branches: LoopBranches = frame.branches;
            if sink_reached(sink, stop) {
                if matches!(kind, LoopKind::While) {
                    match finish_loop_state(state, work.steps) {
                        Ok(v) => v,
                        Err(e) => break 'defer_14 Err(e),
                    };
                } else {
                    drop_value_iter(state);
                }
                break 'defer_14 Ok(());
            }
            if work.steps >= MAX_LOOP_STEPS {
                drop_value_iter(state);
                break 'defer_14 Err(loop_too_long(kind));
            }
            work.steps = work.steps + 1;
            work.pending = work.pending - 1;
            match branches {
                LoopBranches::Eval => {
                    if !multiple(&ast.flow, cond) {
                        let c_res: Result<Option<Value>, Fault> = match 'try_16: {
                            Ok(Ok(match eval_one(ast, cond, &state) {
                                Ok(v) => v,
                                Err(e) => break 'try_16 Err(e),
                            }))
                        } {
                            Ok(v) => v,
                            Err(err) => Err(err.clone()),
                        };
                        let cv_opt: Option<Value> = match c_res {
                            Ok(o) => o,
                            Err(err) => {
                                work.hold(hold_fault(ast, err));
                                None
                            }
                        };
                        let Some(cv) = cv_opt else {
                            if matches!(kind, LoopKind::While) {
                                match finish_loop_state(state, work.steps) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_14 Err(e),
                                };
                            } else {
                                drop_value_iter(state);
                            }
                            continue;
                        };
                        let ok = truthy(&cv);
                        drop_value_iter(cv);
                        match kind {
                            LoopKind::While => {
                                if !ok {
                                    match finish_loop_state(state, work.steps) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_14 Err(e),
                                    };
                                    continue;
                                }
                                if match step_while_branch(
                                    ast, step, state, 0, conts, at, stop, sink, &mut work,
                                    start_len,
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_14 Err(e),
                                } {
                                    break 'defer_14 Ok(());
                                }
                            }
                            LoopKind::Until => {
                                if match step_until_branch(
                                    ast,
                                    step,
                                    state,
                                    ok,
                                    Vec::new(),
                                    conts,
                                    at,
                                    stop,
                                    sink,
                                    &mut work,
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_14 Err(e),
                                } {
                                    break 'defer_14 Ok(());
                                }
                            }
                        }
                        continue;
                    }
                    let mut conds: Vec<Value> = Vec::new();
                    let end_17__: rt::Flow<_, _, std::convert::Infallible, rt::Jump> = 'defer_17: {
                        rt::Flow::Value({
                            let held = eval_held(ast, cond, &state, &mut conds);
                            if let Some(fault) = held {
                                work.hold(fault);
                            }
                            match kind {
                                LoopKind::While => {
                                    let count: u64 = drain_while_truthy_count(&mut conds);
                                    if count == 0 {
                                        match finish_loop_state(state, work.steps) {
                                            Ok(v) => v,
                                            Err(e) => break 'defer_17 rt::Flow::Return(Err(e)),
                                        };
                                        break 'defer_17 rt::Flow::Loop(rt::Jump::Continue);
                                    }
                                    let rem: u64 = count - 1;
                                    if !reserve_loop_pending(&mut work, rem) {
                                        drop_value_iter(state);
                                        break 'defer_17 rt::Flow::Return(Err(loop_too_long(kind)));
                                    }
                                    if match step_while_branch(
                                        ast, step, state, rem, conts, at, stop, sink, &mut work,
                                        start_len,
                                    ) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_17 rt::Flow::Return(Err(e)),
                                    } {
                                        break 'defer_17 rt::Flow::Return(Ok(()));
                                    }
                                }
                                LoopKind::Until => {
                                    if conds.is_empty() {
                                        drop_value_iter(state);
                                        break 'defer_17 rt::Flow::Loop(rt::Jump::Continue);
                                    }
                                    let (emit, tail) = drain_until_flags(&mut conds);
                                    if !reserve_loop_pending(&mut work, tail.len() as u64) {
                                        drop_value_iter(state);
                                        break 'defer_17 rt::Flow::Return(Err(loop_too_long(kind)));
                                    }
                                    if match step_until_branch(
                                        ast, step, state, emit, tail, conts, at, stop, sink,
                                        &mut work,
                                    ) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_17 rt::Flow::Return(Err(e)),
                                    } {
                                        break 'defer_17 rt::Flow::Return(Ok(()));
                                    }
                                }
                            }
                        })
                    };
                    drain_buf_iter(&mut conds);
                    match end_17__ {
                        rt::Flow::Value(()) => {}
                        rt::Flow::Return(v) => break 'defer_14 v,
                        rt::Flow::Loop(rt::Jump::Break) => unreachable!(),
                        rt::Flow::Loop(rt::Jump::Continue) => continue,
                    }
                }
                LoopBranches::WhileRest(rem) => {
                    if match step_while_branch(
                        ast,
                        step,
                        state,
                        rem - 1,
                        conts,
                        at,
                        stop,
                        sink,
                        &mut work,
                        start_len,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_14 Err(e),
                    } {
                        break 'defer_14 Ok(());
                    }
                }
                LoopBranches::UntilRest(mut tail) => {
                    let emit: bool = tail.pop().expect("pop of an empty buffer");
                    if match step_until_branch(
                        ast, step, state, emit, tail, conts, at, stop, sink, &mut work,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_14 Err(e),
                    } {
                        break 'defer_14 Ok(());
                    }
                }
            }
        }
        if matches!(kind, LoopKind::While) {
            match check_last_sink_item_depth(sink, at, conts.len() as u64, start_len) {
                Ok(v) => v,
                Err(e) => break 'defer_14 Err(e),
            };
        }
        if !sink_reached(sink, stop) {
            match raise_held(ast, &mut work.held) {
                Ok(v) => v,
                Err(e) => break 'defer_14 Err(e),
            };
        };
        Ok(())
    };
    {
        drain_loop_frames(&mut work.stack);
        drop_held_fault(&mut work.held);
    }
    end_14__
}

/// `while(cond; update)` streamed: every state runs through the rest of the pipe as it is made,
/// so `0 | [limit(3; while(true; . + 1))]` is `[0,1,2]` and stops there.
pub(crate) fn while_limited(
    ast: &mut Ast,
    cond: NodeId,
    update: NodeId,
    v: &Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    loop_limited(ast, LoopKind::While, cond, update, v, conts, at, stop, sink)
}

/// `until(cond; next)` streamed: each terminal state whose `cond` holds runs through the rest of
/// the pipe as it is reached, stopping before unvisited branches when the sink reaches its limit.
pub(crate) fn until_limited(
    ast: &mut Ast,
    cond: NodeId,
    next: NodeId,
    v: &Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    loop_limited(ast, LoopKind::Until, cond, next, v, conts, at, stop, sink)
}

pub(crate) fn repeat_const_sink(
    value: &Value,
    need: u64,
    target: u64,
    sink: &mut EvalSink,
) -> Result<bool, Fault> {
    if matches!(sink.mode, SinkMode::Count) {
        sink_count_borrowed(sink, value)?;
        sink.count = target;
        return Ok(true);
    }
    if matches!(sink.mode, SinkMode::Discard) {
        sink.count = target;
        return Ok(true);
    }
    if matches!(sink.mode, SinkMode::Collect) {
        if need <= 16_777_216 {
            buf_reserve(&mut sink.items, need);
        }
        for _ in 0..need {
            sink.items.push_grown(clone_value(value));
        }
        return Ok(true);
    }
    if matches!(sink.mode, SinkMode::Add)
        && let Value::Str(s) = value
        && matches!(sink.add_folds[0].kind, AddKind::Empty | AddKind::Str)
    {
        add_fold_repeat_str(&mut sink.add_folds[0], s, need);
        sink.count = target;
        return Ok(true);
    }
    Ok(false)
}

/// `repeat(f)` streamed: each pass's values run through the rest of the pipe one at a time, so
/// `[first(repeat(1,2) | select(. == 2))]` is `[2]` and `[limit(3; repeat(1) | . + 1)]` is
/// `[2,2,2]`.
pub(crate) fn repeat_limited(
    ast: &mut Ast,
    expr: NodeId,
    v: &Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    if at >= conts.len() as u64
        && let Some(target) = stop
    {
        let seen = sink_len(sink);
        if seen >= target {
            return Ok(());
        }
        let need = target - seen;
        match &ast.nodes[expr.raw as usize] {
            Node::Literal(value) => {
                if repeat_const_sink(value, need, target, sink)? {
                    return Ok(());
                }
            }
            Node::Identity => {
                if repeat_const_sink(v, need, target, sink)? {
                    return Ok(());
                }
            }
            _ => {}
        }
    }
    let bounded = matches!(stop, Some(_)) || has_take_cont(conts, at);
    let mut idle: u64 = 0;
    let mut last_prog: u64 = if bounded {
        outer_bound_progress(ast, conts, at, sink)
    } else {
        0
    };
    loop {
        if sink_reached(sink, stop) {
            return Ok(());
        }
        if idle >= MAX_LOOP_STEPS {
            return Err(runtime("repeat ran too long"));
        }
        eval_stage_limited(ast, expr, conts, at, v, stop, sink)?;
        if bounded {
            let prog = outer_bound_progress(ast, conts, at, sink);
            if prog != last_prog {
                idle = 0;
                last_prog = prog;
            } else {
                idle += 1;
            }
        } else {
            idle += 1;
        }
    }
}

/// A downstream filter can drop a value or expand one value into many.
/// Count here, at the input to that filter. The private cut only unwinds to
/// the matching counter; neither a user `catch` nor a nested limit sees it.
pub(crate) fn limit_limited(
    ast: &mut Ast,
    count: NodeId,
    expr: NodeId,
    v: &Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let mut counts = Vec::new();
    let end_20__ = 'defer_20: {
        match eval_into(ast, count, v, &mut counts) {
            Ok(v) => v,
            Err(e) => break 'defer_20 Err(e),
        };
        for i in 0..counts.len() as u64 {
            if sink_reached(sink, stop) {
                break 'defer_20 Ok(());
            }
            match take_count(ast, &counts[i as usize], expr, v, conts, at, stop, sink) {
                Ok(v) => v,
                Err(e) => break 'defer_20 Err(e),
            };
        }
        Ok(())
    };
    drain_buf_iter(&mut counts);
    end_20__
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum CountBound {
    /// String or container: jq faults on subtraction only when the generator yields a value.
    Deferred,
    /// Resolved count (`None` at or above `EXACT_INT_MAX`, including `infinite`).
    Bound(Option<u64>),
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum CountDemand {
    /// Probing a deferred count exhausted the source; do not replay its effects.
    Empty,
    /// Resolved count (`None` at or above `EXACT_INT_MAX`, including `infinite`).
    Bound(Option<u64>),
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum StreamPick {
    Last,
    Nth(Option<u64>),
}

/// jq orders strings and containers above zero. Their first subtraction
/// faults only when the generator produces a value. Both path and value
/// evaluation handle that case lazily. `skip` and `nth` round down.
pub(crate) fn count_bound(op: Builtin, count: &Value) -> Result<CountBound, Fault> {
    if matches!(count, Value::Str(_) | Value::Object(_) | Value::List(_)) {
        return Ok(CountBound::Deferred);
    }
    let ord = value_cmp(count, &num_value(0));
    if matches!(ord, Ordering::Less) {
        if matches!(op, Builtin::Nth) {
            return Err(runtime("nth doesn't support negative indices"));
        }
        let name: &str = if matches!(op, Builtin::Limit) {
            "limit"
        } else {
            "skip"
        };
        return Err(runtime(&rt::text(&[
            &name,
            &" doesn't support negative count",
        ])));
    }
    if matches!(ord, Ordering::Equal) {
        return Ok(CountBound::Bound(Some(0)));
    }
    let n = as_f64(count);
    if n >= EXACT_INT_MAX as f64 {
        return Ok(CountBound::Bound(None));
    }
    if matches!(op, Builtin::Skip | Builtin::Nth) {
        return Ok(CountBound::Bound(Some(n.floor() as u64)));
    }
    // A positive literal below the smallest double still takes one value.
    Ok(CountBound::Bound(Some(if n < 1.0 {
        1
    } else {
        n.ceil() as u64
    })))
}

/// `Empty` means the probe exhausted the source. Don't replay its effects.
pub(crate) fn generator_count(
    ast: &mut Ast,
    op: Builtin,
    count: &Value,
    expr: NodeId,
    v: &Value,
) -> Result<CountDemand, Fault> {
    if let CountBound::Bound(want) = count_bound(op, count)? {
        return Ok(CountDemand::Bound(want));
    }
    let mut got = Vec::new();
    let end_22__ = 'defer_22: {
        match eval_limited_buf(ast, expr, v, Some(1), &mut got) {
            Ok(v) => v,
            Err(e) => break 'defer_22 Err(e),
        };
        if !got.is_empty() {
            break 'defer_22 Err(arithmetic_fault(count, &number_of(1.0), "subtracted"));
        }
        Ok(CountDemand::Empty)
    };
    drain_buf_iter(&mut got);
    end_22__
}

pub(crate) fn take_count(
    ast: &mut Ast,
    count: &Value,
    expr: NodeId,
    v: &Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let CountDemand::Bound(bound) = generator_count(ast, Builtin::Limit, count, expr, v)? else {
        return Ok(());
    };
    let Some(want) = bound else {
        eval_stage_limited(ast, expr, conts, at, v, stop, sink)?;
        return Ok(());
    };
    if want == 0 {
        return Ok(());
    }
    if at >= conts.len() as u64 {
        let seen = sink_len(sink);
        match stop {
            Some(limit) => {
                let target = if seen >= limit || want >= limit - seen {
                    limit
                } else {
                    seen + want
                };
                eval_limited(ast, expr, v, Some(target), sink)?;
                return Ok(());
            }
            None => {
                let rem = u64::MAX - seen;
                if want <= rem {
                    eval_limited(ast, expr, v, Some(seen + want), sink)?;
                    return Ok(());
                } else if matches!(sink.mode, SinkMode::Count) {
                    // `want > rem` ensures `rem < std.u64.MAX`, so `rem + 1` stops on the first
                    // overflowing item instead of running up to `want`; `hold_fault` keeps any
                    // trailing `error(v)`/`break` payload off `ast.error_values` on overflow.
                    let mut sub = sink_buf(Vec::new());
                    sub.mode = SinkMode::Count;
                    sub.track_count_depth = sink.track_count_depth;
                    let mut held: Option<HeldFault> = match 'try_23: {
                        match eval_limited(ast, expr, v, Some(rem + 1), &mut sub) {
                            Ok(v) => v,
                            Err(e) => break 'try_23 Err(e),
                        };
                        Ok(None)
                    } {
                        Ok(v) => v,
                        Err(err) => Some(hold_fault(ast, err)),
                    };
                    let end_24__: rt::Flow<
                        std::convert::Infallible,
                        _,
                        std::convert::Infallible,
                        std::convert::Infallible,
                    > = 'defer_24: {
                        if sub.max_count_depth > sink.max_count_depth {
                            sink.max_count_depth = sub.max_count_depth;
                        }
                        match sink_add_count(sink, sub.count) {
                            Ok(v) => v,
                            Err(e) => break 'defer_24 rt::Flow::Return(Err(e)),
                        };
                        match raise_held(ast, &mut held) {
                            Ok(v) => v,
                            Err(e) => break 'defer_24 rt::Flow::Return(Err(e)),
                        };
                        break 'defer_24 rt::Flow::Return(Ok(()));
                    };
                    drop_held_fault(&mut held);
                    match end_24__ {
                        rt::Flow::Return(v) => return v,
                    }
                } else if matches!(sink.mode, SinkMode::Last) {
                    let mut sub = sink_buf(Vec::new());
                    sub.mode = SinkMode::Last;
                    let end_25__: rt::Flow<
                        std::convert::Infallible,
                        _,
                        std::convert::Infallible,
                        std::convert::Infallible,
                    > = 'defer_25: {
                        let failed: Option<Fault> = match 'try_26: {
                            match eval_limited(ast, expr, v, Some(want), &mut sub) {
                                Ok(v) => v,
                                Err(e) => break 'try_26 Err(e),
                            };
                            Ok(None)
                        } {
                            Ok(v) => v,
                            Err(err) => Some(err.clone()),
                        };
                        if !sub.items.is_empty() {
                            if !sink.items.is_empty() {
                                drop_value_iter(sink.items.pop().expect("pop of an empty buffer"));
                            }
                            sink.items
                                .push_grown(sub.items.pop().expect("pop of an empty buffer"));
                        }
                        sink.count = sink.count.saturating_add(sub.count);
                        if let Some(err) = &failed {
                            break 'defer_25 rt::Flow::Return(Err(err.clone()));
                        }
                        break 'defer_25 rt::Flow::Return(Ok(()));
                    };
                    drain_buf_iter(&mut sub.items);
                    match end_25__ {
                        rt::Flow::Return(v) => return v,
                    }
                } else if matches!(sink.mode, SinkMode::Add | SinkMode::Discard) {
                    // With no outer stop or continuation, rebase the sink counter so a bounded
                    // stream (such as `repeat("")`) keeps its O(1) fold past `u64::MAX` items.
                    sink.count = 0;
                    let failed: Option<Fault> = match 'try_27: {
                        match eval_limited(ast, expr, v, Some(want), sink) {
                            Ok(v) => v,
                            Err(e) => break 'try_27 Err(e),
                        };
                        Ok(None)
                    } {
                        Ok(v) => v,
                        Err(err) => Some(err.clone()),
                    };
                    sink.count = seen.saturating_add(sink.count);
                    if let Some(err) = &failed {
                        return Err(err.clone());
                    }
                    return Ok(());
                }
            }
        }
    }
    let slot = ast.counters.len() as u64;
    ast.counters.push_grown(want);
    let end_28__ = 'defer_28: {
        let next = conts_prefix(
            Cont {
                id: expr,
                env: ast.cur,
                kind: ContKind::Take(slot),
            },
            conts,
            at,
        );
        match eval_stage_limited(ast, expr, &next, 0, v, stop, sink) {
            Ok(()) => {}
            Err(Fault {
                kind: FaultKind::Cut(counter),
                ..
            }) => {
                if counter != slot {
                    break 'defer_28 Err(cut(counter));
                }
            }
            Err(err) => break 'defer_28 Err(err),
        };
        Ok(())
    };
    ast.counters.truncate(slot as usize);
    end_28__
}

/// `first(f)` = `limit(1; f)`: one value is all it keeps, so the limited walker stops the source
/// the moment the first one exists.
pub(crate) fn first_limited(
    ast: &mut Ast,
    expr: NodeId,
    v: &Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let mut got: Vec<Value> = Vec::new();
    eval_limited_buf(ast, expr, v, Some(1), &mut got)?;
    if !got.is_empty() {
        let first: Value = take_slot_null(&mut got, 0);
        drain_buf_iter(&mut got);
        eval_pipe_owned_limited(ast, conts, at, first, stop, sink)?;
    };
    Ok(())
}

/// `isempty(f)`: one value asked for, and only whether it came.
pub(crate) fn isempty_limited(
    ast: &mut Ast,
    expr: NodeId,
    v: &Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let mut got: Vec<Value> = Vec::new();
    let end_29__ = 'defer_29: {
        match eval_limited_buf(ast, expr, v, Some(1), &mut got) {
            Ok(v) => v,
            Err(e) => break 'defer_29 Err(e),
        };
        let empty: bool = got.is_empty();
        drain_buf_iter(&mut got);
        eval_pipe_limited(ast, conts, at, &Value::Bool(empty), stop, sink)
    };
    drain_buf_iter(&mut got);
    end_29__
}

/// `limit(n; f)` outside a pipe: the kept values go straight onto `out`.
pub(crate) fn limit_by_into(
    ast: &mut Ast,
    count: NodeId,
    expr: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let empty: Vec<Cont> = Vec::new();
    let taken: Vec<Value> = std::mem::take(out);
    *out = Vec::new();
    let mut sink: EvalSink = sink_buf(taken);
    let failed: Option<Fault> = {
        let _layer_31 = DiscardStdio::provide();

        match 'try_30: {
            match limit_limited(ast, count, expr, input, &empty, 0, None, &mut sink) {
                Ok(v) => v,
                Err(e) => break 'try_30 Err(e),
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

/// A one-slot receiver. `nth` drops a prefix and stops at its first answer;
/// `last` consumes the whole stream without seeding an empty stream with null.
pub(crate) fn stream_item(
    ast: &mut Ast,
    expr: NodeId,
    input: &Value,
    pick: StreamPick,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let slot = ast.counters.len() as u64;
    let end_32__ = 'defer_32: {
        let mut sink = sink_buf(Vec::new());
        let mut conts: Vec<Cont> = Vec::new();
        let stop: Option<u64> = match pick {
            StreamPick::Nth(want) => {
                ast.counters.push_grown(0);
                conts.push_grown(Cont {
                    id: expr,
                    env: ast.cur,
                    kind: ContKind::Skip { slot, want },
                });
                Some(1)
            }
            StreamPick::Last => {
                sink.mode = SinkMode::Last;
                None
            }
        };
        let failed: Option<Fault> = {
            let _layer_34 = DiscardStdio::provide();

            match 'try_33: {
                match eval_stage_limited(ast, expr, &conts, 0, input, stop, &mut sink) {
                    Ok(v) => v,
                    Err(e) => break 'try_33 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(err) => Some(err),
            }
        };
        if let Some(err) = &failed {
            drain_buf_iter(&mut sink.items);
            break 'defer_32 Err(err.clone());
        }
        if !sink.items.is_empty() {
            let value = sink.items.pop().expect("pop of an empty buffer");
            observe_value_depth(ast, &value);
            out.push_grown(value);
        };
        Ok(())
    };
    ast.counters.truncate(slot as usize);
    end_32__
}

/// jq 1.8 defines nth(n; g) as first(skip(n; g)) after its negative-index
/// check. Use the same generator demand for an empty or failing g as skip.
pub(crate) fn nth_item(
    ast: &mut Ast,
    count: &Value,
    expr: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if let CountDemand::Bound(want) = generator_count(ast, Builtin::Nth, count, expr, input)? {
        stream_item(ast, expr, input, StreamPick::Nth(want), out)?;
    };
    Ok(())
}

pub(crate) fn nth_by_into(
    ast: &mut Ast,
    count: NodeId,
    expr: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut counts = Vec::new();
    let end_35__ = 'defer_35: {
        match eval_into(ast, count, input, &mut counts) {
            Ok(v) => v,
            Err(e) => break 'defer_35 Err(e),
        };
        for i in 0..counts.len() as u64 {
            match nth_item(ast, &counts[i as usize], expr, input, out) {
                Ok(v) => v,
                Err(e) => break 'defer_35 Err(e),
            };
        }
        Ok(())
    };
    drain_buf_iter(&mut counts);
    end_35__
}

/// `first(f)`: the first output of f, and nothing when f makes none.
pub(crate) fn first_by_into(
    ast: &mut Ast,
    expr: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if !multiple(&ast.flow, expr) {
        eval_into(ast, expr, input, out)?;
        return Ok(());
    }
    let mut got: Vec<Value> = Vec::new();
    let end_37__ = 'defer_37: {
        match eval_limited_buf(ast, expr, input, Some(1), &mut got) {
            Ok(v) => v,
            Err(e) => break 'defer_37 Err(e),
        };
        if !got.is_empty() {
            out.push_grown(take_slot_null(&mut got, 0));
        };
        Ok(())
    };
    drain_buf_iter(&mut got);
    end_37__
}

pub(crate) fn isempty_by_into(
    ast: &mut Ast,
    expr: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut got: Vec<Value> = Vec::new();
    let end_38__ = 'defer_38: {
        match eval_limited_buf(ast, expr, input, Some(1), &mut got) {
            Ok(v) => v,
            Err(e) => break 'defer_38 Err(e),
        };
        out.push_grown(Value::Bool(got.is_empty()));
        Ok(())
    };
    drain_buf_iter(&mut got);
    end_38__
}

pub(crate) fn loop_into(
    ast: &mut Ast,
    kind: LoopKind,
    cond: NodeId,
    step: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let empty: Vec<Cont> = Vec::new();
    let taken: Vec<Value> = std::mem::take(out);
    *out = Vec::new();
    let mut sink: EvalSink = sink_buf(taken);
    let failed: Option<Fault> = {
        let _layer_40 = DiscardStdio::provide();

        match 'try_39: {
            match loop_limited(ast, kind, cond, step, input, &empty, 0, None, &mut sink) {
                Ok(v) => v,
                Err(e) => break 'try_39 Err(e),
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

/// `until(cond; next)`: every terminal state whose `cond` holds, walked in DFS order.
pub(crate) fn until_by_into(
    ast: &mut Ast,
    cond: NodeId,
    next: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    loop_into(ast, LoopKind::Until, cond, next, input, out)
}

/// `while(cond; update)`: every state (the input first) whose `cond` holds, outside a limit.
pub(crate) fn while_by_into(
    ast: &mut Ast,
    cond: NodeId,
    update: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    loop_into(ast, LoopKind::While, cond, update, input, out)
}

/// `error`'s message: a string is itself, anything else is its JSON text (what jq prints).
pub(crate) fn error_message(v: &Value) -> Str {
    match v {
        Value::Str(value) => rt::owned(&value),
        other => to_json_text(other),
    }
}

/// `error(msg)`: the first output of `msg` becomes the runtime fault's message.
pub(crate) fn error_by_into(
    ast: &mut Ast,
    arg: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let thrown: Value = if !multiple(&ast.flow, arg) && can_eval_one_stage(ast, arg) {
        let Some(v) = eval_one(ast, arg, input)? else {
            return Ok(());
        };
        v
    } else {
        let mut msgs = Vec::new();
        let end_41__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_41: {
            rt::Flow::Value({
                match eval_limited_buf(ast, arg, input, Some(1), &mut msgs) {
                    Ok(v) => v,
                    Err(e) => break 'defer_41 rt::Flow::Return(Err(e)),
                };
                if msgs.is_empty() {
                    break 'defer_41 rt::Flow::Return(Ok(()));
                }
                take_slot_null(&mut msgs, 0)
            })
        };
        drain_buf_iter(&mut msgs);
        match end_41__ {
            rt::Flow::Value(v) => v,
            rt::Flow::Return(v) => return v,
        }
    };
    Err(raise_error_value(ast, thrown))
}

/// One `range` bound as jq takes it: a number, anything else a typed fault.
pub(crate) fn range_bound(v: &Value) -> Result<f64, Fault> {
    match v {
        Value::Number(value) => Ok(text_f64(&value.text)),
        _ => Err(runtime("Range bounds must be numeric")),
    }
}

/// `repeat(f)`: f's outputs forever, outside a limit, where [[MAX_LOOP_STEPS]] is the only bound.
pub(crate) fn repeat_by_into(
    ast: &mut Ast,
    expr: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut steps: u64 = 0;
    while true {
        if steps >= MAX_LOOP_STEPS {
            return Err(runtime("repeat ran too long"));
        }
        steps = steps + 1;
        eval_into(ast, expr, input, out)?;
    }
    Ok(())
}
