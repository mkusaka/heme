//! Loops over the fields of a record, or over the elements 1, 2, ... of an array, whose body
//! is one common operation.

use super::{Opt, Unit, loops, single_entry};
use crate::ast::{ArithOp, Func, Incr, RelOp};
use crate::code::*;

impl Opt {
    pub fn item_loops(&mut self, u: &mut Unit) {
        // From the back, so that insertions do not move the loops still to come.
        let mut spans = loops(&mut u.code);
        spans.sort_by_key(|s| std::cmp::Reverse(s.from));
        for s in spans {
            if !single_entry(&mut u.code, s) {
                continue;
            }
            // A `NumLoop` in the range means that this is not such a loop.
            let body: Vec<Op> = u.code[s.from + 1..=s.to]
                .iter()
                .filter(|op| !matches!(op, Op::Label { .. }))
                .copied()
                .collect();
            if let Some(mut l) = self.item_loop(&body, s.label) {
                let id = self.p.items.len() as u32;
                l.exit = self.label();
                u.code.insert(s.to + 1, Op::Label { t: l.exit });
                self.p.items.push(l);
                u.code.insert(s.from + 1, Op::ItemLoop { id });
            }
        }
    }

    fn item_loop(&self, code: &[Op], top: u32) -> Option<ItemLoop> {
        let [
            work @ ..,
            Op::Incr {
                how: Incr::PreInc | Incr::PostInc,
                to: var,
                d: NONE,
            },
            Op::JCmp {
                op,
                want: true,
                a,
                b: limit,
                t,
            },
        ] = code
        else {
            return None;
        };
        let below = match op {
            RelOp::Lt => 1,
            RelOp::Le => 0,
            _ => return None,
        };
        if *t != top || a != var || var.tag() != Tag::Global || limit == var {
            return None;
        }
        let shared = |a: &Arr| a.split().ok();
        // `a[k]++` or `a[k] += x`
        let adds = |op: &Op, key: Opd| match op {
            Op::IncrElem {
                how: Incr::PreInc | Incr::PostInc,
                arr,
                k,
                d: NONE,
            } if *k == key => Some((shared(arr)?, 1.0)),
            Op::AugElem {
                op: ArithOp::Add,
                arr,
                k,
                b,
            } if *k == key => Some((shared(arr)?, self.num(*b)?)),
            _ => None,
        };
        let arg = |at: u32| self.p.args[at as usize];
        let body = match work {
            [Op::FieldNo { d, a }, rest @ ..] if a == var => {
                let field = Opd::new(Tag::FieldAt, *d);
                match rest {
                    [
                        Op::Text {
                            f: f @ (Func::Tolower | Func::Toupper),
                            d,
                            at,
                            n: 1,
                        },
                        op,
                    ] if arg(*at) == field => {
                        let (arr, x) = adds(op, Opd::new(Tag::V, *d))?;
                        Items::CountCase(arr, x, *f == Func::Toupper)
                    }
                    [
                        Op::Aug {
                            op: ArithOp::Add,
                            to,
                            b,
                            d: NONE,
                        },
                    ] if *b == field && to != var && to != limit && to.tag() == Tag::Global => {
                        Items::SumFields(*to)
                    }
                    [op] => {
                        let (arr, x) = adds(op, field)?;
                        Items::CountFields(arr, x)
                    }
                    _ => return None,
                }
            }
            [Op::Get { d, arr, k }, rest @ ..] if k == var => {
                let elem = Opd::new(Tag::V, *d);
                let from = shared(arr)?;
                match rest {
                    [
                        Op::Num {
                            f: Func::Length,
                            d,
                            at,
                            n: 1,
                        },
                        Op::AugElem {
                            op: ArithOp::Add,
                            arr,
                            k,
                            b,
                        },
                    ] if arg(*at) == elem && k == var && *b == Opd::new(Tag::F, *d) => {
                        let to = shared(arr).filter(|a| *a != from)?;
                        Items::SumLengths(from, to)
                    }
                    [op] => {
                        let (to, x) = adds(op, elem)?;
                        if to == from {
                            return None;
                        }
                        Items::CountElems(from, to, x)
                    }
                    _ => return None,
                }
            }
            _ => return None,
        };
        Some(ItemLoop {
            var: *var,
            limit: *limit,
            below,
            body,
            exit: 0,
        })
    }
}
