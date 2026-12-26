//! POSIX.1-2017 BRE (§9.3) and ERE (§9.4) parser feeding `pkg/regex`'s `Parser` and `Part` arena.
//!
//! Kept separate from `engine/parse_tree.blood` so `Dialect.Default` stays untouched and incurs no
//! extra branches, while reusing `Parser`'s budgets, set interning, folding, POSIX bracket classes,
//! and capture allocation. Source-byte spans in `Refused` point directly into the caller's pattern.
use crate::*;

/// Position within a BRE pattern or `\(...\)` subexpression for context-sensitive `^` and `*`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BrePos {
    Start,
    AfterCaret,
    Body,
}

/// Parse `p.text` as strict POSIX.1-2017 BRE (`bre == true`) or ERE (`bre == false`).
///
/// Refuses backreferences (`\1`–`\9`), collating symbols (`[.ch.]`), equivalence classes
/// (`[=a=]`), negated `[:^...:]` classes, stacked quantifiers, and malformed repetition bounds.
/// Unmatched `)` and bare `}` outside a bound match literally in ERE per POSIX.1-2017 §9.4.3.
pub(crate) fn pat_posix_tree(p: &mut Parser, u: &Unicode, bre: bool) -> Result<usize, Refused> {
    let mut stack: Vec<Frame> = Vec::new();
    let mut frame = pat_frame(0, p.flags, FrameKind::Plain);
    let mut pos = BrePos::Start;
    loop {
        let b = pat_peek(p);
        if b == PAT_END {
            if !stack.is_empty() {
                let close_label = if bre {
                    "\\)".to_string()
                } else {
                    ")".to_string()
                };
                return Err(Refused {
                    from: frame.open,
                    to: p.at,
                    why: format!("a group needs `{close_label}`"),
                });
            }
            return pat_frame_part(p, &mut frame);
        }
        if bre {
            if b == b'\\' && p.at + 1 < p.text.len() && p.text.as_bytes()[p.at + 1] == b')' {
                if stack.is_empty() {
                    return Err(Refused {
                        from: p.at,
                        to: p.at + 2,
                        why: "an unmatched `\\)`".to_string(),
                    });
                }
                frame = pat_posix_close(p, &mut stack, frame, true)?;
                pos = BrePos::Body;
            } else {
                pos = pat_bre_step(p, u, &mut stack, &mut frame, pos, b)?;
            }
        } else if b == b')' && !stack.is_empty() {
            frame = pat_posix_close(p, &mut stack, frame, false)?;
        } else {
            pat_ere_step(p, u, &mut stack, &mut frame, b)?;
        }
    }
}

pub(crate) fn pat_posix_open(
    p: &mut Parser,
    stack: &mut Vec<Frame>,
    frame: &mut Frame,
    delim_len: usize,
) -> Result<(), Refused> {
    let open = p.at;
    if stack.len() + 1 >= PAT_DEPTH {
        return Err(Refused {
            from: open,
            to: open + delim_len,
            why: "groups nest too deep".to_string(),
        });
    }
    p.at += delim_len;
    let idx = match pat_alloc_capture(p, open, String::new()) {
        Ok(v) => v,
        Err(Refused { from, to, why }) => {
            let wide_to: usize =
                if delim_len == 2 && from == open && to == open + 1 && open + 2 <= p.text.len() {
                    open + 2
                } else {
                    to
                };
            return Err(Refused {
                from,
                to: wide_to,
                why,
            });
        }
    };
    stack.push(frame.clone());
    *frame = pat_frame(open, p.flags, FrameKind::Capture { idx });
    Ok(())
}

pub(crate) fn pat_posix_close(
    p: &mut Parser,
    stack: &mut Vec<Frame>,
    mut frame: Frame,
    bre: bool,
) -> Result<Frame, Refused> {
    let delim_len: usize = if bre { 2 } else { 1 };
    let nested = frame.repeat_depth;
    let FrameKind::Capture { idx } = frame.kind else {
        return Err(Refused {
            from: p.at,
            to: p.at + delim_len,
            why: "an unmatched `)`".to_string(),
        });
    };
    let body = pat_frame_part(p, &mut frame)?;
    p.at += delim_len;
    let wrapped = pat_part(
        p,
        Part::Capture {
            idx,
            name: String::new(),
            body,
        },
    );
    let mut parent = stack.pop().unwrap();
    let part = pat_posix_quantified(p, bre, wrapped, nested, &mut parent.repeat_depth)?;
    pat_push_item(&mut parent, part);
    Ok(parent)
}

