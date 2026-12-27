//! The reader's frame machine: one `Frame` per open group, `pat_tree` walking the text once, the
//! groups and inline flags it opens, quantifiers, and the atoms that are one scalar, `.`, `^`/`$`
//! or a word boundary. Character classes are in `parse/classes.blood`, escapes in `parse/escapes.blood`, and the scalar sets
//! they name are in `regex_parse_sets.blood`.
use crate::*;

/// One part, returning its index.
pub(crate) fn pat_part(p: &mut Parser, v: Part) -> usize {
    let id = p.parts.len();
    p.parts.push(v);
    id
}

/// Hash of a canonical (sorted, disjoint, merged) scalar set.
pub(crate) fn pat_set_hash(s: &Set) -> usize {
    let mut h = FNV_BASIS;
    let n = s.ranges.len();
    h = (h ^ n).wrapping_mul(FNV_PRIME);
    for i in 0..n {
        let r = s.ranges[i];
        h = (h ^ r.lo).wrapping_mul(FNV_PRIME);
        h = (h ^ r.hi).wrapping_mul(FNV_PRIME);
    }
    h
}

/// Whether two canonical scalar sets hold the exact same ranges.
pub(crate) fn pat_set_eq(a: &Set, b: &Set) -> bool {
    let n = a.ranges.len();
    if n != b.ranges.len() {
        return false;
    }
    for i in 0..n {
        let ra = a.ranges[i];
        let rb = b.ranges[i];
        if ra.lo != rb.lo || ra.hi != rb.hi {
            return false;
        }
    }
    true
}

pub(crate) const PAT_SET_INDEX_MIN: usize = 16;

pub(crate) fn pat_set_index_rebuild(p: &mut Parser, cap: usize) {
    let mut table: Vec<usize> = Vec::with_capacity(cap);
    for _i in 0..cap {
        table.push(0);
    }
    let mask = cap - 1;
    let n = p.sets.len();
    for i in 0..n {
        let h = p.set_hashes[i];
        let mut slot = h & mask;
        while table[slot] != 0 {
            slot = (slot + 1) & mask;
        }
        table[slot] = i + 1;
    }
    p.set_index = table;
}

/// Intern one atom's canonical set, deduplicating identical sets in `p.sets` and refusing a
/// new distinct atom as soon as the active budget's distinct-atom cap is reached.
pub(crate) fn pat_set(p: &mut Parser, s: Set) -> Result<usize, Refused> {
    let h = pat_set_hash(&s);
    let n = p.sets.len();
    let cap = p.set_index.len();
    let mut slot: usize = 0;
    if cap == 0 {
        for i in 0..n {
            if p.set_hashes[i] == h && pat_set_eq(&p.sets[i], &s) {
                return Ok(i);
            }
        }
    } else {
        let mask = cap - 1;
        slot = h & mask;
        loop {
            let entry = p.set_index[slot];
            if entry == 0 {
                break;
            }
            let idx = entry - 1;
            if p.set_hashes[idx] == h && pat_set_eq(&p.sets[idx], &s) {
                return Ok(idx);
            }
            slot = (slot + 1) & mask;
        }
    }
    let max_atoms = pat_max_atoms(p.budget);
    if n >= max_atoms {
        return Err(Refused {
            from: 0,
            to: p.text.len(),
            why: format!("a pattern may name at most {max_atoms} distinct atoms"),
        });
    }
    p.sets.push(s);
    p.set_hashes.push(h);
    if cap == 0 {
        if n + 1 >= PAT_SET_INDEX_MIN {
            pat_set_index_rebuild(p, PAT_SET_INDEX_MIN * 4);
        }
    } else {
        p.set_index[slot] = n + 1;
        if (n + 1) * 2 >= cap && n + 1 < max_atoms {
            pat_set_index_rebuild(p, cap * 2);
        }
    }
    Ok(n)
}

/// One atom as a part.
pub(crate) fn pat_symbol(p: &mut Parser, s: Set, from: usize) -> Result<usize, Refused> {
    let id = pat_set(p, s)?;
    pat_checked_part(p, Part::Sym { set: id }, from)
}

/// `x` ignores Unicode space and `#` comments, including between digits.
/// PCRE's `x` keeps the narrower ASCII rule.
pub(crate) fn pat_skip_ws(p: &mut Parser) {
    if !p.flags.extended {
        return;
    }
    while p.at < p.text.len() {
        let b = p.text.as_bytes()[p.at];
        if (9..=13).contains(&b) || b == b' ' {
            p.at += 1;
        } else if b == b'#' {
            while p.at < p.text.len() && p.text.as_bytes()[p.at] != b'\n' {
                p.at += 1;
            }
        } else if b >= 128 && !p.pcre_mode && is_whitespace(scalar_at(&p.text, p.at)) {
            p.at += scalar_len(b);
        } else {
            break;
        }
    }
}

/// Within class items and escapes only the default dialect ignores spacing.
pub(crate) fn pat_token_gap(p: &mut Parser) {
    if !p.pcre_mode {
        pat_skip_ws(p);
    }
}

/// Whether byte `b` begins an inline flag list inside `(?...)`.
pub(crate) fn pat_is_flag(b: u8) -> bool {
    b == 105 || b == 117 || b == 115 || b == 109 || b == 120 || b == 85 || b == 45
}

