//! PCRE bytecode compiler (`PcreCompiler`, `PendingSub`, instruction/literal emission,
//! AST lowering, sorted Unicode case folds, and `pcre_compile_ast`) for `pkg/regex/pcre.blood`.
use crate::*;

/// Convert a deduplicated `Set` into a fast ASCII-bitmask + sorted-wide-ranges `PcreSet`.
pub(crate) fn pcre_build_set(s: &Set) -> PcreSet {
    let ascii = set_to_mask(s);
    let mut wide: Vec<Chars> = Vec::new();
    for i in 0..s.ranges.len() {
        let r = s.ranges[i];
        if r.hi > 128 {
            let wlo: usize = if r.lo > 128 { r.lo } else { 128 };
            wide.push(Chars { lo: wlo, hi: r.hi });
        }
    }
    PcreSet {
        ascii_lo: ascii.lo,
        ascii_hi: ascii.hi,
        wide,
    }
}

/// Deferred lookaround sub-program queued for lowering after the main program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PendingSub {
    pub(crate) sub_idx: u16,
    pub(crate) kind: PcreLookKind,
    pub(crate) body: usize,
}

/// Bytecode compiler accumulator.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PcreCompiler {
    pub(crate) ops: Vec<PcreOp>,
    pub(crate) lit_pool: Vec<u8>,
    pub(crate) keep_cap: Vec<bool>,
    pub(crate) subs: Vec<PcreSub>,
    pub(crate) pending: Vec<PendingSub>,
    pub(crate) loop_slots: usize,
    pub(crate) atom_slots: usize,
    pub(crate) text_len: usize,
}

pub(crate) fn pcre_emit(cc: &mut PcreCompiler, op: PcreOp) -> Result<u32, Refused> {
    let idx = cc.ops.len();
    if idx >= PCRE_MAX_OPS {
        return Err(Refused {
            from: 0,
            to: cc.text_len,
            why: "pattern exceeds the 32768 instruction budget".to_string(),
        });
    }
    cc.ops.push(op);
    Ok(idx as u32)
}

pub(crate) fn pcre_add_lit(cc: &mut PcreCompiler, bytes: &[u8]) -> Result<(u32, u16), Refused> {
    let off = cc.lit_pool.len();
    if bytes.len() > 65535 || off + bytes.len() > 1_048_576 {
        return Err(Refused {
            from: 0,
            to: cc.text_len,
            why: "pattern literal pool exceeds budget".to_string(),
        });
    }
    for i in 0..bytes.len() {
        cc.lit_pool.push(bytes[i]);
    }
    Ok((off as u32, bytes.len() as u16))
}

