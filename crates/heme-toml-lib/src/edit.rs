//! `pkg/toml/edit.blood`.
use crate::*;

/// Error raised when applying comment-preserving TOML edits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditError {
    Parse(Error),
    NotFound(Str),
    Conflict { path: Str, msg: Str },
}
rt::shown_piece!(EditError);
impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EditError::Parse(v0) => write!(f, "EditError.Parse {{ error: {} }}", v0),
            EditError::NotFound(v0) => write!(f, "EditError.NotFound {{ path: {} }}", v0),
            EditError::Conflict { path: v0, msg: v1 } => {
                write!(f, "EditError.Conflict {{ path: {}, msg: {} }}", v0, v1)
            }
        }
    }
}

/// One comment-preserving edit operation.
#[derive(Clone, Debug)]
pub enum EditOp {
    Set {
        path: Str,
        raw_value: Str,
        as_string: bool,
    },
    Del {
        path: Str,
        if_exists: bool,
    },
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ByteRange {
    pub(crate) start: u64,
    pub(crate) end: u64,
}

pub(crate) fn eol_bytes(crlf: bool) -> &'static [u8] {
    if crlf { &b"\r\n"[..] } else { &b"\n"[..] }
}

pub(crate) fn splice_one(src: &[u8], start: u64, end: u64, repl: &[u8]) -> Bytes {
    let mut out = Bytes::with_capacity(src.len() + repl.len());
    if start > 0 {
        rt::push_bytes(&mut out, &src[..start as usize]);
    }
    if !repl.is_empty() {
        rt::push_bytes(&mut out, repl);
    }
    if end < src.len() as u64 {
        rt::push_bytes(&mut out, &src[end as usize..src.len()]);
    }
    out
}

pub(crate) fn delete_ranges(src: &[u8], mut ranges: Vec<ByteRange>) -> Bytes {
    if ranges.is_empty() {
        let mut out = Bytes::with_capacity(src.len());
        rt::push_bytes(&mut out, src);
        return out;
    }
    rt::sure(rt::vec_::sort_by(
        &mut ranges,
        |&a, &b| -> Result<_, std::convert::Infallible> {
            if a.start < b.start {
                Ok(Ordering::Less)
            } else if a.start > b.start {
                Ok(Ordering::Greater)
            } else if a.end < b.end {
                Ok(Ordering::Less)
            } else if a.end > b.end {
                Ok(Ordering::Greater)
            } else {
                Ok(Ordering::Equal)
            }
        },
    ));
    let mut merged: Vec<ByteRange> = Vec::new();
    for &r in ranges.iter() {
        if r.start >= r.end {
            continue;
        }
        if !merged.is_empty() {
            let last: u64 = merged.len() as u64 - 1;
            if r.start <= merged[last as usize].end {
                if r.end > merged[last as usize].end {
                    merged[last as usize].end = r.end;
                }
                continue;
            }
        }
        merged.push_grown(r);
    }
    let mut out = Bytes::with_capacity(src.len());
    let mut pos: u64 = 0;
    for &r in merged.iter() {
        if r.start > pos {
            rt::push_bytes(&mut out, &src[pos as usize..r.start as usize]);
        }
        pos = r.end;
    }
    if pos < src.len() as u64 {
        rt::push_bytes(&mut out, &src[pos as usize..src.len()]);
    }
    out
}

/// Synthetic document prefix used to validate a standalone value with the full grammar.
pub(crate) const PROBE_PREFIX: &str = "_ = ";

