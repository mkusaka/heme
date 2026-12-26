use crate::*;

#[derive(Debug)]
pub struct ResultDrain {
    pub rows: Spool,
    pub boundary: WriteBoundary,
    pub floor: u64,
    pub left: u64,
    pub changes: i64,
    pub total_changes: i64,
    pub aborted_total: i64,
    pub last_insert_rowid: i64,
}

/// Check the exact encoded length, including serial types, *before*
/// forming a buffered DML record. Repeated indexed columns count again.
pub fn record_budget(vals: &[OwnedVal], id: i64, slots: &[Field]) -> Result<(), Error> {
    let n = if slots.is_empty() {
        vals.len() as u64
    } else {
        slots.len() as u64
    };
    let mut serials = 0u64;
    let mut body = 0u64;
    for i in 0..n {
        let code = tr_code(vals, id, tr_field(vals, slots, i)?)?;
        serials += varint_len(code);
        body += serial_len(code)?;
        if body > MAX_BUFFERED_RECORD {
            return Err(Error::ResourceLimit);
        }
    }
    let mut h = serials + 1;
    while varint_len(h) + serials != h {
        h += 1;
    }
    if h + body > MAX_BUFFERED_RECORD {
        return Err(Error::ResourceLimit);
    };
    Ok(())
}

pub fn buffer_record(vals: &[OwnedVal], bytes: &mut Bytes) -> Result<(), Error> {
    record_budget(vals, 0, &[])?;
    put_record(vals, 0, &[], bytes)
}

pub fn write_budget(
    cat: &Catalog,
    rules: &Rules,
    row: &WriteRow,
    indexes: IndexSet<'_>,
) -> Result<(), Error> {
    record_budget(
        &row.vals,
        row.id,
        &cat.trees[rules.primary.raw as usize].slots,
    )?;
    for &tree in mu_indexes(rules, indexes).iter() {
        record_budget(&row.vals, row.id, &cat.trees[tree.raw as usize].slots)?;
    }
    Ok(())
}

/// Changes, targets and immediate checks are complete before publishing
/// even the first row. A drain keeps its own range above the frozen targets.
pub fn start_change(
    s: &mut Session,
    prog: &Program,
    values: &[OwnedVal],
    fragments: &[ReadFragment],
    fast: &Option<FastDml>,
) -> Result<(), Error> {
    if !s.draining.is_empty() || values.len() as u64 != prog.parameter_count as u64 {
        return Err(Error::Corrupt);
    }
    let boundary = begin_statement(s)?;
    seed_attempt(&mut s.pager);
    let floor = s.pager.work.spool_top;
    let result: Result<_, Error> = (|| {
        let mut out = Output {
            destination: Destination::Typed,
            buf: Bytes::new(),
            cells: Vec::new(),
            returning: spool_new(),
            scratch: String::new(),
            spill: None,
            spilled: 0,
            sent: 0,
            sealed: 0,
            last_size: 0,
            repeats: Vec::new(),
        };
        let ran = 'try_1: {
            let Some(held) = s.catalog.clone() else {
                break 'try_1 Err(Error::Corrupt);
            };
            let cat = &*held;
            s.exec.values.clear();
            let quick = if s.pager.fast_paths {
                match fast_auto(s, boundary, fast, prog, values) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }
            } else {
                None
            };
            let tried = if quick.is_some() || !s.pager.fast_paths {
                quick
            } else {
                match try_bound_update_scan(s, cat, prog, values) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }
            };
            let done = match tried {
                Some(done) => done,
                None => match execute_dml(
                    &mut s.pager,
                    cat,
                    prog,
                    b"",
                    DmlInput::Prepared(values, fragments),
                    &mut s.exec,
                    &mut s.facts,
                    &mut s.rules,
                    &mut s.work,
                    &mut s.tree,
                    false,
                    &mut out,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
            };
            match check_session(s, CheckTime::Statement) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(done)
        };
        let pending = match ran {
            Ok(done) => done,
            Err(e) => {
                reset_work_to(&mut s.pager.work, &mut s.work, floor);
                let _ = finish_failed_attempt(s, boundary)?;
                return Err(e);
            }
        };
        let top = if out.returning.span.is_some() {
            s.pager.work.spool_top
        } else {
            floor
        };
        reset_work_to(&mut s.pager.work, &mut s.work, top);
        s.draining.push(ResultDrain {
            rows: out.returning,
            boundary,
            floor,
            left: pending.rows,
            changes: pending.changes,
            total_changes: pending.total_changes,
            aborted_total: s.pager.attempt.aborted_total,
            last_insert_rowid: pending.last_insert_rowid,
        });
        Ok(())
    })();
    trim_execution(&mut s.exec);
    result
}