/// Whether `$` at `p.at` sits at end of pattern or immediately before `\)` (POSIX §9.3.8).
pub(crate) fn pat_bre_at_end(p: &Parser) -> bool {
    let next = p.at + 1;
    next >= p.text.len()
        || (next + 1 < p.text.len()
            && p.text.as_bytes()[next] == b'\\'
            && p.text.as_bytes()[next + 1] == b')')
}

pub(crate) fn pat_bre_step(
    p: &mut Parser,
    u: &Unicode,
    stack: &mut Vec<Frame>,
    frame: &mut Frame,
    pos: BrePos,
    b: u8,
) -> Result<BrePos, Refused> {
    let from = p.at;
    if b == b'\\' {
        if from + 1 < p.text.len() {
            let nb = p.text.as_bytes()[from + 1];
            if nb == b'(' {
                pat_posix_open(p, stack, frame, 2)?;
                return Ok(BrePos::Start);
            }
            if nb == b'{' {
                return Err(Refused {
                    from,
                    to: from + 2,
                    why: "a repetition bound has nothing before it to repeat".to_string(),
                });
            }
            if nb == b'}' {
                return Err(Refused {
                    from,
                    to: from + 2,
                    why: "an unmatched `\\}`".to_string(),
                });
            }
        }
        let atom = pat_posix_escape(p, u, from)?;
        let part = pat_posix_quantified(p, true, atom, 0, &mut frame.repeat_depth)?;
        pat_push_item(frame, part);
        return Ok(BrePos::Body);
    }
    if b == b'^' && matches!(pos, BrePos::Start) {
        pat_push_item(frame, pat_posix_anchor(p, true));
        return Ok(BrePos::AfterCaret);
    }
    if b == b'$' && pat_bre_at_end(p) {
        pat_push_item(frame, pat_posix_anchor(p, false));
        return Ok(BrePos::Body);
    }
    if b == b'*' && matches!(pos, BrePos::Body) {
        return Err(Refused {
            from,
            to: from + 1,
            why: "a repetition has nothing before it to repeat".to_string(),
        });
    }
    let atom = pat_posix_basic_atom(p, u, from, b)?;
    let part = pat_posix_quantified(p, true, atom, 0, &mut frame.repeat_depth)?;
    pat_push_item(frame, part);
    Ok(BrePos::Body)
}

pub(crate) fn pat_ere_step(
    p: &mut Parser,
    u: &Unicode,
    stack: &mut Vec<Frame>,
    frame: &mut Frame,
    b: u8,
) -> Result<(), Refused> {
    let from = p.at;
    if b == b'|' {
        p.at = from + 1;
        frame.alts.push(Vec::new());
        return Ok(());
    }
    if b == b'(' {
        pat_posix_open(p, stack, frame, 1)?;
        return Ok(());
    }
    if b == b'^' || b == b'$' {
        pat_push_item(frame, pat_posix_anchor(p, b == b'^'));
        return Ok(());
    }
    if b == b'*' || b == b'+' || b == b'?' {
        return Err(Refused {
            from,
            to: from + 1,
            why: "a repetition has nothing before it to repeat".to_string(),
        });
    }
    if b == b'{' {
        return Err(Refused {
            from,
            to: from + 1,
            why: "a repetition bound has nothing before it to repeat".to_string(),
        });
    }
    let atom: usize = if b == b'\\' {
        pat_posix_escape(p, u, from)?
    } else {
        pat_posix_basic_atom(p, u, from, b)?
    };
    let part = pat_posix_quantified(p, false, atom, 0, &mut frame.repeat_depth)?;
    pat_push_item(frame, part);
    Ok(())
}

pub(crate) fn pat_posix_basic_atom(
    p: &mut Parser,
    u: &Unicode,
    from: usize,
    b: u8,
) -> Result<usize, Refused> {
    if b == b'[' {
        let s = pat_posix_class(p, u)?;
        pat_symbol(p, s, from)
    } else if b == b'.' {
        pat_posix_dot(p, from)
    } else {
        pat_posix_literal(p, u, from)
    }
}