/// Validate a standalone TOML value snippet under `spec` and return its trimmed bytes.
pub(crate) fn prepare_value_bytes(
    raw_value: &str,
    as_string: bool,
    spec: Spec,
) -> Result<Bytes, EditError> {
    if as_string {
        let mut out = Bytes::with_capacity(raw_value.len() + 2);
        write_toml_basic_str(&mut out, raw_value);
        return Ok(out);
    }
    let b = raw_value.as_bytes();
    let mut start: u64 = 0;
    let mut end: u64 = b.len() as u64;
    while start < end && (b[start as usize] == b' ' || b[start as usize] == b'\t') {
        start += 1;
    }
    while end > start && (b[(end - 1) as usize] == b' ' || b[(end - 1) as usize] == b'\t') {
        end -= 1;
    }
    if start >= end {
        return Err(EditError::Parse(err_at(b, 0, "expected a TOML value")));
    }
    let trimmed = &b[start as usize..end as usize];
    // Every error below is rebuilt against the caller's untrimmed bytes `b`, so offset, line and
    // col point at the input as written (leading whitespace, multi-byte UTF-8 and CRLF included).
    // Verify via full document grammar (catches invalid UTF-8, lone CR, invalid escapes, calendar/range, etc.)
    let mut probe = Bytes::with_capacity(trimmed.len() + PROBE_PREFIX.len());
    rt::push_bytes(&mut probe, PROBE_PREFIX.as_bytes());
    rt::push_bytes(&mut probe, trimmed);
    if let Err(e) = check_bytes_with(&probe, spec) {
        let in_trimmed: u64 = if e.offset >= PROBE_PREFIX.len() as u64 {
            e.offset - PROBE_PREFIX.len() as u64
        } else {
            0
        };
        return Err(EditError::Parse(err_at(b, start + in_trimmed, &e.msg)));
    }
    // Also ensure it is strictly ONE value with no trailing comment or extra statements.
    let has_cr: bool =
        rt::bytes::find_byte(trimmed, 0, trimmed.len() as u64, b'\r') < trimmed.len() as u64;
    let norm: Bytes = if has_cr {
        normalize(trimmed)
    } else {
        Bytes::new()
    };
    let nb = if has_cr { &norm[..] } else { trimmed };
    // `nb` may be CRLF-normalized: map offsets back onto `trimmed`, then past the leading whitespace.
    let mut p = Parser {
        at: 0,
        mode: Mode::Check,
        spec,
        eol: EolMode::Lf,
    };
    if let Err(e) = 'try_5: {
        let _ = match parser_value(&mut p, nb, 0) {
            Ok(v) => v,
            Err(e) => break 'try_5 Err(e),
        };
        Ok(())
    } {
        let off: u64 = if has_cr {
            raw_offset(trimmed, e.offset)
        } else {
            e.offset
        };
        return Err(EditError::Parse(err_at(b, start + off, &e.msg)));
    }
    parser_skip_ws(&mut p, nb);
    if p.at != nb.len() as u64 {
        let off: u64 = if has_cr {
            raw_offset(trimmed, p.at)
        } else {
            p.at
        };
        return Err(EditError::Parse(err_at(
            b,
            start + off,
            "unexpected trailing content after TOML value",
        )));
    }
    let mut out = Bytes::with_capacity(trimmed.len());
    rt::push_bytes(&mut out, trimmed);
    Ok(out)
}

// ── Path / section matching helpers ─────────────────────────────────────────────────────────
pub(crate) fn aot_total_count(doc: &CstDoc, addr_prefix: &[AddrPart], key: &str) -> Option<u64> {
    match find_aot_count_with_tail(&doc.aot_counts, &doc.aot_slots, addr_prefix, key) {
        Some(ci) => Some(doc.aot_counts[ci as usize].count),
        None => None,
    }
}

/// Match a `PathSeg` against an array of length `len`, distinguishing explicit `[i]` vs dotted key.
pub(crate) fn seg_as_array_index(seg: &PathSeg, len: u64, path: &str) -> Result<u64, EditError> {
    match seg {
        PathSeg::Index(idx) => match resolve_array_index(*idx, len) {
            Some(u) => Ok(u),
            None => Err(EditError::Conflict {
                path: rt::owned(&path),
                msg: rt::text(&[
                    &"array index ",
                    &idx,
                    &" out of bounds (length ",
                    &len,
                    &")",
                ]),
            }),
        },
        PathSeg::Key(k) => match array_index(k) {
            Some(u) => {
                if u < len {
                    Ok(u)
                } else {
                    Err(EditError::Conflict {
                        path: rt::owned(&path),
                        msg: rt::text(&[
                            &"array index ",
                            &u,
                            &" out of bounds (length ",
                            &len,
                            &")",
                        ]),
                    })
                }
            }
            None => Err(EditError::Conflict {
                path: rt::owned(&path),
                msg: rt::text(&[&"cannot index array with non-integer key '", &k, &"'"]),
            }),
        },
    }
}

