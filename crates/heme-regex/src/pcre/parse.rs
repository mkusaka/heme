//! PCRE AST and parser helpers (brace quantifiers, captures, `PcreAst`, `PcreRefCheck`,
//! `\Q..\E` quoting, backslash escapes, and backreference validation) for `pkg/regex/pcre.blood`.
use crate::*;
use std::collections::{HashMap, HashSet};

/// Whether `text[at..]` has PCRE2 `{m}`, `{m,}`, `{m,n}`, or `{,n}` quantifier syntax.
pub(crate) fn pcre_is_brace_quant_syntax(text: &str, at: usize) -> bool {
    let mut k = at + 1;
    let d0 = k;
    while k < text.len() && text.as_bytes()[k] >= b'0' && text.as_bytes()[k] <= b'9' {
        k += 1;
    }
    let has_min = k > d0;
    let mut has_comma = false;
    let mut has_max = false;
    if k < text.len() && text.as_bytes()[k] == b',' {
        has_comma = true;
        k += 1;
        let m0 = k;
        while k < text.len() && text.as_bytes()[k] >= b'0' && text.as_bytes()[k] <= b'9' {
            k += 1;
        }
        has_max = k > m0;
    }
    k < text.len() && text.as_bytes()[k] == b'}' && (has_min || (has_comma && has_max))
}

/// Parse a PCRE2 `{m}`, `{m,}`, `{m,n}`, or `{,n}` quantifier already checked by `pcre_is_brace_quant_syntax`.
pub(crate) fn pcre_parse_bounds(
    p: &mut Parser,
    min: &mut usize,
    max: &mut usize,
) -> Result<(), Refused> {
    let from = p.at;
    p.at += 1;
    let low = p.at;
    let m = pat_decimal(p)?;
    let has_min = p.at > low;
    if has_min && m > PCRE_MAX_REPEAT {
        return Err(Refused {
            from,
            to: p.at + 1,
            why: "number too big in {} quantifier".to_string(),
        });
    }
    if pat_peek(p) == b'}' {
        *min = m;
        *max = m;
        p.at += 1;
        Ok(())
    } else {
        p.at += 1;
        *min = if has_min { m } else { 0 };
        *max = usize::MAX;
        if pat_peek(p) != b'}' {
            *max = pat_decimal(p)?;
            if *max > PCRE_MAX_REPEAT {
                return Err(Refused {
                    from,
                    to: p.at + 1,
                    why: "number too big in {} quantifier".to_string(),
                });
            }
        }
        p.at += 1;
        if *max < *min {
            return Err(Refused {
                from,
                to: p.at,
                why: "a repetition bound ends before it starts".to_string(),
            });
        }
        Ok(())
    }
}

/// Skip `(?x)` whitespace/comments and empty `\Q\E` / stray `\E` markers before a quantifier.
pub(crate) fn pcre_skip_ws_and_empty_quotes(p: &mut Parser) {
    loop {
        pat_skip_ws(p);
        if p.at + 1 < p.text.len() && p.text.as_bytes()[p.at] == b'\\' {
            let nb = p.text.as_bytes()[p.at + 1];
            if nb == b'E' {
                p.at += 2;
                continue;
            }
            if nb == b'Q'
                && p.at + 3 < p.text.len()
                && p.text.as_bytes()[p.at + 2] == b'\\'
                && p.text.as_bytes()[p.at + 3] == b'E'
            {
                p.at += 4;
                continue;
            }
            if nb == b'Q' && p.at + 2 == p.text.len() {
                p.at += 2;
                continue;
            }
        }
        break;
    }
}

