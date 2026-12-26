//! Bracketed character-class parsing (`SetOp`, nested `[...]`, POSIX/set-operator application,
//! whitespace/comment skipping, and `pat_class_item`) for `pkg/regex/parse.blood`.
use crate::*;

/// Left-associative binary set operator inside a bracketed character class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SetOp {
    None,
    And,
    Diff,
    SymDiff,
}

pub(crate) fn pat_apply_set_op(op: SetOp, acc: &Set, cur: Set) -> Set {
    match op {
        SetOp::None => cur,
        SetOp::And => pat_intersect(acc, &cur),
        SetOp::Diff => pat_difference(acc, &cur),
        SetOp::SymDiff => pat_sym_difference(acc, &cur),
    }
}

/// A `[ ... ]` class at the cursor, as the scalars it matches, supporting Rust `regex-syntax`
/// nested `[...]` and left-associative set operations (`&&`, `--`, `~~`). Under `-P`
/// (`p.pcre_mode`) PCRE2 semantics win instead: no set operators, no nested classes, and `-` may
/// be a range endpoint (`[a--b]` is the out-of-order range `a`..`-`).
pub(crate) fn pat_class(p: &mut Parser, u: &Unicode) -> Result<Set, Refused> {
    pat_class_depth(p, u, 0)
}

/// Only the runtime dialect ignores unescaped space and comments inside a class.
/// Const-bounded patterns and PCRE `x` retain literal whitespace between brackets.
pub(crate) fn pat_class_space(p: &mut Parser) {
    if matches!(p.budget, BudgetMode::Runtime) {
        pat_token_gap(p);
    }
}

pub(crate) fn pat_class_gap(p: &mut Parser) {
    if !p.pcre_mode {
        pat_class_space(p);
        return;
    }
    while p.at + 1 < p.text.len() && p.text.as_bytes()[p.at] == 92 {
        let qb = p.text.as_bytes()[p.at + 1];
        if !p.in_quote && qb == 81 {
            p.in_quote = true;
            p.at += 2;
        } else if qb == 69 {
            p.in_quote = false;
            p.at += 2;
        } else {
            break;
        }
    }
}

/// Minimum pending-range count before a character-class operand compacts into `merged`.
pub(crate) const PAT_ACC_COMPACT_MIN: usize = 256;

/// Accumulator for one union operand inside `[...]`. Keeps live storage bounded by the coalesced
/// canonical range count (plus an amortized pending tail of at most `max(256, merged.len())`)
/// rather than the raw sum of repeated item ranges.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ClassAcc {
    /// Sorted, disjoint, merged ranges compacted so far.
    pub(crate) merged: Vec<Chars>,
    /// Unsorted small ranges awaiting compaction.
    pub(crate) pending: Vec<Chars>,
    /// Reusable destination buffer for linear merges into `merged`.
    pub(crate) scratch: Vec<Chars>,
    /// Bitmask of Perl shorthands (`w/W/d/D/s/S`) already added to this operand.
    pub(crate) seen: u8,
}

pub(crate) fn pat_acc_new() -> ClassAcc {
    ClassAcc {
        merged: Vec::new(),
        pending: Vec::new(),
        scratch: Vec::new(),
        seen: 0,
    }
}

pub(crate) fn pat_acc_limit(a: &ClassAcc) -> usize {
    let m = a.merged.len();
    if m > PAT_ACC_COMPACT_MIN {
        m
    } else {
        PAT_ACC_COMPACT_MIN
    }
}

pub(crate) fn pat_acc_merge_sorted(a: &mut ClassAcc, rs: &[Chars]) {
    if rs.is_empty() || pat_ranges_subset(&a.merged[..], rs) {
        return;
    }
    let mut tmp = std::mem::take(&mut a.scratch);
    a.scratch = Vec::new();
    pat_union_into(&a.merged[..], rs, &mut tmp);
    a.scratch = std::mem::take(&mut a.merged);
    a.merged = tmp;
}

pub(crate) fn pat_acc_compact(a: &mut ClassAcc) {
    if a.pending.is_empty() {
        return;
    }
    let pend = std::mem::take(&mut a.pending);
    a.pending = Vec::new();
    let norm = pat_normalize_owned(pend);
    if a.merged.is_empty() {
        a.merged = norm.ranges;
    } else {
        pat_acc_merge_sorted(a, &norm.ranges[..]);
    }
}