/// Lower `node_id` forward into `cc.ops`, applying sound auto-possessification via `follow`.
pub(crate) fn pcre_lower(
    cc: &mut PcreCompiler,
    p: &mut Parser,
    u: &Unicode,
    ast: &PcreAst,
    node_id: usize,
    follow: FollowInfo,
    depth: usize,
) -> Result<(), Refused> {
    if depth >= PCRE_MAX_AST_DEPTH {
        return Err(Refused {
            from: 0,
            to: cc.text_len,
            why: "pattern nests too deeply".to_string(),
        });
    }
    match &ast.nodes[node_id] {
        Part::Nothing => Ok(()),
        Part::Sym { set } => {
            match literal_scalar(&p.sets[*set]) {
                Some(c) => {
                    if c < 128 {
                        let _ = pcre_emit(cc, PcreOp::Byte { b: c as u8 })?;
                        Ok(())
                    } else {
                        let _ = pcre_emit(cc, PcreOp::Char { ch: c as u32 })?;
                        Ok(())
                    }
                }
                None => {
                    // A byte-mode class of one high byte is one `Byte`, not a set to decode.
                    match pcre_raw_byte(&p.sets[*set]) {
                        Some(b) => {
                            let _ = pcre_emit(cc, PcreOp::Byte { b })?;
                            Ok(())
                        }
                        None => {
                            let _ = pcre_emit(cc, PcreOp::Set { id: *set as u32 })?;
                            Ok(())
                        }
                    }
                }
            }
        }
        Part::AtStart => {
            let _ = pcre_emit(
                cc,
                PcreOp::Anchor {
                    kind: PcreAnchor::StartText,
                },
            )?;
            Ok(())
        }
        Part::AtEnd => {
            let _ = pcre_emit(
                cc,
                PcreOp::Anchor {
                    kind: PcreAnchor::EndText,
                },
            )?;
            Ok(())
        }
        Part::StartSearch => {
            let _ = pcre_emit(
                cc,
                PcreOp::Anchor {
                    kind: PcreAnchor::StartSearch,
                },
            )?;
            Ok(())
        }
        Part::EndTextOptNl { crlf } => {
            let _ = pcre_emit(
                cc,
                PcreOp::Anchor {
                    kind: PcreAnchor::EndTextOptNl { crlf: *crlf },
                },
            )?;
            Ok(())
        }
        Part::LineStart { crlf } => {
            let kind = if *crlf {
                PcreAnchor::StartLineCrlf
            } else {
                PcreAnchor::StartLine
            };
            let _ = pcre_emit(cc, PcreOp::Anchor { kind })?;
            Ok(())
        }
        Part::LineEnd { crlf } => {
            let kind = if *crlf {
                PcreAnchor::EndLineCrlf
            } else {
                PcreAnchor::EndLine
            };
            let _ = pcre_emit(cc, PcreOp::Anchor { kind })?;
            Ok(())
        }
        Part::Not { .. } => Err(Refused {
            from: 0,
            to: cc.text_len,
            why: "unexpected single-symbol assertion in PCRE".to_string(),
        }),
        Part::WordBound { set, kind } => {
            let negate = matches!(*kind, WordBoundKind::NotBoundary);
            let _ = pcre_emit(
                cc,
                PcreOp::WordBound {
                    set_id: *set as u32,
                    negate,
                },
            )?;
            Ok(())
        }
        Part::Series { kids } => {
            let n = kids.len();
            let mut i: usize = 0;
            let mut run_b: Vec<u8> = Vec::new();
            let mut tmp_b: Vec<u8> = Vec::new();
            let mut cache_until: usize = 0;
            let mut cache_kf = follow;
            while i < n {
                run_b.clear();
                let mut rj = i;
                while rj < n {
                    tmp_b.clear();
                    let exact_ok = pcre_try_exact_bytes(
                        ast,
                        p,
                        &cc.keep_cap[..],
                        kids[rj],
                        depth + 1,
                        &mut tmp_b,
                    );
                    if exact_ok && run_b.len() + tmp_b.len() <= 4096 {
                        for bk in 0..tmp_b.len() {
                            run_b.push(tmp_b[bk]);
                        }
                        rj += 1;
                    } else {
                        break;
                    }
                }
                if rj > i {
                    if run_b.len() == 1 {
                        let _ = pcre_emit(cc, PcreOp::Byte { b: run_b[0] })?;
                    } else if run_b.len() >= 2 {
                        let (off, len) = pcre_add_lit(cc, &run_b[..])?;
                        let _ = pcre_emit(cc, PcreOp::Bytes { off, len })?;
                    }
                    i = rj;
                    continue;
                }
                let kf = if i < cache_until {
                    cache_kf
                } else {
                    let mut found = follow;
                    let mut j = i + 1;
                    while j < n {
                        let kj = kids[j];
                        if pcre_is_follow_transparent(ast, kj) {
                            j += 1;
                            continue;
                        }
                        if let Part::Look { kind, body } = &ast.nodes[kj] {
                            if matches!(*kind, PcreLookKind::PosAhead) {
                                let f = pcre_follow_of(ast, *body, 0, true, depth + 1);
                                if !matches!(f, FollowInfo::Any) {
                                    found = f;
                                    break;
                                }
                            }
                            j += 1;
                            continue;
                        }
                        found = pcre_follow_of(ast, kj, 0, true, depth + 1);
                        break;
                    }
                    cache_until = j;
                    cache_kf = found;
                    found
                };
                pcre_lower(cc, p, u, ast, kids[i], kf, depth + 1)?;
                i += 1;
            }
            Ok(())
        }
        Part::Choice { kids } => {
            pcre_lower_alt(cc, p, u, ast, kids, follow, depth + 1)?;
            Ok(())
        }
        Part::Capture { idx, body, .. } => {
            let gu = *idx;
            let keep = gu < cc.keep_cap.len() && cc.keep_cap[gu];
            if keep {
                let g = *idx as u16;
                let _ = pcre_emit(cc, PcreOp::CapOpen { group: g })?;
                pcre_lower(cc, p, u, ast, *body, follow, depth + 1)?;
                let _ = pcre_emit(cc, PcreOp::CapClose { group: g })?;
                Ok(())
            } else {
                pcre_lower(cc, p, u, ast, *body, follow, depth + 1)?;
                Ok(())
            }
        }
        Part::Atomic { body } => {
            let mut exact_b: Vec<u8> = Vec::new();
            if pcre_try_exact_bytes(ast, p, &cc.keep_cap[..], *body, depth + 1, &mut exact_b) {
                if exact_b.len() == 1 {
                    let _ = pcre_emit(cc, PcreOp::Byte { b: exact_b[0] })?;
                } else if exact_b.len() >= 2 {
                    let (off, len) = pcre_add_lit(cc, &exact_b[..])?;
                    let _ = pcre_emit(cc, PcreOp::Bytes { off, len })?;
                }
                Ok(())
            } else {
                let aid = cc.atom_slots;
                if aid >= 65535 {
                    return Err(Refused {
                        from: 0,
                        to: cc.text_len,
                        why: "too many atomic groups or possessive quantifiers".to_string(),
                    });
                }
                cc.atom_slots += 1;
                let atom_slot = aid as u16;
                let _ = pcre_emit(cc, PcreOp::AtomSave { slot: atom_slot })?;
                pcre_lower(cc, p, u, ast, *body, follow, depth + 1)?;
                let _ = pcre_emit(cc, PcreOp::AtomCut { slot: atom_slot })?;
                Ok(())
            }
        }
        Part::Repeat {
            body,
            min,
            max,
            lazy,
            possessive,
        } => {
            pcre_lower_repeat(
                cc,
                p,
                u,
                ast,
                *body,
                *min,
                *max,
                *lazy,
                *possessive,
                follow,
                depth + 1,
            )?;
            Ok(())
        }
        Part::Backref {
            idx,
            icase,
            unicode,
        } => {
            let _ = pcre_emit(
                cc,
                PcreOp::Backref {
                    group: *idx as u16,
                    icase: *icase,
                    unicode: *unicode,
                },
            )?;
            Ok(())
        }
        Part::ResetStart => {
            let _ = pcre_emit(cc, PcreOp::Save { slot: 0 })?;
            Ok(())
        }
        Part::Grapheme => {
            // `\X` reads raw bytes exactly where it was parsed inside a `(?-u)` scope; the flags
            // left at the end of the pattern say nothing about this node's mode.
            let _ = pcre_emit(
                cc,
                PcreOp::Grapheme {
                    unicode: !pcre_is_raw_grapheme(ast, node_id),
                },
            )?;
            Ok(())
        }
        Part::Look { kind, body } => {
            let mut min_w: usize = 0;
            let mut max_w: usize = 0;
            let mut byte_units = false;
            if matches!(*kind, PcreLookKind::PosBehind | PcreLookKind::NegBehind) {
                let wb = pcre_width(ast, &p.sets, *body, WidthUnit::Scalars, 0, depth + 1);
                if !wb.bounded || wb.max > PCRE_MAX_LOOKBEHIND {
                    return Err(Refused {
                        from: 0,
                        to: cc.text_len,
                        why: "lookbehind must have a bounded width of at most 256 scalars"
                            .to_string(),
                    });
                }
                min_w = wb.min;
                max_w = wb.max;
                if pcre_ast_raw_bytes(ast, &p.sets, *body, 0, depth + 1) {
                    // Bytes, not scalars: `(?-u)(?<=..)a` steps two bytes back from `a`, even
                    // where those two bytes spell one `é`, and `(?<=a?\xa9)b` tries both byte starts.
                    let bb = pcre_width(ast, &p.sets, *body, WidthUnit::Bytes, 0, depth + 1);
                    if !bb.bounded {
                        return Err(Refused {
                            from: 0,
                            to: cc.text_len,
                            why: "lookbehind over raw bytes must have a bounded byte width"
                                .to_string(),
                        });
                    }
                    byte_units = true;
                    min_w = bb.min;
                    max_w = bb.max;
                }
            }
            let mut lit_b: Vec<u8> = Vec::new();
            let is_exact =
                pcre_try_exact_bytes(ast, p, &cc.keep_cap[..], *body, depth + 1, &mut lit_b);
            if is_exact
                && lit_b.is_empty()
                && matches!(*kind, PcreLookKind::PosAhead | PcreLookKind::PosBehind)
            {
                return Ok(());
            }
            if is_exact && !lit_b.is_empty() && lit_b.len() <= 65535 {
                let (off, len) = pcre_add_lit(cc, &lit_b[..])?;
                if matches!(*kind, PcreLookKind::PosAhead | PcreLookKind::NegAhead) {
                    let _ = pcre_emit(
                        cc,
                        PcreOp::LookAheadLit {
                            off,
                            len,
                            positive: matches!(*kind, PcreLookKind::PosAhead),
                        },
                    )?;
                } else {
                    let _ = pcre_emit(
                        cc,
                        PcreOp::LookBehindLit {
                            off,
                            len,
                            positive: matches!(*kind, PcreLookKind::PosBehind),
                        },
                    )?;
                }
                return Ok(());
            }
            if matches!(*kind, PcreLookKind::PosAhead | PcreLookKind::NegAhead) {
                let mut ahead_set: Option<u32> =
                    pcre_unwrap_sym(ast, &cc.keep_cap[..], *body, depth + 1);
                if ahead_set.is_none()
                    && let Part::Repeat {
                        body: rbody,
                        min: rmin,
                        max: rmax,
                        ..
                    } = &ast.nodes[*body]
                    && *rmin == 1
                    && *rmax >= 1
                {
                    ahead_set = pcre_unwrap_sym(ast, &cc.keep_cap[..], *rbody, depth + 1);
                }
                if let Some(set_id) = ahead_set {
                    let _ = pcre_emit(
                        cc,
                        PcreOp::LookAheadSet {
                            set_id,
                            positive: matches!(*kind, PcreLookKind::PosAhead),
                        },
                    )?;
                    return Ok(());
                }
            }
            if matches!(*kind, PcreLookKind::PosBehind | PcreLookKind::NegBehind)
                && let Some(set_id) = pcre_unwrap_sym(ast, &cc.keep_cap[..], *body, depth + 1)
            {
                let _ = pcre_emit(
                    cc,
                    PcreOp::LookBehindSet {
                        set_id,
                        positive: matches!(*kind, PcreLookKind::PosBehind),
                    },
                )?;
                return Ok(());
            }
            let sub_idx = cc.subs.len();
            if sub_idx >= 65535 {
                return Err(Refused {
                    from: 0,
                    to: cc.text_len,
                    why: "too many lookarounds in pattern".to_string(),
                });
            }
            cc.subs.push(PcreSub {
                kind: *kind,
                entry: 0,
                min_width: min_w,
                max_width: max_w,
                arms_off: 0,
                arms_len: 0,
                byte_units,
            });
            cc.pending.push(PendingSub {
                sub_idx: sub_idx as u16,
                kind: *kind,
                body: *body,
            });
            let _ = pcre_emit(
                cc,
                PcreOp::Look {
                    sub_idx: sub_idx as u16,
                },
            )?;
            Ok(())
        }
    }
}

