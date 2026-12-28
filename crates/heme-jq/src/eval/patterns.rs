//! `apps/bjq/eval/patterns.blood`.
use crate::*;

#[derive(Clone, Copy, Debug)]
pub(crate) enum BindConflict {
    KeepFirst,
    Overwrite,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PatternArms {
    Single,
    Choice { count: u64, width: u64 },
}

pub(crate) fn bind_cell(row: &mut Vec<Option<Value>>, slot: u64, v: Value, conflict: BindConflict) {
    if (row.len() as u64) < slot {
        let pad = slot - row.len() as u64;
        buf_reserve(row, pad + 1);
        for _ in 0..pad {
            row.push_grown(None);
        }
    }
    if row.len() as u64 == slot {
        row.push_grown(Some(v));
    } else if matches!(conflict, BindConflict::Overwrite) || matches!(row[slot as usize], None) {
        let prev = std::mem::replace(&mut row[slot as usize], Some(v));
        drop_opt_value_iter(prev);
    } else {
        drop_value_iter(v);
    }
}

pub(crate) fn clone_opt_row(row: &Vec<Option<Value>>) -> Vec<Option<Value>> {
    let mut out: Vec<Option<Value>> = Vec::with_capacity(row.len());
    for cell in row.iter() {
        out.push_grown(match cell {
            Some(v) => Some(clone_value(v)),
            None => None,
        });
    }
    out
}

pub(crate) fn drop_opt_row(row: &mut Vec<Option<Value>>) {
    while !row.is_empty() {
        drop_opt_value_iter(row.pop().expect("pop of an empty buffer"));
    }
}

pub(crate) fn finish_opt_row(mut row: Vec<Option<Value>>, width: u64) -> Vec<Value> {
    let n = if row.len() as u64 > width {
        row.len() as u64
    } else {
        width
    };
    let mut out: Vec<Value> = Vec::with_capacity(n as usize);
    for cell in row.iter_mut() {
        let taken = std::mem::replace(cell, None);
        out.push_grown(match taken {
            Some(v) => v,
            None => Value::Null,
        });
    }
    if (out.len() as u64) < width {
        let pad = width - out.len() as u64;
        for _ in 0..pad {
            out.push_grown(Value::Null);
        }
    }
    out
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PatNodeKind {
    Var(u64),
    Array(u64),
    Object(u64),
    Choice,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PatBody {
    Bind(NodeId),
    Foreach {
        fold: u64,
        update: NodeId,
        extract: Option<NodeId>,
    },
    Reduce {
        fold: u64,
        update: NodeId,
    },
    PathBind {
        op_slot: u64,
        body: NodeId,
    },
}

/// Value carried by a [[PatternTask]]: `.Root` borrows the caller's `item` without cloning it
/// unless a branching computed key suspends into [[PatKeyFrame]].
#[derive(Debug)]
pub(crate) enum PatVal {
    Root,
    Owned(Value),
}

pub(crate) fn pat_val_take(pv: PatVal, root: &Value) -> Value {
    match pv {
        PatVal::Root => clone_value(root),
        PatVal::Owned(v) => v,
    }
}

pub(crate) fn pat_val_clone_owned(pv: &PatVal) -> Result<PatVal, Fault> {
    match pv {
        PatVal::Owned(v) => Ok(PatVal::Owned(clone_value(v))),
        PatVal::Root => Err(runtime(
            "internal: unmaterialized root in saved pattern task",
        )),
    }
}

pub(crate) fn drop_pat_val(pv: PatVal) {
    if let PatVal::Owned(v) = pv {
        drop_value_iter(v);
    }
}

#[derive(Debug)]
pub(crate) enum PatternTask {
    Match {
        path: Vec<u64>,
        val: PatVal,
    },
    ArrayRest {
        path: Vec<u64>,
        next: u64,
        parent: PatVal,
    },
    ObjRest {
        path: Vec<u64>,
        next: u64,
        len: u64,
        parent: PatVal,
    },
}

#[derive(Debug)]
pub(crate) struct PatKeyFrame {
    pub(crate) owner: NodeId,
    pub(crate) arm: Option<u64>,
    pub(crate) parent: Value,
    pub(crate) pat_path: Vec<u64>,
    pub(crate) tasks: Vec<PatternTask>,
    pub(crate) row: Vec<Option<Value>>,
    pub(crate) width: u64,
    pub(crate) conflict: BindConflict,
    pub(crate) env: u64,
    pub(crate) body: PatBody,
    pub(crate) input: Value,
}

pub(crate) fn clone_pattern_tasks(tasks: &Vec<PatternTask>) -> Result<Vec<PatternTask>, Fault> {
    let mut out: Vec<PatternTask> = Vec::with_capacity(tasks.len());
    let end_6__ = 'defer_6: {
        for task in tasks.iter() {
            let cloned: PatternTask = match task {
                PatternTask::Match { path, val } => PatternTask::Match {
                    path: rt::clone_vec(path),
                    val: match pat_val_clone_owned(val) {
                        Ok(v) => v,
                        Err(e) => break 'defer_6 Err(e),
                    },
                },
                PatternTask::ArrayRest { path, next, parent } => PatternTask::ArrayRest {
                    path: rt::clone_vec(path),
                    next: *next,
                    parent: match pat_val_clone_owned(parent) {
                        Ok(v) => v,
                        Err(e) => break 'defer_6 Err(e),
                    },
                },
                PatternTask::ObjRest {
                    path,
                    next,
                    len,
                    parent,
                } => PatternTask::ObjRest {
                    path: rt::clone_vec(path),
                    next: *next,
                    len: *len,
                    parent: match pat_val_clone_owned(parent) {
                        Ok(v) => v,
                        Err(e) => break 'defer_6 Err(e),
                    },
                },
            };
            out.push_grown(cloned);
        }
        Ok(std::mem::take(&mut out))
    };
    if end_6__.is_err() {
        drop_pattern_tasks(&mut out);
    }
    end_6__
}

pub(crate) fn materialize_pattern_tasks(
    mut tasks: Vec<PatternTask>,
    root: &Value,
) -> Vec<PatternTask> {
    for task in tasks.iter_mut() {
        match task {
            PatternTask::Match {
                val: PatVal::Root, ..
            } => {
                let prev = std::mem::replace(
                    task,
                    PatternTask::Match {
                        path: Vec::new(),
                        val: PatVal::Root,
                    },
                );
                let PatternTask::Match { path, .. } = prev else {
                    continue;
                };
                *task = PatternTask::Match {
                    path,
                    val: PatVal::Owned(clone_value(root)),
                };
            }
            PatternTask::ArrayRest {
                parent: PatVal::Root,
                ..
            } => {
                let prev = std::mem::replace(
                    task,
                    PatternTask::Match {
                        path: Vec::new(),
                        val: PatVal::Root,
                    },
                );
                let PatternTask::ArrayRest { path, next, .. } = prev else {
                    continue;
                };
                *task = PatternTask::ArrayRest {
                    path,
                    next,
                    parent: PatVal::Owned(clone_value(root)),
                };
            }
            PatternTask::ObjRest {
                parent: PatVal::Root,
                ..
            } => {
                let prev = std::mem::replace(
                    task,
                    PatternTask::Match {
                        path: Vec::new(),
                        val: PatVal::Root,
                    },
                );
                let PatternTask::ObjRest {
                    path, next, len, ..
                } = prev
                else {
                    continue;
                };
                *task = PatternTask::ObjRest {
                    path,
                    next,
                    len,
                    parent: PatVal::Owned(clone_value(root)),
                };
            }
            _ => {}
        }
    }
    tasks
}

pub(crate) fn drop_pattern_tasks(tasks: &mut Vec<PatternTask>) {
    while !tasks.is_empty() {
        match tasks.pop().expect("pop of an empty buffer") {
            PatternTask::Match { val, .. } => drop_pat_val(val),
            PatternTask::ArrayRest { parent, .. } => drop_pat_val(parent),
            PatternTask::ObjRest { parent, .. } => drop_pat_val(parent),
        }
    }
}

pub(crate) fn pop_pat_key_frame(ast: &mut Ast, slot: u64) {
    while ast.pat_keys.len() as u64 > slot {
        let mut frame = ast.pat_keys.pop().expect("pop of an empty buffer");
        drop_value_iter(frame.parent);
        drop_pattern_tasks(&mut frame.tasks);
        drop_opt_row(&mut frame.row);
        drop_value_iter(frame.input);
    }
}

pub(crate) fn push_child_path(base: &Vec<u64>, idx: u64) -> Vec<u64> {
    let mut out: Vec<u64> = Vec::with_capacity(base.len() + 1);
    for &step in base.iter() {
        out.push_grown(step);
    }
    out.push_grown(idx);
    out
}

pub(crate) fn pat_kind_of(pat: &Pattern) -> PatNodeKind {
    match pat {
        Pattern::Var(slot) => PatNodeKind::Var(*slot),
        Pattern::Array(parts) => PatNodeKind::Array(parts.len() as u64),
        Pattern::Object(fields) => PatNodeKind::Object(fields.len() as u64),
        Pattern::Choice { .. } => PatNodeKind::Choice,
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PatQuery {
    Kind,
    ChildKind(u64),
    FieldKey(u64),
}

#[derive(Debug)]
pub(crate) enum PatLookup {
    Kind(PatNodeKind),
    FieldKey(Key),
}

pub(crate) fn pat_walk_in(
    pat: &Pattern,
    path: &[u64],
    at: u64,
    query: PatQuery,
) -> Result<PatLookup, Fault> {
    if at < path.len() as u64 {
        let idx = path[at as usize];
        return Ok(match pat {
            Pattern::Array(parts) => pat_walk_in(&parts[idx as usize], path, at + 1, query)?,
            Pattern::Object(fields) => pat_walk_in(&fields[idx as usize].pat, path, at + 1, query)?,
            _ => return Err(runtime("internal: invalid pattern traversal")),
        });
    }
    match query {
        PatQuery::Kind => Ok(PatLookup::Kind(pat_kind_of(pat))),
        PatQuery::ChildKind(idx) => match pat {
            Pattern::Array(parts) => Ok(PatLookup::Kind(pat_kind_of(&parts[idx as usize]))),
            Pattern::Object(fields) => Ok(PatLookup::Kind(pat_kind_of(&fields[idx as usize].pat))),
            _ => Err(runtime("internal: invalid pattern child lookup")),
        },
        PatQuery::FieldKey(idx) => match pat {
            Pattern::Object(fields) => Ok(PatLookup::FieldKey(match &fields[idx as usize].key {
                Key::Name(text) => Key::Name(rt::owned(&text)),
                Key::Expr(node) => Key::Expr(*node),
            })),
            _ => Err(runtime("internal: invalid pattern field lookup")),
        },
    }
}

pub(crate) fn pat_lookup(
    ast: &Ast,
    owner: NodeId,
    arm: Option<u64>,
    path: &[u64],
    query: PatQuery,
) -> Result<PatLookup, Fault> {
    match &ast.nodes[owner.raw as usize] {
        Node::Bind { pattern, .. }
        | Node::Foreach { pattern, .. }
        | Node::Reduce { pattern, .. } => match arm {
            Some(i) => match pattern {
                Pattern::Choice { arms, .. } => pat_walk_in(&arms[i as usize], path, 0, query),
                _ => Err(runtime("internal: pattern arm outside choice")),
            },
            None => pat_walk_in(pattern, path, 0, query),
        },
        _ => Err(runtime("internal: pattern owner is not a binding")),
    }
}

pub(crate) fn pat_kind_at(
    ast: &Ast,
    owner: NodeId,
    arm: Option<u64>,
    path: &[u64],
    child: Option<u64>,
) -> Result<PatNodeKind, Fault> {
    let query = match child {
        Some(idx) => PatQuery::ChildKind(idx),
        None => PatQuery::Kind,
    };
    let PatLookup::Kind(kind) = pat_lookup(ast, owner, arm, path, query)? else {
        return Err(runtime("internal: unexpected pattern kind lookup"));
    };
    Ok(kind)
}

pub(crate) fn pat_field_key_at(
    ast: &Ast,
    owner: NodeId,
    arm: Option<u64>,
    path: &[u64],
    field_idx: u64,
) -> Result<Key, Fault> {
    let PatLookup::FieldKey(key) =
        pat_lookup(ast, owner, arm, path, PatQuery::FieldKey(field_idx))?
    else {
        return Err(runtime("internal: unexpected pattern key lookup"));
    };
    Ok(key)
}

pub(crate) fn pattern_arms(ast: &Ast, owner: NodeId) -> PatternArms {
    match &ast.nodes[owner.raw as usize] {
        Node::Bind { pattern, .. }
        | Node::Foreach { pattern, .. }
        | Node::Reduce { pattern, .. } => match pattern {
            Pattern::Choice { arms, width } => PatternArms::Choice {
                count: arms.len() as u64,
                width: *width,
            },
            _ => PatternArms::Single,
        },
        _ => PatternArms::Single,
    }
}

pub(crate) fn run_pat_key_limited(
    ast: &mut Ast,
    slot: u64,
    key: Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let mut got = Vec::new();
    let end_12__ = 'defer_12: {
        if let Err(err) = dyn_index_into(&ast.pat_keys[slot as usize].parent, &key, false, &mut got)
        {
            drop_value_iter(key);
            break 'defer_12 Err(err.clone());
        }
        drop_value_iter(key);
        let owner = ast.pat_keys[slot as usize].owner;
        let arm = ast.pat_keys[slot as usize].arm;
        let mut next_tasks = match clone_pattern_tasks(&ast.pat_keys[slot as usize].tasks) {
            Ok(v) => v,
            Err(e) => break 'defer_12 Err(e),
        };
        next_tasks.push_grown(PatternTask::Match {
            path: rt::clone_vec(&ast.pat_keys[slot as usize].pat_path),
            val: PatVal::Owned(got.pop().expect("pop of an empty buffer")),
        });
        let next_row = clone_opt_row(&ast.pat_keys[slot as usize].row);
        let width = ast.pat_keys[slot as usize].width;
        let conflict = ast.pat_keys[slot as usize].conflict;
        let env = ast.pat_keys[slot as usize].env;
        let body = ast.pat_keys[slot as usize].body;
        // Check `input` out of `ast.pat_keys[slot]` instead of deep-cloning it on every yielded key:
        // `conts[at..]` is strictly outer to this `PatternKey` frame, so inner keys push higher slots
        // and cannot re-enter `slot`.
        let input = std::mem::replace(&mut ast.pat_keys[slot as usize].input, Value::Null);
        let failed: Option<Fault> = match 'try_13: {
            match stream_pattern_tasks(
                ast,
                owner,
                arm,
                &Value::Null,
                next_tasks,
                next_row,
                width,
                conflict,
                env,
                body,
                conts,
                at,
                &input,
                stop,
                sink,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(err) => Some(err.clone()),
        };
        ast.pat_keys[slot as usize].input = input;
        if let Some(err) = &failed {
            break 'defer_12 Err(err.clone());
        };
        Ok(())
    };
    drain_buf_iter(&mut got);
    end_12__
}

pub(crate) fn run_pattern_body(
    ast: &mut Ast,
    env: u64,
    body: PatBody,
    vars: Vec<Value>,
    conts: &Vec<Cont>,
    at: u64,
    input: &Value,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    match body {
        PatBody::Bind(body_id) => {
            let prev = ast.cur;
            let frame = push_frame(ast, env, vars, Vec::new());
            let end_14__ = { eval_stage_limited(ast, body_id, conts, at, input, stop, sink) };
            pop_frame(ast, frame, prev);
            end_14__
        }
        PatBody::Foreach {
            fold,
            update,
            extract,
        } => {
            let prev = ast.cur;
            let frame = push_frame(ast, env, vars, Vec::new());
            let end_15__ = { run_fold_value(ast, fold, update, extract, conts, at, stop, sink) };
            pop_frame(ast, frame, prev);
            end_15__
        }
        PatBody::Reduce { fold, update } => {
            let prev = ast.cur;
            let frame = push_frame(ast, env, vars, Vec::new());
            let end_16__ = { reduce_fold_step(ast, fold, update) };
            pop_frame(ast, frame, prev);
            end_16__
        }
        PatBody::PathBind {
            op_slot,
            body: body_id,
        } => run_path_bind_body(ast, op_slot, body_id, env, vars, sink),
    }
}

pub(crate) fn advance_obj_field(
    ast: &Ast,
    owner: NodeId,
    arm: Option<u64>,
    path: Vec<u64>,
    next: u64,
    len: u64,
    parent: PatVal,
    child_val: Value,
    conflict: BindConflict,
    row: &mut Vec<Option<Value>>,
    tasks: &mut Vec<PatternTask>,
) -> Result<(), Fault> {
    let child_kind = match pat_kind_at(ast, owner, arm, &path, Some(next)) {
        Ok(v) => v,
        Err(err) => {
            drop_pat_val(parent);
            drop_value_iter(child_val);
            return Err(err);
        }
    };
    if let PatNodeKind::Var(slot) = child_kind {
        bind_cell(row, slot, child_val, conflict);
        if next + 1 < len {
            tasks.push_grown(PatternTask::ObjRest {
                path,
                next: next + 1,
                len,
                parent,
            });
            Ok(())
        } else {
            drop_pat_val(parent);
            Ok(())
        }
    } else {
        let child_path = push_child_path(&path, next);
        if next + 1 < len {
            tasks.push_grown(PatternTask::ObjRest {
                path,
                next: next + 1,
                len,
                parent,
            });
        } else {
            drop_pat_val(parent);
        }
        tasks.push_grown(PatternTask::Match {
            path: child_path,
            val: PatVal::Owned(child_val),
        });
        Ok(())
    }
}

/// Streams a destructuring pattern depth-first into `body`: array elements run right-to-left,
/// object fields run left-to-right, single-value computed keys advance iteratively without
/// recursion, and branching computed keys stream through `ContKind.PatternKey` so a cutoff stops
/// before later keys or inputs run.
pub(crate) fn stream_pattern_tasks(
    ast: &mut Ast,
    owner: NodeId,
    arm: Option<u64>,
    root: &Value,
    mut tasks: Vec<PatternTask>,
    mut row: Vec<Option<Value>>,
    width: u64,
    conflict: BindConflict,
    env: u64,
    body: PatBody,
    conts: &Vec<Cont>,
    at: u64,
    input: &Value,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let end_17__ = 'defer_17: {
        loop {
            if sink_reached(sink, stop) {
                break 'defer_17 Ok(());
            }
            if tasks.is_empty() {
                let vars = finish_opt_row(std::mem::replace(&mut row, Vec::new()), width);
                match run_pattern_body(ast, env, body, vars, conts, at, input, stop, sink) {
                    Ok(v) => v,
                    Err(e) => break 'defer_17 Err(e),
                };
                break 'defer_17 Ok(());
            }
            let task = tasks.pop().expect("pop of an empty buffer");
            match task {
                PatternTask::Match { path, val } => {
                    match match pat_kind_at(ast, owner, arm, &path, None) {
                        Ok(v) => v,
                        Err(err) => {
                            drop_pat_val(val);
                            break 'defer_17 Err(err);
                        }
                    } {
                        PatNodeKind::Var(slot) => {
                            bind_cell(&mut row, slot, pat_val_take(val, root), conflict)
                        }
                        PatNodeKind::Array(len) => {
                            if len == 0 {
                                drop_pat_val(val);
                            } else {
                                tasks.push_grown(PatternTask::ArrayRest {
                                    path,
                                    next: len,
                                    parent: val,
                                });
                            }
                        }
                        PatNodeKind::Object(len) => {
                            if len == 0 {
                                drop_pat_val(val);
                            } else {
                                tasks.push_grown(PatternTask::ObjRest {
                                    path,
                                    next: 0,
                                    len,
                                    parent: val,
                                });
                            }
                        }
                        PatNodeKind::Choice => {
                            drop_pat_val(val);
                            break 'defer_17 Err(runtime(
                                "a pattern alternative must be outermost",
                            ));
                        }
                    }
                }
                PatternTask::ArrayRest { path, next, parent } => {
                    let idx = next - 1;
                    let mut got = Vec::new();
                    let end_19__: rt::Flow<
                        _,
                        _,
                        std::convert::Infallible,
                        std::convert::Infallible,
                    > = 'defer_19: {
                        rt::Flow::Value({
                            if let Err(err) = 'try_20: {
                                match &parent {
                                    PatVal::Root => {
                                        match index_into(root, idx as i64, false, &mut got) {
                                            Ok(v) => v,
                                            Err(e) => break 'try_20 Err(e),
                                        }
                                    }
                                    PatVal::Owned(pv) => {
                                        match index_into(pv, idx as i64, false, &mut got) {
                                            Ok(v) => v,
                                            Err(e) => break 'try_20 Err(e),
                                        }
                                    }
                                }
                                Ok(())
                            } {
                                drop_pat_val(parent);
                                break 'defer_19 rt::Flow::Return(Err(err.clone()));
                            }
                            let child_kind = match pat_kind_at(ast, owner, arm, &path, Some(idx)) {
                                Ok(v) => v,
                                Err(err) => {
                                    drop_pat_val(parent);
                                    break 'defer_19 rt::Flow::Return(Err(err));
                                }
                            };
                            let child_val = got.pop().expect("pop of an empty buffer");
                            if let PatNodeKind::Var(slot) = child_kind {
                                bind_cell(&mut row, slot, child_val, conflict);
                                if idx > 0 {
                                    tasks.push_grown(PatternTask::ArrayRest {
                                        path,
                                        next: idx,
                                        parent,
                                    });
                                } else {
                                    drop_pat_val(parent);
                                }
                            } else {
                                let child_path = push_child_path(&path, idx);
                                if idx > 0 {
                                    tasks.push_grown(PatternTask::ArrayRest {
                                        path,
                                        next: idx,
                                        parent,
                                    });
                                } else {
                                    drop_pat_val(parent);
                                }
                                tasks.push_grown(PatternTask::Match {
                                    path: child_path,
                                    val: PatVal::Owned(child_val),
                                });
                            }
                        })
                    };
                    drain_buf_iter(&mut got);
                    match end_19__ {
                        rt::Flow::Value(()) => {}
                        rt::Flow::Return(v) => break 'defer_17 v,
                    }
                }
                PatternTask::ObjRest {
                    path,
                    next,
                    len,
                    parent,
                } => {
                    let field_key = match pat_field_key_at(ast, owner, arm, &path, next) {
                        Ok(v) => v,
                        Err(err) => {
                            drop_pat_val(parent);
                            break 'defer_17 Err(err.clone());
                        }
                    };
                    match field_key {
                        Key::Name(text) => {
                            let mut got = Vec::new();
                            let end_21__: rt::Flow<
                                _,
                                _,
                                std::convert::Infallible,
                                std::convert::Infallible,
                            > = 'defer_21: {
                                rt::Flow::Value({
                                    if let Err(err) = 'try_22: {
                                        match &parent {
                                            PatVal::Root => {
                                                match field_into(root, &text, false, &mut got) {
                                                    Ok(v) => v,
                                                    Err(e) => break 'try_22 Err(e),
                                                }
                                            }
                                            PatVal::Owned(pv) => {
                                                match field_into(pv, &text, false, &mut got) {
                                                    Ok(v) => v,
                                                    Err(e) => break 'try_22 Err(e),
                                                }
                                            }
                                        }
                                        Ok(())
                                    } {
                                        drop_pat_val(parent);
                                        break 'defer_21 rt::Flow::Return(Err(err));
                                    }
                                    match advance_obj_field(
                                        ast,
                                        owner,
                                        arm,
                                        path,
                                        next,
                                        len,
                                        parent,
                                        got.pop().expect("pop of an empty buffer"),
                                        conflict,
                                        &mut row,
                                        &mut tasks,
                                    ) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_21 rt::Flow::Return(Err(e)),
                                    };
                                })
                            };
                            drain_buf_iter(&mut got);
                            match end_21__ {
                                rt::Flow::Value(()) => {}
                                rt::Flow::Return(v) => break 'defer_17 v,
                            }
                        }
                        Key::Expr(node) if !multiple(&ast.flow, node) => {
                            let mut keys = Vec::new();
                            let end_23__: rt::Flow<
                                _,
                                _,
                                std::convert::Infallible,
                                std::convert::Infallible,
                            > = 'defer_23: {
                                rt::Flow::Value({
                                    if let Err(err) = 'try_24: {
                                        match &parent {
                                            PatVal::Root => {
                                                match eval_into(ast, node, root, &mut keys) {
                                                    Ok(v) => v,
                                                    Err(e) => break 'try_24 Err(e),
                                                }
                                            }
                                            PatVal::Owned(pv) => {
                                                match eval_into(ast, node, pv, &mut keys) {
                                                    Ok(v) => v,
                                                    Err(e) => break 'try_24 Err(e),
                                                }
                                            }
                                        }
                                        Ok(())
                                    } {
                                        drop_pat_val(parent);
                                        break 'defer_23 rt::Flow::Return(Err(err.clone()));
                                    }
                                    if keys.is_empty() {
                                        drop_pat_val(parent);
                                        break 'defer_23 rt::Flow::Return(Ok(()));
                                    }
                                    let mut got = Vec::new();
                                    let end_25__: rt::Flow<
                                        _,
                                        _,
                                        std::convert::Infallible,
                                        std::convert::Infallible,
                                    > = 'defer_25: {
                                        rt::Flow::Value({
                                            if let Err(err) = 'try_26: {
                                                match &parent {
                                                    PatVal::Root => match dyn_index_into(
                                                        root, &keys[0], false, &mut got,
                                                    ) {
                                                        Ok(v) => v,
                                                        Err(e) => break 'try_26 Err(e),
                                                    },
                                                    PatVal::Owned(pv) => match dyn_index_into(
                                                        pv, &keys[0], false, &mut got,
                                                    ) {
                                                        Ok(v) => v,
                                                        Err(e) => break 'try_26 Err(e),
                                                    },
                                                }
                                                Ok(())
                                            } {
                                                drop_pat_val(parent);
                                                break 'defer_25 rt::Flow::Return(Err(err));
                                            }
                                            match advance_obj_field(
                                                ast,
                                                owner,
                                                arm,
                                                path,
                                                next,
                                                len,
                                                parent,
                                                got.pop().expect("pop of an empty buffer"),
                                                conflict,
                                                &mut row,
                                                &mut tasks,
                                            ) {
                                                Ok(v) => v,
                                                Err(e) => break 'defer_25 rt::Flow::Return(Err(e)),
                                            };
                                        })
                                    };
                                    drain_buf_iter(&mut got);
                                    match end_25__ {
                                        rt::Flow::Value(()) => {}
                                        rt::Flow::Return(v) => break 'defer_23 rt::Flow::Return(v),
                                    }
                                })
                            };
                            drain_buf_iter(&mut keys);
                            match end_23__ {
                                rt::Flow::Value(()) => {}
                                rt::Flow::Return(v) => break 'defer_17 v,
                            }
                        }
                        Key::Expr(node) => {
                            if ast.products >= ast.max_depth {
                                drop_pat_val(parent);
                                break 'defer_17 Err(runtime("recursion limit exceeded"));
                            }
                            ast.products += 1;
                            let end_27__: rt::Flow<
                                std::convert::Infallible,
                                _,
                                std::convert::Infallible,
                                std::convert::Infallible,
                            > = 'defer_27: {
                                let owned_parent = pat_val_take(parent, root);
                                let child_path = push_child_path(&path, next);
                                let key_parent = clone_value(&owned_parent);
                                if next + 1 < len {
                                    tasks.push_grown(PatternTask::ObjRest {
                                        path,
                                        next: next + 1,
                                        len,
                                        parent: PatVal::Owned(clone_value(&owned_parent)),
                                    });
                                }
                                let saved_tasks = materialize_pattern_tasks(
                                    std::mem::replace(&mut tasks, Vec::new()),
                                    root,
                                );
                                let slot = ast.pat_keys.len() as u64;
                                ast.pat_keys.push_grown(PatKeyFrame {
                                    owner,
                                    arm,
                                    parent: owned_parent,
                                    pat_path: child_path,
                                    tasks: saved_tasks,
                                    row: std::mem::replace(&mut row, Vec::new()),
                                    width,
                                    conflict,
                                    env,
                                    body,
                                    input: clone_value(input),
                                });
                                let end_28__: rt::Flow<
                                    std::convert::Infallible,
                                    _,
                                    std::convert::Infallible,
                                    std::convert::Infallible,
                                > = 'defer_28: {
                                    let key_conts = conts_prefix(
                                        Cont {
                                            id: node,
                                            env,
                                            kind: ContKind::PatternKey(slot),
                                        },
                                        conts,
                                        at,
                                    );
                                    if let Err(err) = eval_stage_limited(
                                        ast,
                                        node,
                                        &key_conts,
                                        0,
                                        &key_parent,
                                        stop,
                                        sink,
                                    ) {
                                        drop_value_iter(key_parent);
                                        break 'defer_28 rt::Flow::Return(Err(err));
                                    }
                                    drop_value_iter(key_parent);
                                    break 'defer_28 rt::Flow::Return(Ok(()));
                                };
                                pop_pat_key_frame(ast, slot);
                                match end_28__ {
                                    rt::Flow::Return(v) => break 'defer_27 rt::Flow::Return(v),
                                }
                            };
                            ast.products -= 1;
                            match end_27__ {
                                rt::Flow::Return(v) => break 'defer_17 v,
                            }
                        }
                    }
                }
            }
        }
    };
    {
        drop_pattern_tasks(&mut tasks);
        drop_opt_row(&mut row);
    }
    end_17__
}