/// Reserve a 1-based capture index in open-paren order within the active budget.
pub(crate) fn pat_alloc_capture(
    p: &mut Parser,
    open: usize,
    name: String,
) -> Result<usize, Refused> {
    let cap_limit = pat_max_captures(p.budget);
    if p.captures >= cap_limit {
        return Err(Refused {
            from: open,
            to: open + 1,
            why: format!("a pattern may name at most {cap_limit} capture groups"),
        });
    }
    p.captures += 1;
    if !name.is_empty() {
        if !p.capture_name_set.is_empty() {
            let _ = p.capture_name_set.insert(name.clone());
        } else if p.capture_names.len() >= 16 {
            for i in 0..p.capture_names.len() {
                let prev_n = &p.capture_names[i];
                if !prev_n.is_empty() {
                    let _ = p.capture_name_set.insert(prev_n.to_string());
                }
            }
            let _ = p.capture_name_set.insert(name.clone());
        }
    }
    p.capture_names.push(name);
    Ok(p.captures)
}

/// Rust regex uses Unicode Alphabetic at the start, Alphanumeric thereafter. Identifiers
/// are syntax, independent of a caller's custom character classes or `(?-u)`.
pub(crate) fn pat_valid_name(name: &str) -> bool {
    let mut alpha = pat_none();
    let mut numbers = pat_none();
    if !is_ascii(name.as_bytes()) {
        let Some(rs) = lookup_script_chars("Alphabetic") else {
            return false;
        };
        alpha = Set { ranges: rs };
        numbers = Set {
            ranges: general_ranges("N"),
        };
    }
    let mut i: usize = 0;
    while i < name.len() {
        let b = name.as_bytes()[i];
        if b < 128 {
            if b != b'_'
                && !is_ascii_alpha(b)
                && (i == 0 || !(is_ascii_digit(b) || b == b'.' || b == b'[' || b == b']'))
            {
                return false;
            }
        } else {
            let c = scalar_at(name, i) as usize;
            if !pat_holds(&alpha, c) && (i == 0 || !pat_holds(&numbers, c)) {
                return false;
            }
        }
        i += scalar_len(b);
    }
    true
}

/// Read `name>` of a `(?<name>...)` or `(?P<name>...)` capture group.
pub(crate) fn pat_cap_name(p: &mut Parser, open: usize) -> Result<String, Refused> {
    let start = p.at;
    while pat_peek(p) != 62 && pat_peek(p) != PAT_END {
        p.at += 1;
    }
    if pat_peek(p) != 62 {
        return Err(Refused {
            from: open,
            to: p.at,
            why: "a capture group name needs `>`".to_string(),
        });
    }
    if p.at == start {
        return Err(Refused {
            from: open,
            to: p.at + 1,
            why: "a capture group name may not be empty".to_string(),
        });
    }
    if p.pcre_mode {
        // Branch resets can reuse names. PCRE checks uniqueness against the allocated slot.
        for i in start..p.at {
            let c = p.text.as_bytes()[i];
            if !is_ascii_alpha(c) && c != b'_' && (i == start || !is_ascii_digit(c)) {
                return Err(Refused {
                    from: start,
                    to: p.at,
                    why: "a capture group name must match [A-Za-z_][A-Za-z0-9_]*".to_string(),
                });
            }
        }
        let name = p.text[start..p.at].to_string();
        p.at += 1;
        return Ok(name);
    }
    if !pat_valid_name(&p.text[start..p.at]) {
        return Err(Refused {
            from: start,
            to: p.at,
            why: "invalid capture group name".to_string(),
        });
    }
    let name = p.text[start..p.at].to_string();
    if !p.capture_name_set.is_empty() {
        if p.capture_name_set.contains(&name) {
            return Err(Refused {
                from: start,
                to: p.at,
                why: "duplicate capture group name".to_string(),
            });
        }
    } else {
        for i in 0..p.capture_names.len() {
            if p.capture_names[i] == name {
                return Err(Refused {
                    from: start,
                    to: p.at,
                    why: "duplicate capture group name".to_string(),
                });
            }
        }
    }
    p.at += 1;
    Ok(name)
}

/// The same frame stack and Part arena serve both dialects. PCRE adds side tables for
/// references and branch-reset captures; the regular path only builds p.parts.
pub(crate) fn pat_tree(p: &mut Parser, u: &Unicode, ast: &mut PcreAst) -> Result<usize, Refused> {
    let mut stack = Vec::new();
    let mut frame = pat_frame(0, p.flags, FrameKind::Plain);
    loop {
        pat_skip_ws(p);
        let b = pat_peek(p);
        if b == PAT_END {
            if !stack.is_empty() {
                return Err(Refused {
                    from: frame.open,
                    to: p.at,
                    why: "a group needs `)`".to_string(),
                });
            }
            return pat_frame_part(p, &mut frame);
        } else if b == b'|' {
            p.at += 1;
            if let FrameKind::BranchReset {
                base_caps,
                max_caps,
            } = frame.kind
            {
                let next_max: usize = if p.captures > max_caps {
                    p.captures
                } else {
                    max_caps
                };
                p.captures = base_caps;
                frame.kind = FrameKind::BranchReset {
                    base_caps,
                    max_caps: next_max,
                };
            }
            frame.alts.push(Vec::new());
            continue;
        } else if b == b'(' {
            pat_open(p, &mut stack, &mut frame, ast)?;
            continue;
        } else if b == b')' {
            frame = pat_close(p, &mut stack, frame, ast)?;
            continue;
        } else if p.pcre_mode
            && b == b'\\'
            && p.at + 1 < p.text.len()
            && (p.text.as_bytes()[p.at + 1] == b'Q' || p.text.as_bytes()[p.at + 1] == b'E')
        {
            pcre_quote(p, u, &mut frame)?;
            continue;
        }
        let atom_unicode = p.flags.unicode;
        let atom = if p.pcre_mode && b == b'\\' {
            let in_look = pcre_in_lookaround(&stack, frame.kind);
            pcre_parse_backslash(p, u, ast, p.at, in_look)?
        } else {
            pat_atom(p, u)?
        };
        let part = pat_quantified(p, atom, 0, &mut frame.repeat_depth)?;
        if pat_single_symbol(&p.parts, part) {
            frame.sym_unicode = atom_unicode;
        }
        pat_push_item(&mut frame, part);
    }
}