pub(crate) fn pat_acc_push_range(a: &mut ClassAcc, r: Chars) {
    let pn = a.pending.len();
    if pn > 0 {
        let last = a.pending[pn - 1];
        if r.lo >= last.lo && r.hi <= last.hi {
            return;
        }
        if r.lo <= last.hi && r.hi >= last.lo {
            let lo: usize = if r.lo < last.lo { r.lo } else { last.lo };
            let hi: usize = if r.hi > last.hi { r.hi } else { last.hi };
            a.pending[pn - 1] = Chars { lo, hi };
            return;
        }
    }
    a.pending.push(r);
    if a.pending.len() >= pat_acc_limit(a) {
        pat_acc_compact(a);
    }
}

pub(crate) fn pat_push_set(a: &mut ClassAcc, s: Set) {
    let sn = s.ranges.len();
    if sn == 0 {
        return;
    }
    if sn == 1 {
        pat_acc_push_range(a, s.ranges[0]);
        return;
    }
    let limit = pat_acc_limit(a);
    if a.merged.is_empty() && sn >= PAT_ACC_COMPACT_MIN {
        a.merged = s.ranges;
        return;
    }
    if sn >= limit {
        pat_acc_merge_sorted(a, &s.ranges[..]);
        return;
    }
    if a.pending.len() + sn >= limit {
        if !a.merged.is_empty() && pat_ranges_subset(&a.merged[..], &s.ranges[..]) {
            return;
        }
        pat_acc_compact(a);
        if a.merged.is_empty() {
            a.merged = s.ranges;
            return;
        }
        if sn >= pat_acc_limit(a) {
            pat_acc_merge_sorted(a, &s.ranges[..]);
            return;
        }
    }
    for i in 0..sn {
        a.pending.push(s.ranges[i]);
    }
}

pub(crate) fn pat_acc_finish(a: ClassAcc) -> Set {
    if a.merged.is_empty() {
        return pat_normalize_owned(a.pending);
    }
    if !a.pending.is_empty() {
        let mut acc = a;
        pat_acc_compact(&mut acc);
        return Set { ranges: acc.merged };
    }
    Set { ranges: a.merged }
}

/// Bit assigned to a context-free Perl shorthand escape inside a single class union operand.
pub(crate) fn pat_class_shorthand_bit(b: u8) -> u8 {
    match b {
        119 => 1,
        // \w
        87 => 2,
        // \W
        100 => 4,
        // \d
        68 => 8,
        // \D
        115 => 16,
        // \s
        83 => 32,
        // \S
        _ => 0,
    }
}