pub(crate) fn pcre_lower_alt(
    cc: &mut PcreCompiler,
    p: &mut Parser,
    u: &Unicode,
    ast: &PcreAst,
    kids: &[usize],
    follow: FollowInfo,
    depth: usize,
) -> Result<(), Refused> {
    let n = kids.len();
    if n == 0 {
        return Ok(());
    }
    if n == 1 {
        pcre_lower(cc, p, u, ast, kids[0], follow, depth)?;
        return Ok(());
    }
    let mut end_jumps: Vec<u32> = Vec::new();
    for i in 0..n - 1 {
        let split_pc = pcre_emit(
            cc,
            PcreOp::Split {
                first: 0,
                second: 0,
            },
        )?;
        let arm_pc = cc.ops.len() as u32;
        pcre_lower(cc, p, u, ast, kids[i], follow, depth)?;
        let jmp_pc = pcre_emit(cc, PcreOp::Jump { to: 0 })?;
        end_jumps.push(jmp_pc);
        let next_pc = cc.ops.len() as u32;
        cc.ops[split_pc as usize] = PcreOp::Split {
            first: arm_pc,
            second: next_pc,
        };
    }
    pcre_lower(cc, p, u, ast, kids[n - 1], follow, depth)?;
    let exit_pc = cc.ops.len() as u32;
    for i in 0..end_jumps.len() {
        cc.ops[end_jumps[i] as usize] = PcreOp::Jump { to: exit_pc };
    }
    Ok(())
}

