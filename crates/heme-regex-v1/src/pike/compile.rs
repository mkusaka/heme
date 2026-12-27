//! Thompson bytecode lowering (`PikeBuild`, UTF-8 and raw-byte set lowering, capture-name
//! helpers, `pike_compile_raw_prog`, and `pike_compile_prog_with_cap`) for `pkg/regex/pike.blood`.
use crate::*;

/// Mutable builder accumulator for backwards Thompson lowering into `PikeOp`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PikeBuild {
    pub(crate) ops: Vec<PikeOp>,
    pub(crate) byte_sets: Vec<ByteMask256>,
    pub(crate) raw_not_sets: Vec<Set>,
    pub(crate) max_ops: usize,
    pub(crate) over: bool,
    pub(crate) raw_ill: bool,
    pub(crate) strict_not: bool,
}

pub(crate) fn pike_add(b: &mut PikeBuild, op: PikeOp) -> u32 {
    let id = b.ops.len();
    if id >= b.max_ops {
        b.over = true;
        0
    } else {
        b.ops.push(op);
        id as u32
    }
}

pub(crate) fn pike_intern_byte_set(b: &mut PikeBuild, m: ByteMask256) -> u32 {
    for i in 0..b.byte_sets.len() {
        let e = b.byte_sets[i];
        if e.w0 == m.w0 && e.w1 == m.w1 && e.w2 == m.w2 && e.w3 == m.w3 {
            return i as u32;
        }
    }
    let id = b.byte_sets.len();
    b.byte_sets.push(m);
    id as u32
}

pub(crate) fn pike_emit_byte_range(b: &mut PikeBuild, lo: u8, hi_incl: u8, to: u32) -> u32 {
    let mut m = byte_mask256_empty();
    byte_mask256_set_range(&mut m, lo, hi_incl);
    let sid = pike_intern_byte_set(b, m);
    pike_add(b, PikeOp::ByteSym { set_id: sid, to })
}

pub(crate) fn pike_chain_alts(b: &mut PikeBuild, arms: &[u32], to: u32) -> u32 {
    let n = arms.len();
    if n == 0 {
        let sid = pike_intern_byte_set(b, byte_mask256_empty());
        return pike_add(b, PikeOp::ByteSym { set_id: sid, to });
    }
    let mut p = arms[n - 1];
    for k in 0..n - 1 {
        p = pike_add(
            b,
            PikeOp::Fork {
                first: arms[n - 2 - k],
                second: p,
            },
        );
    }
    p
}

/// Lower fixed-width UTF-8 scalar range `lo..=hi` (`total_w` in `2..=4`, `rem` bytes remaining)
/// back-to-front into a compact shared-suffix DAG of `PikeOp.ByteSym` instructions.
pub(crate) fn pike_lower_utf8_fixed(
    b: &mut PikeBuild,
    rem: usize,
    total_w: usize,
    lo: usize,
    hi: usize,
    to: u32,
) -> u32 {
    if b.over {
        return to;
    }
    if rem == 1 {
        let tag: u8 = if total_w == 2 {
            0xC0
        } else if total_w == 3 {
            0xE0
        } else {
            0xF0
        };
        return pike_emit_byte_range(b, tag | lo as u8, tag | hi as u8, to);
    }
    let mut arms: Vec<u32> = Vec::new();
    let mut cur_lo = lo;
    let mut cur_hi = hi;
    let mut tail_arm: Option<u32> = None;
    if (cur_lo & 63) != 0 {
        let hi1: usize = if (cur_lo | 63) < cur_hi {
            cur_lo | 63
        } else {
            cur_hi
        };
        let sub_to =
            pike_emit_byte_range(b, 0x80 | (cur_lo & 63) as u8, 0x80 | (hi1 & 63) as u8, to);
        arms.push(pike_lower_utf8_fixed(
            b,
            rem - 1,
            total_w,
            cur_lo >> 6,
            cur_lo >> 6,
            sub_to,
        ));
        cur_lo = hi1 + 1;
    }
    if cur_lo <= cur_hi && (cur_hi & 63) != 63 {
        let base_hi = cur_hi & (!63);
        let lo2: usize = if base_hi > cur_lo { base_hi } else { cur_lo };
        let sub_to =
            pike_emit_byte_range(b, 0x80 | (lo2 & 63) as u8, 0x80 | (cur_hi & 63) as u8, to);
        tail_arm = Some(pike_lower_utf8_fixed(
            b,
            rem - 1,
            total_w,
            cur_hi >> 6,
            cur_hi >> 6,
            sub_to,
        ));
        if lo2 == 0 {
            cur_lo = 1;
            cur_hi = 0;
        } else {
            cur_hi = lo2 - 1;
        }
    }
    if cur_lo <= cur_hi {
        let mid_to = pike_emit_byte_range(b, 0x80, 0xBF, to);
        arms.push(pike_lower_utf8_fixed(
            b,
            rem - 1,
            total_w,
            cur_lo >> 6,
            cur_hi >> 6,
            mid_to,
        ));
    }
    if let Some(ta) = tail_arm {
        arms.push(ta);
    }
    pike_chain_alts(b, &arms, to)
}