pub(crate) fn pat_posix_anchor(p: &mut Parser, is_start: bool) -> usize {
    p.at += 1;
    let anchor = if p.flags.multiline {
        p.has_multiline = true;
        if is_start {
            Part::LineStart { crlf: p.flags.crlf }
        } else {
            Part::LineEnd { crlf: p.flags.crlf }
        }
    } else if is_start {
        Part::AtStart
    } else {
        Part::AtEnd
    };
    pat_part(p, anchor)
}

pub(crate) fn pat_posix_dot(p: &mut Parser, from: usize) -> Result<usize, Refused> {
    p.at += 1;
    let s = if p.flags.dotall {
        if pat_runtime_bytes(p) {
            pat_byte_all()
        } else {
            pat_single(0, PAT_SCALARS)
        }
    } else {
        let breaks = if p.flags.crlf {
            pat_union(&pat_one('\n' as usize), &pat_one('\r' as usize))
        } else {
            pat_one('\n' as usize)
        };
        if pat_runtime_bytes(p) {
            pat_byte_complement(&breaks)
        } else {
            pat_complement(&breaks)
        }
    };
    pat_symbol(p, s, from)
}

pub(crate) fn pat_posix_literal(
    p: &mut Parser,
    u: &Unicode,
    from: usize,
) -> Result<usize, Refused> {
    let c = scalar_at(&p.text, p.at) as usize;
    p.at += scalar_len(p.text.as_bytes()[p.at]);
    pat_note_scalar(p, c);
    pat_note_nl(p, from, c);
    pat_note_cr(p, from, c);
    pat_note_nul(p, from, c);
    let s = pat_folded(p, &pat_one(c), u)?;
    pat_symbol(p, s, from)
}

/// Outside `[...]`, `\1`–`\9` are refused (no backreference engine) and a trailing `\` is refused.
/// Every other `\c` matches the literal scalar `c` (no Perl/PCRE escapes such as `\d`, `\w`, `\s`).
pub(crate) fn pat_posix_escape(p: &mut Parser, u: &Unicode, from: usize) -> Result<usize, Refused> {
    if from + 1 >= p.text.len() {
        return Err(Refused {
            from,
            to: p.text.len(),
            why: "trailing backslash".to_string(),
        });
    }
    let nb = p.text.as_bytes()[from + 1];
    if (b'1'..=b'9').contains(&nb) {
        return Err(Refused {
            from,
            to: from + 2,
            why: "backreferences are not supported in POSIX dialect".to_string(),
        });
    }
    p.at = from + 1;
    pat_posix_literal(p, u, from)
}

/// Consume at most one POSIX quantifier (`*` or `\{m,n\}` in BRE; `*`, `+`, `?`, `{m,n}` in ERE).
/// Never treats trailing `?` or `+` as lazy/possessive; a following quantifier fails in the caller.
pub(crate) fn pat_posix_quantified(
    p: &mut Parser,
    bre: bool,
    atom: usize,
    nested: usize,
    deepest: &mut usize,
) -> Result<usize, Refused> {
    let b = pat_peek(p);
    let from = p.at;
    let mut min: usize = 1;
    let mut max: usize = 1;
    let mut matched = false;
    if b == b'*' {
        min = 0;
        max = usize::MAX;
        p.at = from + 1;
        matched = true;
    } else if !bre && b == b'+' {
        max = usize::MAX;
        p.at = from + 1;
        matched = true;
    } else if !bre && b == b'?' {
        min = 0;
        p.at = from + 1;
        matched = true;
    } else if bre && b == b'\\' && from + 1 < p.text.len() && p.text.as_bytes()[from + 1] == b'{' {
        pat_posix_bounds(p, true, &mut min, &mut max)?;
        matched = true;
    } else if !bre && b == b'{' {
        pat_posix_bounds(p, false, &mut min, &mut max)?;
        matched = true;
    }
    if !matched {
        if nested > *deepest {
            *deepest = nested;
        }
        return Ok(atom);
    }
    if nested >= PAT_REPEAT_DEPTH {
        return Err(Refused {
            from,
            to: p.at,
            why: "repetitions nest too deep".to_string(),
        });
    }
    let depth = nested + 1;
    if depth > *deepest {
        *deepest = depth;
    }
    Ok(pat_part(
        p,
        Part::Repeat {
            body: atom,
            min,
            max,
            possessive: false,
            lazy: false,
        },
    ))
}

pub(crate) fn pat_posix_at_bound_end(p: &Parser, bre: bool) -> bool {
    if bre {
        p.at + 1 < p.text.len()
            && p.text.as_bytes()[p.at] == b'\\'
            && p.text.as_bytes()[p.at + 1] == b'}'
    } else {
        p.at < p.text.len() && p.text.as_bytes()[p.at] == b'}'
    }
}

