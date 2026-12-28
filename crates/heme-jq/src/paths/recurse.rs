//! `apps/bjq/paths/recurse.blood`.
use crate::*;

pub(crate) fn path_recurse_deep(
    ast: &mut Ast,
    pconts: &Vec<PathCont>,
    at: u64,
    start: Value,
    prefix: &mut Vec<PathStep>,
    t_idx: u64,
) -> Result<(), Fault> {
    let base_len = prefix.len() as u64;
    let mut frames: Vec<WalkFrame> = Vec::new();
    let mut cur = start;
    let empty_det: [Value; 0] = [];
    let res: Option<Fault> = match 'try_1: {
        loop {
            if path_target_done(ast, t_idx) {
                drop_value_iter(cur);
                break;
            }
            if let Err(err) = path_continue(ast, pconts, at, prefix, &cur, &empty_det[..0], t_idx) {
                drop_value_iter(cur);
                break 'try_1 Err(err);
            }
            if path_target_done(ast, t_idx) {
                drop_value_iter(cur);
                break;
            }
            if let Some(next) = walk_descend_path(cur, &mut frames, prefix) {
                cur = next;
                continue;
            }
            cur = Value::Null;
            let mut stepped = false;
            while !frames.is_empty() {
                prefix.truncate(prefix.len() - 1);
                if path_target_done(ast, t_idx) {
                    break;
                }
                if let Some(next) = walk_pop_next_path(&mut frames, prefix) {
                    cur = next;
                    stepped = true;
                    break;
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

pub(crate) fn path_recurse_walk(
    ast: &mut Ast,
    pconts: &Vec<PathCont>,
    at: u64,
    depth: u64,
    prefix: &mut Vec<PathStep>,
    node: &Value,
    t_idx: u64,
) -> Result<(), Fault> {
    if path_target_done(ast, t_idx) {
        return Ok(());
    }
    if depth >= FAST_WALK_DEPTH {
        path_recurse_deep(ast, pconts, at, clone_value(node), prefix, t_idx)?;
        return Ok(());
    }
    let empty_det: [Value; 0] = [];
    path_continue(ast, pconts, at, prefix, node, &empty_det[..0], t_idx)?;
    if path_target_done(ast, t_idx) {
        return Ok(());
    }
    let saved = prefix.len() as u64;
    let end_4__ = 'defer_4: {
        match node {
            Value::List(items) => {
                for i in 0..items.len() as u64 {
                    if path_target_done(ast, t_idx) {
                        break 'defer_4 Ok(());
                    }
                    prefix.push_grown(array_step(i as i64));
                    match path_recurse_walk(
                        ast,
                        pconts,
                        at,
                        depth + 1,
                        prefix,
                        &items[i as usize],
                        t_idx,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_4 Err(e),
                    };
                    prefix.truncate(saved as usize);
                }
                Ok(())
            }
            Value::Object(JsonObj { keys, values, .. }) => {
                for i in 0..keys.len() as u64 {
                    if path_target_done(ast, t_idx) {
                        break 'defer_4 Ok(());
                    }
                    prefix.push_grown(PathStep::Key(keys[i as usize].clone()));
                    match path_recurse_walk(
                        ast,
                        pconts,
                        at,
                        depth + 1,
                        prefix,
                        &values[i as usize],
                        t_idx,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_4 Err(e),
                    };
                    prefix.truncate(saved as usize);
                }
                Ok(())
            }
            _ => Ok(()),
        }
    };
    prefix.truncate(saved as usize);
    end_4__
}

pub(crate) fn path_recurse_all(
    ast: &mut Ast,
    pconts: &Vec<PathCont>,
    at: u64,
    prefix: &mut Vec<PathStep>,
    at_path: &Value,
    detached: &[Value],
    t_idx: u64,
) -> Result<(), Fault> {
    if !detached.is_empty() {
        path_continue(ast, pconts, at, prefix, at_path, detached, t_idx)?;
        if path_target_done(ast, t_idx) {
            return Ok(());
        }
        fail_invalid_path_iterate(&detached[0])?;
    }
    path_recurse_walk(ast, pconts, at, 0, prefix, at_path, t_idx)
}

pub(crate) fn path_recurse_custom(
    ast: &mut Ast,
    id: NodeId,
    step: NodeId,
    cond: Option<NodeId>,
    pconts: &Vec<PathCont>,
    at: u64,
    prefix: &mut Vec<PathStep>,
    at_path: &Value,
    detached: &[Value],
    t_idx: u64,
) -> Result<(), Fault> {
    path_continue(ast, pconts, at, prefix, at_path, detached, t_idx)?;
    if path_target_done(ast, t_idx) {
        return Ok(());
    }
    if ast.depth >= ast.max_depth {
        return Err(runtime("recursion limit exceeded"));
    }
    ast.depth += 1;
    let end_7__ = {
        let next = pconts_prefix(
            PathCont {
                id,
                env: ast.cur,
                kind: PathContKind::RecurseNext { step, cond },
            },
            pconts,
            at,
        );
        path_stage_at(ast, step, &next, 0, prefix, at_path, detached, t_idx)
    };
    ast.depth -= 1;
    end_7__
}

pub(crate) fn path_recurse_after(
    ast: &mut Ast,
    id: NodeId,
    step: NodeId,
    cond: Option<NodeId>,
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
    if let Some(c) = cond {
        if multiple(&ast.flow, c) {
            path_stream_subexpr(
                ast,
                id,
                c,
                PathOpKind::RecurseCond { step, cond: c },
                pconts,
                at,
                prefix,
                at_path,
                detached,
                t_idx,
            )?;
            return Ok(());
        }
        let mut ok = Vec::new();
        let end_8__: rt::Flow<
            std::convert::Infallible,
            _,
            std::convert::Infallible,
            std::convert::Infallible,
        > = 'defer_8: {
            match path_subexpr_into(ast, c, at_path, detached, &mut ok) {
                Ok(v) => v,
                Err(e) => break 'defer_8 rt::Flow::Return(Err(e)),
            };
            for i in 0..ok.len() as u64 {
                if path_target_done(ast, t_idx) {
                    break 'defer_8 rt::Flow::Return(Ok(()));
                }
                if truthy(&ok[i as usize]) {
                    match path_recurse_custom(
                        ast, id, step, cond, pconts, at, prefix, at_path, detached, t_idx,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_8 rt::Flow::Return(Err(e)),
                    };
                }
            }
            break 'defer_8 rt::Flow::Return(Ok(()));
        };
        drain_buf_iter(&mut ok);
        match end_8__ {
            rt::Flow::Return(v) => return v,
        }
    }
    path_recurse_custom(
        ast, id, step, cond, pconts, at, prefix, at_path, detached, t_idx,
    )
}

pub(crate) fn path_while_branch(
    ast: &mut Ast,
    id: NodeId,
    cond: NodeId,
    update: NodeId,
    choice: &Value,
    pconts: &Vec<PathCont>,
    at: u64,
    prefix: &mut Vec<PathStep>,
    at_path: &Value,
    detached: &[Value],
    t_idx: u64,
) -> Result<(), Fault> {
    if !truthy(choice) {
        return Ok(());
    }
    path_continue(ast, pconts, at, prefix, at_path, detached, t_idx)?;
    if path_target_done(ast, t_idx) {
        return Ok(());
    }
    if ast.depth >= ast.max_depth {
        return Err(runtime("recursion limit exceeded"));
    }
    ast.depth += 1;
    let end_10__ = {
        let next = pconts_prefix(
            PathCont {
                id,
                env: ast.cur,
                kind: PathContKind::WhileNext { cond, update },
            },
            pconts,
            at,
        );
        path_stage_at(ast, update, &next, 0, prefix, at_path, detached, t_idx)
    };
    ast.depth -= 1;
    end_10__
}

pub(crate) fn path_while(
    ast: &mut Ast,
    id: NodeId,
    cond: NodeId,
    update: NodeId,
    pconts: &Vec<PathCont>,
    at: u64,
    prefix: &mut Vec<PathStep>,
    at_path: &Value,
    detached: &[Value],
    t_idx: u64,
) -> Result<(), Fault> {
    if multiple(&ast.flow, cond) {
        path_stream_subexpr(
            ast,
            id,
            cond,
            PathOpKind::WhileCond { cond, update },
            pconts,
            at,
            prefix,
            at_path,
            detached,
            t_idx,
        )?;
        return Ok(());
    }
    let mut choices = Vec::new();
    let end_11__ = 'defer_11: {
        match path_subexpr_into(ast, cond, at_path, detached, &mut choices) {
            Ok(v) => v,
            Err(e) => break 'defer_11 Err(e),
        };
        for i in 0..choices.len() as u64 {
            if path_target_done(ast, t_idx) {
                break 'defer_11 Ok(());
            }
            match path_while_branch(
                ast,
                id,
                cond,
                update,
                &choices[i as usize],
                pconts,
                at,
                prefix,
                at_path,
                detached,
                t_idx,
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_11 Err(e),
            };
        }
        Ok(())
    };
    drain_buf_iter(&mut choices);
    end_11__
}

pub(crate) fn path_until_branch(
    ast: &mut Ast,
    id: NodeId,
    cond: NodeId,
    next_node: NodeId,
    choice: &Value,
    pconts: &Vec<PathCont>,
    at: u64,
    prefix: &mut Vec<PathStep>,
    at_path: &Value,
    detached: &[Value],
    t_idx: u64,
) -> Result<(), Fault> {
    if truthy(choice) {
        path_continue(ast, pconts, at, prefix, at_path, detached, t_idx)
    } else {
        if ast.depth >= ast.max_depth {
            return Err(runtime("recursion limit exceeded"));
        }
        ast.depth += 1;
        let end_13__ = {
            let next = pconts_prefix(
                PathCont {
                    id,
                    env: ast.cur,
                    kind: PathContKind::UntilNext {
                        cond,
                        next: next_node,
                    },
                },
                pconts,
                at,
            );
            path_stage_at(ast, next_node, &next, 0, prefix, at_path, detached, t_idx)
        };
        ast.depth -= 1;
        end_13__
    }
}

pub(crate) fn path_until(
    ast: &mut Ast,
    id: NodeId,
    cond: NodeId,
    next_node: NodeId,
    pconts: &Vec<PathCont>,
    at: u64,
    prefix: &mut Vec<PathStep>,
    at_path: &Value,
    detached: &[Value],
    t_idx: u64,
) -> Result<(), Fault> {
    if multiple(&ast.flow, cond) {
        path_stream_subexpr(
            ast,
            id,
            cond,
            PathOpKind::UntilCond {
                cond,
                next: next_node,
            },
            pconts,
            at,
            prefix,
            at_path,
            detached,
            t_idx,
        )?;
        return Ok(());
    }
    let mut choices = Vec::new();
    let end_14__ = 'defer_14: {
        match path_subexpr_into(ast, cond, at_path, detached, &mut choices) {
            Ok(v) => v,
            Err(e) => break 'defer_14 Err(e),
        };
        for i in 0..choices.len() as u64 {
            if path_target_done(ast, t_idx) {
                break 'defer_14 Ok(());
            }
            match path_until_branch(
                ast,
                id,
                cond,
                next_node,
                &choices[i as usize],
                pconts,
                at,
                prefix,
                at_path,
                detached,
                t_idx,
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_14 Err(e),
            };
        }
        Ok(())
    };
    drain_buf_iter(&mut choices);
    end_14__
}

