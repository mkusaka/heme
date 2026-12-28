//! `pkg/toml/edit/batch.blood`.
use crate::*;

#[derive(Clone, Copy, Debug)]
pub(crate) struct SpliceSlot {
    pub(crate) start: u64,
    pub(crate) end: u64,
    pub(crate) repl: Option<u64>,
}

#[derive(Clone, Debug)]
pub(crate) struct SecInsert {
    pub(crate) repl_idx: u64,
    pub(crate) insert_at: u64,
    pub(crate) indent_start: u64,
    pub(crate) indent_end: u64,
    pub(crate) can_chain: bool,
    pub(crate) keys: Set<Str>,
}

#[derive(Clone, Debug)]
pub(crate) struct EditBatch {
    pub(crate) splices: Vec<SpliceSlot>,
    pub(crate) repls: Vec<Bytes>,
    pub(crate) sec_inserts: Vec<SecInsert>,
    pub(crate) sec_insert_map: Map<u64, u64>,
    pub(crate) del_sections: Set<u64>,
    pub(crate) min_start: u64,
    pub(crate) max_end: u64,
    pub(crate) is_sorted: bool,
    pub(crate) crlf_dirty: bool,
    pub(crate) eol_ready: bool,
    pub(crate) first_nl: u64,
    pub(crate) first_eol_start: u64,
}

pub(crate) fn edit_batch_new() -> EditBatch {
    EditBatch {
        splices: Vec::new(),
        repls: Vec::new(),
        sec_inserts: Vec::new(),
        sec_insert_map: rt::Map::new(),
        del_sections: rt::Set::new(),
        min_start: 0,
        max_end: 0,
        is_sorted: true,
        crlf_dirty: false,
        eol_ready: false,
        first_nl: 0,
        first_eol_start: 0,
    }
}

pub(crate) fn edit_batch_clear(b: &mut EditBatch) {
    b.splices.clear();
    b.repls.clear();
    b.sec_inserts.clear();
    b.sec_insert_map.clear();
    b.del_sections.clear();
    b.min_start = 0;
    b.max_end = 0;
    b.is_sorted = true;
    b.crlf_dirty = false;
    b.eol_ready = false;
    b.first_nl = 0;
    b.first_eol_start = 0;
}

#[inline]
pub(crate) fn bytes_contain(s: &[u8], needle: u8) -> bool {
    rt::bytes::find_byte(s, 0, s.len() as u64, needle) < s.len() as u64
}

/// Record whether splicing `[start, end) -> repl` could flip `detect_crlf` for later insertions.
pub(crate) fn note_crlf(
    b: &mut EditBatch,
    src: &[u8],
    has_cr: bool,
    start: u64,
    end: u64,
    repl: &[u8],
) {
    if b.crlf_dirty {
        return;
    }
    if !has_cr {
        if !repl.is_empty() && bytes_contain(repl, b'\r') {
            b.crlf_dirty = true;
        }
        return;
    }
    if !b.eol_ready {
        let nl: u64 = rt::bytes::find_byte(src, 0, src.len() as u64, b'\n');
        b.first_nl = nl;
        b.first_eol_start = if nl < src.len() as u64 && nl > 0 && src[(nl - 1) as usize] == b'\r' {
            nl - 1
        } else {
            nl
        };
        b.eol_ready = true;
    }
    if start > b.first_nl {
        return;
    }
    if end <= b.first_eol_start && !bytes_contain(repl, b'\n') && !bytes_contain(repl, b'\r') {
        return;
    }
    b.crlf_dirty = true;
}

/// Require strict separation (neither overlapping nor touching endpoints) so `expand_blank_around_line`
/// and adjacent insert/replace boundaries always match sequential execution.
pub(crate) fn can_place_span(b: &EditBatch, start: u64, end: u64) -> bool {
    if b.splices.is_empty() {
        return true;
    }
    if start > b.max_end || end < b.min_start {
        return true;
    }
    for &sp in b.splices.iter() {
        if !(sp.end < start || end < sp.start) {
            return false;
        }
    }
    true
}