pub(crate) fn pike_push_utf8_span(
    b: &mut PikeBuild,
    arms: &mut Vec<u32>,
    lo: usize,
    hi_excl: usize,
    to: u32,
) {
    if lo >= hi_excl {
        return;
    }
    if lo < 2048 {
        let end2: usize = if hi_excl < 2048 { hi_excl } else { 2048 };
        arms.push(pike_lower_utf8_fixed(b, 2, 2, lo, end2 - 1, to));
    }
    let lo3: usize = if lo > 2048 { lo } else { 2048 };
    let hi3: usize = if hi_excl < 65536 { hi_excl } else { 65536 };
    if lo3 < hi3 {
        if lo3 < 55296 {
            let pre_hi: usize = if hi3 < 55296 { hi3 } else { 55296 };
            if lo3 < pre_hi {
                arms.push(pike_lower_utf8_fixed(b, 3, 3, lo3, pre_hi - 1, to));
            }
        }
        if hi3 > 57344 {
            let post_lo: usize = if lo3 > 57344 { lo3 } else { 57344 };
            if post_lo < hi3 {
                arms.push(pike_lower_utf8_fixed(b, 3, 3, post_lo, hi3 - 1, to));
            }
        }
    }
    if hi_excl > 65536 {
        let lo4: usize = if lo > 65536 { lo } else { 65536 };
        let hi4: usize = if hi_excl < PAT_SCALARS {
            hi_excl
        } else {
            PAT_SCALARS
        };
        if lo4 < hi4 {
            arms.push(pike_lower_utf8_fixed(b, 4, 4, lo4, hi4 - 1, to));
        }
    }
}

/// Split the one-byte members from the scalars that require UTF-8 lowering.
pub(crate) fn pike_byte_mask(s: &Set) -> (ByteMask256, bool) {
    let mut one_b = byte_mask256_empty();
    let mut wide = false;
    for i in 0..s.ranges.len() {
        let r = s.ranges[i];
        if r.hi > 128 && r.lo < PAT_SCALARS {
            wide = true;
        }
        if r.lo < 128 {
            let ahi: usize = if r.hi < 128 { r.hi } else { 128 };
            if r.lo < ahi {
                byte_mask256_set_range(&mut one_b, r.lo as u8, (ahi - 1) as u8);
            }
        }
        if r.hi > PAT_RAW_BASE {
            let rlo: usize = if r.lo > PAT_RAW_BASE {
                r.lo
            } else {
                PAT_RAW_BASE
            };
            let rhi: usize = if r.hi < PAT_RAW_END {
                r.hi
            } else {
                PAT_RAW_END
            };
            if rlo < rhi {
                byte_mask256_set_range(
                    &mut one_b,
                    (rlo - PAT_RAW_BASE + 128) as u8,
                    (rhi - PAT_RAW_BASE + 127) as u8,
                );
            }
        }
    }
    (one_b, wide)
}