pub(crate) fn pcre_alloc_loop(cc: &mut PcreCompiler) -> Result<u16, Refused> {
    let id = cc.loop_slots;
    if id >= 65535 {
        return Err(Refused {
            from: 0,
            to: cc.text_len,
            why: "too many loops in pattern".to_string(),
        });
    }
    cc.loop_slots += 1;
    Ok(id as u16)
}

pub(crate) fn pcre_lower_repeat(
    cc: &mut PcreCompiler,
    p: &mut Parser,
    u: &Unicode,
    ast: &PcreAst,
    body: usize,
    min: usize,
    max: usize,
    lazy: bool,
    possessive: bool,
    follow: FollowInfo,
    depth: usize,
) -> Result<(), Refused> {
    if min == 0 && max == 0 {
        return Ok(());
    }
    if min == max && min <= 64 {
        let mut fixed_b: Vec<u8> = Vec::new();
        if pcre_try_exact_bytes(ast, p, &cc.keep_cap[..], body, depth + 1, &mut fixed_b) {
            if fixed_b.is_empty() {
                return Ok(());
            }
            if min * fixed_b.len() <= 4096 {
                let mut tot = Vec::with_capacity(min * fixed_b.len());
                for _r in 0..min {
                    for j in 0..fixed_b.len() {
                        tot.push(fixed_b[j]);
                    }
                }
                if tot.len() == 1 {
                    let _ = pcre_emit(cc, PcreOp::Byte { b: tot[0] })?;
                } else {
                    let (off, len) = pcre_add_lit(cc, &tot[..])?;
                    let _ = pcre_emit(cc, PcreOp::Bytes { off, len })?;
                }
                return Ok(());
            }
        }
    }
    let eff_lazy = lazy && min != max;
    if min <= 65535 && (max == usize::MAX || max <= 65535) {
        if !eff_lazy {
            if let Some(set) = pcre_unwrap_sym(ast, &cc.keep_cap[..], body, depth + 1) {
                let auto_poss =
                    possessive || min == max || pcre_follow_disjoint(p, u, set, follow)?;
                let max_u32: u32 = if max == usize::MAX {
                    u32::MAX
                } else {
                    max as u32
                };
                let _ = pcre_emit(
                    cc,
                    PcreOp::RepSet {
                        set_id: set,
                        min: min as u32,
                        max: max_u32,
                        possessive: auto_poss,
                    },
                )?;
                return Ok(());
            }
            let mut rep_b: Vec<u8> = Vec::new();
            if pcre_try_exact_bytes(ast, p, &cc.keep_cap[..], body, depth + 1, &mut rep_b)
                && rep_b.len() >= 2
                && rep_b.len() <= 65535
            {
                // A unit starting above ASCII is one raw `(?-u)` byte run or the UTF-8 bytes of a
                // scalar, so both readings must be disjoint from `follow` before possessing.
                let (c0, w0) = pcre_decode_utf8(&rep_b[..], 0);
                let b0 = rep_b[0];
                let raw_ok = b0 < 128
                    || pcre_scalar_disjoint_follow(
                        p,
                        u,
                        pat_byte_to_raw_code(b0 as usize),
                        follow,
                    )?;
                let auto_poss = possessive
                    || min == max
                    || (w0 > 0 && raw_ok && pcre_scalar_disjoint_follow(p, u, c0, follow)?);
                let max_u32: u32 = if max == usize::MAX {
                    u32::MAX
                } else {
                    max as u32
                };
                let (off, len) = pcre_add_lit(cc, &rep_b[..])?;
                let _ = pcre_emit(
                    cc,
                    PcreOp::RepBytes {
                        off,
                        len,
                        min: min as u32,
                        max: max_u32,
                        possessive: auto_poss,
                    },
                )?;
                return Ok(());
            }
        } else if !possessive
            && let Some(set) = pcre_unwrap_sym(ast, &cc.keep_cap[..], body, depth + 1)
        {
            let max_u32: u32 = if max == usize::MAX {
                u32::MAX
            } else {
                max as u32
            };
            let _ = pcre_emit(
                cc,
                PcreOp::RepSetLazy {
                    set_id: set,
                    min: min as u32,
                    max: max_u32,
                },
            )?;
            return Ok(());
        }
    }
    let mut atom_slot: u16 = 0;
    if possessive {
        let aid = cc.atom_slots;
        if aid >= 65535 {
            return Err(Refused {
                from: 0,
                to: cc.text_len,
                why: "too many possessive quantifiers".to_string(),
            });
        }
        cc.atom_slots += 1;
        atom_slot = aid as u16;
        let _ = pcre_emit(cc, PcreOp::AtomSave { slot: atom_slot })?;
    }
    let body_follow = if max == 1 { follow } else { FollowInfo::Any };
    if min == 0 && max == 1 {
        let split_pc = pcre_emit(
            cc,
            PcreOp::Split {
                first: 0,
                second: 0,
            },
        )?;
        let body_pc = cc.ops.len() as u32;
        pcre_lower(cc, p, u, ast, body, body_follow, depth)?;
        let exit_pc = cc.ops.len() as u32;
        cc.ops[split_pc as usize] = if lazy {
            PcreOp::Split {
                first: exit_pc,
                second: body_pc,
            }
        } else {
            PcreOp::Split {
                first: body_pc,
                second: exit_pc,
            }
        };
    } else if min == 0 && max == usize::MAX {
        let lslot = pcre_alloc_loop(cc)?;
        let loop_pc = pcre_emit(
            cc,
            PcreOp::Split {
                first: 0,
                second: 0,
            },
        )?;
        let body_pc = cc.ops.len() as u32;
        let _ = pcre_emit(cc, PcreOp::LoopEnter { slot: lslot })?;
        pcre_lower(cc, p, u, ast, body, FollowInfo::Any, depth)?;
        let lc_pc = pcre_emit(
            cc,
            PcreOp::LoopCheck {
                slot: lslot,
                exit: 0,
            },
        )?;
        let _ = pcre_emit(cc, PcreOp::Jump { to: loop_pc })?;
        let exit_pc = cc.ops.len() as u32;
        cc.ops[lc_pc as usize] = PcreOp::LoopCheck {
            slot: lslot,
            exit: exit_pc,
        };
        cc.ops[loop_pc as usize] = if lazy {
            PcreOp::Split {
                first: exit_pc,
                second: body_pc,
            }
        } else {
            PcreOp::Split {
                first: body_pc,
                second: exit_pc,
            }
        };
    } else if min == 1 && max == usize::MAX {
        let lslot = pcre_alloc_loop(cc)?;
        let body_pc = cc.ops.len() as u32;
        let _ = pcre_emit(cc, PcreOp::LoopEnter { slot: lslot })?;
        pcre_lower(cc, p, u, ast, body, FollowInfo::Any, depth)?;
        let split_pc = pcre_emit(
            cc,
            PcreOp::Split {
                first: 0,
                second: 0,
            },
        )?;
        let again_pc = cc.ops.len() as u32;
        let lc_pc = pcre_emit(
            cc,
            PcreOp::LoopCheck {
                slot: lslot,
                exit: 0,
            },
        )?;
        let _ = pcre_emit(cc, PcreOp::Jump { to: body_pc })?;
        let exit_pc = cc.ops.len() as u32;
        cc.ops[lc_pc as usize] = PcreOp::LoopCheck {
            slot: lslot,
            exit: exit_pc,
        };
        cc.ops[split_pc as usize] = if lazy {
            PcreOp::Split {
                first: exit_pc,
                second: again_pc,
            }
        } else {
            PcreOp::Split {
                first: again_pc,
                second: exit_pc,
            }
        };
    } else {
        for _i in 0..min {
            pcre_lower(cc, p, u, ast, body, body_follow, depth)?;
        }
        if max == usize::MAX {
            let lslot = pcre_alloc_loop(cc)?;
            let loop_pc = pcre_emit(
                cc,
                PcreOp::Split {
                    first: 0,
                    second: 0,
                },
            )?;
            let body_pc = cc.ops.len() as u32;
            let _ = pcre_emit(cc, PcreOp::LoopEnter { slot: lslot })?;
            pcre_lower(cc, p, u, ast, body, FollowInfo::Any, depth)?;
            let lc_pc = pcre_emit(
                cc,
                PcreOp::LoopCheck {
                    slot: lslot,
                    exit: 0,
                },
            )?;
            let _ = pcre_emit(cc, PcreOp::Jump { to: loop_pc })?;
            let exit_pc = cc.ops.len() as u32;
            cc.ops[lc_pc as usize] = PcreOp::LoopCheck {
                slot: lslot,
                exit: exit_pc,
            };
            cc.ops[loop_pc as usize] = if lazy {
                PcreOp::Split {
                    first: exit_pc,
                    second: body_pc,
                }
            } else {
                PcreOp::Split {
                    first: body_pc,
                    second: exit_pc,
                }
            };
        } else {
            let extra = max - min;
            let mut splits: Vec<u32> = Vec::new();
            for _i in 0..extra {
                let sp = pcre_emit(
                    cc,
                    PcreOp::Split {
                        first: 0,
                        second: 0,
                    },
                )?;
                splits.push(sp);
                pcre_lower(cc, p, u, ast, body, FollowInfo::Any, depth)?;
            }
            let exit_pc = cc.ops.len() as u32;
            for i in 0..splits.len() {
                let sp = splits[i];
                let body_pc = sp + 1;
                cc.ops[sp as usize] = if lazy {
                    PcreOp::Split {
                        first: exit_pc,
                        second: body_pc,
                    }
                } else {
                    PcreOp::Split {
                        first: body_pc,
                        second: exit_pc,
                    }
                };
            }
        }
    }
    if possessive {
        let _ = pcre_emit(cc, PcreOp::AtomCut { slot: atom_slot })?;
    }
    Ok(())
}

