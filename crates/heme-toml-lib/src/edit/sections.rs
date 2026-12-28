//! `pkg/toml/edit/sections.blood`.
use crate::*;

pub(crate) fn section_last_entry_info(sec: &CstSection) -> Option<(Span, Span, Span)> {
    let mut i: u64 = sec.items.len() as u64;
    while i > 0 {
        i -= 1;
        if let Item::Entry(e) = &sec.items[i as usize] {
            return Some((e.line_span, e.indent_span, e.eol_span));
        }
    }
    None
}

pub(crate) fn section_has_dotted_prefix(sec: &CstSection, key: &str) -> bool {
    for item in sec.items.iter() {
        if let Item::Entry(e) = item {
            if e.keys.len() > 1 && e.keys[0].name == *key {
                return true;
            }
        }
    }
    false
}

/// Resolved insertion site and surrounding whitespace for appending an entry into section `si`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SectionInsertPoint {
    pub(crate) insert_at: u64,
    pub(crate) needs_leading_eol: bool,
    pub(crate) indent_start: u64,
    pub(crate) indent_end: u64,
    pub(crate) extra_trailing_eol: bool,
}

pub(crate) fn section_insert_point(src: &[u8], doc: &CstDoc, si: u64) -> SectionInsertPoint {
    if let Some((lspan, ispan, espan)) = section_last_entry_info(&doc.sections[si as usize]) {
        return SectionInsertPoint {
            insert_at: lspan.end,
            needs_leading_eol: espan.is_empty(),
            indent_start: ispan.start,
            indent_end: ispan.end,
            extra_trailing_eol: false,
        };
    }
    if si > 0 {
        let hspan: Span = doc.sections[si as usize].header_line_span;
        let heol: Span = doc.sections[si as usize].header_eol_span;
        return SectionInsertPoint {
            insert_at: hspan.end,
            needs_leading_eol: heol.is_empty(),
            indent_start: 0,
            indent_end: 0,
            extra_trailing_eol: false,
        };
    }
    // Root section has no entries yet.
    if doc.sections.len() > 1 {
        let at: u64 = doc.sections[1].start_offset;
        return SectionInsertPoint {
            insert_at: at,
            needs_leading_eol: at > 0 && src[(at - 1) as usize] != b'\n',
            indent_start: 0,
            indent_end: 0,
            extra_trailing_eol: true,
        };
    }
    // No sections at all (empty or comment-only document).
    SectionInsertPoint {
        insert_at: src.len() as u64,
        needs_leading_eol: !src.is_empty() && src[src.len() - 1] != b'\n',
        indent_start: 0,
        indent_end: 0,
        extra_trailing_eol: false,
    }
}

pub(crate) fn append_single_key_line(
    out: &mut Bytes,
    src: &[u8],
    indent_start: u64,
    indent_end: u64,
    needs_leading_eol: bool,
    key: &str,
    val_bytes: &[u8],
    eol: &[u8],
    extra_trailing_eol: bool,
) {
    if needs_leading_eol {
        rt::push_bytes(out, eol);
    }
    if indent_end > indent_start {
        rt::push_bytes(out, &src[indent_start as usize..indent_end as usize]);
    }
    write_toml_key_seg(out, key);
    rt::push_bytes(out, " = ".as_bytes());
    rt::push_bytes(out, val_bytes);
    rt::push_bytes(out, eol);
    if extra_trailing_eol {
        rt::push_bytes(out, eol);
    }
}