pub(crate) fn pat_posix_decimal(p: &mut Parser) -> Result<usize, Refused> {
    let from = p.at;
    let mut v: usize = 0;
    while pat_peek(p) >= b'0' && pat_peek(p) <= b'9' {
        if v > 429_496_729 {
            return Err(Refused {
                from,
                to: p.at + 1,
                why: "number too big in {} quantifier".to_string(),
            });
        }
        v = v * 10 + pat_peek(p) as usize - 48;
        if v > 4_294_967_295 {
            return Err(Refused {
                from,
                to: p.at + 1,
                why: "number too big in {} quantifier".to_string(),
            });
        }
        p.at += 1;
    }
    Ok(v)
}

/// Strict POSIX `{m}`, `{m,}`, `{m,n}` (or `\{...\}` in BRE): ASCII digits only, no whitespace.
pub(crate) fn pat_posix_bounds(
    p: &mut Parser,
    bre: bool,
    min: &mut usize,
    max: &mut usize,
) -> Result<(), Refused> {
    let close_label = if bre {
        "\\}".to_string()
    } else {
        "}".to_string()
    };
    let delim_len: usize = if bre { 2 } else { 1 };
    let from = p.at;
    p.at = from + delim_len;
    let low = p.at;
    let m = pat_posix_decimal(p)?;
    if p.at == low {
        let err_to: usize = if p.at < p.text.len() { p.at + 1 } else { p.at };
        return Err(Refused {
            from,
            to: err_to,
            why: "a repetition bound needs a number".to_string(),
        });
    }
    if pat_posix_at_bound_end(p, bre) {
        *min = m;
        *max = m;
        p.at += delim_len;
    } else if pat_peek(p) == b',' {
        p.at += 1;
        *min = m;
        *max = usize::MAX;
        if !pat_posix_at_bound_end(p, bre) {
            let hi_start = p.at;
            *max = pat_posix_decimal(p)?;
            if p.at == hi_start {
                return Err(Refused {
                    from,
                    to: p.at,
                    why: "a repetition bound needs a number".to_string(),
                });
            }
            if !pat_posix_at_bound_end(p, bre) {
                return Err(Refused {
                    from,
                    to: p.at,
                    why: format!("a repetition bound needs `{close_label}`"),
                });
            }
        }
        p.at += delim_len;
        if *max < *min {
            return Err(Refused {
                from,
                to: p.at,
                why: "a repetition bound ends before it starts".to_string(),
            });
        }
        if !matches!(p.budget, BudgetMode::Runtime)
            && *max != usize::MAX
            && *max - *min > PAT_UNROLL
        {
            return Err(Refused {
                from,
                to: p.at,
                why: format!("a repetition is unrolled and may span at most {PAT_UNROLL}"),
            });
        }
    } else {
        return Err(Refused {
            from,
            to: p.at,
            why: format!("a repetition bound needs `{close_label}`"),
        });
    }
    if !matches!(p.budget, BudgetMode::Runtime) && *min > PAT_UNROLL {
        return Err(Refused {
            from,
            to: p.at,
            why: format!("a repetition is unrolled and may span at most {PAT_UNROLL}"),
        });
    }
    Ok(())
}

pub(crate) fn pat_posix_find_bracket_end(text: &str, from: usize, kind: u8) -> Option<usize> {
    let mut i = from;
    while i + 1 < text.len() {
        if text.as_bytes()[i] == kind && text.as_bytes()[i + 1] == b']' {
            return Some(i);
        }
        i += 1;
    }
    None
}