/// Non-failing version for `--del` (misses return `.None` -> `NotFound`).
pub(crate) fn try_seg_as_array_index(seg: &PathSeg, len: u64) -> Option<u64> {
    match seg {
        PathSeg::Index(idx) => resolve_array_index(*idx, len),
        PathSeg::Key(k) => match array_index(k) {
            Some(u) => {
                if u < len {
                    Some(u)
                } else {
                    None
                }
            }
            None => None,
        },
    }
}

/// Matches `addr` against leading segments of `segs`, returning the count of consumed segments.
/// When `allow_short` is true, exhausting `segs` before `addr` ends returns `.Some(pi)`.
pub(crate) fn addr_match_prefix(
    doc: &CstDoc,
    addr: &[AddrPart],
    segs: &[PathSeg],
    allow_short: bool,
) -> Option<u64> {
    let mut pi: u64 = 0;
    for ai in 0..addr.len() as u64 {
        if pi >= segs.len() as u64 {
            return if allow_short { Some(pi) } else { None };
        }
        let PathSeg::Key(k) = &segs[pi as usize] else {
            return None;
        };
        if *k != addr[ai as usize].key {
            return None;
        }
        pi += 1;
        if let Some(want_idx) = addr[ai as usize].aot_index {
            if pi >= segs.len() as u64 {
                return if allow_short { Some(pi) } else { None };
            }
            let total: u64 =
                aot_total_count(doc, &addr[..ai as usize], &addr[ai as usize].key).unwrap_or(0);
            let Some(got) = try_seg_as_array_index(&segs[pi as usize], total) else {
                return None;
            };
            if got != want_idx {
                return None;
            }
            pi += 1;
        }
    }
    Some(pi)
}

/// How many leading `segs` match section `addr` completely (or `.None` if `addr` diverges).
pub(crate) fn match_section_addr(doc: &CstDoc, addr: &[AddrPart], segs: &[PathSeg]) -> Option<u64> {
    addr_match_prefix(doc, addr, segs, false)
}

/// True if section `addr` equals OR lies strictly beneath `segs` (e.g. `[server.tls]` under `server`,
/// or `[[items]]` / `[items.meta]` under `items` or `items[0]`).
pub(crate) fn section_under_target(doc: &CstDoc, addr: &[AddrPart], segs: &[PathSeg]) -> bool {
    !addr.is_empty()
        && (match addr_match_prefix(doc, addr, segs, true) {
            Some(pi) => pi == segs.len() as u64,
            None => false,
        })
}

pub(crate) fn keys_match_prefix(keys: &[KeySegment], segs: &[PathSeg]) -> bool {
    if keys.len() > segs.len() {
        return false;
    }
    for i in 0..keys.len() as u64 {
        let PathSeg::Key(name) = &segs[i as usize] else {
            return false;
        };
        if keys[i as usize].name != *name {
            return false;
        }
    }
    true
}

pub(crate) fn segs_match_key_prefix(segs: &[PathSeg], keys: &[KeySegment]) -> bool {
    if segs.len() > keys.len() {
        return false;
    }
    for i in 0..segs.len() as u64 {
        let PathSeg::Key(name) = &segs[i as usize] else {
            return false;
        };
        if keys[i as usize].name != *name {
            return false;
        }
    }
    true
}

