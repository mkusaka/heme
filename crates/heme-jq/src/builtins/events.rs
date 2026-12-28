//! `apps/bjq/builtins/events.blood`.
use crate::*;

// ---------------------------------------------------------------- event values
/// One stream event as the value jq prints: `[path, value]` for a leaf, `[path]` for a container's
/// end marker.
pub(crate) fn event_pair(path: Value, v: Value) -> Value {
    let mut items: Vec<Value> = Vec::new();
    items.push_grown(path);
    items.push_grown(v);
    list_of(items)
}

pub(crate) fn event_mark(path: Value) -> Value {
    let mut items: Vec<Value> = Vec::new();
    items.push_grown(path);
    list_of(items)
}

// ---------------------------------------------------------------- tostream
/// jq's `tostream`, the event order its streaming parser emits: every leaf (a scalar, an empty
/// array or an empty object) as `[path, value]`, then one `[path of the container's last child]`
/// marker per non-empty container, deepest first. The root's marker names its last child's path
/// too, so `[1,2]` ends with `[[1]]` and `{"a":{}}` with `[["a"]]`.
pub(crate) fn tostream_deep(
    ast: &mut Ast,
    start: Value,
    prefix: &mut Vec<PathStep>,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let base_len = prefix.len() as u64;
    let mut frames: Vec<WalkFrame> = Vec::new();
    let mut cur = start;
    let res: Option<Fault> = match 'try_1: {
        loop {
            if sink_reached(sink, stop) {
                drop_value_iter(cur);
                break;
            }
            let desc = walk_descend(cur, true, &mut frames);
            match desc {
                WalkDescend::Child { value: next, step } => {
                    if let Some(s) = step {
                        prefix.push_grown(s);
                    }
                    cur = next;
                    continue;
                }
                WalkDescend::Leaf(leaf) => {
                    let ev = event_pair(path_value_of(prefix), leaf);
                    match eval_pipe_owned_limited(ast, conts, at, ev, stop, sink) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                }
            }
            cur = Value::Null;
            let mut stepped = false;
            while !frames.is_empty() {
                if sink_reached(sink, stop) {
                    prefix.truncate(prefix.len() - 1);
                    break;
                }
                let popped = walk_pop_next(&mut frames, true);
                match popped {
                    WalkNext::Child { value: next, step } => {
                        prefix.truncate(prefix.len() - 1);
                        if let Some(s) = step {
                            prefix.push_grown(s);
                        }
                        cur = next;
                        stepped = true;
                        break;
                    }
                    WalkNext::Done => {
                        // Top of `prefix` still holds the exhausted container's last child step.
                        match tostream_end(ast, prefix, conts, at, stop, sink) {
                            Ok(v) => v,
                            Err(e) => break 'try_1 Err(e),
                        };
                        prefix.truncate(prefix.len() - 1);
                    }
                }
            }
            if !stepped {
                break;
            }
        }
        Ok(None)
    } {
        Ok(v) => v,
        Err(err) => Some(err.clone()),
    };
    prefix.truncate(base_len as usize);
    drop_walk_frames(frames);
    if let Some(err) = &res {
        return Err(err.clone());
    };
    Ok(())
}