pub(crate) fn pat_class_depth(p: &mut Parser, u: &Unicode, depth: usize) -> Result<Set, Refused> {
    if depth >= PAT_DEPTH {
        return Err(Refused {
            from: p.at,
            to: p.at + 1,
            why: "character classes nest too deep".to_string(),
        });
    }
    let open = p.at;
    p.at += 1;
    pat_class_space(p);
    let negated = pat_peek(p) == 94;
    if negated {
        p.at += 1;
        pat_class_space(p);
    }
    let prev_neg = p.in_neg_class;
    let prev_nl: Option<usize> = p.literal_newline_at;
    let prev_cr: Option<usize> = p.literal_cr_at;
    let prev_nul: Option<usize> = p.literal_nul_at;
    p.in_neg_class = prev_neg || negated;
    let mut acc = pat_none();
    let mut op = SetOp::None;
    let mut cur = pat_acc_new();
    let mut first_item = true;
    // Rust `regex` reads a leading `-` run as literals before any set operator (`[--a]`, `[---]`);
    // PCRE2 makes `[--a]` the range `-`..`a`, so its first `-` reaches the item/range path instead.
    while !p.pcre_mode && !p.in_quote && pat_peek(p) == 45 {
        p.at += 1;
        pat_class_space(p);
        pat_acc_push_range(&mut cur, Chars { lo: 45, hi: 46 });
        first_item = false;
    }
    loop {
        pat_class_gap(p);
        let b = pat_peek(p);
        if !p.in_quote && b == 93 && !first_item {
            break;
        }
        if b == PAT_END {
            p.in_quote = false;
            p.in_neg_class = prev_neg;
            return Err(Refused {
                from: open,
                to: p.at,
                why: "an unclosed character class".to_string(),
            });
        }
        // PCRE2 has no set operators: `[a&&b]` is `a`, `&`, `&`, `b`, not an intersection.
        if !p.pcre_mode
            && !p.in_quote
            && (b == 38 || b == 45 || b == 126)
            && p.at + 1 < p.text.len()
            && p.text.as_bytes()[p.at + 1] == b
        {
            acc = pat_apply_set_op(op, &acc, pat_acc_finish(cur));
            cur = pat_acc_new();
            op = if b == 38 {
                SetOp::And
            } else if b == 45 {
                SetOp::Diff
            } else {
                SetOp::SymDiff
            };
            p.at += 2;
            first_item = false;
            continue;
        }
        // Skip a repeated Perl shorthand within the same union operand without re-cloning its
        // cached UCD range table; fall through before `-` in default mode so `[\w\w-a]` still refuses.
        let esc_bit: u8 = if !p.in_quote && b == 92 && p.at + 1 < p.text.len() {
            pat_class_shorthand_bit(p.text.as_bytes()[p.at + 1])
        } else {
            0
        };
        if esc_bit != 0 && (cur.seen & esc_bit) != 0 {
            let saved = p.at;
            let saved_quote = p.in_quote;
            p.at += 2;
            pat_class_gap(p);
            if p.pcre_mode || pat_peek(p) != b'-' {
                first_item = false;
                continue;
            }
            p.at = saved;
            p.in_quote = saved_quote;
        }
        let first = pat_class_item(p, u, depth)?;
        first_item = false;
        pat_class_gap(p);
        let dash = p.at;
        // A class escape can be a union member or a set operand, never a range
        // endpoint. Nested brackets and POSIX classes already form their own terms.
        if !p.in_quote
            && (first.is_scalar || (!p.pcre_mode && b == b'\\'))
            && pat_peek(p) == b'-'
            && p.at + 1 < p.text.len()
        {
            p.at += 1;
            pat_class_space(p);
            let after_dash = pat_peek(p);
            let endpoint = p.at;
            p.at = dash;
            // PCRE2 accepts `-` as a range endpoint, so `[a--b]` is the out-of-order range `a`..`-`.
            if after_dash != PAT_END && after_dash != b']' && (p.pcre_mode || after_dash != b'-') {
                if !first.is_scalar {
                    return Err(Refused {
                        from: dash,
                        to: dash + 1,
                        why: "a class range needs one scalar on each side, in order".to_string(),
                    });
                }
                p.at = endpoint;
                pat_class_gap(p);
                if p.at == p.text.len() {
                    return Err(Refused {
                        from: open,
                        to: p.at,
                        why: "an unclosed character class".to_string(),
                    });
                }
                if !p.in_quote && pat_peek(p) == 93 {
                    pat_push_set(&mut cur, pat_folded(p, &first.set, u)?);
                    pat_acc_push_range(&mut cur, Chars { lo: 45, hi: 46 });
                    continue;
                }
                let second = pat_class_item(p, u, depth)?;
                if !p.in_neg_class && second.is_scalar && p.literal_cr_at.is_none() {
                    let lo_sc = first.set.ranges[0].lo;
                    let hi_sc = second.set.ranges[0].lo;
                    if lo_sc <= 13 && 13 <= hi_sc {
                        p.literal_cr_at = Some(dash);
                    }
                }
                if pat_runtime_bytes(p) {
                    let b1_opt: Option<u8> = if first.is_scalar {
                        pat_raw_code_to_byte(first.set.ranges[0].lo)
                    } else {
                        None
                    };
                    let b2_opt: Option<u8> = if second.is_scalar {
                        pat_raw_code_to_byte(second.set.ranges[0].lo)
                    } else {
                        None
                    };
                    match (b1_opt, b2_opt) {
                        (Some(b1), Some(b2)) => {
                            if b2 < b1 {
                                p.in_quote = false;
                                p.in_neg_class = prev_neg;
                                return Err(Refused {
                                    from: dash,
                                    to: p.at,
                                    why: "a class range needs one scalar on each side, in order"
                                        .to_string(),
                                });
                            }
                            let range_set = pat_byte_range(b1, b2);
                            pat_push_set(&mut cur, pat_folded(p, &range_set, u)?);
                            continue;
                        }
                        _ => {
                            p.in_quote = false;
                            p.in_neg_class = prev_neg;
                            return Err(Refused {
                                from: dash,
                                to: p.at,
                                why: "a class range needs one scalar on each side, in order"
                                    .to_string(),
                            });
                        }
                    }
                }
                if !second.is_scalar || second.set.ranges[0].lo < first.set.ranges[0].lo {
                    p.in_quote = false;
                    p.in_neg_class = prev_neg;
                    return Err(Refused {
                        from: dash,
                        to: p.at,
                        why: "a class range needs one scalar on each side, in order".to_string(),
                    });
                }
                let range_set = pat_single(first.set.ranges[0].lo, second.set.ranges[0].lo + 1);
                pat_push_set(&mut cur, pat_folded(p, &range_set, u)?);
                continue;
            }
        }
        if first.is_scalar {
            pat_push_set(&mut cur, pat_folded(p, &first.set, u)?);
        } else {
            if esc_bit != 0 {
                cur.seen |= esc_bit;
            }
            pat_push_set(&mut cur, first.set);
        }
        continue;
    }
    p.in_neg_class = prev_neg;
    p.at += 1;
    let res = pat_apply_set_op(op, &acc, pat_acc_finish(cur));
    let final_set = if negated {
        if pat_runtime_bytes(p) {
            pat_byte_complement(&res)
        } else {
            pat_complement(&res)
        }
    } else {
        res
    };
    if !pat_holds(&final_set, 10) {
        p.literal_newline_at = prev_nl;
    }
    if !pat_holds(&final_set, 13) {
        p.literal_cr_at = prev_cr;
    }
    // A class of NUL alone is a literal NUL (rg refuses it under `--null-data`); NUL beside any
    // other scalar simply loses NUL, so `[a\x00]` and `[\x00-\x01]` stay accepted.
    let only_nul =
        final_set.ranges.len() == 1 && final_set.ranges[0].lo == 0 && final_set.ranges[0].hi == 1;
    if !only_nul {
        p.literal_nul_at = prev_nul;
    }
    Ok(final_set)
}