/// An open transaction tried the fast plan before its statement mark; an
/// automatic one tries a single-row plan here, once its boundary holds the
/// write lock (a scan keeps try_bound_update_scan, which never poisons). The
/// counts publish only after the commit (complete_change), as ordinary DML's do.
pub fn fast_auto(
    s: &mut Session,
    boundary: WriteBoundary,
    fast: &Option<FastDml>,
    prog: &Program,
    values: &[OwnedVal],
) -> Result<Option<Outcome>, Error> {
    let Some(plan) = fast else {
        return Ok(None);
    };
    if !matches!(boundary, WriteBoundary::Automatic) || matches!(plan, FastDml::UpdateScan(_)) {
        return Ok(None);
    }
    let kept = s.pager.sql;
    if !fast_dml(s, plan, prog, values)? {
        return Ok(None);
    }
    let a = s.pager.attempt;
    s.pager.sql.changes = kept.changes;
    s.pager.sql.total_changes = kept.total_changes;
    s.pager.sql.last_insert_rowid = kept.last_insert_rowid;
    Ok(Some(Outcome {
        rows: 0,
        peak_rows: 0,
        plan: Plan::NoTable,
        changes: a.changes,
        total_changes: a.total_changes,
        last_insert_rowid: a.last_insert_rowid,
        used_outer: false,
        used_non_trig_outer: false,
        ran: false,
    }))
}

pub fn drain_row(
    s: &mut Session,
    cells: &mut Vec<OwnedVal>,
    width: u64,
) -> Result<StepResult, Error> {
    if s.draining.len() != 1 {
        return Err(Error::Corrupt);
    }
    let more = spool_take(
        &mut s.pager.work,
        &mut s.draining[0].rows,
        &mut s.exec.row,
        MAX_BUFFERED_RECORD,
    )?;
    if !more {
        if s.draining[0].left != 0 {
            return Err(Error::Corrupt);
        }
        complete_change(s, width)?;
        return Ok(StepResult::Done);
    }
    if s.draining[0].left == 0 {
        return Err(Error::Corrupt);
    }
    s.draining[0].left -= 1;
    decode_owned(&s.exec.row, width + 1, cells)?;
    if cells.len() as u64 != width {
        return Err(Error::Corrupt);
    }
    Ok(StepResult::Row)
}

pub fn take_boundary(s: &mut Session) -> WriteBoundary {
    let boundary = s.draining[0].boundary;
    {
        let floor = s.draining[0].floor;
        rewind_spool(&mut s.pager.work, floor)
    };
    s.draining.clear();
    trim_execution(&mut s.exec);
    boundary
}

pub fn trim_execution(e: &mut ExecScratch) {
    if e.row.capacity() as u64 > SS_KEEP_BYTES {
        e.row = Bytes::new();
    }
    if e.result.capacity() as u64 > SS_KEEP_BYTES {
        e.result = Bytes::new();
    }
    if e.decode.bytes.capacity() as u64 > SS_KEEP_BYTES {
        e.decode = decode_new();
    }
}

pub fn cancel_change(s: &mut Session) -> Result<(), Error> {
    let pending = DmlAttempt {
        changes: s.draining[0].changes,
        total_changes: s.draining[0].total_changes,
        aborted_total: s.draining[0].aborted_total,
        last_insert_rowid: s.draining[0].last_insert_rowid,
    };
    let boundary = take_boundary(s);
    cancel_statement(s, boundary)?;
    publish_aborted(&mut s.pager, pending);
    Ok(())
}

/// Consume the pending boundary before accepting it: a failed final sync
/// is reported once and is never retried by reset or close.
pub fn complete_change(s: &mut Session, width: u64) -> Result<(), Error> {
    let pending = DmlAttempt {
        changes: s.draining[0].changes,
        total_changes: s.draining[0].total_changes,
        aborted_total: s.draining[0].aborted_total,
        last_insert_rowid: s.draining[0].last_insert_rowid,
    };
    let boundary = take_boundary(s);
    // accept_statement(.Automatic) calls verify_commit_names (check_lease for
    // exclusive_wal) first and cancels the boundary on error, so skip repeating it.
    // A nested write without RETURNING only merges its private statement
    // level into the transaction. Keep the check for parked results.
    let private_edit = width == 0
        && matches!(boundary, WriteBoundary::Nested(_))
        && pinned_rollback_edit(&s.pager);
    if !private_edit
        && !(matches!(s.pager.lease.scope, LeaseScope::PrivateVolume)
            && !matches!(s.pager.phase, Phase::Poisoned))
        && !(matches!(boundary, WriteBoundary::Automatic) && exclusive_wal(&s.pager))
        && !windows_wal_statement_pinned(&s.pager)
    {
        let valid = check_lease(&s.pager);
        if let Err(e) = valid {
            cancel_statement(s, boundary)?;
            s.pager.sql.changes = 0;
            return Err(e);
        }
    }
    let accepted = accept_statement(s, boundary);
    if let Err(e) = accepted {
        if matches!(e, Error::Constraint) {
            publish_aborted(&mut s.pager, pending);
        } else {
            s.pager.sql.changes = 0;
        }
        return Err(e);
    }
    s.pager.sql.changes = pending.changes;
    s.pager.sql.total_changes = pending.total_changes;
    s.pager.sql.last_insert_rowid = pending.last_insert_rowid;
    Ok(())
}