/// Reserve or reuse a 1-based capture slot in PCRE mode (handling `(?|...)` branch resets).
pub(crate) fn pcre_alloc_capture(
    p: &mut Parser,
    ast: &mut PcreAst,
    open: usize,
    name: String,
) -> Result<u32, Refused> {
    if p.captures >= pat_max_captures(p.budget) {
        return Err(Refused {
            from: open,
            to: open + 1,
            why: "too many capture groups".to_string(),
        });
    }
    let slot0 = p.captures;
    p.captures += 1;
    let idx = p.captures as u32;
    if !name.is_empty() {
        match ast.cap_alias_map.get(&name).copied() {
            Some(prev_idx) => {
                if prev_idx != idx {
                    return Err(Refused {
                        from: open,
                        to: p.at,
                        why: "duplicate capture group name".to_string(),
                    });
                }
            }
            None => {
                ast.cap_alias_map.insert(name.clone(), idx);
                ast.cap_aliases.push(PcreCapAlias {
                    name: name.clone(),
                    idx,
                });
            }
        }
    }
    if slot0 < p.capture_names.len() {
        if !name.is_empty() && p.capture_names[slot0].is_empty() {
            p.capture_names[slot0] = name;
        }
    } else {
        p.capture_names.push(name);
    }
    if slot0 >= ast.group_bodies.len() {
        ast.group_bodies.push(None);
    }
    Ok(idx)
}

/// Deferred backreference check resolved after all capture groups are parsed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PcreRefCheck {
    pub(crate) node: usize,
    pub(crate) idx: u32,
    pub(crate) name: String,
    pub(crate) from: usize,
    pub(crate) to: usize,
}

/// The shared Part arena plus PCRE-only reference, capture and lookbehind metadata.
/// The parser transfers its arena here before resolving references and lowering.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PcreAst {
    pub(crate) nodes: Vec<Part>,
    pub(crate) refs: Vec<PcreRefCheck>,
    pub(crate) cap_aliases: Vec<PcreCapAlias>,
    pub(crate) cap_alias_map: HashMap<String, u32>,
    pub(crate) group_bodies: Vec<Option<usize>>,
    pub(crate) look_top_alts: Vec<usize>,
    pub(crate) look_top_alt_set: HashSet<usize>,
    /// `\X` nodes parsed inside a `(?-u)` scope, which read raw bytes rather than UTF-8
    /// clusters; a later `(?u)` in the same pattern must not turn them back.
    pub(crate) raw_graphemes: Vec<usize>,
    pub(crate) raw_grapheme_set: HashSet<usize>,
    pub(crate) has_icase_u_backref: bool,
    pub(crate) has_reset_start: bool,
    pub(crate) has_start_search: bool,
}

pub(crate) fn pcre_ast_new() -> PcreAst {
    PcreAst {
        nodes: Vec::new(),
        refs: Vec::new(),
        cap_aliases: Vec::new(),
        cap_alias_map: HashMap::new(),
        group_bodies: Vec::new(),
        look_top_alts: Vec::new(),
        look_top_alt_set: HashSet::new(),
        raw_graphemes: Vec::new(),
        raw_grapheme_set: HashSet::new(),
        has_icase_u_backref: false,
        has_reset_start: false,
        has_start_search: false,
    }
}

pub(crate) fn pcre_is_look_top_alt(ast: &PcreAst, node_id: usize) -> bool {
    if !ast.look_top_alt_set.is_empty() {
        return ast.look_top_alt_set.contains(&node_id);
    }
    for i in 0..ast.look_top_alts.len() {
        if ast.look_top_alts[i] == node_id {
            return true;
        }
    }
    false
}

/// Whether the `\X` at `node_id` was parsed inside a `(?-u)` scope, so it steps one raw byte
/// (except a CR LF pair) instead of one UAX #29 cluster.
pub(crate) fn pcre_is_raw_grapheme(ast: &PcreAst, node_id: usize) -> bool {
    if !ast.raw_grapheme_set.is_empty() {
        return ast.raw_grapheme_set.contains(&node_id);
    }
    for i in 0..ast.raw_graphemes.len() {
        if ast.raw_graphemes[i] == node_id {
            return true;
        }
    }
    false
}