// ── Line-level helpers for surgical edits ───────────────────────────────────────────────────
/// Apply a sequence of comment-preserving edits to TOML bytes under `spec`.
/// Single-op and trailing single-op replacements use the zero-CST fast path when eligible;
/// multi-op batches parse the CST once, accumulate strictly separated splices into one pass,
/// and re-validate once on flush, falling back to sequential replay on conflicts or validation errors
/// so output bytes and error ordering stay identical to per-op execution.
pub fn edit_bytes_with(bytes: &[u8], ops: &[EditOp], spec: Spec) -> Result<Bytes, EditError> {
    let mut has_cr: bool =
        check_bytes_with_cr(bytes, spec).map_err(|e| EditError::Parse(e.clone()))?;
    if !has_cr && ops.len() >= 1 {
        if let Some(fast) = try_fast_replace_batch(bytes, ops, spec)? {
            return Ok(fast);
        }
    }
    if ops.len() <= 1 {
        return apply_sequential(bytes, ops, spec, has_cr);
    }
    let mut has_owned: bool = false;
    let mut owned = Bytes::new();
    let mut batch = edit_batch_new();
    let mut doc_opt: Option<CstDoc> = None;
    let mut batch_start: u64 = 0;
    let mut i: u64 = 0;
    let n: u64 = ops.len() as u64;
    while i < n {
        let has_pending: bool = !batch.splices.is_empty();
        if matches!(doc_opt, None) {
            if !has_pending && i + 1 == n {
                let step: OpStep = if has_owned {
                    apply_single_op_immediate(&owned, &ops[i as usize], spec, has_cr)?
                } else {
                    apply_single_op_immediate(bytes, &ops[i as usize], spec, has_cr)?
                };
                if let OpStep::Applied(next) = &step {
                    let _ = check_bytes_with_cr(next, spec).map_err(|e| EditError::Parse(e))?;
                    return Ok(rt::clone_vec(next));
                }
                break;
            }
            let parsed: CstDoc = if has_owned {
                parse_cst_bytes_validated(&owned, spec, true, has_cr)
                    .map_err(|e| EditError::Parse(e))?
            } else {
                parse_cst_bytes_validated(bytes, spec, true, has_cr)
                    .map_err(|e| EditError::Parse(e))?
            };
            doc_opt = Some(parsed);
        }
        let mode: ApplyMode = if has_pending {
            ApplyMode::Batch
        } else if i + 1 < n {
            ApplyMode::BatchFresh
        } else {
            ApplyMode::Immediate
        };
        let outcome: BatchAction = match &doc_opt {
            Some(doc) => {
                if has_owned {
                    plan_and_enqueue(
                        &owned,
                        doc,
                        &mut batch,
                        has_cr,
                        &ops[i as usize],
                        spec,
                        mode,
                    )?
                } else {
                    plan_and_enqueue(bytes, doc, &mut batch, has_cr, &ops[i as usize], spec, mode)?
                }
            }
            None => BatchAction::FlushAndRetry,
        };
        match outcome {
            BatchAction::Enqueued => {
                if !has_pending && batch.splices.is_empty() {
                    batch_start = i + 1;
                }
                i += 1;
            }
            BatchAction::Applied(next) => {
                has_cr = check_bytes_with_cr(&next, spec).map_err(|e| EditError::Parse(e))?;
                owned = next;
                has_owned = true;
                doc_opt = None;
                batch_start = i + 1;
                i += 1;
            }
            BatchAction::FlushAndRetry => {
                let flushed: FlushResult = if has_owned {
                    flush_or_replay(
                        &owned,
                        &mut batch,
                        &ops[batch_start as usize..n as usize],
                        spec,
                        has_cr,
                    )?
                } else {
                    flush_or_replay(
                        bytes,
                        &mut batch,
                        &ops[batch_start as usize..n as usize],
                        spec,
                        has_cr,
                    )?
                };
                match flushed {
                    FlushResult::Ready {
                        bytes: next,
                        has_cr: next_cr,
                    } => {
                        has_cr = next_cr;
                        owned = next;
                        has_owned = true;
                        edit_batch_clear(&mut batch);
                        doc_opt = None;
                        batch_start = i;
                    }
                    FlushResult::Replayed(replayed) => return Ok(replayed),
                }
            }
        }
    }
    if !batch.splices.is_empty() {
        let flushed: FlushResult = if has_owned {
            flush_or_replay(
                &owned,
                &mut batch,
                &ops[batch_start as usize..n as usize],
                spec,
                has_cr,
            )?
        } else {
            flush_or_replay(
                bytes,
                &mut batch,
                &ops[batch_start as usize..n as usize],
                spec,
                has_cr,
            )?
        };
        return Ok(match flushed {
            FlushResult::Ready { bytes: next, .. } => next,
            FlushResult::Replayed(replayed) => replayed,
        });
    }
    if has_owned {
        return Ok(owned);
    }
    let mut out = Bytes::with_capacity(bytes.len());
    rt::push_bytes(&mut out, bytes);
    Ok(out)
}

/// Apply a sequence of comment-preserving edits to a TOML string under `spec`.
pub fn edit_with(text: &str, ops: &[EditOp], spec: Spec) -> Result<Str, EditError> {
    let out: Bytes = edit_bytes_with(text.as_bytes(), ops, spec)?;
    Ok(decode_bytes_owned(out).map_err(|e| EditError::Parse(e))?)
}