/// Insert `key_names = val_bytes` into an existing section `si`, matching its indent and EOL.
pub(crate) fn insert_entry_in_section(
    src: &[u8],
    doc: &CstDoc,
    si: u64,
    key_names: &[Str],
    val_bytes: &[u8],
) -> Bytes {
    let eol = eol_bytes(doc.crlf);
    let pt: SectionInsertPoint = section_insert_point(src, doc, si);
    let mut ins = Bytes::with_capacity(
        (val_bytes.len() as u64 + (pt.indent_end - pt.indent_start) + 40) as usize,
    );
    if pt.needs_leading_eol {
        rt::push_bytes(&mut ins, eol);
    }
    if pt.indent_end > pt.indent_start {
        rt::push_bytes(
            &mut ins,
            &src[pt.indent_start as usize..pt.indent_end as usize],
        );
    }
    write_toml_key_path(&mut ins, key_names);
    rt::push_bytes(&mut ins, " = ".as_bytes());
    rt::push_bytes(&mut ins, val_bytes);
    rt::push_bytes(&mut ins, eol);
    if pt.extra_trailing_eol {
        rt::push_bytes(&mut ins, eol);
    }
    splice_one(src, pt.insert_at, pt.insert_at, &ins)
}

pub(crate) fn addr_starts_with(full: &[AddrPart], prefix: &[AddrPart]) -> bool {
    if prefix.len() > full.len() {
        return false;
    }
    addr_prefix_eq(&full[..prefix.len()], prefix)
}

pub(crate) fn addr_has_aot(addr: &[AddrPart]) -> bool {
    for p in addr.iter() {
        if matches!(p.aot_index, Some(..)) {
            return true;
        }
    }
    false
}

pub(crate) fn ends_with_blank_line(src: &[u8], end: u64) -> bool {
    if end == 0 {
        return false;
    }
    if end >= 4
        && src[(end - 4) as usize] == b'\r'
        && src[(end - 3) as usize] == b'\n'
        && src[(end - 2) as usize] == b'\r'
        && src[(end - 1) as usize] == b'\n'
    {
        return true;
    }
    end >= 2 && src[(end - 2) as usize] == b'\n' && src[(end - 1) as usize] == b'\n'
}

pub(crate) fn starts_with_blank_line(src: &[u8], at: u64) -> bool {
    at < src.len() as u64
        && (src[at as usize] == b'\n'
            || (src[at as usize] == b'\r'
                && at + 1 < src.len() as u64
                && src[(at + 1) as usize] == b'\n'))
}

/// Append (or insert right after an owning `[[aot]]` group) a new `[header]` section with one entry.
pub(crate) fn insert_new_table_section(
    src: &[u8],
    doc: &CstDoc,
    owner_si: u64,
    table_keys: &[Str],
    entry_key: &str,
    val_bytes: &[u8],
) -> Bytes {
    let eol = eol_bytes(doc.crlf);
    let insert_at: u64 = if owner_si > 0 && addr_has_aot(&doc.sections[owner_si as usize].addr) {
        let mut last_sub: u64 = owner_si;
        for si in owner_si + 1..doc.sections.len() as u64 {
            if addr_starts_with(
                &doc.sections[si as usize].addr,
                &doc.sections[owner_si as usize].addr,
            ) {
                last_sub = si;
            }
        }
        doc.sections[last_sub as usize].end_offset
    } else {
        src.len() as u64
    };
    let mut block = Bytes::with_capacity(val_bytes.len() + 64);
    if insert_at > 0 {
        if src[(insert_at - 1) as usize] != b'\n' {
            rt::push_bytes(&mut block, eol);
        }
        if !ends_with_blank_line(src, insert_at) {
            rt::push_bytes(&mut block, eol);
        }
    }
    rt::push_byte(&mut block, b'[');
    write_toml_key_path(&mut block, table_keys);
    rt::push_byte(&mut block, b']');
    rt::push_bytes(&mut block, eol);
    write_toml_key_seg(&mut block, entry_key);
    rt::push_bytes(&mut block, " = ".as_bytes());
    rt::push_bytes(&mut block, val_bytes);
    rt::push_bytes(&mut block, eol);
    if insert_at < src.len() as u64 && !starts_with_blank_line(src, insert_at) {
        rt::push_bytes(&mut block, eol);
    }
    splice_one(src, insert_at, insert_at, &block)
}