pub(crate) fn pat_push_item(frame: &mut Frame, item: usize) {
    let mut kids = frame.alts.pop().unwrap();
    kids.push(item);
    frame.alts.push(kids);
}

pub(crate) fn pat_capture_frame(
    p: &mut Parser,
    ast: &mut PcreAst,
    open: usize,
    name: String,
) -> Result<Frame, Refused> {
    let stored = name.clone();
    let idx: usize = if p.pcre_mode {
        pcre_alloc_capture(p, ast, open, stored)? as usize
    } else {
        pat_alloc_capture(p, open, stored)?
    };
    let mut frame = pat_frame(open, p.flags, FrameKind::Capture { idx });
    frame.name = name;
    Ok(frame)
}

/// Handle `(`: capturing, non-capturing, named, inline flags, comments, and lookarounds.
pub(crate) fn pat_open(
    p: &mut Parser,
    stack: &mut Vec<Frame>,
    frame: &mut Frame,
    ast: &mut PcreAst,
) -> Result<(), Refused> {
    let open = p.at;
    if !p.pcre_mode && stack.len() + 1 >= PAT_DEPTH {
        return Err(Refused {
            from: open,
            to: open + 1,
            why: "groups nest too deep".to_string(),
        });
    }
    p.at += 1;
    if pat_peek(p) != b'?' {
        if p.pcre_mode {
            pcre_check_nest(stack.len(), open)?;
        }
        let capture = pat_capture_frame(p, ast, open, String::new())?;
        stack.push(frame.clone());
        *frame = capture;
        return Ok(());
    }
    p.at += 1;
    let kind = pat_peek(p);
    if p.pcre_mode && kind == b'#' {
        p.at += 1;
        while p.at < p.text.len() {
            let cb = p.text.as_bytes()[p.at];
            if cb == b'\\' && p.at + 1 < p.text.len() {
                p.at += 2;
            } else if cb == b')' {
                p.at += 1;
                return Ok(());
            } else {
                p.at += 1;
            }
        }
        return Err(Refused {
            from: open,
            to: p.at,
            why: "an unclosed inline comment `(?#...)`".to_string(),
        });
    }
    if kind == b':' {
        if p.pcre_mode {
            pcre_check_nest(stack.len(), open)?;
        }
        p.at += 1;
        stack.push(frame.clone());
        *frame = pat_frame(open, p.flags, FrameKind::Plain);
        return Ok(());
    }
    if pat_is_flag(kind) || (!p.pcre_mode && kind == b'R') {
        let next = pat_flags(p, p.flags)?;
        if pat_peek(p) == b':' {
            if p.pcre_mode {
                pcre_check_nest(stack.len(), open)?;
            }
            p.at += 1;
            stack.push(frame.clone());
            *frame = pat_frame(open, p.flags, FrameKind::Plain);
            p.flags = next;
        } else {
            p.at += 1;
            p.flags = next;
        }
        return Ok(());
    }
    if p.pcre_mode {
        pcre_check_nest(stack.len(), open)?;
    }
    if kind == b'=' {
        if !p.pcre_mode {
            return Err(Refused {
                from: open,
                to: p.at + 1,
                why: "`(?=...)` is refused; only `(?!X)` with one symbol".to_string(),
            });
        }
        p.at += 1;
        stack.push(frame.clone());
        *frame = pat_frame(
            open,
            p.flags,
            FrameKind::Look {
                kind: PcreLookKind::PosAhead,
            },
        );
        return Ok(());
    }
    if kind == b'!' {
        p.at += 1;
        stack.push(frame.clone());
        let assertion = if p.pcre_mode {
            FrameKind::Look {
                kind: PcreLookKind::NegAhead,
            }
        } else {
            FrameKind::Not
        };
        *frame = pat_frame(open, p.flags, assertion);
        return Ok(());
    }
    if p.pcre_mode && kind == b'>' {
        p.at += 1;
        stack.push(frame.clone());
        *frame = pat_frame(open, p.flags, FrameKind::Atomic);
        return Ok(());
    }
    if p.pcre_mode && kind == b'|' {
        p.at += 1;
        let bc = p.captures;
        stack.push(frame.clone());
        *frame = pat_frame(
            open,
            p.flags,
            FrameKind::BranchReset {
                base_caps: bc,
                max_caps: bc,
            },
        );
        return Ok(());
    }
    if kind == b'<' {
        p.at += 1;
        let after = pat_peek(p);
        if !p.pcre_mode && (after == b'=' || after == b'!') {
            return Err(Refused {
                from: open,
                to: p.at + 1,
                why: "lookbehind is refused".to_string(),
            });
        }
        if after == b'=' {
            p.at += 1;
            stack.push(frame.clone());
            *frame = pat_frame(
                open,
                p.flags,
                FrameKind::Look {
                    kind: PcreLookKind::PosBehind,
                },
            );
            return Ok(());
        }
        if after == b'!' {
            p.at += 1;
            stack.push(frame.clone());
            *frame = pat_frame(
                open,
                p.flags,
                FrameKind::Look {
                    kind: PcreLookKind::NegBehind,
                },
            );
            return Ok(());
        }
        let name = pat_cap_name(p, open)?;
        let capture = pat_capture_frame(p, ast, open, name)?;
        stack.push(frame.clone());
        *frame = capture;
        return Ok(());
    }
    if kind == b'P' {
        p.at += 1;
        let pk = pat_peek(p);
        if p.pcre_mode && pk == b'=' {
            p.at += 1;
            let nstart = p.at;
            while pat_peek(p) != b')' && pat_peek(p) != PAT_END {
                p.at += 1;
            }
            if pat_peek(p) != b')' || p.at == nstart {
                return Err(Refused {
                    from: open,
                    to: p.at,
                    why: "named backreference needs `(?P=name)`".to_string(),
                });
            }
            let name = p.text[nstart..p.at].to_string();
            p.at += 1;
            let nid = pcre_push_ref(p, ast, 0, name, open)?;
            let part = pat_quantified(p, nid, 0, &mut frame.repeat_depth)?;
            pat_push_item(frame, part);
            return Ok(());
        }
        if pk != b'<' {
            if !p.pcre_mode {
                return Err(Refused {
                    from: open,
                    to: p.at + 1,
                    why: "only `(?P<name>...)` is supported here".to_string(),
                });
            }
            return Err(Refused {
                from: open,
                to: p.at + 1,
                why: "only `(?P<name>...)` and `(?P=name)` are supported here".to_string(),
            });
        }
        p.at += 1;
        let name = pat_cap_name(p, open)?;
        let capture = pat_capture_frame(p, ast, open, name)?;
        stack.push(frame.clone());
        *frame = capture;
        return Ok(());
    }
    Err(Refused {
        from: open,
        to: p.at + 1,
        why: "an unknown group prefix is refused".to_string(),
    })
}

