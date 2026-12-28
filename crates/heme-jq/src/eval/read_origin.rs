//! `apps/bjq/eval/read_origin.blood`.
use crate::*;

#[derive(Clone, Copy, Debug)]
pub(crate) enum ReadOrigin {
    Frame,            // No proof beyond the value in the lexical frame.
    Input,            // The bound value is the current `.`.
    Selected,         // It is the tracked path value, even after a detached result.
    Selector(NodeId), // Repeating this static selector reads the binding.
}

pub(crate) fn read_origin(ast: &Ast, id: NodeId) -> ReadOrigin {
    if id.raw < ast.origins.len() as u64 {
        ast.origins[id.raw as usize]
    } else {
        ReadOrigin::Frame
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ReadSite {
    pub(crate) id: NodeId,
    pub(crate) levels: u64,
    // Matched prefix length in the binding's static selector.
    pub(crate) dot: Option<u64>,
    pub(crate) tracked: Option<u64>,
}

impl ReadSite {
    pub(crate) fn for_node(self, id: NodeId) -> ReadSite {
        ReadSite {
            id,
            levels: self.levels,
            dot: self.dot,
            tracked: self.tracked,
        }
    }
}

impl ReadSite {
    pub(crate) fn value(self, id: NodeId) -> ReadSite {
        ReadSite {
            id,
            levels: self.levels,
            dot: self.dot,
            tracked: None,
        }
    }
}

impl ReadSite {
    pub(crate) fn path(self, id: NodeId) -> ReadSite {
        ReadSite {
            id,
            levels: self.levels,
            dot: self.dot,
            tracked: self.dot,
        }
    }
}

/// Pipes pass values forward. Only a path step advances the tracked
/// selection. Detached value steps change `.` without moving that selection.
pub(crate) fn advance_read(ast: &Ast, steps: &Vec<NodeId>, id: NodeId, site: &mut ReadSite) {
    let step = infallible_read(ast, id);
    match &ast.nodes[step.raw as usize] {
        Node::Identity
        | Node::Call {
            op: Builtin::Debug | Builtin::Stderr | Builtin::Select,
            ..
        } => {}
        Node::Field { .. } | Node::Index { .. } => {
            let matched: Option<u64> = if let Some(n) = site.dot
                && n < steps.len() as u64
                && same_read_step(
                    &ast.nodes[step.raw as usize],
                    &ast.nodes[steps[(steps.len() as u64 - n - 1) as usize].raw as usize],
                ) {
                Some(n + 1)
            } else {
                None
            };
            site.dot = matched;
            if matches!(site.tracked, Some(_)) {
                site.tracked = matched;
            }
        }
        Node::EnvVar { levels, slot } => {
            site.dot = if *levels == site.levels && *slot == 0 {
                Some(steps.len() as u64)
            } else {
                None
            };
        }
        Node::Literal(..)
        | Node::Var(..)
        | Node::Object(..)
        | Node::Array(..)
        | Node::Assign {
            op: AssignOp::Set, ..
        }
        | Node::Del(..)
        | Node::FreshLabel => {
            site.dot = None;
        }
        Node::Negate(operand) => {
            site.dot = None;
            if !matches!(ast.nodes[operand.raw as usize], Node::Literal(_)) {
                site.tracked = None;
            }
        }
        Node::Regex(call) if matches!(call.op, Builtin::Test) => {
            site.dot = None;
        }
        Node::Binary { op, .. } if !matches!(*op, BinOp::Alt | BinOp::And | BinOp::Or) => {
            site.dot = None;
        }
        _ => {
            site.dot = None;
            site.tracked = None;
        }
    }
}

pub(crate) fn same_input_unary(op: Builtin) -> bool {
    match op {
        Builtin::Select
        | Builtin::Isempty
        | Builtin::Getpath
        | Builtin::Has
        | Builtin::In
        | Builtin::Contains
        | Builtin::Inside
        | Builtin::Startswith
        | Builtin::Endswith
        | Builtin::Split
        | Builtin::Join
        | Builtin::Delpaths
        | Builtin::Index
        | Builtin::Rindex
        | Builtin::Indices
        | Builtin::Ltrimstr
        | Builtin::Rtrimstr
        | Builtin::Bsearch
        | Builtin::Error
        | Builtin::Debug
        | Builtin::Range => true,
        _ => false,
    }
}

pub(crate) fn trace_binding(ast: &Ast, expr: NodeId, body: NodeId, plan: &mut Vec<ReadOrigin>) {
    let steps = flatten_pipe(ast, expr);
    for &step in steps.iter() {
        if !matches!(
            ast.nodes[step.raw as usize],
            Node::Field { .. } | Node::Index { .. }
        ) {
            return;
        }
    }
    let mut work: Vec<ReadSite> = vec![ReadSite {
        id: body,
        levels: 0,
        dot: Some(0),
        tracked: None,
    }];
    while !work.is_empty() {
        let mut here: ReadSite = work.pop().expect("pop of an empty buffer");
        match &ast.nodes[here.id.raw as usize] {
            Node::EnvVar { levels, slot } => {
                if *levels != here.levels || *slot != 0 {
                    continue;
                }
                let origin: ReadOrigin = if here.dot == Some(steps.len() as u64) {
                    ReadOrigin::Input
                } else if here.tracked == Some(steps.len() as u64) {
                    ReadOrigin::Selected
                } else if here.dot == Some(0) {
                    ReadOrigin::Selector(expr)
                } else {
                    ReadOrigin::Frame
                };
                if plan.is_empty() {
                    *plan = vec![ReadOrigin::Frame; ast.nodes.len()];
                }
                plan[here.id.raw as usize] = origin;
            }
            Node::Pipe { .. } => {
                let mut rest = flatten_pipe(ast, here.id);
                while !rest.is_empty() {
                    let step = rest.pop().expect("pop of an empty buffer");
                    work.push_grown(here.for_node(step));
                    advance_read(ast, &steps, step, &mut here);
                }
            }
            Node::Comma { left, right } => {
                work.push_grown(here.for_node(*left));
                work.push_grown(here.for_node(*right));
            }
            Node::Binary { op, left, right } => {
                if matches!(*op, BinOp::Alt) {
                    work.push_grown(here.for_node(*left));
                    work.push_grown(here.for_node(*right));
                } else {
                    work.push_grown(here.value(*left));
                    work.push_grown(here.value(*right));
                }
            }
            Node::Negate(operand) => work.push_grown(here.value(*operand)),
            Node::Array(Some(inner)) => work.push_grown(here.value(*inner)),
            Node::Try { body: inner, .. } => work.push_grown(here.for_node(*inner)),
            Node::Object(entries) => {
                for entry in entries.iter() {
                    if let Key::Expr(node) = &entry.key {
                        work.push_grown(here.value(*node));
                    }
                    work.push_grown(here.value(entry.value));
                }
            }
            Node::If { cond, then, els } => {
                work.push_grown(here.value(*cond));
                work.push_grown(here.for_node(*then));
                work.push_grown(here.for_node(*els));
            }
            Node::Bind {
                expr: rhs,
                body: inner,
                ..
            } => {
                work.push_grown(here.value(*rhs));
                here.levels += 1;
                work.push_grown(here.for_node(*inner));
            }
            Node::Reduce {
                expr: gen_, init, ..
            }
            | Node::Foreach {
                expr: gen_, init, ..
            } => {
                work.push_grown(here.value(*gen_));
                work.push_grown(here.value(*init));
            }
            Node::Call {
                op: Builtin::Path | Builtin::Pick,
                arg: Some(inner),
            } => work.push_grown(here.path(*inner)),
            Node::Assign { path, op, rhs } => {
                work.push_grown(here.path(*path));
                if !matches!(*op, AssignOp::Update) {
                    work.push_grown(here.value(*rhs));
                }
            }
            Node::Del(path) => work.push_grown(here.path(*path)),
            Node::DynIndex { target, key, .. } => {
                work.push_grown(here.for_node(*target));
                work.push_grown(here.value(*key));
            }
            Node::DynSlice {
                target, from, to, ..
            } => {
                work.push_grown(here.for_node(*target));
                if let Some(f) = *from {
                    work.push_grown(here.value(f));
                }
                if let Some(t) = *to {
                    work.push_grown(here.value(t));
                }
            }
            Node::Call {
                op: Builtin::First | Builtin::Last,
                arg: Some(inner),
            } => work.push_grown(here.for_node(*inner)),
            Node::Call {
                op,
                arg: Some(inner),
            } => {
                if same_input_unary(*op) {
                    work.push_grown(here.value(*inner));
                }
            }
            Node::Call2 {
                op: Builtin::Limit | Builtin::Skip | Builtin::Nth,
                a,
                b,
            } => {
                work.push_grown(here.value(*a));
                work.push_grown(here.for_node(*b));
            }
            Node::Call2 {
                op: Builtin::Any | Builtin::All,
                a,
                b,
            } => {
                work.push_grown(here.value(*a));
                if matches!(ast.nodes[a.raw as usize], Node::Identity) {
                    work.push_grown(here.value(*b));
                }
            }
            Node::Call2 {
                op: Builtin::Range | Builtin::Setpath,
                a,
                b,
            } => {
                work.push_grown(here.value(*a));
                work.push_grown(here.value(*b));
            }
            Node::Call3 {
                op: Builtin::Range,
                a,
                b,
                c,
            } => {
                work.push_grown(here.value(*a));
                work.push_grown(here.value(*b));
                work.push_grown(here.value(*c));
            }
            // A function argument, fold update or element map can run on a different input.
            _ => {}
        }
    }
}

pub(crate) fn plan_reads(ast: &Ast) -> Vec<ReadOrigin> {
    let mut plan: Vec<ReadOrigin> = Vec::new();
    for node in ast.nodes.iter() {
        if let Node::Bind {
            expr,
            pattern: Pattern::Var(slot),
            body,
        } = node
            && *slot == 0
        {
            trace_binding(ast, *expr, *body, &mut plan);
        }
    }
    plan
}

/// Protecting a direct read with `try` does not change its value. A
/// selector can still fail and run the handler, so keep its wrapper.
pub(crate) fn infallible_read(ast: &Ast, id: NodeId) -> NodeId {
    let mut node = id;
    while let Node::Try { body, .. } = &ast.nodes[node.raw as usize] {
        node = *body;
    }
    if matches!(
        ast.nodes[node.raw as usize],
        Node::Identity | Node::EnvVar { .. } | Node::Var(_)
    ) {
        node
    } else {
        id
    }
}