pub(crate) fn path_take_limited(
    ast: &mut Ast,
    id: NodeId,
    want: Option<u64>,
    expr: NodeId,
    pconts: &Vec<PathCont>,
    at: u64,
    prefix: &mut Vec<PathStep>,
    at_path: &Value,
    detached: &[Value],
    t_idx: u64,
) -> Result<(), Fault> {
    let Some(limit) = want else {
        path_stage_at(ast, expr, pconts, at, prefix, at_path, detached, t_idx)?;
        return Ok(());
    };
    if limit == 0 {
        return Ok(());
    }
    let slot = ast.counters.len() as u64;
    ast.counters.push_grown(limit);
    let end_16__ = 'defer_16: {
        let next = pconts_prefix(
            PathCont {
                id,
                env: ast.cur,
                kind: PathContKind::Take(slot),
            },
            pconts,
            at,
        );
        match path_stage_at(ast, expr, &next, 0, prefix, at_path, detached, t_idx) {
            Ok(()) => {}
            Err(Fault {
                kind: FaultKind::Cut(counter),
                ..
            }) => {
                if counter != slot {
                    break 'defer_16 Err(cut(counter));
                }
            }
            Err(err) => break 'defer_16 Err(err),
        };
        Ok(())
    };
    ast.counters.truncate(slot as usize);
    end_16__
}