/// Handle `)`: close the current group, wrap in Capture/Look, and parse trailing quantifier.
pub(crate) fn pat_close(
    p: &mut Parser,
    stack: &mut Vec<Frame>,
    mut frame: Frame,
    ast: &mut PcreAst,
) -> Result<Frame, Refused> {
    if stack.is_empty() {
        return Err(Refused {
            from: p.at,
            to: p.at + 1,
            why: "an unmatched `)`".to_string(),
        });
    }
    let nested = frame.repeat_depth;
    let outer_flags = frame.outer;
    let kind = frame.kind;
    let had_top_alt = frame.alts.len() > 1;
    let sym_unicode = frame.sym_unicode;
    let body = pat_frame_part(p, &mut frame)?;
    p.at += 1;
    p.flags = outer_flags;
    let wrapped: usize = match kind {
        FrameKind::Not => pat_assert(p, frame.open, body, sym_unicode)?,
        FrameKind::Plain => body,
        FrameKind::BranchReset { max_caps, .. } => {
            if max_caps > p.captures {
                p.captures = max_caps;
            }
            body
        }
        FrameKind::Capture { idx } => {
            if p.pcre_mode {
                pcre_record_body(p, ast, idx - 1, body)?;
            }
            let name = frame.name;
            pat_checked_part(p, Part::Capture { idx, name, body }, p.at)?
        }
        FrameKind::Atomic => pat_checked_part(p, Part::Atomic { body }, p.at)?,
        FrameKind::Look { kind: lk } => {
            if had_top_alt && matches!(lk, PcreLookKind::PosBehind | PcreLookKind::NegBehind) {
                ast.look_top_alts.push(body);
                if !ast.look_top_alt_set.is_empty() {
                    let _ = ast.look_top_alt_set.insert(body);
                } else if ast.look_top_alts.len() > 16 {
                    for k in 0..ast.look_top_alts.len() {
                        let _ = ast.look_top_alt_set.insert(ast.look_top_alts[k]);
                    }
                }
            }
            pat_checked_part(p, Part::Look { kind: lk, body }, p.at)?
        }
    };
    let mut parent = stack.pop().unwrap();
    let part = pat_quantified(p, wrapped, nested, &mut parent.repeat_depth)?;
    if matches!(kind, FrameKind::Plain) && pat_single_symbol(&p.parts, part) {
        parent.sym_unicode = sym_unicode;
    }
    pat_push_item(&mut parent, part);
    Ok(parent)
}

/// Check the PCRE arena limit before inserting a node, including synthetic alternatives.
pub(crate) fn pat_checked_part(p: &mut Parser, node: Part, at: usize) -> Result<usize, Refused> {
    if p.pcre_mode && p.parts.len() >= PCRE_MAX_NODES {
        return Err(Refused {
            from: at,
            to: at,
            why: "pattern exceeds the 16384 AST node budget".to_string(),
        });
    }
    Ok(pat_part(p, node))
}