pub(crate) fn retry_pattern(
    ast: &mut Ast,
    err: Fault,
    attempt: u64,
    count: u64,
) -> Result<(), Fault> {
    if !matches!(err.kind, FaultKind::Runtime) || attempt + 1 == count {
        return Err(err);
    }
    drop_opt_value_iter(take_error_value(ast));
    Ok(())
}

pub(crate) fn run_pattern_arms(
    ast: &mut Ast,
    owner: NodeId,
    env: u64,
    body: PatBody,
    conts: &Vec<Cont>,
    at: u64,
    input: &Value,
    item: &Value,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let arms = pattern_arms(ast, owner);
    let (count, width, conflict) = match arms {
        PatternArms::Single => (1, 0, BindConflict::KeepFirst),
        PatternArms::Choice { count, width } => (count, width, BindConflict::Overwrite),
    };
    for i in 0..count {
        // `?//` retries even if the *body* raised the fault. Values it
        // already emitted remain in the sink. An empty result is success.
        let arm: Option<u64> = if matches!(arms, PatternArms::Choice { .. }) {
            Some(i)
        } else {
            None
        };
        let saved_try_esc = ast.try_escape;
        let saved_path_esc: PathEscape = if let PatBody::PathBind { op_slot, .. } = body {
            path_op_escape(ast, op_slot)
        } else {
            PathEscape::Open
        };
        let failed: Option<Fault> = match 'try_30: {
            let tasks: Vec<PatternTask> = vec![PatternTask::Match {
                path: Vec::new(),
                val: PatVal::Root,
            }];
            match stream_pattern_tasks(
                ast,
                owner,
                arm,
                item,
                tasks,
                Vec::new(),
                width,
                conflict,
                env,
                body,
                conts,
                at,
                input,
                stop,
                sink,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_30 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(err) => Some(err),
        };
        let Some(err) = &failed else {
            return Ok(());
        };
        retry_pattern(ast, err.clone(), i, count)?;
        ast.try_escape = saved_try_esc;
        if let PatBody::PathBind { op_slot, .. } = body {
            path_op_restore_escape(ast, op_slot, saved_path_esc);
        }
    }
    Ok(())
}