/// Check if any prefix of `segs` points at an `[[array_of_tables]]` with an invalid or out-of-bounds index.
pub(crate) fn check_aot_conflicts(
    doc: &CstDoc,
    segs: &[PathSeg],
    path: &str,
) -> Result<(), EditError> {
    for ac in doc.aot_counts.iter() {
        if let Some(pi) = match_section_addr(doc, &ac.prefix, segs)
            && pi < segs.len() as u64
        {
            let _ = seg_as_array_index(&segs[pi as usize], ac.count, path)?;
        }
    }
    Ok(())
}

// ── Single-op & batched SET / DEL execution ─────────────────────────────────────────────────
#[derive(Clone, Debug)]
pub(crate) struct FastTarget {
    pub(crate) sec: Str,
    pub(crate) leaf: Str,
    pub(crate) want_aot: bool,
    pub(crate) want_idx: u64,
    pub(crate) active: bool,
    pub(crate) start: u64,
    pub(crate) end: u64,
}

pub(crate) fn build_fast_target(segs: &[PathSeg]) -> Option<FastTarget> {
    let n: u64 = segs.len() as u64;
    if n == 0 {
        return None;
    }
    let PathSeg::Key(leaf) = &segs[(n - 1) as usize] else {
        return None;
    };
    if !is_valid_bare_key(leaf) {
        return None;
    }
    let (mut want_aot, mut want_idx, mut ke): (bool, u64, u64) = (false, 0, n - 1);
    if ke >= 2
        && let PathSeg::Index(ix) = &segs[(ke - 1) as usize]
    {
        if *ix < 0 {
            return None;
        }
        want_aot = true;
        want_idx = *ix as u64;
        ke -= 1;
    }
    let mut sec: Str = Str::new();
    for i in 0u64..ke {
        let PathSeg::Key(part) = &segs[i as usize] else {
            return None;
        };
        if !is_valid_bare_key(part) {
            return None;
        }
        if i > 0 {
            sec.push_str(".");
        }
        sec.push_str(part);
    }
    Some(FastTarget {
        sec,
        leaf: rt::owned(&leaf),
        want_aot,
        want_idx,
        active: !want_aot && ke == 0,
        start: 0,
        end: 0,
    })
}

/// Skip one value in already-validated LF-only TOML, returning the offset immediately after it.
pub(crate) fn skip_validated_value(s: &[u8], vi: u64) -> u64 {
    let n: u64 = s.len() as u64;
    if vi >= n {
        return n;
    }
    let c: u8 = s[vi as usize];
    if c == b'"' || c == b'\'' {
        return scan_quoted_any(s, vi);
    }
    if c == b'[' {
        let ae: u64 = skip_plain_str_array(s, vi);
        if ae > 0 {
            return ae;
        }
    }
    if c != b'[' && c != b'{' {
        return cst_scan_unquoted_scalar(s, vi);
    }
    let (mut depth, mut i): (u64, u64) = (1, vi.wrapping_add(1));
    while i < n && depth > 0 {
        let b: u8 = s[i as usize];
        if b == b'[' || b == b'{' {
            depth = depth.wrapping_add(1);
            i = i.wrapping_add(1);
        } else if b == b']' || b == b'}' {
            depth = depth.wrapping_sub(1);
            i = i.wrapping_add(1);
        } else if b == b'"' || b == b'\'' {
            i = scan_quoted_any(s, i);
        } else if b == b'#' {
            i = rt::bytes::find_byte(s, i.wrapping_add(1), n, b'\n');
        } else {
            i = i.wrapping_add(1);
        }
    }
    i
}