pub(crate) fn path_counted_one(
    ast: &mut Ast,
    id: NodeId,
    op: Builtin,
    count: &Value,
    expr: NodeId,
    pconts: &Vec<PathCont>,
    at: u64,
    prefix: &mut Vec<PathStep>,
    at_path: &Value,
    detached: &[Value],
    t_idx: u64,
) -> Result<(), Fault> {
    let CountBound::Bound(want) = count_bound(op, count)? else {
        let slot = ast.binds.len() as u64;
        ast.binds.push_grown(clone_value(count));
        let end_17__: rt::Flow<
            std::convert::Infallible,
            _,
            std::convert::Infallible,
            std::convert::Infallible,
        > = 'defer_17: {
            let next = pconts_prefix(
                PathCont {
                    id,
                    env: ast.cur,
                    kind: PathContKind::BadCount(slot),
                },
                pconts,
                at,
            );
            match path_stage_at(ast, expr, &next, 0, prefix, at_path, detached, t_idx) {
                Ok(v) => v,
                Err(e) => break 'defer_17 rt::Flow::Return(Err(e)),
            };
            break 'defer_17 rt::Flow::Return(Ok(()));
        };
        truncate_vec_values_iter(&mut ast.binds, slot);
        match end_17__ {
            rt::Flow::Return(v) => return v,
        }
    };
    if matches!(op, Builtin::Limit) {
        path_take_limited(
            ast, id, want, expr, pconts, at, prefix, at_path, detached, t_idx,
        )
    } else if matches!(op, Builtin::Skip) {
        if matches!(want, Some(0)) {
            path_stage_at(ast, expr, pconts, at, prefix, at_path, detached, t_idx)
        } else {
            let slot = ast.counters.len() as u64;
            ast.counters.push_grown(0);
            let end_18__ = {
                let next = pconts_prefix(
                    PathCont {
                        id,
                        env: ast.cur,
                        kind: PathContKind::Skip { slot, want },
                    },
                    pconts,
                    at,
                );
                path_stage_at(ast, expr, &next, 0, prefix, at_path, detached, t_idx)
            };
            ast.counters.truncate(slot as usize);
            end_18__
        }
    } else {
        if matches!(want, Some(0)) {
            path_take_limited(
                ast,
                id,
                Some(1),
                expr,
                pconts,
                at,
                prefix,
                at_path,
                detached,
                t_idx,
            )
        } else {
            let skip_slot = ast.counters.len() as u64;
            let take_slot = skip_slot + 1;
            ast.counters.push_grown(0);
            ast.counters.push_grown(1);
            let end_19__ = 'defer_19: {
                let with_take = pconts_prefix(
                    PathCont {
                        id,
                        env: ast.cur,
                        kind: PathContKind::Take(take_slot),
                    },
                    pconts,
                    at,
                );
                let with_skip = pconts_prefix(
                    PathCont {
                        id,
                        env: ast.cur,
                        kind: PathContKind::Skip {
                            slot: skip_slot,
                            want,
                        },
                    },
                    &with_take,
                    0,
                );
                match path_stage_at(ast, expr, &with_skip, 0, prefix, at_path, detached, t_idx) {
                    Ok(()) => {}
                    Err(Fault {
                        kind: FaultKind::Cut(counter),
                        ..
                    }) => {
                        if counter != take_slot {
                            break 'defer_19 Err(cut(counter));
                        }
                    }
                    Err(err) => break 'defer_19 Err(err),
                };
                Ok(())
            };
            ast.counters.truncate(skip_slot as usize);
            end_19__
        }
    }
}