pub(crate) fn pat_posix_class_item(p: &mut Parser, u: &Unicode) -> Result<ClassItem, Refused> {
    let at = p.at;
    let b = p.text.as_bytes()[at];
    if b == b'[' && at + 1 < p.text.len() {
        let kind = p.text.as_bytes()[at + 1];
        if kind == b'.' || kind == b'=' {
            let to: usize = match pat_posix_find_bracket_end(&p.text, at + 2, kind) {
                Some(close) => close + 2,
                None => p.text.len(),
            };
            let why = if kind == b'.' {
                "collating symbols are not supported".to_string()
            } else {
                "equivalence classes are not supported".to_string()
            };
            return Err(Refused { from: at, to, why });
        }
        if kind == b':' {
            let Some(close) = pat_posix_find_bracket_end(&p.text, at + 2, b':') else {
                return Err(Refused {
                    from: at,
                    to: p.text.len(),
                    why: "an unclosed POSIX character class".to_string(),
                });
            };
            if at + 2 < close && p.text.as_bytes()[at + 2] == b'^' {
                return Err(Refused {
                    from: at,
                    to: close + 2,
                    why: "negated POSIX character classes `[:^...:]` are not supported".to_string(),
                });
            }
            let Some(set) = pat_try_posix(p, u)? else {
                return Err(Refused {
                    from: at,
                    to: close + 2,
                    why: "unknown POSIX character class".to_string(),
                });
            };
            return Ok(ClassItem {
                set,
                is_scalar: false,
            });
        }
    }
    let c = scalar_at(&p.text, at) as usize;
    p.at = at + scalar_len(b);
    if pat_runtime_bytes(p) && c >= 128 {
        return Err(Refused {
            from: at,
            to: p.at,
            why: "Unicode scalar is not allowed in byte class".to_string(),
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

/// POSIX.1-2017 §9.3.5 bracket expression: `\` is literal, `]` is literal when first after `[` or
/// `[^`, `-` is literal when first or immediately before closing `]`, no nested `[...]` and no set
/// operators (`&&`, `--`, `~~`). Reuses `pat_try_posix` for `[:class:]` (honoring `ucp`).
pub(crate) fn pat_posix_class(p: &mut Parser, u: &Unicode) -> Result<Set, Refused> {
    let open = p.at;
    p.at = open + 1;
    let negated = pat_peek(p) == b'^';
    if negated {
        p.at += 1;
    }
    let prev_neg = p.in_neg_class;
    let prev_nl: Option<usize> = p.literal_newline_at;
    let prev_cr: Option<usize> = p.literal_cr_at;
    let prev_nul: Option<usize> = p.literal_nul_at;
    p.in_neg_class = prev_neg || negated;
    let mut cur = pat_acc_new();
    let mut first = true;
    loop {
        let b = pat_peek(p);
        if b == PAT_END {
            p.in_neg_class = prev_neg;
            return Err(Refused {
                from: open,
                to: p.at,
                why: "an unclosed character class".to_string(),
            });
        }
        if b == b']' && !first {
            break;
        }
        let head = pat_posix_class_item(p, u)?;
        first = false;
        let dash = p.at;
        if pat_peek(p) == b'-' && dash + 1 < p.text.len() && p.text.as_bytes()[dash + 1] != b']' {
            if !head.is_scalar {
                return Err(Refused {
                    from: dash,
                    to: dash + 1,
                    why: "a class range needs one scalar on each side, in order".to_string(),
                });
            }
            p.at = dash + 1;
            let tail = pat_posix_class_item(p, u)?;
            if !tail.is_scalar {
                return Err(Refused {
                    from: dash,
                    to: p.at,
                    why: "a class range needs one scalar on each side, in order".to_string(),
                });
            }
            let lo_sc = head.set.ranges[0].lo;
            let hi_sc = tail.set.ranges[0].lo;
            if hi_sc < lo_sc {
                return Err(Refused {
                    from: dash,
                    to: p.at,
                    why: "a class range needs one scalar on each side, in order".to_string(),
                });
            }
            if !p.in_neg_class {
                if lo_sc <= 10 && 10 <= hi_sc {
                    pat_note_nl(p, dash, 10);
                }
                if lo_sc <= 13 && 13 <= hi_sc {
                    pat_note_cr(p, dash, 13);
                }
            }
            let range_set = if pat_runtime_bytes(p) {
                pat_byte_range(lo_sc as u8, hi_sc as u8)
            } else {
                pat_single(lo_sc, hi_sc + 1)
            };
            pat_push_set(&mut cur, pat_folded(p, &range_set, u)?);
        } else if head.is_scalar {
            pat_push_set(&mut cur, pat_folded(p, &head.set, u)?);
        } else {
            pat_push_set(&mut cur, head.set);
        }
    }
    p.in_neg_class = prev_neg;
    p.at += 1;
    let res = pat_acc_finish(cur);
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
    let only_nul =
        final_set.ranges.len() == 1 && final_set.ranges[0].lo == 0 && final_set.ranges[0].hi == 1;
    if !only_nul {
        p.literal_nul_at = prev_nul;
    }
    Ok(final_set)
}