/// Zero-CST single-pass scanner locating existing bare-key entries in validated LF-only TOML.
/// Covers root, `[a.b]`, and `[[a.b]][i]` (i >= 0); bails conservatively on any AoT prefix aliasing.
pub(crate) fn scan_fast_targets(
    src: &[u8],
    targets: &mut Vec<FastTarget>,
    want_line: bool,
) -> bool {
    let nt: u64 = targets.len() as u64;
    if nt == 0 || nt > 64 {
        return false;
    }
    let (mut active_mask, mut found_mask, mut aot_mask, mut dot_mask): (u64, u64, u64, u64) =
        (0, 0, 0, 0);
    let mut seens: [u64; 64] = [0u64; 64];
    for ti in 0u64..nt {
        let bit: u64 = 1u64.wrapping_shl(ti as u32);
        if targets[ti as usize].active {
            active_mask = active_mask | bit;
        }
        if targets[ti as usize].want_aot {
            aot_mask = aot_mask | bit;
        }
        if bytes_contain(targets[ti as usize].sec.as_bytes(), b'.') {
            dot_mask = dot_mask | bit;
        }
    }
    let all_mask: u64 = if nt == 64 {
        u64::MAX
    } else {
        1u64.wrapping_shl(nt as u32).wrapping_sub(1)
    };
    let (n, mut at, mut found): (u64, u64, u64) = (src.len() as u64, 0, 0);
    let (mut kf, mut kt, mut is_aot): (u64, u64, bool) = (0, 0, false);
    while at < n {
        let line_start: u64 = at;
        if src[at as usize] == b' ' || src[at as usize] == b'\t' {
            cst_skip_ws(&mut at, src);
        }
        if at >= n {
            break;
        }
        let c: u8 = src[at as usize];
        if c == b'\n' {
            at = at.wrapping_add(1);
            continue;
        }
        if c == b'#' {
            let nl: u64 = rt::bytes::find_byte(src, at, n, b'\n');
            at = if nl < n { nl.wrapping_add(1) } else { n };
            continue;
        }
        if c == b'[' {
            let he: u64 = scan_bare_header(src, at, true, &mut is_aot, &mut kf, &mut kt);
            if he == 0 {
                if at.wrapping_add(1) < n && src[at.wrapping_add(1) as usize] == b'[' {
                    return false;
                }
                active_mask = 0;
                at = rt::bytes::find_byte(src, at, n, b'\n');
                continue;
            }
            let hslice = &src[kf as usize..kt as usize];
            active_mask = 0;
            if is_aot && dot_mask != 0 {
                let mut dm: u64 = dot_mask;
                while dm != 0 {
                    let ti: u64 = dm.trailing_zeros() as u64;
                    dm = dm & dm.wrapping_sub(1);
                    let sb = targets[ti as usize].sec.as_bytes();
                    if sb.len() > hslice.len()
                        && sb[hslice.len()] == b'.'
                        && bytes_eq_short(&sb[..hslice.len()], hslice)
                    {
                        return false;
                    }
                }
            }
            let mut rem: u64 = (all_mask & (found_mask ^ u64::MAX))
                & (if is_aot {
                    aot_mask
                } else {
                    aot_mask ^ u64::MAX
                });
            while rem != 0 {
                let ti: u64 = rem.trailing_zeros() as u64;
                let bit: u64 = 1u64.wrapping_shl(ti as u32);
                rem = rem & rem.wrapping_sub(1);
                if bytes_eq_short(hslice, targets[ti as usize].sec.as_bytes()) {
                    if !is_aot {
                        active_mask = active_mask | bit;
                    } else {
                        let cur: u64 = seens[ti as usize];
                        seens[ti as usize] = cur.wrapping_add(1);
                        if cur == targets[ti as usize].want_idx {
                            active_mask = active_mask | bit;
                        }
                    }
                }
            }
            at = if he < n && src[he as usize] == b'\n' {
                he.wrapping_add(1)
            } else {
                rt::bytes::find_byte(src, he, n, b'\n')
            };
            continue;
        }
        kf = at;
        kt = scan_key_seg_tight(src, kf);
        if kt == 0 {
            return false;
        }
        let mut single_bare: bool = is_bare(c);
        if single_bare && kt < n && src[kt as usize] == b'.' {
            single_bare = false;
            kt = scan_dotted_bare_tight(src, kf);
            if kt == 0 {
                return false;
            }
        }
        let mut vi: u64 = kt;
        if !scan_assign_ws(&mut vi, src) || vi >= n {
            return false;
        }
        let mut ve: u64 = if src[vi as usize] == b'"' {
            scan_plain_str_at(src, vi)
        } else {
            0
        };
        if ve == 0 {
            ve = skip_validated_value(src, vi);
        }
        if ve < n && !is_stmt_end_byte(src[ve as usize]) {
            return false;
        }
        let eol: u64 = if ve < n && src[ve as usize] == b'\n' {
            ve.wrapping_add(1)
        } else {
            let nl: u64 = rt::bytes::find_byte(src, ve, n, b'\n');
            if nl < n { nl.wrapping_add(1) } else { n }
        };
        if active_mask != 0 && single_bare {
            let kslice = &src[kf as usize..kt as usize];
            let mut am: u64 = active_mask;
            while am != 0 {
                let ti: u64 = am.trailing_zeros() as u64;
                let bit: u64 = 1u64.wrapping_shl(ti as u32);
                am = am & am.wrapping_sub(1);
                if bytes_eq_short(kslice, targets[ti as usize].leaf.as_bytes()) {
                    found_mask = found_mask | bit;
                    active_mask = active_mask & (bit ^ u64::MAX);
                    targets[ti as usize].start = if want_line { line_start } else { vi };
                    targets[ti as usize].end = if want_line { eol } else { ve };
                    found = found.wrapping_add(1);
                    if found == nt {
                        return true;
                    }
                }
            }
        }
        at = eol;
    }
    false
}