pub(crate) fn push_splice(b: &mut EditBatch, start: u64, end: u64, repl: Option<u64>) {
    if b.splices.is_empty() {
        b.min_start = start;
        b.max_end = end;
        b.is_sorted = true;
    } else if start > b.max_end {
        b.max_end = end;
    } else {
        b.is_sorted = false;
        if start < b.min_start {
            b.min_start = start;
        }
        if end > b.max_end {
            b.max_end = end;
        }
    }
    b.splices.push_grown(SpliceSlot { start, end, repl });
}

pub(crate) fn try_add_replace(
    b: &mut EditBatch,
    src: &[u8],
    has_cr: bool,
    start: u64,
    end: u64,
    repl: Bytes,
) -> bool {
    if !can_place_span(b, start, end) {
        return false;
    }
    note_crlf(b, src, has_cr, start, end, &repl);
    let ri: u64 = b.repls.len() as u64;
    b.repls.push_grown(repl);
    push_splice(b, start, end, Some(ri));
    true
}

pub(crate) fn try_add_insert(
    b: &mut EditBatch,
    src: &[u8],
    has_cr: bool,
    crlf: bool,
    section_idx: u64,
    key: Str,
    point: SectionInsertPoint,
    val_bytes: &[u8],
) -> bool {
    if b.crlf_dirty || b.del_sections.contains(&section_idx) {
        return false;
    }
    let eol = eol_bytes(crlf);
    if let Some(slot_i) = b.sec_insert_map.get_cloned(&section_idx) {
        if !b.sec_inserts[slot_i as usize].can_chain {
            return false;
        }
        if b.sec_inserts[slot_i as usize].keys.contains_str(&key) {
            return false;
        }
        let ri: u64 = b.sec_inserts[slot_i as usize].repl_idx;
        let is: u64 = b.sec_inserts[slot_i as usize].indent_start;
        let ie: u64 = b.sec_inserts[slot_i as usize].indent_end;
        let at: u64 = b.sec_inserts[slot_i as usize].insert_at;
        append_single_key_line(
            &mut b.repls[ri as usize],
            src,
            is,
            ie,
            false,
            &key,
            val_bytes,
            eol,
            false,
        );
        let _ = b.sec_inserts[slot_i as usize].keys.insert(key);
        note_crlf(b, src, has_cr, at, at, val_bytes);
        return true;
    }
    if !can_place_span(b, point.insert_at, point.insert_at) {
        return false;
    }
    let mut ins = Bytes::with_capacity(
        (val_bytes.len() as u64 + key.len() as u64 + (point.indent_end - point.indent_start) + 12)
            as usize,
    );
    append_single_key_line(
        &mut ins,
        src,
        point.indent_start,
        point.indent_end,
        point.needs_leading_eol,
        &key,
        val_bytes,
        eol,
        point.extra_trailing_eol,
    );
    let ri: u64 = b.repls.len() as u64;
    note_crlf(b, src, has_cr, point.insert_at, point.insert_at, &ins);
    b.repls.push_grown(ins);
    push_splice(b, point.insert_at, point.insert_at, Some(ri));
    let mut keys: Set<Str> = rt::Set::new();
    let _ = keys.insert(key);
    let slot_i: u64 = b.sec_inserts.len() as u64;
    b.sec_inserts.push_grown(SecInsert {
        repl_idx: ri,
        insert_at: point.insert_at,
        indent_start: point.indent_start,
        indent_end: point.indent_end,
        can_chain: !point.extra_trailing_eol,
        keys,
    });
    b.sec_insert_map.insert(section_idx, slot_i);
    true
}

pub(crate) fn try_add_delete(
    b: &mut EditBatch,
    src: &[u8],
    has_cr: bool,
    section_idx: u64,
    start: u64,
    end: u64,
) -> bool {
    if b.sec_insert_map.contains(&section_idx) {
        return false;
    }
    if !can_place_span(b, start, end) {
        return false;
    }
    note_crlf(b, src, has_cr, start, end, b"");
    push_splice(b, start, end, None);
    let _ = b.del_sections.insert(section_idx);
    true
}