/// A frame's alternatives, as one part. Pop in source order to transfer each series to its node.
pub(crate) fn pat_frame_part(p: &mut Parser, frame: &mut Frame) -> Result<usize, Refused> {
    let mut pending = Vec::new();
    for _i in 0..frame.alts.len() {
        pending.push(frame.alts.pop().unwrap());
    }
    let mut choices: Vec<usize> = Vec::new();
    for _i in 0..pending.len() {
        let kids = pending.pop().unwrap();
        if kids.is_empty() {
            choices.push(pat_checked_part(p, Part::Nothing, p.at)?);
        } else if kids.len() == 1 {
            choices.push(kids[0]);
        } else {
            choices.push(pat_checked_part(p, Part::Series { kids }, p.at)?);
        }
    }
    if choices.len() == 1 {
        Ok(choices[0])
    } else {
        p.has_choice = true;
        pat_checked_part(p, Part::Choice { kids: choices }, p.at)
    }
}

/// `(?!X)`, where `X` must be one class or scalar parsed with `Flags.unicode == unicode`.
pub(crate) fn pat_assert(
    p: &mut Parser,
    open: usize,
    inner: usize,
    unicode: bool,
) -> Result<usize, Refused> {
    let set: usize;
    if pat_single_symbol(&p.parts, inner) {
        match &p.parts[inner] {
            Part::Sym { set: s } => {
                set = *s;
            }
            _ => {
                set = 0;
            }
        }
    } else {
        return Err(Refused {
            from: open,
            to: p.at,
            why: "an assertion may name one class or scalar, no more".to_string(),
        });
    }
    Ok(pat_part(p, Part::Not { set, unicode }))
}

/// Whether part `i` is one `Sym`, which an assertion and a possessive repeat need.
pub(crate) fn pat_single_symbol(parts: &[Part], i: usize) -> bool {
    matches!(parts[i], Part::Sym { .. })
}

/// The flags of a `(?..` prefix, up to the `:` or `)` that ends them, starting from `cur` so
/// untouched flags are preserved (e.g. `(?i)(?-u)` keeps `i` on). `-` clears subsequent flags.
pub(crate) fn pat_flags(p: &mut Parser, cur: Flags) -> Result<Flags, Refused> {
    let mut f = cur;
    let mut negate = false;
    let mut seen_after_dash = false;
    let mut seen: usize = 0;
    Ok(loop {
        let b = pat_peek(p);
        if !p.pcre_mode && b != b'-' && (pat_is_flag(b) || b == b'R') {
            // Each supported letter has a distinct low-six-bit index (including U and u).
            let bit = 1 << (b as usize & 63);
            if (seen & bit) != 0 {
                return Err(Refused {
                    from: p.at,
                    to: p.at + 1,
                    why: "duplicate flag".to_string(),
                });
            }
            seen |= bit;
        }
        if b == 105 {
            f.icase = !negate;
            if negate {
                seen_after_dash = true;
            }
            p.at += 1;
        } else if b == 117 {
            f.unicode = !negate;
            if negate {
                seen_after_dash = true;
            }
            p.at += 1;
        } else if b == 115 {
            f.dotall = !negate;
            if negate {
                seen_after_dash = true;
            }
            p.at += 1;
        } else if b == 109 {
            f.multiline = !negate;
            if negate {
                seen_after_dash = true;
            }
            p.at += 1;
        } else if b == b'R' && !p.pcre_mode {
            f.crlf = !negate;
            if negate {
                seen_after_dash = true;
            }
            p.at += 1;
        } else if b == 120 {
            f.extended = !negate;
            if negate {
                seen_after_dash = true;
            }
            p.at += 1;
        } else if b == 85 {
            f.swap_greed = !negate;
            if negate {
                seen_after_dash = true;
            }
            p.at += 1;
        } else if b == 45 {
            if negate {
                return Err(Refused {
                    from: p.at,
                    to: p.at + 1,
                    why: "flag negation `-` may appear only once".to_string(),
                });
            }
            negate = true;
            p.at += 1;
        } else if b == 58 || b == 41 {
            if negate && !seen_after_dash {
                return Err(Refused {
                    from: p.at - 1,
                    to: p.at,
                    why: "dangling flag negation `-`".to_string(),
                });
            }
            break f;
        } else {
            return Err(Refused {
                from: p.at,
                to: p.at + 1,
                why: "only `i`, `m`, `R`, `s`, `u`, `x` and `U` are flags here".to_string(),
            });
        }
        continue;
    })
}

/// Whether `id` contains any explicit capture group (`Part.Capture`).
pub(crate) fn pat_has_capture(parts: &[Part], id: usize) -> bool {
    match &parts[id] {
        Part::Capture { .. } => true,
        Part::Series { kids } | Part::Choice { kids } => {
            for k in 0..kids.len() {
                if pat_has_capture(parts, kids[k]) {
                    return true;
                }
            }
            false
        }
        Part::Repeat { body, .. } => pat_has_capture(parts, *body),
        _ => false,
    }
}

/// Group depth alone does not bound a chain such as `a***...`. Charge each repetition
/// on the path through this atom, never siblings such as the thousand `a?`s in a series.
pub(crate) const PAT_REPEAT_DEPTH: usize = 250;