pub(crate) fn try_fast_entry_span(src: &[u8], segs: &[PathSeg], want_line: bool) -> Option<Span> {
    let mut targets: Vec<FastTarget> = vec![build_fast_target(segs)?];
    if scan_fast_targets(src, &mut targets, want_line) {
        Some(Span {
            start: targets[0].start,
            end: targets[0].end,
        })
    } else {
        None
    }
}

pub(crate) fn is_plain_scalar_bytes(vb: &[u8]) -> bool {
    let (mut at, mut payload): (u64, u64) = (0, 0);
    !vb.is_empty()
        && scan_keep_scalar_at(vb, &mut at, true, &mut payload) != 0
        && at == vb.len() as u64
}

pub(crate) fn try_fast_replace_batch(
    src: &[u8],
    ops: &[EditOp],
    spec: Spec,
) -> Result<Option<Bytes>, EditError> {
    let n: u64 = ops.len() as u64;
    if n == 0 || n > 64 {
        return Ok(None);
    }
    let mut targets: Vec<FastTarget> = Vec::with_capacity(n as usize);
    let mut repls: Vec<Bytes> = Vec::with_capacity(n as usize);
    let mut all_plain: bool = true;
    for k in 0u64..n {
        let EditOp::Set {
            path,
            raw_value,
            as_string,
        } = &ops[k as usize]
        else {
            return Ok(None);
        };
        let segs: Vec<PathSeg> = match parse_segments_with(path, spec) {
            Ok(v) => v,
            Err(e) => {
                if k == 0 {
                    return Err(EditError::Parse(e.clone()));
                } else {
                    return Ok(None);
                }
            }
        };
        let val_buf: Bytes = match prepare_value_bytes(raw_value, *as_string, spec) {
            Ok(v) => v,
            Err(e) => {
                if k == 0 {
                    return Err(e);
                } else {
                    return Ok(None);
                }
            }
        };
        let t: FastTarget = match build_fast_target(&segs) {
            Some(v) => v,
            None => return Ok(None),
        };
        for j in 0u64..k {
            if targets[j as usize].want_aot == t.want_aot
                && targets[j as usize].want_idx == t.want_idx
                && bytes_eq_short(targets[j as usize].sec.as_bytes(), t.sec.as_bytes())
                && bytes_eq_short(targets[j as usize].leaf.as_bytes(), t.leaf.as_bytes())
            {
                return Ok(None);
            }
        }
        all_plain = all_plain && is_plain_scalar_bytes(&val_buf);
        targets.push_grown(t);
        repls.push_grown(val_buf);
    }
    if !scan_fast_targets(src, &mut targets, false) {
        return Ok(None);
    }
    let mut batch = edit_batch_new();
    for k in 0u64..n {
        let rv: Bytes = std::mem::replace(&mut repls[k as usize], Bytes::new());
        if !try_add_replace(
            &mut batch,
            src,
            false,
            targets[k as usize].start,
            targets[k as usize].end,
            rv,
        ) {
            return Ok(None);
        }
    }
    let next: Bytes = apply_splices(src, &mut batch);
    if !all_plain
        && !(match 'try_16: {
            let _ = match check_bytes_with_cr(&next, spec) {
                Ok(v) => v,
                Err(e) => break 'try_16 Err(e),
            };
            Ok(true)
        } {
            Ok(v) => v,
            Err(Error { .. }) => false,
        })
    {
        return Ok(None);
    }
    Ok(Some(next))
}