/// Branch resets can assign more than one body to a slot. Width analysis must see every arm.
pub(crate) fn pcre_record_body(
    p: &mut Parser,
    ast: &mut PcreAst,
    slot: usize,
    body: usize,
) -> Result<(), Refused> {
    if let Some(prev) = ast.group_bodies[slot] {
        let mut kids = vec![prev];
        kids.push(body);
        ast.group_bodies[slot] = Some(pat_checked_part(p, Part::Choice { kids }, p.at)?);
        Ok(())
    } else {
        ast.group_bodies[slot] = Some(body);
        Ok(())
    }
}

/// Only the last quoted scalar can take a trailing quantifier.
pub(crate) fn pcre_quote(p: &mut Parser, u: &Unicode, frame: &mut Frame) -> Result<(), Refused> {
    let qb = p.text.as_bytes()[p.at + 1];
    p.at += 2;
    if qb == b'E' {
        return Ok(());
    }
    let mut last: Option<usize> = None;
    while p.at < p.text.len() {
        if p.text.as_bytes()[p.at] == b'\\'
            && p.at + 1 < p.text.len()
            && p.text.as_bytes()[p.at + 1] == b'E'
        {
            p.at += 2;
            break;
        }
        if let Some(prev) = last {
            pat_push_item(frame, prev);
        }
        let from = p.at;
        let c = scalar_at(&p.text, from) as usize;
        p.at += scalar_len(p.text.as_bytes()[from]);
        let s = pat_folded(p, &pat_one(c), u)?;
        last = Some(pat_symbol(p, s, from)?);
    }
    if let Some(id) = last {
        let part = pat_quantified(p, id, 0, &mut frame.repeat_depth)?;
        pat_push_item(frame, part);
    }
    Ok(())
}

pub(crate) fn pcre_in_lookaround(stack: &[Frame], cur_kind: FrameKind) -> bool {
    if matches!(cur_kind, FrameKind::Look { .. }) {
        return true;
    }
    for i in 0..stack.len() {
        if matches!(stack[i].kind, FrameKind::Look { .. }) {
            return true;
        }
    }
    false
}

/// Refuse one more group open when it would nest past `PCRE_MAX_DEPTH` (249 opens succeed, 250 refused).
pub(crate) fn pcre_check_nest(stack_len: usize, open: usize) -> Result<(), Refused> {
    if stack_len + 1 >= PCRE_MAX_DEPTH {
        return Err(Refused {
            from: open,
            to: open + 1,
            why: "parentheses are too deeply nested".to_string(),
        });
    }
    Ok(())
}

/// Emit a `Backref` node for group `idx` (a named group when `name` is non-empty) and register the
/// reference check that resolves the name and rejects a number past the pattern's capture count.
pub(crate) fn pcre_push_ref(
    p: &mut Parser,
    ast: &mut PcreAst,
    idx: u32,
    name: String,
    from: usize,
) -> Result<usize, Refused> {
    let fl = p.flags;
    let to = p.at;
    if fl.icase && fl.unicode {
        ast.has_icase_u_backref = true;
    }
    let nid = pat_checked_part(
        p,
        Part::Backref {
            idx,
            icase: fl.icase,
            unicode: fl.unicode,
        },
        from,
    )?;
    ast.refs.push(PcreRefCheck {
        node: nid,
        idx,
        name,
        from,
        to,
    });
    Ok(nid)
}

/// The one-symbol part an octal escape names: the raw byte `0x80..=0xFF` in `(?-u)` byte mode
/// (its `PAT_RAW_BASE` virtual code), else the scalar it spells. A value past `0xFF` under
/// `(?-u)` is refused exactly as `\1`..`\9` refuse one, so `\400` cannot become U+0100 there.
pub(crate) fn pcre_octal_part(
    p: &mut Parser,
    u: &Unicode,
    v: usize,
    from: usize,
) -> Result<usize, Refused> {
    if !p.flags.unicode && v > 0xFF {
        return Err(Refused {
            from,
            to: p.at,
            why: "octal escape value is greater than 0xFF".to_string(),
        });
    }
    let c: usize = if pat_runtime_bytes(p) && v >= 128 {
        PAT_RAW_BASE + (v - 128)
    } else {
        v
    };
    let s = pat_folded(p, &pat_one(c), u)?;
    let sid = pat_set(p, s)?;
    pat_checked_part(p, Part::Sym { set: sid }, from)
}