pub(crate) fn pat_quantified(
    p: &mut Parser,
    atom: usize,
    nested: usize,
    deepest: &mut usize,
) -> Result<usize, Refused> {
    let mut depth = nested;
    let mut cur = atom;
    loop {
        if p.pcre_mode {
            pcre_skip_ws_and_empty_quotes(p);
        } else {
            pat_skip_ws(p);
        }
        let b = pat_peek(p);
        let mut min: usize = 1;
        let mut max: usize = 1;
        let bounded = b == 123;
        if b == 63 {
            min = 0;
            p.at += 1;
        } else if b == 42 {
            min = 0;
            max = usize::MAX;
            p.at += 1;
        } else if b == 43 {
            max = usize::MAX;
            p.at += 1;
        } else if bounded && (!p.pcre_mode || pcre_is_brace_quant_syntax(&p.text, p.at)) {
            min = 0;
            max = 0;
            if p.pcre_mode {
                pcre_parse_bounds(p, &mut min, &mut max)?;
            } else {
                pat_bounds(p, &mut min, &mut max)?;
            }
        } else {
            break;
        }
        pat_skip_ws(p);
        if !p.pcre_mode && depth >= PAT_REPEAT_DEPTH {
            return Err(Refused {
                from: p.at - 1,
                to: p.at,
                why: "repetitions nest too deep".to_string(),
            });
        }
        depth += 1;
        let q = pat_peek(p);
        let possessive = q == b'+' && (p.pcre_mode || !matches!(p.budget, BudgetMode::Runtime));
        let has_qmark = q == 63;
        if possessive || has_qmark {
            p.at += 1;
        }
        if possessive && !p.pcre_mode && !pat_single_symbol(&p.parts, cur) {
            return Err(Refused {
                from: p.at - 1,
                to: p.at,
                why: "a possessive repeat needs one class or scalar, not a group".to_string(),
            });
        }
        let lazy = if possessive {
            false
        } else if has_qmark {
            !p.flags.swap_greed
        } else {
            p.flags.swap_greed
        };
        if p.pcre_mode {
            pcre_skip_ws_and_empty_quotes(p);
            let after = pat_peek(p);
            if after == b'*'
                || after == b'+'
                || after == b'?'
                || (after == b'{' && pcre_is_brace_quant_syntax(&p.text, p.at))
            {
                return Err(Refused {
                    from: p.at,
                    to: p.at + 1,
                    why: "quantifier does not follow a repeatable item".to_string(),
                });
            }
            return pat_checked_part(
                p,
                Part::Repeat {
                    body: cur,
                    min,
                    max,
                    lazy,
                    possessive,
                },
                p.at,
            );
        }
        if lazy {
            p.has_lazy = true;
        }
        if matches!(p.budget, BudgetMode::Runtime) && matches!(p.parts[cur], Part::Nothing) {
        } else if matches!(p.budget, BudgetMode::Runtime)
            && !possessive
            && min == max
            && min != usize::MAX
        {
            let mut collapsed = false;
            if let Part::Repeat {
                body: ib,
                min: imin,
                max: imax,
                possessive: false,
                lazy: ilazy,
            } = &p.parts[cur]
                && *imin == *imax
                && *imin != usize::MAX
                && !pat_has_capture(&p.parts, *ib)
            {
                let prod = pat_saturating_mul(*imin, min);
                cur = pat_part(
                    p,
                    Part::Repeat {
                        body: *ib,
                        min: prod,
                        max: prod,
                        possessive: false,
                        lazy: lazy || *ilazy,
                    },
                );
                collapsed = true;
            }
            if !collapsed {
                cur = pat_part(
                    p,
                    Part::Repeat {
                        body: cur,
                        min,
                        max,
                        possessive,
                        lazy,
                    },
                );
            }
        } else {
            cur = pat_part(
                p,
                Part::Repeat {
                    body: cur,
                    min,
                    max,
                    possessive,
                    lazy,
                },
            );
        }
        if !matches!(p.budget, BudgetMode::Runtime) {
            break;
        }
    }
    if depth > *deepest {
        *deepest = depth;
    }
    Ok(cur)
}

/// Space around a decimal is legal even outside `x`. Only `x` admits comments and
/// space between digits, or between the comma and a missing upper bound.
pub(crate) fn pat_bound_space(p: &mut Parser) {
    pat_skip_ws(p);
    while p.at < p.text.len() && is_whitespace(scalar_at(&p.text, p.at)) {
        p.at += scalar_len(p.text.as_bytes()[p.at]);
    }
}