pub(crate) fn path_counted_gen(
    ast: &mut Ast,
    id: NodeId,
    op: Builtin,
    count_node: NodeId,
    expr: NodeId,
    pconts: &Vec<PathCont>,
    at: u64,
    prefix: &mut Vec<PathStep>,
    at_path: &Value,
    detached: &[Value],
    t_idx: u64,
) -> Result<(), Fault> {
    if multiple(&ast.flow, count_node) {
        path_stream_subexpr(
            ast,
            id,
            count_node,
            PathOpKind::CountArg { op, expr },
            pconts,
            at,
            prefix,
            at_path,
            detached,
            t_idx,
        )?;
        return Ok(());
    }
    let mut counts = Vec::new();
    let end_20__ = 'defer_20: {
        match path_subexpr_into(ast, count_node, at_path, detached, &mut counts) {
            Ok(v) => v,
            Err(e) => break 'defer_20 Err(e),
        };
        for i in 0..counts.len() as u64 {
            if path_target_done(ast, t_idx) {
                break 'defer_20 Ok(());
            }
            match path_counted_one(
                ast,
                id,
                op,
                &counts[i as usize],
                expr,
                pconts,
                at,
                prefix,
                at_path,
                detached,
                t_idx,
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_20 Err(e),
            };
        }
        Ok(())
    };
    drain_buf_iter(&mut counts);
    end_20__
}