/// One item of a class: a POSIX bracket class, a nested `[...]` class, an escape, or one scalar.
/// PCRE2 has no nested classes, so there an unclaimed `[` is just the scalar `[`.
/// Inner POSIX, nested `[...]`, and `\p`/`\P` classes fold before any inner negation so `pat_class`
/// never folds across an already-complemented item (which made `(?i)[[:^lower:]]` match all).
pub(crate) fn pat_class_item(
    p: &mut Parser,
    u: &Unicode,
    depth: usize,
) -> Result<ClassItem, Refused> {
    if !p.in_quote && pat_peek(p) == 91 {
        if let Some(value) = pat_try_posix(p, u)? {
            return Ok(ClassItem {
                set: value,
                is_scalar: false,
            });
        }
        if p.pcre_mode {
            // PCRE2 has no nested classes: an unclaimed `[` inside `[...]` is a literal `[`.
            let at = p.at;
            p.at += 1;
            pat_note_scalar(p, 91);
            if !p.in_neg_class {
                pat_note_nl(p, at, 91);
                pat_note_cr(p, at, 91);
            }
            return Ok(ClassItem {
                set: pat_one(91),
                is_scalar: true,
            });
        }
        let nested = pat_class_depth(p, u, depth + 1)?;
        return Ok(ClassItem {
            set: nested,
            is_scalar: false,
        });
    }
    if !p.in_quote && pat_peek(p) == 92 {
        let esc_from = p.at;
        let item = pat_escape(p, u, false)?;
        if pat_runtime_bytes(p) && item.is_scalar {
            let c0 = item.set.ranges[0].lo;
            if (128..PAT_RAW_BASE).contains(&c0) {
                return Err(Refused {
                    from: esc_from,
                    to: p.at,
                    why: "Unicode scalar is not allowed in byte class under `(?-u)`".to_string(),
                });
            }
        }
        Ok(item)
    } else {
        let at = p.at;
        let c = scalar_at(&p.text, p.at) as usize;
        p.at += scalar_len(p.text.as_bytes()[p.at]);
        if pat_runtime_bytes(p) && c >= 128 {
            return Err(Refused {
                from: at,
                to: p.at,
                why: "Unicode scalar is not allowed in byte class under `(?-u)`".to_string(),
            });
        }
        pat_note_scalar(p, c);
        if !p.in_neg_class {
            pat_note_nl(p, at, c);
            pat_note_cr(p, at, c);
            pat_note_nul(p, at, c);
        }
        Ok(ClassItem {
            set: pat_one(c),
            is_scalar: true,
        })
    }
}