/// Apply all strictly separated pending splices to `src` in a single sorted pass.
pub(crate) fn apply_splices(src: &[u8], b: &mut EditBatch) -> Bytes {
    if !b.is_sorted && b.splices.len() > 1 {
        rt::sure(rt::vec_::sort_by(
            &mut b.splices,
            |&a, &c| -> Result<_, std::convert::Infallible> {
                if a.start < c.start {
                    Ok(Ordering::Less)
                } else if a.start > c.start {
                    Ok(Ordering::Greater)
                } else {
                    Ok(Ordering::Equal)
                }
            },
        ));
    }
    let mut removed: u64 = 0;
    let mut added: u64 = 0;
    for &sp in b.splices.iter() {
        removed += sp.end - sp.start;
        if let Some(ri) = sp.repl {
            added += b.repls[ri as usize].len() as u64;
        }
    }
    let mut out = Bytes::with_capacity((src.len() as u64 - removed + added) as usize);
    let mut pos: u64 = 0;
    for &sp in b.splices.iter() {
        if sp.start > pos {
            rt::push_bytes(&mut out, &src[pos as usize..sp.start as usize]);
        }
        if let Some(ri) = sp.repl {
            let rv = &b.repls[ri as usize];
            if !rv.is_empty() {
                rt::push_bytes(&mut out, rv);
            }
        }
        pos = sp.end;
    }
    if pos < src.len() as u64 {
        rt::push_bytes(&mut out, &src[pos as usize..src.len()]);
    }
    out
}

#[derive(Clone, Debug)]
pub(crate) enum BatchAction {
    Enqueued,
    Applied(Bytes),
    FlushAndRetry,
}

pub(crate) fn eval_op_doc(
    src: &[u8],
    doc: &CstDoc,
    op: &EditOp,
    spec: Spec,
    mode: ApplyMode,
) -> Result<OpStep, EditError> {
    match op {
        EditOp::Set {
            path,
            raw_value,
            as_string,
        } => apply_set_doc(src, doc, path, raw_value, *as_string, spec, mode),
        EditOp::Del { path, if_exists } => apply_del_doc(src, doc, path, *if_exists, spec, mode),
    }
}

pub(crate) fn plan_and_enqueue(
    src: &[u8],
    doc: &CstDoc,
    batch: &mut EditBatch,
    has_cr: bool,
    op: &EditOp,
    spec: Spec,
    mode: ApplyMode,
) -> Result<BatchAction, EditError> {
    // While splices are pending, a planning error may stem from an earlier op's container reshape
    // or mask an earlier op's validation failure; flush first and retry on the updated buffer.
    let step: OpStep = match mode {
        ApplyMode::Batch => match eval_op_doc(src, doc, op, spec, mode) {
            Ok(v) => v,
            Err(EditError::Parse(..) | EditError::NotFound(..) | EditError::Conflict { .. }) => {
                return Ok(BatchAction::FlushAndRetry);
            }
        },
        ApplyMode::BatchFresh | ApplyMode::Immediate => eval_op_doc(src, doc, op, spec, mode)?,
    };
    match step {
        OpStep::Noop => Ok(BatchAction::Enqueued),
        OpStep::Applied(edited) => Ok(BatchAction::Applied(edited)),
        OpStep::Fallback => Ok(BatchAction::FlushAndRetry),
        OpStep::Replace { start, end, repl } => {
            if try_add_replace(batch, src, has_cr, start, end, repl) {
                Ok(BatchAction::Enqueued)
            } else {
                Ok(BatchAction::FlushAndRetry)
            }
        }
        OpStep::InsertKey {
            section_idx,
            key,
            point,
            val_buf,
        } => {
            if try_add_insert(
                batch,
                src,
                has_cr,
                doc.crlf,
                section_idx,
                key,
                point,
                &val_buf,
            ) {
                Ok(BatchAction::Enqueued)
            } else {
                Ok(BatchAction::FlushAndRetry)
            }
        }
        OpStep::DeleteEntry {
            section_idx,
            start,
            end,
        } => {
            if try_add_delete(batch, src, has_cr, section_idx, start, end) {
                Ok(BatchAction::Enqueued)
            } else {
                Ok(BatchAction::FlushAndRetry)
            }
        }
    }
}