/// Lower one `Set` (combining ASCII, multi-byte UTF-8 scalars, and raw high bytes) to `PikeOp.ByteSym`.
pub(crate) fn pike_lower_raw_sym(b: &mut PikeBuild, s: &Set, to: u32) -> u32 {
    let mut arms: Vec<u32> = Vec::new();
    let (one_b, wide) = pike_byte_mask(s);
    if (one_b.w0 | one_b.w1 | one_b.w2 | one_b.w3) != 0 {
        let sid = pike_intern_byte_set(b, one_b);
        arms.push(pike_add(b, PikeOp::ByteSym { set_id: sid, to }));
    }
    if !wide {
        return pike_chain_alts(b, &arms, to);
    }
    if b.raw_ill {
        let mut ill_b = byte_mask256_empty();
        for i in 0..s.ranges.len() {
            let r = s.ranges[i];
            if r.hi > 0xdc80 && r.lo <= 0xdcff {
                let ilo: usize = if r.lo > 0xdc80 { r.lo } else { 0xdc80 };
                let ihi: usize = if r.hi <= 0xdcff { r.hi } else { 0xdd00 };
                if ilo < ihi {
                    byte_mask256_set_range(&mut ill_b, (ilo - 0xdc00) as u8, (ihi - 0xdc01) as u8);
                }
            }
        }
        if (ill_b.w2 | ill_b.w3) != 0 {
            let sid = pike_intern_byte_set(b, ill_b);
            arms.push(pike_add(b, PikeOp::IllByteSym { set_id: sid, to }));
        }
    }
    for i in 0..s.ranges.len() {
        let r = s.ranges[i];
        if r.hi > 128 && r.lo < PAT_SCALARS {
            let u_lo: usize = if r.lo > 128 { r.lo } else { 128 };
            let u_hi: usize = if r.hi < PAT_SCALARS {
                r.hi
            } else {
                PAT_SCALARS
            };
            pike_push_utf8_span(b, &mut arms, u_lo, u_hi, to);
        }
    }
    pike_chain_alts(b, &arms, to)
}