#[derive(Clone, Debug)]
pub(crate) enum OpStep {
    Noop,
    Applied(Bytes),
    Replace {
        start: u64,
        end: u64,
        repl: Bytes,
    },
    InsertKey {
        section_idx: u64,
        key: Str,
        point: SectionInsertPoint,
        val_buf: Bytes,
    },
    DeleteEntry {
        section_idx: u64,
        start: u64,
        end: u64,
    },
    Fallback,
}

pub(crate) fn apply_set_doc(
    src: &[u8],
    doc: &CstDoc,
    path: &str,
    raw_value: &str,
    as_string: bool,
    spec: Spec,
    mode: ApplyMode,
) -> Result<OpStep, EditError> {
    let segs: Vec<PathSeg> = parse_segments_with(path, spec).map_err(|e| EditError::Parse(e))?;
    let val_buf: Bytes = prepare_value_bytes(raw_value, as_string, spec)?;
    apply_set_parsed(src, doc, path, &segs, val_buf, mode)
}

pub(crate) fn apply_set_parsed(
    src: &[u8],
    doc: &CstDoc,
    path: &str,
    segs: &[PathSeg],
    val_buf: Bytes,
    mode: ApplyMode,
) -> Result<OpStep, EditError> {
    // 1. Look for existing entry or descent into an array / inline table value.
    let mut best_si: u64 = 0;
    let mut best_consumed: u64 = 0;
    let mut exact_section: Option<u64> = None;
    for si in 0..doc.sections.len() as u64 {
        let Some(consumed) = match_section_addr(doc, &doc.sections[si as usize].addr, segs) else {
            continue;
        };
        if consumed == segs.len() as u64 {
            exact_section = Some(si);
            continue;
        }
        if consumed >= best_consumed {
            best_consumed = consumed;
            best_si = si;
        }
        let rem = &segs[consumed as usize..segs.len()];
        for item in doc.sections[si as usize].items.iter() {
            let Item::Entry(entry) = item else {
                continue;
            };
            let ek = &entry.keys[..];
            if ek.len() == rem.len() && keys_match_prefix(ek, rem) {
                return Ok(match mode {
                    ApplyMode::Immediate => OpStep::Applied(splice_one(
                        src,
                        entry.value_span.start,
                        entry.value_span.end,
                        &val_buf,
                    )),
                    ApplyMode::BatchFresh | ApplyMode::Batch => OpStep::Replace {
                        start: entry.value_span.start,
                        end: entry.value_span.end,
                        repl: val_buf,
                    },
                });
            }
            if ek.len() < rem.len() && keys_match_prefix(ek, rem) {
                return Ok(
                    match set_in_value(
                        src,
                        &entry.value,
                        &rem[ek.len()..rem.len()],
                        &val_buf,
                        doc.crlf,
                        path,
                        mode,
                    )? {
                        ValueSet::Replace(sp) => match mode {
                            ApplyMode::Immediate => {
                                OpStep::Applied(splice_one(src, sp.start, sp.end, &val_buf))
                            }
                            ApplyMode::BatchFresh | ApplyMode::Batch => OpStep::Replace {
                                start: sp.start,
                                end: sp.end,
                                repl: val_buf,
                            },
                        },
                        ValueSet::Applied(edited) => OpStep::Applied(edited),
                        ValueSet::Fallback => OpStep::Fallback,
                    },
                );
            }
            if rem.len() < ek.len() && segs_match_key_prefix(rem, ek) {
                return Err(EditError::Conflict {
                    path: rt::owned(&path),
                    msg: rt::text(&[
                        &"path '",
                        &path,
                        &"' is an existing table; set a key inside it or delete it first",
                    ]),
                });
            }
        }
    }
    // 2. Reject overwriting an existing [table] / [[aot]] section directly unless deleted first.
    if matches!(exact_section, Some(..)) {
        return Err(EditError::Conflict {
            path: rt::owned(&path),
            msg: rt::text(&[
                &"path '",
                &path,
                &"' is an existing table section; set a key inside it or delete it first",
            ]),
        });
    }
    for si in 1..doc.sections.len() as u64 {
        if section_under_target(doc, &doc.sections[si as usize].addr, segs) {
            return Err(EditError::Conflict {
                path: rt::owned(&path),
                msg: rt::text(&[
                    &"path '",
                    &path,
                    &"' is an existing table or array of tables; set a key inside it or delete it first",
                ]),
            });
        }
    }
    // 3. Check for out-of-bounds or non-integer index into an existing [[array_of_tables]].
    check_aot_conflicts(doc, segs, path)?;
    // 4. Insert new key (into existing section, dotted table in existing section, or new [table]).
    let rem = &segs[best_consumed as usize..segs.len()];
    let mut rem_names: Vec<Str> = collect_key_names(rem, path)?;
    if rem_names.len() == 1 {
        if matches!(mode, ApplyMode::BatchFresh | ApplyMode::Batch) {
            let key: Str = rem_names.pop().ok_or(NotFound {}).unwrap_or_default();
            return Ok(OpStep::InsertKey {
                section_idx: best_si,
                key,
                point: section_insert_point(src, doc, best_si),
                val_buf,
            });
        }
        return Ok(OpStep::Applied(insert_entry_in_section(
            src, doc, best_si, &rem_names, &val_buf,
        )));
    }
    if matches!(mode, ApplyMode::Batch) {
        return Ok(OpStep::Fallback);
    }
    if section_has_dotted_prefix(&doc.sections[best_si as usize], &rem_names[0]) {
        return Ok(OpStep::Applied(insert_entry_in_section(
            src, doc, best_si, &rem_names, &val_buf,
        )));
    }
    let mut table_keys: Vec<Str> =
        Vec::with_capacity(doc.sections[best_si as usize].header_keys.len() + rem_names.len() - 1);
    for hk in doc.sections[best_si as usize].header_keys.iter() {
        table_keys.push_grown(hk.name.clone());
    }
    let last_key: Str = rem_names.pop().ok_or(NotFound {}).unwrap_or_default();
    for name in rem_names {
        table_keys.push_grown(name);
    }
    Ok(OpStep::Applied(insert_new_table_section(
        src,
        doc,
        best_si,
        &table_keys,
        &last_key,
        &val_buf,
    )))
}