/// Execute one op immediately without a pre-parsed CST, taking the zero-CST fast path when eligible.
pub(crate) fn apply_single_op_immediate(
    src: &[u8],
    op: &EditOp,
    spec: Spec,
    has_cr: bool,
) -> Result<OpStep, EditError> {
    if !has_cr {
        if let EditOp::Set {
            path,
            raw_value,
            as_string,
        } = op
        {
            let segs: Vec<PathSeg> =
                parse_segments_with(path, spec).map_err(|e| EditError::Parse(e.clone()))?;
            let val_buf: Bytes = prepare_value_bytes(raw_value, *as_string, spec)?;
            if let Some(sp) = try_fast_entry_span(src, &segs, false) {
                return Ok(OpStep::Applied(splice_one(src, sp.start, sp.end, &val_buf)));
            }
            let doc: CstDoc = parse_cst_bytes_validated(src, spec, true, has_cr)
                .map_err(|e| EditError::Parse(e))?;
            return apply_set_parsed(src, &doc, path, &segs, val_buf, ApplyMode::Immediate);
        } else if let EditOp::Del { path, .. } = op {
            let segs: Vec<PathSeg> =
                parse_segments_with(path, spec).map_err(|e| EditError::Parse(e))?;
            if let Some(sp) = try_fast_entry_span(src, &segs, true) {
                let r: ByteRange = expand_blank_around_line(src, sp.start, sp.end);
                return Ok(OpStep::Applied(splice_one(src, r.start, r.end, b"")));
            }
        }
    }
    let doc: CstDoc =
        parse_cst_bytes_validated(src, spec, true, has_cr).map_err(|e| EditError::Parse(e))?;
    eval_op_doc(src, &doc, op, spec, ApplyMode::Immediate)
}

/// Apply `ops` sequentially against `src` (already validated), re-validating after every mutating op.
pub(crate) fn apply_sequential(
    src: &[u8],
    ops: &[EditOp],
    spec: Spec,
    init_has_cr: bool,
) -> Result<Bytes, EditError> {
    let mut has_cr: bool = init_has_cr;
    let mut has_owned: bool = false;
    let mut owned = Bytes::new();
    for op in ops.iter() {
        let step: OpStep = if has_owned {
            apply_single_op_immediate(&owned, op, spec, has_cr)?
        } else {
            apply_single_op_immediate(src, op, spec, has_cr)?
        };
        if let OpStep::Applied(next) = step {
            has_cr = check_bytes_with_cr(&next, spec).map_err(|e| EditError::Parse(e))?;
            owned = next;
            has_owned = true;
        }
    }
    if has_owned {
        return Ok(owned);
    }
    let mut out = Bytes::with_capacity(src.len());
    rt::push_bytes(&mut out, src);
    Ok(out)
}

#[derive(Clone, Debug)]
pub(crate) enum FlushResult {
    Ready { bytes: Bytes, has_cr: bool },
    Replayed(Bytes),
}

pub(crate) fn flush_or_replay(
    src: &[u8],
    batch: &mut EditBatch,
    tail_ops: &[EditOp],
    spec: Spec,
    has_cr: bool,
) -> Result<FlushResult, EditError> {
    let next: Bytes = apply_splices(src, batch);
    let validated: Option<bool> = check_bytes_with_cr(&next, spec).ok();
    match validated {
        Some(next_cr) => Ok(FlushResult::Ready {
            bytes: next,
            has_cr: next_cr,
        }),
        None => Ok(FlushResult::Replayed(apply_sequential(
            src, tail_ops, spec, has_cr,
        )?)),
    }
}