/// Parse `\A`, `\z`, `\Z`, `\b`, `\B`, backreferences (`\1..\9`, `\10`..`\99`, `\g<..>`,
/// `\g{..}`, `\g'..'`, `\k<name>`), octal escapes (`\0dd`, `\ddd`), or delegate to `pat_escape`.
pub(crate) fn pcre_parse_backslash(
    p: &mut Parser,
    u: &Unicode,
    ast: &mut PcreAst,
    from: usize,
    in_look: bool,
) -> Result<usize, Refused> {
    if p.at + 1 < p.text.len() {
        let nb = p.text.as_bytes()[p.at + 1];
        if nb == b'A' {
            p.at += 2;
            return pat_checked_part(p, Part::AtStart, from);
        }
        if nb == b'z' {
            p.at += 2;
            return pat_checked_part(p, Part::AtEnd, from);
        }
        if nb == b'Z' {
            p.at += 2;
            return pat_checked_part(p, Part::EndTextOptNl { crlf: p.flags.crlf }, from);
        }
        if nb == b'G' {
            p.at += 2;
            ast.has_start_search = true;
            return pat_checked_part(p, Part::StartSearch, from);
        }
        if nb == b'X' {
            p.at += 2;
            // `\X` reads raw bytes exactly where its own `(?-u)` scope holds, so record that
            // mode on the node: the flags at lowering time belong to the end of the pattern.
            let nid = pat_checked_part(p, Part::Grapheme, from)?;
            if !p.flags.unicode {
                ast.raw_graphemes.push(nid);
                if !ast.raw_grapheme_set.is_empty() {
                    let _ = ast.raw_grapheme_set.insert(nid);
                } else if ast.raw_graphemes.len() > 16 {
                    for g in 0..ast.raw_graphemes.len() {
                        let _ = ast.raw_grapheme_set.insert(ast.raw_graphemes[g]);
                    }
                }
            }
            return Ok(nid);
        }
        if nb == b'R' {
            p.at += 2;
            let cr_id = pat_set(p, pat_one(13))?;
            let lf_id = pat_set(p, pat_one(10))?;
            let vs_id = pat_set(p, pat_pcre_vspace(p.flags.unicode))?;
            let cr_n = pat_checked_part(p, Part::Sym { set: cr_id }, from)?;
            let lf_n = pat_checked_part(p, Part::Sym { set: lf_id }, from)?;
            let seq_k = vec![cr_n, lf_n];
            let crlf_n = pat_checked_part(p, Part::Series { kids: seq_k }, from)?;
            let vs_n = pat_checked_part(p, Part::Sym { set: vs_id }, from)?;
            let alt_k = vec![crlf_n, vs_n];
            let alt_n = pat_checked_part(p, Part::Choice { kids: alt_k }, from)?;
            return pat_checked_part(p, Part::Atomic { body: alt_n }, from);
        }
        if nb == b'K' {
            if in_look {
                return Err(Refused {
                    from,
                    to: p.at + 2,
                    why: "\\K is not allowed in lookarounds".to_string(),
                });
            }
            p.at += 2;
            ast.has_reset_start = true;
            return pat_checked_part(p, Part::ResetStart, from);
        }
        if nb == b'b' || nb == b'B' {
            p.at += 2;
            let ws = pat_word(p, u)?;
            let sid = pat_set(p, ws)?;
            let kind = if nb == b'B' {
                WordBoundKind::NotBoundary
            } else {
                WordBoundKind::Boundary
            };
            return pat_checked_part(p, Part::WordBound { set: sid, kind }, from);
        }
        if nb == b'0' {
            // `\0`, `\0d`, `\0dd`: a NUL followed by at most two octal digits (`\0123` is `\012` + `3`).
            let (next, v) = pcre_octal(&p.text, p.at + 1);
            p.at = next;
            return pcre_octal_part(p, u, v, from);
        }
        if (b'1'..=b'9').contains(&nb) {
            // PCRE2 reads every following digit as one decimal number. It is a backreference when it is
            // `\1`..`\9`, when its first digit is `8`/`9`, or when that many groups are already open;
            // otherwise the escape is octal and takes at most three digits (`\123456789` is `\123` + `456789`).
            let mut k = p.at + 1;
            let mut n: usize = 0;
            let mut over = false;
            while k < p.text.len() && p.text.as_bytes()[k] >= b'0' && p.text.as_bytes()[k] <= b'9' {
                let d = (p.text.as_bytes()[k] - b'0') as usize;
                if n > 65535 || n * 10 + d > 65535 {
                    over = true;
                } else {
                    n = n * 10 + d;
                }
                k += 1;
            }
            if n < 10 || nb >= b'8' || (!over && n <= p.captures) {
                if over {
                    return Err(Refused {
                        from,
                        to: k,
                        why: "subpattern number is too big".to_string(),
                    });
                }
                p.at = k;
                return pcre_push_ref(p, ast, n as u32, String::new(), from);
            }
            let (next, v) = pcre_octal(&p.text, p.at + 1);
            p.at = next;
            return pcre_octal_part(p, u, v, from);
        }
        if nb == b'g' && p.at + 2 < p.text.len() {
            // `\g` backreferences: `\g10`, `\g{10}`, `\g-1`, `\g{-1}`, `\g+1`, `\g{+1}`,
            // `\g{name}`. `\g<...>` and `\g'...'` are PCRE2 subroutine calls, not backreferences,
            // so refuse them explicitly rather than miscompiling them as backreferences.
            let g0 = p.text.as_bytes()[p.at + 2];
            if g0 == b'<' || g0 == b'\'' {
                return Err(Refused {
                    from,
                    to: p.at + 3,
                    why: "subroutine calls (`\\g<...>` / `\\g'...'`) are not supported".to_string(),
                });
            }
            if g0.is_ascii_digit() || g0 == b'+' || g0 == b'-' || g0 == b'{' {
                p.at += 2;
                let gb = p.text.as_bytes()[p.at];
                let mut delim: u8 = 0;
                if gb == b'{' {
                    delim = gb;
                    p.at += 1;
                }
                let close: u8 = if delim == b'{' { b'}' } else { 0 };
                let mut signed = false;
                let mut neg = false;
                let mut digits = false;
                if p.at < p.text.len() {
                    let sb = p.text.as_bytes()[p.at];
                    if sb == b'+' || sb == b'-' {
                        signed = true;
                        neg = sb == b'-';
                        p.at += 1;
                    } else if sb.is_ascii_digit() {
                        digits = true;
                    }
                }
                if digits || signed {
                    let num_at = p.at;
                    let mut num: usize = 0;
                    let mut over = false;
                    while p.at < p.text.len()
                        && p.text.as_bytes()[p.at] >= b'0'
                        && p.text.as_bytes()[p.at] <= b'9'
                    {
                        let d = (p.text.as_bytes()[p.at] - b'0') as usize;
                        if num > 65535 || num * 10 + d > 65535 {
                            over = true;
                        } else {
                            num = num * 10 + d;
                        }
                        p.at += 1;
                    }
                    if p.at == num_at {
                        return Err(Refused {
                            from,
                            to: p.at,
                            why: "a `\\g` backreference needs a group number or name".to_string(),
                        });
                    }
                    if over {
                        return Err(Refused {
                            from,
                            to: p.at,
                            why: "subpattern number is too big".to_string(),
                        });
                    }
                    if delim != 0 {
                        if pat_peek(p) != close {
                            return Err(Refused {
                                from,
                                to: p.at,
                                why: "a `\\g` backreference needs a closing delimiter".to_string(),
                            });
                        }
                        p.at += 1;
                    }
                    if num == 0 {
                        return Err(Refused {
                            from,
                            to: p.at,
                            why: "a `\\g` backreference needs a nonzero group number".to_string(),
                        });
                    }
                    let mut idx = num;
                    if signed {
                        if neg {
                            if num > p.captures {
                                return Err(Refused {
                                    from,
                                    to: p.at,
                                    why: "backreference to non-existent capture group".to_string(),
                                });
                            }
                            idx = p.captures + 1 - num;
                        } else {
                            idx = p.captures + num;
                        }
                    }
                    if idx == 0 || idx > 65535 {
                        return Err(Refused {
                            from,
                            to: p.at,
                            why: "a `\\g` backreference needs a nonzero group number".to_string(),
                        });
                    }
                    return pcre_push_ref(p, ast, idx as u32, String::new(), from);
                }
                if delim == 0 {
                    return Err(Refused {
                        from,
                        to: p.at,
                        why: "a `\\g` backreference needs a group number or name".to_string(),
                    });
                }
                let nstart = p.at;
                while pat_peek(p) != close && pat_peek(p) != PAT_END {
                    p.at += 1;
                }
                if pat_peek(p) != close || p.at == nstart {
                    return Err(Refused {
                        from,
                        to: p.at,
                        why: "a `\\g` backreference needs a group number or name".to_string(),
                    });
                }
                let name = p.text[nstart..p.at].to_string();
                p.at += 1;
                return pcre_push_ref(p, ast, 0, name, from);
            }
        }
        if nb == b'k' && p.at + 2 < p.text.len() {
            let delim = p.text.as_bytes()[p.at + 2];
            if delim == b'<' || delim == b'\'' || delim == b'{' {
                let close: u8 = if delim == b'<' {
                    b'>'
                } else if delim == b'{' {
                    b'}'
                } else {
                    b'\''
                };
                p.at += 3;
                let nstart = p.at;
                while pat_peek(p) != close && pat_peek(p) != PAT_END {
                    p.at += 1;
                }
                if pat_peek(p) != close || p.at == nstart {
                    return Err(Refused {
                        from,
                        to: p.at,
                        why: "named backreference needs `\\k<name>` or `\\k'name'`".to_string(),
                    });
                }
                let name = p.text[nstart..p.at].to_string();
                p.at += 1;
                return pcre_push_ref(p, ast, 0, name, from);
            }
        }
    }
    let item = pat_escape(p, u, true)?;
    pat_symbol(p, item.set, from)
}

/// Resolve named backreferences and reject references to non-existent capture groups.
pub(crate) fn pcre_validate_refs(p: &Parser, ast: &mut PcreAst) -> Result<(), Refused> {
    for i in 0..ast.refs.len() {
        let from = ast.refs[i].from;
        let to = ast.refs[i].to;
        let node_id = ast.refs[i].node;
        let mut idx = ast.refs[i].idx as usize;
        if idx == 0 {
            let found: usize = match ast.cap_alias_map.get(&ast.refs[i].name).copied() {
                Some(v) => v as usize,
                None => 0,
            };
            if found == 0 {
                return Err(Refused {
                    from,
                    to,
                    why: "backreference to unknown capture group name".to_string(),
                });
            }
            idx = found;
            if let Part::Backref { icase, unicode, .. } = &ast.nodes[node_id] {
                ast.nodes[node_id] = Part::Backref {
                    idx: idx as u32,
                    icase: *icase,
                    unicode: *unicode,
                };
            }
        } else if idx > p.captures {
            return Err(Refused {
                from,
                to,
                why: "backreference to non-existent capture group".to_string(),
            });
        }
    }
    Ok(())
}