pub(crate) fn pike_lower_raw(
    b: &mut PikeBuild,
    parts: &[Part],
    sets: &[Set],
    id: usize,
    to: u32,
) -> u32 {
    if b.over {
        return to;
    }
    match &parts[id] {
        Part::StartSearch
        | Part::EndTextOptNl { .. }
        | Part::Atomic { .. }
        | Part::Look { .. }
        | Part::Backref { .. }
        | Part::ResetStart
        | Part::Grapheme => {
            b.over = true;
            to
        }
        Part::Nothing => to,
        Part::Sym { set } => pike_lower_raw_sym(b, &sets[*set], to),
        Part::AtStart => pike_add(
            b,
            PikeOp::Assert {
                kind: AssertKind::StartText,
                to,
            },
        ),
        Part::AtEnd => pike_add(
            b,
            PikeOp::Assert {
                kind: AssertKind::EndText,
                to,
            },
        ),
        Part::LineStart { crlf } => pike_add(
            b,
            PikeOp::Assert {
                kind: AssertKind::StartLine { crlf: *crlf },
                to,
            },
        ),
        Part::LineEnd { crlf } => pike_add(
            b,
            PikeOp::Assert {
                kind: AssertKind::EndLine { crlf: *crlf },
                to,
            },
        ),
        Part::Not { set, unicode } => {
            let s = &sets[*set];
            let nid = b.raw_not_sets.len() as u32;
            b.raw_not_sets.push(Set {
                ranges: s.ranges.clone(),
            });
            let reject_ill = b.strict_not && *unicode && !s.ranges.is_empty();
            pike_add(
                b,
                PikeOp::RawNot {
                    set_id: nid,
                    reject_ill,
                    to,
                },
            )
        }
        Part::WordBound { set, kind } => {
            let s = &sets[*set];
            let uni = !s.ranges.is_empty() && s.ranges[s.ranges.len() - 1].hi > 128;
            // `\b{start-half}` and `\b{end-half}` are the one-sided relations `PrevNotWord` and
            // `NextNotWord` already model (start and end of input count as non-word).
            if matches!(*kind, WordBoundKind::StartHalf) {
                return pike_add(b, PikeOp::RawPrevNotWord { unicode: uni, to });
            }
            if matches!(*kind, WordBoundKind::EndHalf) {
                return pike_add(b, PikeOp::RawNextNotWord { unicode: uni, to });
            }
            pike_add(
                b,
                PikeOp::RawWordBound {
                    unicode: uni,
                    kind: *kind,
                    to,
                },
            )
        }
        Part::Capture { idx, body, .. } => {
            let close_slot = (*idx * 2 + 1) as u16;
            let open_slot = (*idx * 2) as u16;
            let after = pike_add(
                b,
                PikeOp::Save {
                    slot: close_slot,
                    to,
                },
            );
            let inner = pike_lower_raw(b, parts, sets, *body, after);
            pike_add(
                b,
                PikeOp::Save {
                    slot: open_slot,
                    to: inner,
                },
            )
        }
        Part::Series { kids } => {
            let mut p = to;
            for k in 0..kids.len() {
                p = pike_lower_raw(b, parts, sets, kids[kids.len() - 1 - k], p);
            }
            p
        }
        Part::Choice { kids } => {
            if kids.is_empty() {
                return to;
            }
            let mut p = pike_lower_raw(b, parts, sets, kids[kids.len() - 1], to);
            for k in 0..kids.len() - 1 {
                let first = pike_lower_raw(b, parts, sets, kids[kids.len() - 2 - k], to);
                p = pike_add(b, PikeOp::Fork { first, second: p });
            }
            p
        }
        Part::Repeat {
            body,
            min,
            max,
            possessive: is_pos,
            lazy,
        } => {
            if *max == 0 {
                return to;
            }
            let mut exit = to;
            if *is_pos && let Part::Sym { set } = &parts[*body] {
                let nid = b.raw_not_sets.len() as u32;
                b.raw_not_sets.push(Set {
                    ranges: sets[*set].ranges.clone(),
                });
                exit = pike_add(
                    b,
                    PikeOp::RawNot {
                        set_id: nid,
                        reject_ill: false,
                        to,
                    },
                );
            }
            if *max == usize::MAX {
                let head = pike_add(
                    b,
                    PikeOp::Loop {
                        first: exit,
                        second: exit,
                        exit,
                    },
                );
                let inner = pike_lower_raw(b, parts, sets, *body, head);
                if !b.over && (head as usize) < b.ops.len() {
                    let op = if *lazy {
                        PikeOp::Loop {
                            first: exit,
                            second: inner,
                            exit,
                        }
                    } else {
                        PikeOp::Loop {
                            first: inner,
                            second: exit,
                            exit,
                        }
                    };
                    b.ops[head as usize] = op;
                }
                // Share the last required copy with the loop, as in pike_lower.
                let mut q = if *min == 0 { head } else { inner };
                for _k in 1..*min {
                    q = pike_lower_raw(b, parts, sets, *body, q);
                }
                q
            } else {
                let mut p = to;
                for _k in 0..*max - *min {
                    let step = pike_lower_raw(b, parts, sets, *body, p);
                    let op = if *lazy {
                        PikeOp::Fork {
                            first: exit,
                            second: step,
                        }
                    } else {
                        PikeOp::Fork {
                            first: step,
                            second: exit,
                        }
                    };
                    p = pike_add(b, op);
                }
                let mut q = p;
                for _k in 0..*min {
                    q = pike_lower_raw(b, parts, sets, *body, q);
                }
                q
            }
        }
    }
}

