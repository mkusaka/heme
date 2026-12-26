//! `path(EXPR as $x | ... $x ...)`: jq compares values by identity, so a variable that still
//! names the tracked node keeps the path. This finds the reads for which the syntax proves it.
use crate::ast::{Assign, Bin, Id, Node, Origin, Pattern, Program, flatten};
use crate::ops::Op;
use crate::value;

#[derive(Clone, Copy)]
struct Site {
    id: Id,
    levels: usize,
    /// How much of the binding's selector `.` and the tracked path have matched.
    dot: Option<usize>,
    tracked: Option<usize>,
}

impl Site {
    fn at(self, id: Id) -> Site {
        Site { id, ..self }
    }
    fn value(self, id: Id) -> Site {
        Site {
            id,
            tracked: None,
            ..self
        }
    }
    fn path(self, id: Id) -> Site {
        Site {
            id,
            tracked: self.dot,
            ..self
        }
    }
}

fn steps_of(nodes: &[Node], id: Id) -> Vec<Id> {
    let mut v = flatten(nodes, id);
    v.retain(|i| !matches!(nodes[*i as usize], Node::Identity));
    v
}

pub fn plan(p: &mut Program) {
    for i in 0..p.nodes.len() {
        if let Node::Bind(expr, pat, body) = &p.nodes[i]
            && matches!(pat.arms[..], [Pattern::Var(0)])
        {
            let (expr, body) = (*expr, *body);
            let steps = steps_of(&p.nodes, expr);
            let simple = |i: &Id| matches!(p.nodes[*i as usize], Node::Index { .. });
            if steps.iter().all(simple) {
                trace(p, &steps, body);
            }
        }
    }
}

fn advance(nodes: &[Node], steps: &[Id], id: Id, s: &mut Site) {
    let mut step = id;
    while let Node::Try(b, _) = nodes[step as usize] {
        step = b;
    }
    let direct = matches!(
        nodes[step as usize],
        Node::Identity | Node::Var { .. } | Node::Global(_)
    );
    if !direct {
        step = id;
    }
    match &nodes[step as usize] {
        Node::Identity | Node::Call(Op::Debug | Op::Stderr | Op::Select, _) => {}
        Node::Index { key, .. } => {
            let hit = s.dot.filter(|n| {
                steps.get(*n).is_some_and(|t| {
                    matches!(&nodes[*t as usize], Node::Index { key: k, .. } if value::eq(k, key))
                })
            });
            s.dot = hit.map(|n| n + 1);
            s.tracked = s.tracked.and(s.dot);
        }
        Node::Var { levels, slot } => {
            s.dot = (*levels == s.levels && *slot == 0).then_some(steps.len());
        }
        Node::Literal(_)
        | Node::Global(_)
        | Node::Object(_)
        | Node::Array(_)
        | Node::Assign(_, Assign::Set, _)
        | Node::Del(_)
        | Node::FreshLabel => s.dot = None,
        Node::Negate(e) => {
            s.dot = None;
            if !matches!(nodes[*e as usize], Node::Literal(_)) {
                s.tracked = None;
            }
        }
        Node::Regex(r) if r.op == Op::Test => s.dot = None,
        Node::Binary(op, ..) if !matches!(op, Bin::Alt | Bin::And | Bin::Or) => s.dot = None,
        _ => (s.dot, s.tracked) = (None, None),
    }
}

fn same_input(op: Op) -> bool {
    matches!(
        op,
        Op::Select
            | Op::Isempty
            | Op::Getpath
            | Op::Has
            | Op::In
            | Op::Contains
            | Op::Inside
            | Op::Startswith
            | Op::Endswith
            | Op::Split
            | Op::Join
            | Op::Delpaths
            | Op::Index
            | Op::Rindex
            | Op::Indices
            | Op::Ltrimstr
            | Op::Rtrimstr
            | Op::Bsearch
            | Op::Error
            | Op::Debug
            | Op::Range
    )
}

fn trace(p: &mut Program, steps: &[Id], body: Id) {
    let n = steps.len();
    let nodes = &p.nodes;
    let mut work = vec![Site {
        id: body,
        levels: 0,
        dot: Some(0),
        tracked: None,
    }];
    while let Some(mut h) = work.pop() {
        match &nodes[h.id as usize] {
            Node::Var { levels, slot } if *levels == h.levels && *slot == 0 => {
                p.origins[h.id as usize] = if h.dot == Some(n) {
                    Origin::Input
                } else if h.tracked == Some(n) {
                    Origin::Selected
                } else {
                    Origin::Unknown
                };
            }
            Node::Pipe(..) => {
                for s in steps_of(nodes, h.id) {
                    work.push(h.at(s));
                    advance(nodes, steps, s, &mut h);
                }
            }
            Node::Comma(a, b) | Node::Binary(Bin::Alt, a, b) => {
                work.extend([h.at(*a), h.at(*b)]);
            }
            Node::Binary(_, a, b) => work.extend([h.value(*a), h.value(*b)]),
            Node::Negate(e) | Node::Array(Some(e)) => work.push(h.value(*e)),
            Node::Try(b, _) => work.push(h.at(*b)),
            Node::Object(entries) => {
                for e in entries {
                    if let crate::ast::Key::Expr(k) = e.key {
                        work.push(h.value(k));
                    }
                    work.push(h.value(e.value));
                }
            }
            Node::If(c, t, e) => work.extend([h.value(*c), h.at(*t), h.at(*e)]),
            Node::Bind(e, _, b) => {
                work.push(h.value(*e));
                h.levels += 1;
                work.push(h.at(*b));
            }
            Node::Reduce { expr, init, .. } | Node::Foreach { expr, init, .. } => {
                work.extend([h.value(*expr), h.value(*init)]);
            }
            Node::Assign(path, op, rhs) => {
                work.push(h.path(*path));
                if *op != Assign::Update {
                    work.push(h.value(*rhs));
                }
            }
            Node::Del(path) => work.push(h.path(*path)),
            Node::DynIndex { target, key, .. } => {
                work.extend([h.at(*target), h.value(*key)]);
            }
            Node::DynSlice {
                target, from, to, ..
            } => {
                work.push(h.at(*target));
                work.extend(from.iter().chain(to).map(|i| h.value(*i)));
            }
            Node::Call(op, a) => match (op, a.len()) {
                (Op::Path | Op::Pick, 1) => work.push(h.path(a[0])),
                (Op::First | Op::Last, 1) => work.push(h.at(a[0])),
                (Op::Limit | Op::Skip | Op::Nth, 2) => {
                    work.extend([h.value(a[0]), h.at(a[1])]);
                }
                (Op::Any | Op::All, 2) => {
                    work.push(h.value(a[0]));
                    if matches!(nodes[a[0] as usize], Node::Identity) {
                        work.push(h.value(a[1]));
                    }
                }
                (Op::Range | Op::Setpath, 2 | 3) => work.extend(a.iter().map(|i| h.value(*i))),
                (op, 1) if same_input(*op) => work.push(h.value(a[0])),
                _ => {}
            },
            _ => {}
        }
    }
}