/// Compute deletion range for a `[table]` / `[[aot]]` section, tidying blank separator lines.
pub(crate) fn section_delete_range(src: &[u8], sec: &CstSection, is_last: bool) -> ByteRange {
    let mut start: u64 = sec.start_offset;
    let end: u64 = sec.end_offset;
    if is_last && start > 0 {
        // Trim one preceding blank line before the deleted trailing section.
        if let Some(prev_start) = prev_blank_line_start(src, start) {
            start = prev_start;
        }
    }
    ByteRange { start, end }
}

pub(crate) fn apply_del_doc(
    src: &[u8],
    doc: &CstDoc,
    path: &str,
    if_exists: bool,
    spec: Spec,
    mode: ApplyMode,
) -> Result<OpStep, EditError> {
    let segs: Vec<PathSeg> = parse_segments_with(path, spec).map_err(|e| EditError::Parse(e))?;
    // 1. Check for exact entry match or nested array / inline-table deletion.
    let mut dotted_del: Vec<ByteRange> = Vec::new();
    for si in 0..doc.sections.len() as u64 {
        let Some(consumed) = match_section_addr(doc, &doc.sections[si as usize].addr, &segs) else {
            continue;
        };
        if consumed >= segs.len() as u64 {
            continue;
        }
        let rem = &(&segs)[consumed as usize..segs.len()];
        for item in doc.sections[si as usize].items.iter() {
            let Item::Entry(entry) = item else {
                continue;
            };
            let ek = &entry.keys[..];
            if ek.len() == rem.len() && keys_match_prefix(ek, rem) {
                let r: ByteRange =
                    expand_blank_around_line(src, entry.line_span.start, entry.line_span.end);
                return Ok(match mode {
                    ApplyMode::Immediate => OpStep::Applied(splice_one(src, r.start, r.end, b"")),
                    ApplyMode::BatchFresh | ApplyMode::Batch => OpStep::DeleteEntry {
                        section_idx: si,
                        start: r.start,
                        end: r.end,
                    },
                });
            }
            if ek.len() < rem.len() && keys_match_prefix(ek, rem) {
                if matches!(mode, ApplyMode::Batch) {
                    return Ok(OpStep::Fallback);
                }
                match del_in_value(src, &entry.value, &rem[ek.len()..rem.len()], path) {
                    Some(edited) => return Ok(OpStep::Applied(edited)),
                    None => {
                        if if_exists {
                            return Ok(OpStep::Noop);
                        }
                        return Err(EditError::NotFound(rt::owned(&path)));
                    }
                }
            }
            if rem.len() < ek.len() && segs_match_key_prefix(rem, ek) {
                if matches!(mode, ApplyMode::Batch) {
                    return Ok(OpStep::Fallback);
                }
                dotted_del.push_grown(expand_blank_around_line(
                    src,
                    entry.line_span.start,
                    entry.line_span.end,
                ));
            }
        }
    }
    // While splices are pending, a missing path may refer to a key inserted or reshaped by an
    // earlier op in the batch, and section deletions shift `[[aot]]` indices / trailing-blank rules.
    if matches!(mode, ApplyMode::Batch) {
        return Ok(OpStep::Fallback);
    }
    // 2. Check for `[table]` / `[[aot]]` section(s) matching or underneath `segs`.
    // Find the last kept section once from the back so `all_tail` is O(1) instead of O(N) per section.
    let nsec: u64 = doc.sections.len() as u64;
    let mut last_kept: u64 = 0;
    let mut scan: u64 = nsec;
    while scan > 1 {
        scan -= 1;
        if !section_under_target(doc, &doc.sections[scan as usize].addr, &segs) {
            last_kept = scan;
            break;
        }
    }
    if last_kept > 1 {
        for si in 1..last_kept {
            if section_under_target(doc, &doc.sections[si as usize].addr, &segs) {
                dotted_del.push_grown(section_delete_range(src, &doc.sections[si as usize], false));
            }
        }
    }
    for si in last_kept + 1..nsec {
        dotted_del.push_grown(section_delete_range(src, &doc.sections[si as usize], true));
    }
    if !dotted_del.is_empty() {
        return Ok(OpStep::Applied(delete_ranges(src, dotted_del)));
    }
    if if_exists {
        return Ok(OpStep::Noop);
    }
    Err(EditError::NotFound(rt::owned(&path)))
}
