//! Recognizes the scripts that have a whole-buffer plan.
use super::translit::Shift;
use crate::script::{Addr, Instr, Op, Range, Script, Subst};
use crate::vm::Mode;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SliceOp {
    Print,
    Delete,
    Quit(u8),
}

pub enum Plan {
    /// One or more `s/literal/text/g`.
    LiteralChain,
    /// One `y`, with its shape when it moves one run of bytes by a constant.
    Translit(Option<Shift>),
    /// `/re/d`, `-n /re/p` and their negations: print the lines whose match equals `keep`.
    Filter { re: usize, keep: bool },
    /// `Np`, `N,Mp`, `Nd`, `N,Md` and `Nq`.
    Slice { op: SliceOp, from: u64, to: u64 },
    /// One `s` over whole blocks.
    Subst(usize),
    /// `/re/s/../../` or `/re/!s/../../`.
    AddressedSubst {
        sub: usize,
        re: usize,
        negated: bool,
    },
    /// 2 to 16 of `s`, `y` and `/re/d`.
    Pipeline,
    /// `N;s/\n/text/`.
    PairJoin(usize),
    /// An empty script or `-n p`, or `p`.
    Identity { twice: bool },
    /// `/a/,/b/d` or `-n /a/,/b/p` with two literals.
    Range { re: [usize; 2], keep: bool },
}

fn has_sep_free_literal(s: &Script, re: usize, sep: u8) -> bool {
    let lit = &s.regexes[re].shape.literal;
    s.regexes[re].has_block_form() && lit.as_ref().is_some_and(|l| !l.contains(&sep))
}

fn is_silent(sub: &Subst) -> bool {
    !sub.print && sub.write.is_none() && sub.re.is_some()
}

/// The lines a command prints or drops, as `keep` in the plans. Only when nothing else happens
/// to the other lines.
fn filter_action(i: &Instr, quiet: bool) -> Option<bool> {
    match i.op {
        Op::Delete if !quiet => Some(i.addr.negated),
        Op::Print if quiet => Some(!i.addr.negated),
        _ => None,
    }
}

fn slice(i: &Instr, quiet: bool) -> Option<Plan> {
    if i.addr.negated {
        return None;
    }
    let (op, ranges, relative) = match i.op {
        Op::Print if quiet => (SliceOp::Print, true, true),
        Op::Delete if !quiet => (SliceOp::Delete, true, false),
        Op::Quit(code) if !quiet => (SliceOp::Quit(code), false, false),
        _ => return None,
    };
    let (from, to) = match i.addr.range {
        Range::One(Addr::Line(n)) => (n, n),
        Range::Two(Addr::Line(a), Addr::Line(b), _) if ranges && a > 0 => (a, b.max(a)),
        Range::Two(Addr::Line(a), Addr::Plus(n), _) if relative && a > 0 => {
            (a, a.saturating_add(n))
        }
        _ => return None,
    };
    Some(Plan::Slice { op, from, to })
}

fn single_subst(s: &Script, x: usize) -> Option<Plan> {
    let sub = &s.substs[x];
    if !is_silent(sub) || sub.nth > 1 {
        return None;
    }
    let re = &s.regexes[sub.re?];
    let whole_block = sub.global
        || sub.plain().is_some_and(|text| {
            let anchor = re.is_anchor_start() || re.is_anchor_end();
            anchor || re.shape.literal.is_some() || (re.shape.trim.is_some() && text.is_empty())
        });
    whole_block.then_some(Plan::Subst(x))
}

fn fits_pipeline(s: &Script, i: &Instr, one_stream: bool) -> bool {
    let edits = match i.op {
        Op::Subst(x) => is_silent(&s.substs[x]),
        Op::Translit(_) => true,
        _ => false,
    };
    !i.addr.negated
        && match i.addr.range {
            Range::Any => edits,
            Range::One(Addr::Regex(Some(_))) => matches!(i.op, Op::Delete),
            Range::One(Addr::Line(n)) | Range::Two(Addr::Line(n), Addr::Line(_), _) => {
                one_stream && n > 0 && edits
            }
            _ => false,
        }
}

pub fn plan(s: &Script, mode: Mode, files: usize) -> Option<Plan> {
    if mode.unbuffered || !s.write_files.is_empty() {
        return None;
    }
    let quiet = mode.quiet;
    // Line numbers run on across files unless each one is a stream of its own.
    let one_stream = mode.separate || files <= 1;
    let is_chain_link = |i: &Instr| match i.op {
        Op::Subst(x) if i.addr.is_any() => {
            let sub = &s.substs[x];
            let literal = |r| has_sep_free_literal(s, r, mode.sep) && !s.regexes[r].shape.icase;
            is_silent(sub)
                && sub.global
                && sub.nth <= 1
                && sub.plain().is_some()
                && sub.re.is_some_and(literal)
        }
        _ => false,
    };
    match &s.instrs[..] {
        [] => (!quiet).then_some(Plan::Identity { twice: false }),
        all if !quiet && all.iter().all(is_chain_link) => Some(Plan::LiteralChain),
        [i] if i.addr.is_any() => match i.op {
            Op::Print => Some(Plan::Identity { twice: !quiet }),
            Op::Translit(x) if !quiet => Some(Plan::Translit(Shift::new(&s.luts[x], mode.sep))),
            Op::Subst(x) if !quiet => single_subst(s, x),
            _ => None,
        },
        [i] => match (i.addr.range, i.op) {
            (Range::One(Addr::Regex(Some(re))), Op::Subst(sub))
                if !quiet && is_silent(&s.substs[sub]) =>
            {
                Some(Plan::AddressedSubst {
                    sub,
                    re,
                    negated: i.addr.negated,
                })
            }
            (Range::One(Addr::Regex(Some(re))), _) => {
                filter_action(i, quiet).map(|keep| Plan::Filter { re, keep })
            }
            (Range::Two(Addr::Regex(Some(a)), Addr::Regex(Some(b)), _), _)
                if [a, b].iter().all(|r| has_sep_free_literal(s, *r, mode.sep)) =>
            {
                filter_action(i, quiet).map(|keep| Plan::Range { re: [a, b], keep })
            }
            _ if one_stream => slice(i, quiet),
            _ => None,
        },
        _ if quiet => None,
        [a, b] if matches!(a.op, Op::NextAppend) => match b.op {
            Op::Subst(x) if a.addr.is_any() && b.addr.is_any() && files <= 1 => {
                let sub = &s.substs[x];
                let shape = &s.regexes[sub.re?].shape;
                let is_sep = shape.literal.as_deref() == Some(&[mode.sep])
                    && !shape.icase
                    && !s.regexes[sub.re?].multiline;
                (is_silent(sub) && sub.nth <= 1 && sub.plain().is_some() && is_sep)
                    .then_some(Plan::PairJoin(x))
            }
            _ => None,
        },
        all => (all.len() <= 16 && all.iter().all(|i| fits_pipeline(s, i, one_stream)))
            .then_some(Plan::Pipeline),
    }
}