/// Apply a sequence of comment-preserving edits under TOML 1.1.
pub fn edit(text: &str, ops: &[EditOp]) -> Result<Str, EditError> {
    edit_with(text, ops, Spec::V1_1)
}

/// Set `path` to TOML value literal `raw_value` under `spec`, preserving comments and formatting.
pub fn set_value_with(
    text: &str,
    path: &str,
    raw_value: &str,
    spec: Spec,
) -> Result<Str, EditError> {
    let ops: Vec<EditOp> = vec![EditOp::Set {
        path: rt::owned(&path),
        raw_value: rt::owned(&raw_value),
        as_string: false,
    }];
    edit_with(text, &ops, spec)
}

/// Set `path` to TOML value literal `raw_value` under TOML 1.1.
pub fn set_value(text: &str, path: &str, raw_value: &str) -> Result<Str, EditError> {
    set_value_with(text, path, raw_value, Spec::V1_1)
}

/// Set `path` to raw string `text_val` (automatically TOML-quoted) under `spec`.
pub fn set_string_with(
    text: &str,
    path: &str,
    text_val: &str,
    spec: Spec,
) -> Result<Str, EditError> {
    let ops: Vec<EditOp> = vec![EditOp::Set {
        path: rt::owned(&path),
        raw_value: rt::owned(&text_val),
        as_string: true,
    }];
    edit_with(text, &ops, spec)
}

/// Delete `path` under `spec`, preserving comments on other entries.
pub fn delete_path_with(
    text: &str,
    path: &str,
    if_exists: bool,
    spec: Spec,
) -> Result<Str, EditError> {
    let ops: Vec<EditOp> = vec![EditOp::Del {
        path: rt::owned(&path),
        if_exists,
    }];
    edit_with(text, &ops, spec)
}

/// Delete `path` under TOML 1.1 (fails with `EditError.NotFound` if missing).
pub fn delete_path(text: &str, path: &str) -> Result<Str, EditError> {
    delete_path_with(text, path, false, Spec::V1_1)
}

/// Split a `PATH=VALUE` CLI assignment using the TOML path parser so quoted keys containing `=`
/// (such as `"a=b"=1`) are split at the exact assignment `=` after the path.
pub fn split_assignment_with(expr: &str, spec: Spec) -> Result<(Str, Str), Error> {
    let mut p = Parser {
        spec,
        at: 0,
        mode: Mode::Parse,
        eol: EolMode::Lf,
    };
    let bytes = expr.as_bytes();
    let mut path_end: u64 = 0;
    let mut seg_count: u64 = 0;
    loop {
        parser_skip_ws(&mut p, expr.as_bytes());
        if p.at + 1 < bytes.len() as u64
            && bytes[p.at as usize] == b'+'
            && is_digit(bytes[(p.at + 1) as usize])
        {
            p.at += 1;
            while p.at < bytes.len() as u64 && is_digit(bytes[p.at as usize]) {
                p.at += 1;
            }
        } else {
            let _ = parser_key_part(&mut p, expr.as_bytes())?;
        }
        seg_count += 1;
        if seg_count > MAX_DEPTH + 1 {
            return Err(parser_bad(p, expr.as_bytes(), "path is too deep"));
        }
        path_end = p.at;
        loop {
            parser_skip_ws(&mut p, expr.as_bytes());
            if p.at < bytes.len() as u64 && bytes[p.at as usize] == b'[' {
                let _ = parse_bracket_index(&mut p, expr)?;
                seg_count += 1;
                if seg_count > MAX_DEPTH + 1 {
                    return Err(parser_bad(p, expr.as_bytes(), "path is too deep"));
                }
                path_end = p.at;
                continue;
            }
            break;
        }
        if p.at < bytes.len() as u64 && bytes[p.at as usize] == b'.' {
            p.at += 1;
            continue;
        }
        break;
    }
    if p.at >= bytes.len() as u64 || bytes[p.at as usize] != b'=' {
        return Err(parser_bad(
            p,
            expr.as_bytes(),
            "expected '=' between path and value (PATH=VALUE)",
        ));
    }
    let path_str: Str = Str::from(&expr[..path_end as usize]);
    let val_str: Str = Str::from(&expr[(p.at + 1) as usize..bytes.len()]);
    Ok((path_str, val_str))
}