/// Return the simple case-folding table sorted by `plain` for Unicode case-insensitive
/// backreferences. `UCD_FOLD` is decoded in strictly increasing `plain` order (all 1,484 pairs).
pub(crate) fn pcre_sorted_folds() -> Vec<Fold> {
    simple_folds()
}

/// Whether any atom `p` parsed names a raw `(?-u)` byte (`PAT_RAW_BASE..PAT_RAW_END`), the way
/// `Parsed.raw_bytes` answers for the default engine.
pub(crate) fn pcre_parser_raw_bytes(p: &Parser) -> bool {
    for i in 0..p.sets.len() {
        if pcre_set_has_raw_bytes(&p.sets[i]) {
            return true;
        }
    }
    false
}

/// Compile parsed AST + deduplicated `Set`s into a `PcreMatcher`.
pub(crate) fn pcre_compile_ast(
    p: &mut Parser,
    u: &Unicode,
    ast: PcreAst,
    root: usize,
    need_captures: bool,
) -> Result<PcreMatcher, Refused> {
    let mut sets = Vec::with_capacity(p.sets.len());
    for i in 0..p.sets.len() {
        sets.push(pcre_build_set(&p.sets[i]));
    }
    let mut keep_cap = vec![need_captures; p.captures + 1];
    let mut active_captures: usize = if need_captures { p.captures } else { 0 };
    if !need_captures && p.captures > 0 {
        for i in 0..ast.nodes.len() {
            if let Part::Backref { idx, .. } = &ast.nodes[i] {
                let g = *idx as usize;
                if g <= p.captures {
                    keep_cap[g] = true;
                    if g > active_captures {
                        active_captures = g;
                    }
                }
            }
        }
    }
    let mut cc = PcreCompiler {
        ops: Vec::new(),
        lit_pool: Vec::new(),
        keep_cap,
        subs: Vec::new(),
        pending: Vec::new(),
        loop_slots: 0,
        atom_slots: 0,
        text_len: p.text.len(),
    };
    pcre_lower(&mut cc, p, u, &ast, root, FollowInfo::Any, 0)?;
    let _ = pcre_emit(&mut cc, PcreOp::Match)?;
    let mut look_arms: Vec<PcreLookArm> = Vec::new();
    let mut qi: usize = 0;
    while qi < cc.pending.len() {
        let sub = cc.pending[qi];
        qi += 1;
        let prev = cc.subs[sub.sub_idx as usize];
        let mut handled_multi = false;
        if matches!(sub.kind, PcreLookKind::PosBehind | PcreLookKind::NegBehind)
            && prev.min_width != prev.max_width
            && pcre_is_look_top_alt(&ast, sub.body)
            && let Part::Choice { kids } = &ast.nodes[sub.body]
            && kids.len() >= 2
            && look_arms.len() + kids.len() <= 65535
        {
            let arms_off = look_arms.len() as u32;
            let arms_len = kids.len() as u16;
            for k in 0..kids.len() {
                let kid = kids[k];
                let unit = if prev.byte_units {
                    WidthUnit::Bytes
                } else {
                    WidthUnit::Scalars
                };
                let wb = pcre_width(&ast, &p.sets, kid, unit, 0, 0);
                let arm_entry = cc.ops.len() as u32;
                pcre_lower(&mut cc, p, u, &ast, kid, FollowInfo::Any, 0)?;
                let _ = pcre_emit(&mut cc, PcreOp::MatchAtTarget)?;
                look_arms.push(PcreLookArm {
                    entry: arm_entry,
                    min_width: wb.min as u16,
                    max_width: wb.max as u16,
                });
            }
            cc.subs[sub.sub_idx as usize] = PcreSub {
                kind: prev.kind,
                entry: 0,
                min_width: prev.min_width,
                max_width: prev.max_width,
                arms_off,
                arms_len,
                byte_units: prev.byte_units,
            };
            handled_multi = true;
        }
        if !handled_multi {
            let entry = cc.ops.len() as u32;
            cc.subs[sub.sub_idx as usize] = PcreSub {
                kind: prev.kind,
                entry,
                min_width: prev.min_width,
                max_width: prev.max_width,
                arms_off: 0,
                arms_len: 0,
                byte_units: prev.byte_units,
            };
            pcre_lower(&mut cc, p, u, &ast, sub.body, FollowInfo::Any, 0)?;
            if matches!(sub.kind, PcreLookKind::PosBehind | PcreLookKind::NegBehind) {
                let _ = pcre_emit(&mut cc, PcreOp::MatchAtTarget)?;
            } else {
                let _ = pcre_emit(&mut cc, PcreOp::Match)?;
            }
        }
    }
    let anchored = pcre_is_anchored(&ast, root, 0);
    let anchored_search = pcre_is_anchored_search(&ast, root, 0);
    let mut plan = pcre_extract_plan(&ast, &p.sets, &sets, root, anchored);
    if !ast.has_reset_start && !ast.has_start_search {
        plan.anchor = pcre_extract_run_anchor(&cc.ops, &cc.lit_pool, &sets);
    }
    let mut is_linear = !ast.has_reset_start
        && active_captures == 0
        && cc.loop_slots == 0
        && cc.atom_slots == 0
        && cc.subs.is_empty();
    let mut pc0_targeted = false;
    for i in 0..cc.ops.len() {
        match cc.ops[i] {
            PcreOp::Jump { to } => {
                is_linear = false;
                if to == 0 {
                    pc0_targeted = true;
                }
            }
            PcreOp::Split { first, second } => {
                is_linear = false;
                if first == 0 || second == 0 {
                    pc0_targeted = true;
                }
            }
            PcreOp::RepSet { possessive, .. } | PcreOp::RepBytes { possessive, .. } => {
                if !possessive {
                    is_linear = false;
                }
            }
            PcreOp::Byte { .. }
            | PcreOp::Bytes { .. }
            | PcreOp::Char { .. }
            | PcreOp::Set { .. }
            | PcreOp::Anchor { .. }
            | PcreOp::WordBound { .. }
            | PcreOp::LookAheadLit { .. }
            | PcreOp::LookBehindLit { .. }
            | PcreOp::LookAheadSet { .. }
            | PcreOp::LookBehindSet { .. }
            | PcreOp::Match => {}
            // `\X` walks a whole cluster, so its cost per instruction is not fixed: it needs the
            // budgeted VM, and it has no run-skip the straight-line search could use.
            _ => {
                is_linear = false;
            }
        }
    }
    let mut lit_covers_masks = false;
    let mut lit_skip_pc: u32 = 0;
    let mut lit_skip_bytes: usize = 0;
    if !anchored
        && !anchored_search
        && !ast.has_start_search
        && let PcreStartScan::Lit { lit, behind_shift } = &plan.start_scan
    {
        let lv = &lit.bytes[..];
        if *behind_shift == 0 && !lit.any_fold && !lv.is_empty() {
            if lv.len() >= plan.pos_masks.len as usize
                && plan.start_mask.allows(lv[0])
                && pcre_pos_masks_ok(plan.pos_masks, lv, 0)
            {
                lit_covers_masks = true;
            }
            if !pc0_targeted && !cc.ops.is_empty() {
                match cc.ops[0] {
                    PcreOp::Byte { b } => {
                        if lv[0] == b {
                            lit_skip_pc = 1;
                            lit_skip_bytes = 1;
                        }
                    }
                    PcreOp::Bytes { off, len } => {
                        let o = off as usize;
                        let l = len as usize;
                        if l <= lv.len() && pcre_exact_holds(lv, 0, &(&cc.lit_pool[..])[o..o + l]) {
                            lit_skip_pc = 1;
                            lit_skip_bytes = l;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    let folds = if ast.has_icase_u_backref {
        pcre_sorted_folds()
    } else {
        Vec::new()
    };
    // A raw-mode `\X` names no set, so it never reaches `pcre_parser_raw_bytes`: a pattern that
    // holds one still tests candidate starts at every byte, so `(?-u:\X)` finds the second byte of
    // `é` at offset 1 instead of aligning past it.
    let raw_bytes = pcre_parser_raw_bytes(p) || !ast.raw_graphemes.is_empty();
    Ok(PcreMatcher {
        ops: cc.ops,
        lit_pool: cc.lit_pool,
        sets,
        subs: cc.subs,
        look_arms,
        folds,
        capture_names: pike_clone_names(&p.capture_names),
        cap_aliases: ast.cap_aliases,
        captures: p.captures,
        active_captures,
        loop_slots: cc.loop_slots,
        atom_slots: cc.atom_slots,
        lit_skip_pc,
        lit_skip_bytes,
        anchored,
        anchored_search,
        has_start_search: ast.has_start_search,
        has_reset_start: ast.has_reset_start,
        is_linear, // A pattern holding any raw `(?-u)` byte tests candidate starts at every byte, never only
        // at UTF-8 scalar boundaries, so a scoped `(?-u:...)` group inside a Unicode pattern can
        // still match bytes that begin inside a scalar.
        unicode: p.flags.unicode && !raw_bytes,
        lit_covers_masks,
        plan,
    })
}