/// Compile literal bytes or a large scalar alphabet into a byte-stepping `PikeProg`.
pub(crate) fn pike_compile_raw_prog(
    parsed: &Parsed,
    wrap_word: bool,
    wrap_unicode: bool,
    raw_inner: InnerSkip,
    teddy_opt: Option<Teddy>,
    teddy_full: bool,
    max_ops: usize,
) -> Result<PikeProg, Refused> {
    if parsed.raw_bytes
        && !wrap_word
        && let Some(prog) = counted_program(parsed, &Vec::new())
    {
        return Ok(prog);
    }
    let mut b = PikeBuild {
        ops: Vec::new(),
        byte_sets: Vec::new(),
        raw_not_sets: Vec::new(),
        max_ops,
        over: false,
        raw_ill: parsed.raw_ill,
        strict_not: pat_strict_not(parsed),
    };
    let fin = pike_add(&mut b, PikeOp::Match);
    let after_end: u32 = if wrap_word {
        pike_add(
            &mut b,
            PikeOp::RawNextNotWord {
                unicode: wrap_unicode,
                to: fin,
            },
        )
    } else {
        fin
    };
    let body = pike_lower_raw(&mut b, &parsed.parts, &parsed.sets, parsed.root, after_end);
    let start: u32 = if wrap_word {
        pike_add(
            &mut b,
            PikeOp::RawPrevNotWord {
                unicode: wrap_unicode,
                to: body,
            },
        )
    } else {
        body
    };
    if b.over {
        return Err(Refused {
            from: 0,
            to: parsed.text_len,
            why: format!("the pattern exceeds the {max_ops} Pike instruction budget"),
        });
    }
    let has_names = pike_has_names(&parsed.capture_names);
    let lex = if !parsed.anchored {
        extract_lead(parsed, wrap_word)
    } else {
        LeadExtract {
            lead: LeadSkip::None,
            lit: String::new(),
        }
    };
    let skip = if !parsed.anchored {
        extract_ast_skip(parsed)
    } else {
        SkipKind::None
    };
    let inner = if !parsed.anchored && prefer_inner(lex.lead, raw_inner) {
        raw_inner
    } else {
        InnerSkip::None
    };
    let min_b = pf_bounds_mode(&parsed.parts, &parsed.sets, parsed.root, 0, parsed.raw_ill).min;
    Ok(PikeProg {
        ops: b.ops,
        byte_sets: b.byte_sets,
        raw_not_sets: b.raw_not_sets,
        raw_bytes: true,
        byte_mode: parsed.raw_bytes || parsed.byte_mode,
        min_bytes: min_b,
        start,
        eof_cls: 0,
        all_mask: 0,
        anchored: parsed.anchored,
        captures: parsed.captures,
        names: pike_clone_names(&parsed.capture_names),
        has_names,
        lead: lex.lead,
        lead_lit: lex.lit,
        skip,
        inner,
        teddy: teddy_opt,
        teddy_full,
        raw_ill: parsed.raw_ill,
        run: None,
        longest: false,
        accel_pc: 0xffff_ffff,
        accel_kind: 0,
        accel_len: 0,
        accel_sole_line: false,
        accel_lit: [0; 16],
    })
}

pub(crate) fn pike_has_names(names: &[String]) -> bool {
    for i in 0..names.len() {
        if !names[i].is_empty() {
            return true;
        }
    }
    false
}

pub(crate) fn pike_clone_names(names: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(names.len());
    for i in 0..names.len() {
        out.push(names[i].clone());
    }
    out
}

/// 1-based capture group index matching `name`, or `None` if absent or empty.
pub(crate) fn pike_name_index(names: &[String], name: &str) -> Option<usize> {
    if name.is_empty() {
        return None;
    }
    for i in 0..names.len() {
        if names[i] == name {
            return Some(i + 1);
        }
    }
    None
}