pub(crate) fn tostream_walk(
    ast: &mut Ast,
    node: &Value,
    prefix: &mut Vec<PathStep>,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    if sink_reached(sink, stop) {
        return Ok(());
    }
    if prefix.len() as u64 >= FAST_WALK_DEPTH {
        tostream_deep(ast, clone_value(node), prefix, conts, at, stop, sink)?;
        return Ok(());
    }
    match node {
        Value::List(items) => {
            if items.is_empty() {
                tostream_leaf(ast, prefix, node, conts, at, stop, sink)?;
                return Ok(());
            }
            for i in 0..items.len() as u64 {
                if sink_reached(sink, stop) {
                    return Ok(());
                }
                prefix.push_grown(array_step(i as i64));
                tostream_walk(ast, &items[i as usize], prefix, conts, at, stop, sink)?;
                prefix.truncate(prefix.len() - 1);
            }
            prefix.push_grown(array_step((items.len() as u64 - 1) as i64));
            tostream_end(ast, prefix, conts, at, stop, sink)?;
            prefix.truncate(prefix.len() - 1);
            Ok(())
        }
        Value::Object(JsonObj { keys, values, .. }) => {
            if keys.is_empty() {
                tostream_leaf(ast, prefix, node, conts, at, stop, sink)?;
                return Ok(());
            }
            for i in 0..keys.len() as u64 {
                if sink_reached(sink, stop) {
                    return Ok(());
                }
                prefix.push_grown(PathStep::Key(keys[i as usize].clone()));
                tostream_walk(ast, &values[i as usize], prefix, conts, at, stop, sink)?;
                prefix.truncate(prefix.len() - 1);
            }
            prefix.push_grown(PathStep::Key(keys[keys.len() - 1].clone()));
            tostream_end(ast, prefix, conts, at, stop, sink)?;
            prefix.truncate(prefix.len() - 1);
            Ok(())
        }
        Value::Null => tostream_leaf(ast, prefix, node, conts, at, stop, sink),
        Value::Bool(..) => tostream_leaf(ast, prefix, node, conts, at, stop, sink),
        Value::Number(..) => tostream_leaf(ast, prefix, node, conts, at, stop, sink),
        Value::Str(..) => tostream_leaf(ast, prefix, node, conts, at, stop, sink),
    }
}

/// One `[path, value]` event, fed through the pipeline continuation so `tostream | f` runs `f` on
/// it, exactly as [[paths_walk]] feeds `paths`.
pub(crate) fn tostream_leaf(
    ast: &mut Ast,
    steps: &[PathStep],
    node: &Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let ev: Value = event_pair(path_value_of(steps), clone_value(node));
    eval_pipe_owned_limited(ast, conts, at, ev, stop, sink)
}

/// One `[path]` end marker, fed through the same continuation.
pub(crate) fn tostream_end(
    ast: &mut Ast,
    steps: &[PathStep],
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let ev: Value = event_mark(path_value_of(steps));
    eval_pipe_owned_limited(ast, conts, at, ev, stop, sink)
}

pub(crate) fn tostream_limited(
    ast: &mut Ast,
    v: &Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let mut prefix: Vec<PathStep> = Vec::new();
    tostream_walk(ast, v, &mut prefix, conts, at, stop, sink)
}