/// `{m}`, `{m,}` or `{m,n}` at the cursor, into `min` and `max`.
pub(crate) fn pat_bounds(p: &mut Parser, min: &mut usize, max: &mut usize) -> Result<(), Refused> {
    let from = p.at;
    p.at += 1;
    pat_bound_space(p);
    let low = p.at;
    let m = pat_decimal(p)?;
    let has_min = p.at > low;
    pat_bound_space(p);
    if pat_peek(p) == 125 {
        if !has_min {
            return Err(Refused {
                from,
                to: p.at + 1,
                why: "a repetition bound needs a number".to_string(),
            });
        }
        *min = m;
        *max = m;
        p.at += 1;
    } else if pat_peek(p) == 44 {
        if !has_min {
            return Err(Refused {
                from,
                to: p.at + 1,
                why: "a repetition bound needs a number".to_string(),
            });
        }
        p.at += 1;
        pat_skip_ws(p);
        *min = m;
        *max = usize::MAX;
        if pat_peek(p) != b'}' {
            pat_bound_space(p);
            let start = p.at;
            *max = pat_decimal(p)?;
            if start == p.at {
                return Err(Refused {
                    from,
                    to: p.at,
                    why: "a repetition bound needs a number".to_string(),
                });
            }
            pat_bound_space(p);
        }
        if pat_peek(p) != 125 {
            return Err(Refused {
                from,
                to: p.at,
                why: "a repetition bound needs `}`".to_string(),
            });
        }
        p.at += 1;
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
            why: "a repetition bound needs `}`".to_string(),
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

/// A decimal number at the cursor, or 0. A bound past `std.u32.MAX` is refused rather than silently
/// clamped: no automaton can honor it, and dropping digits once turned `a{10000000000,1000000000}`
/// into a bound that still looked valid.
pub(crate) fn pat_decimal(p: &mut Parser) -> Result<usize, Refused> {
    let from = p.at;
    let mut v: usize = 0;
    while pat_peek(p) >= 48 && pat_peek(p) <= 57 {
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
        pat_token_gap(p);
    }
    Ok(v)
}

/// One atom at the cursor, which is never `(` or `)`.
pub(crate) fn pat_atom(p: &mut Parser, u: &Unicode) -> Result<usize, Refused> {
    let b = pat_peek(p);
    let from = p.at;
    if b == 91 {
        let s = pat_class(p, u)?;
        pat_symbol(p, s, from)
    } else if b == 46 {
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
    } else if b == b'$' || b == b'^' {
        p.at += 1;
        let anchor = if p.flags.multiline {
            p.has_multiline = true;
            if b == b'^' {
                Part::LineStart { crlf: p.flags.crlf }
            } else {
                Part::LineEnd { crlf: p.flags.crlf }
            }
        } else if b == b'^' {
            Part::AtStart
        } else if p.pcre_mode {
            // PCRE2's plain `$` also matches before one final newline, exactly as `\Z` does.
            Part::EndTextOptNl { crlf: p.flags.crlf }
        } else {
            Part::AtEnd
        };
        pat_checked_part(p, anchor, from)
    } else if b == b'\\' {
        if p.at + 1 < p.text.len() {
            let nb = p.text.as_bytes()[p.at + 1];
            if nb == 65 {
                p.at += 2;
                return pat_checked_part(p, Part::AtStart, from);
            } else if nb == 122 {
                p.at += 2;
                return pat_checked_part(p, Part::AtEnd, from);
            } else if nb == 98 || nb == 66 || (!p.pcre_mode && (nb == 60 || nb == 62)) {
                p.at += 2;
                let ws = pat_word(p, u)?;
                if ws.ranges.is_empty() {
                    return Err(Refused {
                        from,
                        to: p.at,
                        why: "the pinned Unicode rows name no scalar for this class".to_string(),
                    });
                }
                let id = pat_set(p, ws)?;
                let mut kind = if nb == 98 {
                    WordBoundKind::Boundary
                } else if nb == 66 {
                    WordBoundKind::NotBoundary
                } else if nb == 60 {
                    WordBoundKind::Start
                } else {
                    WordBoundKind::End
                };
                // rg's extended word boundaries: `\b{start}`, `\b{end}`, `\b{start-half}` and
                // `\b{end-half}`. Any other brace stays the repetition it always was (`\b{2}`).
                if nb == 98 && pat_peek(p) == 123 {
                    let open = p.at;
                    let mut end = open + 1;
                    while end < p.text.len() && end - open <= 11 && p.text.as_bytes()[end] != 125 {
                        end += 1;
                    }
                    if end < p.text.len() && p.text.as_bytes()[end] == 125 {
                        let name = &p.text[open + 1..end];
                        if name == "start" {
                            kind = WordBoundKind::Start;
                            p.at = end + 1;
                        } else if name == "end" {
                            kind = WordBoundKind::End;
                            p.at = end + 1;
                        } else if name == "start-half" {
                            kind = WordBoundKind::StartHalf;
                            p.at = end + 1;
                        } else if name == "end-half" {
                            kind = WordBoundKind::EndHalf;
                            p.at = end + 1;
                        }
                    }
                }
                return pat_checked_part(p, Part::WordBound { set: id, kind }, from);
            }
        }
        let item = pat_escape(p, u, true)?;
        pat_symbol(p, item.set, from)
    } else if b == 42 || b == 43 || b == 63 {
        Err(Refused {
            from,
            to: from + 1,
            why: "a repetition has nothing before it to repeat".to_string(),
        })
    } else if b == b'{' && (!p.pcre_mode || pcre_is_brace_quant_syntax(&p.text, from)) {
        Err(Refused {
            from,
            to: from + 1,
            why: "a repetition bound has nothing before it to repeat".to_string(),
        })
    } else if b == PAT_END {
        Err(Refused {
            from,
            to: from,
            why: "the pattern ends where an atom belongs".to_string(),
        })
    } else {
        let c = scalar_at(&p.text, p.at) as usize;
        p.at += scalar_len(p.text.as_bytes()[p.at]);
        if !p.pcre_mode {
            pat_note_scalar(p, c);
            pat_note_nl(p, from, c);
            pat_note_cr(p, from, c);
            pat_note_nul(p, from, c);
        }
        let s = pat_folded(p, &pat_one(c), u)?;
        pat_symbol(p, s, from)
    }
}

/// One of the 14 strictly-ASCII POSIX bracket classes, or empty when `name` is unknown.
pub(crate) fn pat_posix(name: &str) -> Set {
    if name == "digit" {
        return pat_ascii_digit();
    }
    if name == "space" {
        return pat_ascii_space();
    }
    if name == "word" {
        return pat_ascii_word();
    }
    if name == "ascii" {
        return pat_single(0, 128);
    }
    if name == "lower" {
        return pat_single(97, 123);
    }
    if name == "upper" {
        return pat_single(65, 91);
    }
    if name == "graph" {
        return pat_single(33, 127);
    }
    if name == "print" {
        return pat_single(32, 127);
    }
    let mut out: Vec<Chars> = Vec::new();
    if name == "alnum" {
        out.push(Chars { lo: 48, hi: 58 });
        out.push(Chars { lo: 65, hi: 91 });
        out.push(Chars { lo: 97, hi: 123 });
    } else if name == "alpha" {
        out.push(Chars { lo: 65, hi: 91 });
        out.push(Chars { lo: 97, hi: 123 });
    } else if name == "blank" {
        out.push(Chars { lo: 9, hi: 10 });
        out.push(Chars { lo: 32, hi: 33 });
    } else if name == "cntrl" {
        out.push(Chars { lo: 0, hi: 32 });
        out.push(Chars { lo: 127, hi: 128 });
    } else if name == "punct" {
        out.push(Chars { lo: 33, hi: 48 });
        out.push(Chars { lo: 58, hi: 65 });
        out.push(Chars { lo: 91, hi: 97 });
        out.push(Chars { lo: 123, hi: 127 });
    } else if name == "xdigit" {
        out.push(Chars { lo: 48, hi: 58 });
        out.push(Chars { lo: 65, hi: 71 });
        out.push(Chars { lo: 97, hi: 103 });
    }
    Set { ranges: out }
}

/// PCRE2 UCP Unicode-aware POSIX bracket classes (`rg -P`), or empty when `name` is unknown.
pub(crate) fn pat_posix_ucp(p: &mut Parser, name: &str, u: &Unicode) -> Result<Set, Refused> {
    if name == "alpha" {
        p.ascii_fast = false;
        return pat_general(p, "L", u);
    }
    if name == "alnum" {
        p.ascii_fast = false;
        return Ok(pat_union(
            &pat_general(p, "L", u)?,
            &pat_general(p, "N", u)?,
        ));
    }
    if name == "ascii" {
        return Ok(pat_single(0, 128));
    }
    if name == "blank" {
        p.ascii_fast = false;
        return Ok(pat_pcre_hspace(true));
    }
    if name == "cntrl" {
        p.ascii_fast = false;
        return pat_general(p, "Cc", u);
    }
    if name == "digit" {
        p.ascii_fast = false;
        return pat_digit(p, u);
    }
    if name == "graph" {
        p.ascii_fast = false;
        return Ok(Set {
            ranges: pcre_graph_ranges(),
        });
    }
    if name == "lower" {
        p.ascii_fast = false;
        return pat_general(p, "Ll", u);
    }
    if name == "print" {
        p.ascii_fast = false;
        return Ok(Set {
            ranges: pcre_print_ranges(),
        });
    }
    if name == "punct" {
        p.ascii_fast = false;
        return Ok(pat_union(&pat_general(p, "P", u)?, &pat_posix("punct")));
    }
    if name == "space" {
        p.ascii_fast = false;
        return pat_space(p, u);
    }
    if name == "upper" {
        p.ascii_fast = false;
        return pat_general(p, "Lu", u);
    }
    if name == "word" {
        p.ascii_fast = false;
        return pat_word(p, u);
    }
    if name == "xdigit" {
        p.ascii_fast = false;
        return Ok(Set {
            ranges: hex_digit_ranges(),
        });
    }
    Ok(pat_none())
}

/// If the cursor sits on `[:name:]` or `[:^name:]` inside `[...]`, parse it; otherwise return
/// `None` so `pat_class_item` opens a nested character class.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ClassItem {
    pub(crate) set: Set,
    pub(crate) is_scalar: bool,
}

pub(crate) fn pat_try_posix(p: &mut Parser, u: &Unicode) -> Result<Option<Set>, Refused> {
    let start = p.at;
    if start + 1 >= p.text.len()
        || p.text.as_bytes()[start] != 91
        || p.text.as_bytes()[start + 1] != 58
    {
        return Ok(None);
    }
    let mut j = start + 2;
    let neg = j < p.text.len() && p.text.as_bytes()[j] == 94;
    if neg {
        j += 1;
    }
    let name_start = j;
    while j < p.text.len() {
        let b = p.text.as_bytes()[j];
        if b == 58 || b == 93 || b == 91 || b == 10 {
            break;
        }
        j += 1;
    }
    if j + 1 >= p.text.len() || p.text.as_bytes()[j] != 58 || p.text.as_bytes()[j + 1] != 93 {
        return Ok(None);
    }
    let name = &p.text[name_start..j].to_string();
    // A Unicode-mode POSIX class is the Unicode property: PCRE2 UCP (rg -P) and the Oniguruma
    // reading jq's regex builtins use both say [[:alpha:]] is every letter, not A-Z a-z.
    let base = if p.flags.unicode && (p.pcre_mode || p.posix_ucp) {
        pat_posix_ucp(p, name, u)?
    } else {
        pat_posix(name)
    };
    if base.ranges.is_empty() {
        return Err(Refused {
            from: start,
            to: j + 2,
            why: "unknown POSIX character class".to_string(),
        });
    }
    p.at = j + 2;
    if !p.flags.icase && name == "upper" {
        p.has_upper = true;
    }
    let folded = pat_folded(p, &base, u)?;
    let res = if neg {
        if p.flags.unicode {
            pat_complement(&folded)
        } else if pat_runtime_bytes(p) {
            pat_byte_complement(&folded)
        } else {
            pat_complement_to(&folded, 128)
        }
    } else {
        folded
    };
    Ok(Some(res))
}