/// Lower `Part` node `id` back-to-front with continuation `to`. The parser bounds both
/// group nesting and repeat nesting before recursive tree walks.
pub(crate) fn pike_lower(
    b: &mut PikeBuild,
    parts: &[Part],
    sets: &[Set],
    id: usize,
    masks: &[usize],
    all: usize,
    to: u32,
) -> u32 {
    if b.over {
        return to;
    }
    match &parts[id] {
        Part::StartSearch
        | Part::EndTextOptNl { .. }
        | Part::Atomic { .. }
        | Part::Look { .. }
        | Part::Backref { .. }
        | Part::ResetStart
        | Part::Grapheme => {
            b.over = true;
            to
        }
        Part::Nothing => to,
        Part::Sym { set } => pike_add(
            b,
            PikeOp::Sym {
                mask: masks[*set],
                to,
            },
        ),
        Part::AtStart => pike_add(
            b,
            PikeOp::Assert {
                kind: AssertKind::StartText,
                to,
            },
        ),
        Part::AtEnd => pike_add(
            b,
            PikeOp::Assert {
                kind: AssertKind::EndText,
                to,
            },
        ),
        Part::LineStart { crlf } => pike_add(
            b,
            PikeOp::Assert {
                kind: AssertKind::StartLine { crlf: *crlf },
                to,
            },
        ),
        Part::LineEnd { crlf } => pike_add(
            b,
            PikeOp::Assert {
                kind: AssertKind::EndLine { crlf: *crlf },
                to,
            },
        ),
        // Intentional: Unicode-mode `(?!X)` rejects ill-formed UTF-8 (see `pat_strict_not`).
        Part::Not { set, unicode } => {
            let m = masks[*set] ^ all;
            pike_add(
                b,
                PikeOp::Ahead {
                    mask: m,
                    inv: !(b.strict_not && *unicode) || m == all,
                    to,
                },
            )
        }
        Part::WordBound { set, kind } => {
            // `PrevNotWord` / `NextNotWord` are the Unicode halves: they refuse a stray ill-formed
            // byte on that side. Under `(?-u)` a raw byte is simply a non-word byte, so the plain
            // class relation `WordBound` is the right one there (`rg` matches `1..4` in
            // `b"\xfffoo\xff"`).
            let s = &sets[*set];
            let uni = !s.ranges.is_empty() && s.ranges[s.ranges.len() - 1].hi > 128;
            if matches!(*kind, WordBoundKind::StartHalf) && uni {
                pike_add(
                    b,
                    PikeOp::PrevNotWord {
                        mask: masks[*set],
                        inv: false,
                        to,
                    },
                )
            } else if matches!(*kind, WordBoundKind::EndHalf) && uni {
                pike_add(
                    b,
                    PikeOp::NextNotWord {
                        mask: masks[*set],
                        inv: false,
                        to,
                    },
                )
            } else {
                pike_add(
                    b,
                    PikeOp::WordBound {
                        mask: masks[*set],
                        kind: *kind,
                        unicode: uni,
                        to,
                    },
                )
            }
        }
        Part::Capture { idx, body, .. } => {
            let close_slot = (*idx * 2 + 1) as u16;
            let open_slot = (*idx * 2) as u16;
            let after = pike_add(
                b,
                PikeOp::Save {
                    slot: close_slot,
                    to,
                },
            );
            let inner = pike_lower(b, parts, sets, *body, masks, all, after);
            pike_add(
                b,
                PikeOp::Save {
                    slot: open_slot,
                    to: inner,
                },
            )
        }
        Part::Series { kids } => {
            let mut p = to;
            for k in 0..kids.len() {
                p = pike_lower(b, parts, sets, kids[kids.len() - 1 - k], masks, all, p);
            }
            p
        }
        Part::Choice { kids } => {
            if kids.is_empty() {
                return to;
            }
            let mut p = pike_lower(b, parts, sets, kids[kids.len() - 1], masks, all, to);
            for k in 0..kids.len() - 1 {
                let first = pike_lower(b, parts, sets, kids[kids.len() - 2 - k], masks, all, to);
                p = pike_add(b, PikeOp::Fork { first, second: p });
            }
            p
        }
        Part::Repeat {
            body,
            min,
            max,
            possessive: is_pos,
            lazy,
        } => {
            if *max == 0 {
                return to;
            }
            let mut pm: usize = 0;
            if *is_pos && let Part::Sym { set } = &parts[*body] {
                pm = masks[*set];
            }
            let exit: u32 = if pm != 0 {
                pike_add(
                    b,
                    PikeOp::Ahead {
                        mask: pm ^ all,
                        inv: true,
                        to,
                    },
                )
            } else {
                to
            };
            if *max == usize::MAX {
                let head = pike_add(
                    b,
                    PikeOp::Loop {
                        first: exit,
                        second: exit,
                        exit,
                    },
                );
                let inner = pike_lower(b, parts, sets, *body, masks, all, head);
                if !b.over && (head as usize) < b.ops.len() {
                    let op = if *lazy {
                        PikeOp::Loop {
                            first: exit,
                            second: inner,
                            exit,
                        }
                    } else {
                        PikeOp::Loop {
                            first: inner,
                            second: exit,
                            exit,
                        }
                    };
                    b.ops[head as usize] = op;
                }
                // The last required copy IS the loop body. A separate copy would let a
                // nullable body run fresh Save instructions at the same byte and overwrite
                // the last consuming capture: (a*)+ on "aa" must capture "aa".
                let mut q = if *min == 0 { head } else { inner };
                for _k in 1..*min {
                    q = pike_lower(b, parts, sets, *body, masks, all, q);
                }
                q
            } else {
                let mut p = to;
                for _k in 0..*max - *min {
                    let step = pike_lower(b, parts, sets, *body, masks, all, p);
                    let op = if *lazy {
                        PikeOp::Fork {
                            first: exit,
                            second: step,
                        }
                    } else {
                        PikeOp::Fork {
                            first: step,
                            second: exit,
                        }
                    };
                    p = pike_add(b, op);
                }
                let mut q = p;
                for _k in 0..*min {
                    q = pike_lower(b, parts, sets, *body, masks, all, q);
                }
                q
            }
        }
    }
}