/// `tostream` into a plain buffer, the shape `[.. | tostream]` and the tests use: no `Stdio` at
/// the caller, one event at a time and no document buffered.
pub(crate) fn tostream_into(ast: &mut Ast, v: &Value, out: &mut Vec<Value>) -> Result<(), Fault> {
    let taken: Vec<Value> = std::mem::take(out);
    *out = Vec::new();
    let mut sink: EvalSink = sink_buf(taken);
    let failed: Option<Fault> = {
        let _layer_7 = DiscardStdio::provide();

        match 'try_6: {
            match tostream_limited(ast, v, &no_conts(), 0, None, &mut sink) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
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

/// fromstream carries one partial tree. truncate_stream carries only the
/// depth; both consume their event generator through the same continuation.
#[derive(Debug)]
pub(crate) struct EventState {
    pub(crate) depth: Option<Value>,
    pub(crate) partial: Vec<Value>,
}

pub(crate) fn event_step(state: &mut EventState, event: &Value) -> Result<Option<Value>, Fault> {
    if let Some(depth) = &state.depth {
        return truncate_step(depth, event);
    }
    let path = stream_event_at(event, 0)?;
    let leaf = stream_count_is(event, 2.0)?;
    if leaf {
        let steps = path_steps_of_value(&path)?;
        let value = stream_event_at(event, 1)?;
        let base = if state.partial.is_empty() {
            Value::Null
        } else {
            state.partial.pop().expect("pop of an empty buffer")
        };
        state.partial.push_grown(path_set(base, &steps, 0, value)?);
    }
    if !stream_count_is(&path, if leaf { 0.0 } else { 1.0 })? {
        return Ok(None);
    }
    if state.partial.is_empty() {
        return Ok(Some(Value::Null));
    }
    Ok(Some(state.partial.pop().expect("pop of an empty buffer")))
}

pub(crate) fn truncate_step(depth: &Value, event: &Value) -> Result<Option<Value>, Fault> {
    let path = stream_event_at(event, 0)?;
    if !matches!(value_cmp(&stream_length(&path)?, depth), Ordering::Greater) {
        drop_value_iter(path);
        return Ok(None);
    }
    let sliced_val = if matches!(path, Value::List(_) | Value::Str(_))
        && matches!(depth, Value::Null | Value::Number(_))
    {
        let start: Option<SliceBound> = match depth {
            Value::Null => None,
            Value::Number(n) => Some(slice_bound_of_text(&n.text)),
            _ => None,
        };
        let mut sliced = Vec::new();
        slice_into(&path, start, None, false, &mut sliced)?;
        drop_value_iter(path);
        sliced.pop().expect("pop of an empty buffer")
    } else {
        let mut obj = ObjAccum::new();
        obj.set("start", clone_value(depth));
        obj.set("end", Value::Null);
        let slice_key = obj.into_value();
        let res = match subscript(&path, &slice_key) {
            Ok(v) => v,
            Err(err) => {
                drop_value_iter(slice_key);
                drop_value_iter(path);
                return Err(err);
            }
        };
        drop_value_iter(slice_key);
        drop_value_iter(path);
        res
    };
    let steps: Vec<PathStep> = vec![array_step(0)];
    Ok(Some(path_set(clone_value(event), &steps, 0, sliced_val)?))
}

pub(crate) fn stream_length(v: &Value) -> Result<Value, Fault> {
    let mut out = Vec::new();
    length_into(v, &mut out)?;
    Ok(out.pop().expect("pop of an empty buffer"))
}

pub(crate) fn stream_count_is(v: &Value, count: f64) -> Result<bool, Fault> {
    Ok(value_eq(&stream_length(v)?, &number_of(count)))
}

pub(crate) fn stream_event_at(event: &Value, index: i64) -> Result<Value, Fault> {
    let mut out = Vec::new();
    index_into(event, index, false, &mut out)?;
    Ok(out.pop().expect("pop of an empty buffer"))
}

pub(crate) fn events_limited(
    ast: &mut Ast,
    op: Builtin,
    arg: NodeId,
    v: &Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let step = EventState {
        depth: if matches!(op, Builtin::TruncateStream) {
            Some(clone_value(v))
        } else {
            None
        },
        partial: Vec::new(),
    };
    let slot = ast.events.len() as u64;
    ast.events.push_grown(step);
    let end_8__ = {
        let next = conts_prefix(
            Cont {
                id: arg,
                env: ast.cur,
                kind: ContKind::Event(slot),
            },
            conts,
            at,
        );
        // jq defines `truncate_stream(stream)` as `. as $n | null | stream | ...`, whereas
        // `fromstream` runs its stream argument against the current input.
        if matches!(op, Builtin::TruncateStream) {
            eval_stage_limited(ast, arg, &next, 0, &Value::Null, stop, sink)
        } else {
            eval_stage_limited(ast, arg, &next, 0, v, stop, sink)
        }
    };
    ast.events.truncate(slot as usize);
    end_8__
}

pub(crate) fn events_into(
    ast: &mut Ast,
    op: Builtin,
    arg: NodeId,
    v: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let taken = std::mem::take(out);
    *out = Vec::new();
    let mut sink = sink_buf(taken);
    let failed: Option<Fault> = {
        let _layer_10 = DiscardStdio::provide();

        match 'try_9: {
            match events_limited(ast, op, arg, v, &no_conts(), 0, None, &mut sink) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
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