/// Compile `parsed` into a `PikeProg` reusing an already-computed alphabet partition.
pub(crate) fn pike_compile_prog_with_cap(
    parsed: &Parsed,
    masks: &[usize],
    count: usize,
    word_mask: usize,
    wrap_word: bool,
    wrap_uni: bool,
    raw_inner: InnerSkip,
    teddy_opt: Option<Teddy>,
    teddy_full: bool,
    max_ops: usize,
) -> Result<PikeProg, Refused> {
    let all: usize = if count + 1 >= 64 {
        usize::MAX
    } else {
        (1 << (count + 1)) - 1
    };
    let mut b = PikeBuild {
        ops: Vec::new(),
        byte_sets: Vec::new(),
        raw_not_sets: Vec::new(),
        max_ops,
        over: false,
        strict_not: pat_strict_not(parsed),
        raw_ill: false,
    };
    let fin = pike_add(&mut b, PikeOp::Match);
    let after_end: u32 = if wrap_word {
        pike_add(
            &mut b,
            PikeOp::NextNotWord {
                mask: word_mask,
                inv: !wrap_uni,
                to: fin,
            },
        )
    } else {
        fin
    };
    let body = pike_lower(
        &mut b,
        &parsed.parts,
        &parsed.sets,
        parsed.root,
        masks,
        all,
        after_end,
    );
    let start: u32 = if wrap_word {
        pike_add(
            &mut b,
            PikeOp::PrevNotWord {
                mask: word_mask,
                inv: !wrap_uni,
                to: body,
            },
        )
    } else {
        body
    };
    if b.over {
        return Err(Refused {
            from: 0,
            to: parsed.text_len,
            why: format!("the pattern exceeds the {max_ops} Pike instruction budget"),
        });
    }
    let has_names = pike_has_names(&parsed.capture_names);
    let lex = if !parsed.anchored {
        extract_lead(parsed, wrap_word)
    } else {
        LeadExtract {
            lead: LeadSkip::None,
            lit: String::new(),
        }
    };
    let skip = if !parsed.anchored {
        extract_ast_skip(parsed)
    } else {
        SkipKind::None
    };
    let inner = if !parsed.anchored && prefer_inner(lex.lead, raw_inner) {
        raw_inner
    } else {
        InnerSkip::None
    };
    let min_b = pf_bounds_mode(&parsed.parts, &parsed.sets, parsed.root, 0, parsed.raw_ill).min;
    Ok(PikeProg {
        ops: b.ops,
        byte_sets: b.byte_sets,
        raw_not_sets: b.raw_not_sets,
        raw_bytes: false,
        byte_mode: parsed.byte_mode,
        min_bytes: min_b,
        start,
        eof_cls: count,
        all_mask: all,
        anchored: parsed.anchored,
        captures: parsed.captures,
        names: pike_clone_names(&parsed.capture_names),
        has_names,
        lead: lex.lead,
        lead_lit: lex.lit,
        skip,
        inner,
        teddy: teddy_opt,
        teddy_full,
        run: None,
        longest: false,
        raw_ill: false,
        accel_pc: 0xffff_ffff,
        accel_kind: 0,
        accel_len: 0,
        accel_sole_line: false,
        accel_lit: [0; 16],
    })
}
