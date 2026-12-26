use crate::*;

/// Prepare the first statement in `sql`, setting `tail` to the offset right
/// past its terminating `;` (or `sql.len`). Returns `.None` for empty input.
/// Permits preparing against the pinned catalog while another statement is
/// active (except ALTER/PRAGMA, which fail Busy).
pub fn prepare_owned_next_in(
    db: &mut Database,
    sql: String,
    tail: &mut u64,
    mode: PrepareMode,
) -> Result<Option<Statement>, Error> {
    let result: Result<_, Error> = (|| {
        let entry = prepare_enter(db)?;
        let result: Result<_, Error> = (|| {
            prepare_refresh(db, &entry, &sql)?;
            let next = prepare_sql_next(&mut db.session, &sql, ReadForm::Compact)?;
            *tail = next.tail;
            let Some(mut plan) = next.plan else {
                return Ok(None);
            };
            plan.source = if next.end == sql.len() as u64 {
                sql
            } else {
                sql[..next.end as usize].to_string()
            };
            if mode == PrepareMode::QuietExpired {
                plan.stamp = EXPIRED_STAMP;
                plan.expire = EXPIRED_EPOCH;
            }
            let values = if plan.arity == 0 {
                Vec::new()
            } else {
                let mut v = Vec::with_capacity(plan.arity as u64 as usize);
                for _ in 0..plan.arity as u64 {
                    v.push(OwnedVal::Null);
                }
                v
            };
            let st = new_statement(db, plan, values)?;
            if mode == PrepareMode::Normal {
                apply_prepared_trusted_schema(&mut db.session, &st.plan);
            }
            Ok(Some(st))
        })();
        prepare_leave(db, &entry);
        result
    })();
    if result.is_err() {
        signal_poison(db);
    }
    result
}

pub fn prepare_owned_next(
    db: &mut Database,
    sql: String,
    tail: &mut u64,
) -> Result<Option<Statement>, Error> {
    prepare_owned_next_in(db, sql, tail, PrepareMode::Normal)
}

impl Database {
    pub fn prepare(&mut self, sql: &str) -> Result<Statement, Error> {
        prepare_owned(self, sql.to_string())
    }
}

pub fn acquire_statement_id(
    family: &mut Option<StatementFamily>,
) -> Result<(u64, u64, Arc<AtomicU64>, Arc<AtomicU64>), Error> {
    let f = family.get_or_insert_with(|| {
        let tag = next_connection_tag();
        StatementFamily {
            tag,
            life: Arc::new(AtomicU64::new(tag)),
            gate: Arc::new(AtomicU64::new(GATE_BUSY)),
            last_serial: 0,
            children: 0,
        }
    });
    if f.last_serial == u64::MAX {
        return Err(Error::ResourceLimit);
    }
    f.last_serial += 1;
    f.children += 1;
    Ok((f.tag, f.last_serial, f.life.clone(), f.gate.clone()))
}

/// A connection identity no other connection of this process ever has. Zero
/// means closed and [`CLOSE_ONLY`] is reserved, so tags start above both.
/// Blood takes the address of a live heap cell instead.
fn next_connection_tag() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(CLOSE_ONLY + 1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

#[inline]
pub fn new_statement(
    db: &mut Database,
    plan: PreparedSql,
    values: Vec<OwnedVal>,
) -> Result<Statement, Error> {
    let (owner, serial, life, gate) = acquire_statement_id(&mut db.family)?;
    Ok(Statement {
        life,
        gate,
        owner,
        serial,
        retained: 0,
        state: StatementPhase::Ready,
        values,
        cells: Vec::new(),
        plan,
        failed_ext: 0,
        single: OwnedVal::Null,
        active_kind: ActiveKind::None,
        rb_gate: 1,
        rb_pos: 0,
        rb_len: 0,
        res_miss: 0,
        res_skip: 0,
        rb_kind: DrainBufKind::Int2,
        rb_has_keys: false,
        eager_done: false,
        meta_rebound: false,
        rb_start_rem: 0,
        rb_start_last: None,
        rb_start_leaf: None,
        rb_start_at: 0,
        rb_vals: Vec::new(),
        rb_rowids: Vec::new(),
        rb_keys: Bytes::new(),
        rb_segs: Vec::new(),
        rb_popped: Vec::new(),
        frame: Vec::new(),
        reading: Vec::new(),
        clock: None,
    })
}

impl Statement {
    pub fn parameter_count(&self) -> u32 {
        self.plan.arity
    }
}

impl Statement {
    #[inline]
    pub fn column_count(&self) -> u32 {
        if matches!(self.plan.body, PreparedBody::Single(_)) {
            1
        } else {
            self.plan.columns.len() as u64 as u32
        }
    }
}

impl Statement {
    pub fn column_name(&self, column: u32) -> Result<&[u8], Error> {
        live_statement(self)?;
        if column >= self.column_count() {
            return Err(Error::Usage);
        }
        if matches!(self.plan.body, PreparedBody::Single(_)) {
            return Ok(self.plan.single_name.as_bytes());
        }
        Ok(self.plan.columns[column as usize].name.as_bytes())
    }
}

impl Statement {
    pub fn column_decltype(&self, column: u32) -> Result<&[u8], Error> {
        live_statement(self)?;
        if column >= self.column_count() {
            return Err(Error::Usage);
        }
        if matches!(self.plan.body, PreparedBody::Single(_)) {
            return Ok(self.plan.single_decl.as_bytes());
        }
        Ok(self.plan.columns[column as usize].decl.as_bytes())
    }
}

impl Statement {
    #[inline]
    pub fn column(&self, column: u32) -> Result<&OwnedVal, Error> {
        live_statement(self)?;
        if let StatementPhase::BoundRow(slot) = self.state {
            if column != 0 {
                return Err(Error::Usage);
            }
            return Ok(&self.values[slot as usize]);
        }
        if matches!(self.state, StatementPhase::SingleRow) {
            if column != 0 {
                return Err(Error::Usage);
            }
            return Ok(&self.single);
        }
        if !matches!(self.state, StatementPhase::Pull) || column as u64 >= self.cells.len() as u64 {
            return Err(Error::Usage);
        }
        Ok(&self.cells[column as usize])
    }
}

#[inline]
pub fn binding_bytes(value: &OwnedVal) -> u64 {
    match value {
        OwnedVal::Text(b) | OwnedVal::Blob(b) => b.len() as u64,
        _ => 0,
    }
}

impl Statement {
    pub fn bind(&mut self, index: u32, value: &OwnedVal) -> Result<(), Error> {
        let binding = match value {
            OwnedVal::Null => Binding::Null,
            OwnedVal::Int(x) => Binding::Int(*x),
            OwnedVal::Real(x) => Binding::Real(*x),
            OwnedVal::Text(t) => Binding::Text(t),
            OwnedVal::Blob(b) => Binding::Blob(b),
        };
        set_binding(self, index, binding)
    }
}

/// Borrow the input until state, range and total budget are known good.
/// This lets both the Blood and foreign entry points copy exactly once.
#[derive(Clone, Copy, Debug)]
pub enum Binding<'a> {
    Null,
    Int(i64),
    Real(f64),
    Text(&'a [u8]),
    Blob(&'a [u8]),
}

#[cold]
pub fn write_binding_int64_slow(st: &mut Statement, slot: u32, value: i64) {
    let old = binding_bytes(&st.values[slot as usize]);
    if old != 0 {
        st.retained -= old;
    }
    st.values[slot as usize] = OwnedVal::Int(value);
}

#[inline]
pub fn set_owned_int(slot: &mut OwnedVal, value: i64) {
    *slot = OwnedVal::Int(value);
}

#[inline]
pub fn clear_owned_val(slot: &mut OwnedVal) {
    if !matches!(slot, OwnedVal::Null) {
        *slot = OwnedVal::Null;
    }
}

#[inline(always)]
pub fn write_binding_int64(st: &mut Statement, slot: u32, value: i64) {
    if matches!(
        st.values[slot as usize],
        OwnedVal::Text(_) | OwnedVal::Blob(_)
    ) {
        write_binding_int64_slow(st, slot, value);
        return;
    }
    st.values[slot as usize] = OwnedVal::Int(value);
}

#[inline]
pub fn set_binding(st: &mut Statement, index: u32, value: Binding<'_>) -> Result<(), Error> {
    live_statement(st)?;
    if !matches!(st.state, StatementPhase::Ready) || index == 0 || index > st.parameter_count() {
        return Err(Error::Usage);
    }
    let n = match value {
        Binding::Text(b) | Binding::Blob(b) => b.len() as u64,
        _ => 0,
    };
    if n > MAX_BUFFERED_RECORD {
        return Err(Error::ResourceLimit);
    }
    let slot = index - 1;
    let mut bytes = st.retained - binding_bytes(&st.values[slot as usize]);
    charge(&mut bytes, n)?;
    match value {
        Binding::Null => {
            st.values[slot as usize] = OwnedVal::Null;
        }
        Binding::Int(i) => {
            st.values[slot as usize] = OwnedVal::Int(i);
        }
        Binding::Real(x) => {
            st.values[slot as usize] = if x.is_nan() {
                OwnedVal::Null
            } else {
                OwnedVal::Real(x)
            };
        }
        Binding::Text(t) => write_binding_bytes_slot(&mut st.values[slot as usize], t, true),
        Binding::Blob(b) => write_binding_bytes_slot(&mut st.values[slot as usize], b, false),
    }
    st.retained = bytes;
    Ok(())
}

#[inline]
pub fn write_binding_bytes_slot(dst: &mut OwnedVal, src: &[u8], is_text: bool) {
    let prev = std::mem::replace(dst, OwnedVal::Null);
    let mut buf = match prev {
        OwnedVal::Text(mut v) | OwnedVal::Blob(mut v)
            if v.len() == src.len() && src.len() <= 4096 =>
        {
            if !src.is_empty() {
                copy_bytes_exact(&mut v, src);
            }
            *dst = if is_text {
                OwnedVal::Text(v)
            } else {
                OwnedVal::Blob(v)
            };
            return;
        }
        OwnedVal::Text(mut v) | OwnedVal::Blob(mut v) if v.len() <= 4096 && src.len() <= 4096 => {
            v.clear();
            v
        }
        _ => Vec::new(),
    };
    if !src.is_empty() {
        buf.extend_from_slice(src);
    }
    *dst = if is_text {
        OwnedVal::Text(buf)
    } else {
        OwnedVal::Blob(buf)
    };
}

impl Statement {
    pub fn clear_bindings(&mut self) -> Result<(), Error> {
        live_statement(self)?;
        if !matches!(self.state, StatementPhase::Ready) {
            return Err(Error::Usage);
        }
        for v in self.values.iter_mut() {
            *v = OwnedVal::Null;
        }
        self.retained = 0;
        Ok(())
    }
}

#[inline]
pub fn plan_is_writer(plan: &PreparedSql) -> bool {
    if plan.writes {
        return true;
    }
    if let PreparedBody::Command(op) = &plan.body {
        return !matches!(op, Control::Pragma(req) if is_read_only_pragma(req));
    }
    false
}

pub fn plan_allowed_while_active(plan: &PreparedSql, access: ActiveAccess) -> bool {
    match &plan.body {
        PreparedBody::Single(_)
        | PreparedBody::Point(_)
        | PreparedBody::Select(_)
        | PreparedBody::Join(_) => true,
        PreparedBody::Schema(_) => matches!(access, ActiveAccess::Idle),
        PreparedBody::Command(op) => control_allowed_while_active(op, access),
        PreparedBody::Data(prog) => {
            if matches!(prog.body, ProgramBody::Select(_)) {
                true
            } else {
                !matches!(access, ActiveAccess::Writer)
            }
        }
    }
}

/// Fast-path reader entry when the connection is already known idle.
#[inline]
pub fn enter_reader_unchecked(db: &mut Database, st: &mut Statement) {
    db.active_readers = 1;
    db.session.active_readers = 1;
    db.active_serial = st.serial;
    st.active_kind = ActiveKind::Reader;
}

#[inline]
pub fn enter_activity(db: &mut Database, st: &mut Statement, kind: ActiveKind) {
    if kind == ActiveKind::Writer {
        db.active_writer = st.serial;
        db.session.active_writer = st.serial;
        db.active_serial = st.serial;
        st.active_kind = ActiveKind::Writer;
        return;
    }
    db.active_readers += 1;
    db.session.active_readers = db.active_readers;
    if db.active_writer == 0 && db.active_serial == 0 {
        db.active_serial = st.serial;
    }
    st.active_kind = ActiveKind::Reader;
}

/// Idempotent exit: decrements the exact counter `st` entered with, never
/// underflowing and never releasing an active sibling's count.
#[inline]
pub fn leave_activity(db: &mut Database, st: &mut Statement) {
    match st.active_kind {
        ActiveKind::None => (),
        ActiveKind::Writer => {
            if db.active_writer == st.serial {
                db.active_writer = 0;
                db.session.active_writer = 0;
            }
            st.active_kind = ActiveKind::None;
            if db.active_writer == 0 {
                db.active_serial = if db.active_readers != 0 { 1 } else { 0 };
            }
        }
        ActiveKind::Reader => {
            if db.active_readers > 0 {
                db.active_readers -= 1;
                db.session.active_readers = db.active_readers;
            }
            st.active_kind = ActiveKind::None;
            if db.active_writer != 0 {
                db.active_serial = db.active_writer;
            } else if db.active_readers == 0 {
                db.active_serial = 0;
            } else if db.active_serial == st.serial {
                db.active_serial = 1;
            }
        }
    }
}

pub fn start_stmt_join(s: &mut Session, st: &mut Statement) -> Result<(), Error> {
    if !st.reading.is_empty() || !matches!(st.plan.body, PreparedBody::Join(_)) {
        return Err(Error::Corrupt);
    }
    let prev = std::mem::replace(&mut st.plan.body, PreparedBody::Join(Vec::new()));
    let PreparedBody::Join(mut plans) = prev else {
        return Err(Error::Corrupt);
    };
    let result: Result<_, Error> = (|| {
        if plans.len() != 1 {
            return Err(Error::Corrupt);
        }
        let result: Result<_, Error> =
            (|| start_join(s, &mut plans[0], &st.values, &mut st.reading))();
        if result.is_err() {
            st.reading.clear();
        }
        result
    })();
    st.plan.body = PreparedBody::Join(plans);
    result
}

pub fn start_stmt_plan(s: &mut Session, st: &mut Statement) -> Result<u32, Error> {
    let PreparedBody::Select(plan) = &st.plan.body else {
        return Err(Error::Corrupt);
    };
    let root = plan.source.root;
    if s.frame_owner == 0 {
        start_plan(s, plan, &st.values)?;
        s.frame_owner = st.serial;
        return Ok(root);
    }
    let Some(cat) = &s.catalog else {
        return Err(Error::Corrupt);
    };
    if !s.reading.is_empty() {
        return Err(Error::Corrupt);
    }
    start_plan_in(&mut s.pager, cat, plan, &st.values, &mut st.frame)?;
    Ok(root)
}

#[inline]
pub fn resume_stmt_plan_checked(s: &mut Session, st: &mut Statement) -> Result<StepResult, Error> {
    let PreparedBody::Select(plan) = &st.plan.body else {
        return Err(Error::Corrupt);
    };
    let Some(cat) = &s.catalog else {
        return Err(Error::Corrupt);
    };
    if s.frame_owner == st.serial {
        return resume_plan_in(
            &mut s.pager,
            cat,
            plan,
            &st.values,
            &mut s.frame,
            &mut st.cells,
        );
    }
    resume_plan_in(
        &mut s.pager,
        cat,
        plan,
        &st.values,
        &mut st.frame,
        &mut st.cells,
    )
}

#[inline]
pub fn resume_stmt_plan(s: &mut Session, st: &mut Statement) -> Result<StepResult, Error> {
    if !catalog_current(s) {
        s.pager.err_primary = ABI_BUSY;
        return Err(Error::Busy);
    }
    resume_stmt_plan_checked(s, st)
}

pub fn flush_range_buf_slow(s: &mut Session, st: &mut Statement, consumed: u64) {
    match st.rb_kind {
        DrainBufKind::Int2 | DrainBufKind::OrderInt2 => {}
        DrainBufKind::Range => {
            if consumed < st.rb_len as u64 {
                s.frame[0].walk.last = if consumed == 0 {
                    st.rb_start_last
                } else if consumed <= st.rb_rowids.len() as u64 {
                    Some(st.rb_rowids[(consumed - 1) as usize])
                } else {
                    st.rb_start_last
                };
                let rem = if consumed <= st.rb_start_rem {
                    st.rb_start_rem - consumed
                } else {
                    0
                };
                s.frame[0].remaining = rem;
                s.frame[0].resume = if rem == 0 {
                    ScanResume::End
                } else {
                    ScanResume::Ordered
                };
                let mut restored = false;
                if rem > 0 && s.frame[0].mutation == Some(s.pager.mutation) {
                    let mut i = 0u64;
                    while i < st.rb_segs.len() as u64 {
                        let s_start = st.rb_segs[i as usize].start_n as u64;
                        let s_end = st.rb_segs[i as usize].end_n as u64;
                        if consumed >= s_start && consumed < s_end {
                            let s_pops = if consumed == s_start {
                                if i == 0 {
                                    0u64
                                } else {
                                    st.rb_segs[(i - 1) as usize].pop_count
                                }
                            } else {
                                st.rb_segs[i as usize].pop_count
                            };
                            let total_pops = st.rb_popped.len() as u64;
                            if s_pops <= total_pops {
                                let mut k = total_pops;
                                while k > s_pops {
                                    k -= 1;
                                    s.frame[0].walk.pending.push(st.rb_popped[k as usize]);
                                }
                                let undo_pops = total_pops - s_pops;
                                s.frame[0].walk.remaining += undo_pops;
                                if s.pager.requests >= undo_pops {
                                    s.pager.requests -= undo_pops;
                                }
                                if consumed == s_start {
                                    if i == 0 {
                                        s.frame[0].leaf = st.rb_start_leaf;
                                        s.frame[0].at = st.rb_start_at;
                                    } else {
                                        s.frame[0].leaf = None;
                                        s.frame[0].at = 0;
                                    }
                                } else {
                                    s.frame[0].leaf = Some(st.rb_segs[i as usize].leaf);
                                    s.frame[0].at =
                                        st.rb_segs[i as usize].first_at + (consumed - s_start);
                                }
                                restored = true;
                            }
                            break;
                        }
                        i += 1;
                    }
                }
                if !restored {
                    s.frame[0].leaf = None;
                    s.frame[0].at = 0;
                    s.frame[0].mutation = None;
                }
            }
            st.rb_start_leaf = None;
        }
        DrainBufKind::Index => {
            if consumed != 0
                && consumed <= st.rb_vals.len() as u64
                && !s.frame[0].ordered.is_empty()
            {
                let depth = s.frame[0].ordered[0].frames.len() as u64;
                if depth > 0 {
                    s.frame[0].ordered[0].frames[(depth - 1) as usize].at =
                        st.rb_vals[(consumed - 1) as usize] as u64;
                    s.frame[0].ordered[0].has_seek = false;
                }
                let rem = if consumed <= st.rb_start_rem {
                    st.rb_start_rem - consumed
                } else {
                    0
                };
                s.frame[0].remaining = rem;
                if st.rb_has_keys && consumed <= st.rb_rowids.len() as u64 {
                    let packed = st.rb_rowids[(consumed - 1) as usize] as u64;
                    let off = packed >> 32;
                    let len = packed & 0xffff_ffff;
                    if off + len <= st.rb_keys.len() as u64 {
                        s.frame[0].idx_key.clear();
                        s.frame[0]
                            .idx_key
                            .extend_from_slice(&st.rb_keys[off as usize..(off + len) as usize]);
                    }
                }
            }
        }
        DrainBufKind::IndexInt2 => {
            if consumed != 0
                && consumed <= st.rb_rowids.len() as u64
                && !s.frame[0].ordered.is_empty()
            {
                let packed = st.rb_rowids[(consumed - 1) as usize] as u64;
                let at = if st.rb_has_keys {
                    packed & 0xffff
                } else {
                    packed
                };
                let depth = s.frame[0].ordered[0].frames.len() as u64;
                if depth > 0 {
                    s.frame[0].ordered[0].frames[(depth - 1) as usize].at = at;
                    s.frame[0].ordered[0].has_seek = false;
                }
                let rem = if consumed <= st.rb_start_rem {
                    st.rb_start_rem - consumed
                } else {
                    0
                };
                s.frame[0].remaining = rem;
                if rem == 0 {
                    s.frame[0].resume = ScanResume::End;
                }
                if st.rb_has_keys && rem > 0 {
                    let off = (packed >> 16) & 0xff_ffff;
                    let len = (packed >> 40) & 0x1_ffff;
                    if off + len <= st.rb_keys.len() as u64 {
                        s.frame[0].idx_key.clear();
                        s.frame[0]
                            .idx_key
                            .extend_from_slice(&st.rb_keys[off as usize..(off + len) as usize]);
                    }
                }
            }
        }
    }
}

#[inline]
pub fn flush_range_buf(s: &mut Session, st: &mut Statement) {
    if st.rb_len == 0 {
        return;
    }
    let consumed = st.rb_pos as u64;
    if matches!(st.rb_kind, DrainBufKind::OrderInt2) {
        if consumed != 0
            && st.reading.len() == 1
            && matches!(st.reading[0].cursor.resume, ScanResume::Flat)
        {
            let c_pos = st.reading[0].cursor.order_rows.pos;
            let c_end = st.reading[0].cursor.order_rows.end;
            let c_rem = st.reading[0].cursor.remaining;
            if c_pos <= c_end && consumed <= c_end - c_pos && consumed <= c_rem {
                st.reading[0].cursor.order_rows.pos = c_pos + consumed;
                st.reading[0].cursor.remaining = c_rem - consumed;
            }
        }
    } else if s.frame_owner == st.serial && s.frame.len() == 1 {
        if matches!(st.rb_kind, DrainBufKind::Int2) {
            if consumed != 0 && consumed <= st.rb_rowids.len() as u64 {
                s.frame[0].at += consumed;
                s.frame[0].remaining -= consumed;
                s.frame[0].walk.last = Some(st.rb_rowids[(consumed - 1) as usize]);
            }
        } else if !(matches!(st.rb_kind, DrainBufKind::Range) && consumed == st.rb_len as u64) {
            flush_range_buf_slow(s, st, consumed);
        }
    }
    st.rb_pos = 0;
    st.rb_len = 0;
    st.rb_kind = DrainBufKind::Int2;
    st.rb_has_keys = false;
}

#[inline]
pub fn resume_guards_ok(s: &Session) -> Option<Epoch> {
    if !s.pager.fast_paths || matches!(s.pager.phase, Phase::Opening | Phase::Poisoned) {
        return None;
    }
    if matches!(s.pager.lease.guard, Guard::Watch | Guard::Absent)
        || s.pager.live_sql.is_some()
        || s.pager.real_now_ns.is_some()
    {
        return None;
    }
    if s.active_readers == 0 {
        return None;
    }
    let Some(cat) = &s.catalog else {
        return None;
    };
    if cat.epoch != s.pager.schema_epoch {
        return None;
    }
    Some(cat.epoch)
}

/// Resume one pre-sorted 2-column non-NULL integer row from a `.Flat` cursor
/// and prefetch up to `RANGE_BUF_CAP` subsequent rows into `st.rb_vals`,
/// leaving at least one row before both `end` and `remaining == 0` so
/// `pull_flat` / `resume_cursor` own the transition to `.End` and `.Done`.
/// Returns `false` with `st` untouched if fewer than 2 rows remain or the next
/// row is not `(Int, Int)`.
pub fn resume_order_int2(st: &mut Statement) -> bool {
    if st.reading.len() != 1
        || st.cells.len() != 2
        || !matches!(st.reading[0].cursor.resume, ScanResume::Flat)
    {
        return false;
    }
    if st.reading[0].cursor.order_rows.width != 2 {
        return false;
    }
    let pos = st.reading[0].cursor.order_rows.pos;
    let end = st.reading[0].cursor.order_rows.end;
    let rem = st.reading[0].cursor.remaining;
    let slots_len = st.reading[0].cursor.order_rows.slots.len() as u64;
    if end > slots_len || pos >= end || rem < 2 {
        return false;
    }
    let avail = end.wrapping_sub(pos).min(rem);
    if avail < 2 {
        return false;
    }
    let max_idx2 = st.reading[0].cursor.order_rows.vals.len() as u64 >> 1;
    let idx0 = st.reading[0].cursor.order_rows.slots[pos as usize].idx as u64;
    if idx0 >= max_idx2 {
        return false;
    }
    let b0 = idx0 << 1;
    let c0 = st.reading[0].cursor.order_rows.vals[b0 as usize];
    let c1 = st.reading[0].cursor.order_rows.vals[b0.wrapping_add(1) as usize];
    if !(c0.tag == KEY_INT && c1.tag == KEY_INT) {
        return false;
    }
    let a0 = c0.data as i64;
    let a1 = c1.data as i64;
    set_owned_int(&mut st.cells[0], a0);
    set_owned_int(&mut st.cells[1], a1);
    st.reading[0].cursor.order_rows.pos = pos.wrapping_add(1);
    st.reading[0].cursor.remaining = rem.wrapping_sub(1);
    let extra = avail.wrapping_sub(2).min(RANGE_BUF_CAP);
    if extra > 0 {
        if (st.rb_vals.len() as u64) < RANGE_BUF_CAP.wrapping_mul(2) {
            st.rb_vals = vec![0; RANGE_BUF_CAP.wrapping_mul(2) as usize];
        }
        let mut n = 0u64;
        while n < extra {
            let idx = st.reading[0].cursor.order_rows.slots
                [pos.wrapping_add(1).wrapping_add(n) as usize]
                .idx as u64;
            if idx >= max_idx2 {
                break;
            }
            let base = idx << 1;
            let c0 = st.reading[0].cursor.order_rows.vals[base as usize];
            let c1 = st.reading[0].cursor.order_rows.vals[base.wrapping_add(1) as usize];
            if !(c0.tag == KEY_INT && c1.tag == KEY_INT) {
                break;
            }
            let dst = n << 1;
            st.rb_vals[dst as usize] = c0.data as i64;
            st.rb_vals[dst.wrapping_add(1) as usize] = c1.data as i64;
            n = n.wrapping_add(1);
        }
        if n > 0 {
            st.rb_pos = 0;
            st.rb_len = n as u32;
            st.rb_kind = DrainBufKind::OrderInt2;
            st.rb_has_keys = false;
        }
    }
    true
}

/// Resume one resident `FastRange`, `.Index`, or `.Flat` 2-column integer row
/// directly without entering `step_owned` or `step_checked`, optionally
/// pre-decoding subsequent interior 2-column non-NULL integer rows into
/// `st.rb_vals`. Returns `false` untouched (after flushing any previously
/// consumed buffered rows) if any precondition misses.
pub fn try_resume_range(db: &mut Database, st: &mut Statement) -> bool {
    flush_range_buf(&mut db.session, st);
    if !matches!(st.state, StatementPhase::Pull) || st.active_kind != ActiveKind::Reader {
        return false;
    }
    let PreparedBody::Select(plan_box) = &st.plan.body else {
        if matches!(st.plan.body, PreparedBody::Point(_))
            || st.eager_done
            || st.plan.columns.len() != 2
            || st.cells.len() != 2
            || st.reading.len() != 1
            || !db.session.draining.is_empty()
        {
            return false;
        }
        if resume_guards_ok(&db.session).is_none() {
            return false;
        }
        return resume_order_int2(st);
    };
    let count = plan_box.range.count;
    if count == 0 || st.plan.columns.len() as u64 != count || st.cells.len() as u64 != count {
        return false;
    }
    let Some(cat_epoch) = resume_guards_ok(&db.session) else {
        return false;
    };
    if db.session.frame_owner != st.serial || db.session.frame.len() != 1 {
        return false;
    }
    if matches!(db.session.frame[0].resume, ScanResume::Index) {
        if count != 2 || !db.session.draining.is_empty() {
            return false;
        }
        // The callee edits the statement but never its plan, so lend the plan out.
        let body = std::mem::replace(&mut st.plan.body, PreparedBody::Join(Vec::new()));
        let done = matches!(&body, PreparedBody::Select(plan) if resume_index_int2(db, st, cat_epoch, plan));
        st.plan.body = body;
        return done;
    }
    resume_range_cursor(
        &db.session.pager,
        cat_epoch,
        plan_box.range,
        &mut db.session.frame[0],
        &mut st.cells,
        &mut st.rb_len,
        &mut st.rb_vals,
        &mut st.rb_rowids,
    )
}

pub fn stop_stmt_read(s: &mut Session, st: &mut Statement) {
    flush_range_buf(s, st);
    st.reading.clear();
    if s.frame_owner == st.serial {
        if s.frame.len() == 1 {
            stop_frame(&mut s.frame[0]);
        }
        s.frame_owner = 0;
    } else if st.frame.len() == 1 {
        stop_frame(&mut st.frame[0]);
    }
}

#[inline]
pub fn retire_statement(family: &mut Option<StatementFamily>) {
    match family.take() {
        None => {
            *family = None;
        }
        Some(mut f) => {
            f.children -= 1;
            *family = Some(f);
        }
    }
}

pub fn rebind(s: &mut Session, st: &mut Statement, form: ReadForm) -> Result<(), Error> {
    let saved_clock = save_sql_clock(&s.pager);
    let result: Result<_, Error> = (|| {
        let mut next = prepare_sql_checked(s, &st.plan.source, form)?;
        if next.arity != st.parameter_count() {
            return Err(Error::Corrupt);
        }
        apply_prepared_trusted_schema(s, &next);
        next.source = std::mem::take(&mut st.plan.source);
        st.plan = next;
        st.meta_rebound = true;
        Ok(())
    })();
    restore_sql_clock(&mut s.pager, saved_clock);
    result
}

/// The read rules have run. Only an overflow or an unclassified key needs
/// the full bound cursor; retain it for subsequent resets under this stamp.
pub fn promote_read(s: &mut Session, st: &mut Statement) -> Result<StepResult, Error> {
    // Also calls rebind without a schema change; causes one harmless shim metadata refresh.
    rebind(s, st, ReadForm::Framed)?;
    let _ = start_stmt_plan(s, st)?;
    resume_stmt_plan(s, st)
}

/// Keep `.Command`/`.Data`/`.Schema` setup (and its large `Output` stack slot)
/// out of the per-row resumed pull path.
pub fn start_on_owner(
    s: &mut Session,
    st: &mut Statement,
    kind: ActiveKind,
    skip_fast_dml: bool,
) -> Result<StepResult, Error> {
    match &st.plan.body {
        PreparedBody::Single(_) | PreparedBody::Point(_) => return Err(Error::Corrupt),
        PreparedBody::Select(_) => {
            let root = start_stmt_plan(s, st)?;
            plan_rules(s, root)?;
        }
        PreparedBody::Join(_) => start_stmt_join(s, st)?,
        PreparedBody::Schema(edit) => {
            run_schema_edit(s, edit)?;
            return Ok(StepResult::Done);
        }
        PreparedBody::Command(op) => {
            if matches!(op, Control::Pragma(PragmaOp::SetTrustedSchema(_))) {
                watch_lease(&s.pager)?;
                tick_semantics(s)?;
                return Ok(StepResult::Done);
            }
            if matches!(op, Control::Pragma(PragmaOp::TrustedSchema)) {
                watch_lease(&s.pager)?;
                let snap = st.plan.trusted_snapshot;
                st.plan.stamp = EXPIRED_STAMP;
                st.plan.expire = EXPIRED_EPOCH;
                st.cells = vec![OwnedVal::Int(if snap { 1 } else { 0 })];
                return Ok(StepResult::Row);
            }
            let mut out = Output {
                buf: Bytes::new(),
                destination: Destination::Typed,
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
            if st.plan.page_access {
                end_read_rules(s);
            }
            let result: Result<_, Error> = (|| {
                stamp_sql_clock(&mut s.pager);
                control(s, op.clone(), false, &mut out)?;
                if !s.reading.is_empty() {
                    st.reading = std::mem::take(&mut s.reading);
                    return resume_read_in(s, &mut st.reading, &mut st.cells);
                }
                if out.cells.is_empty() {
                    return Ok(StepResult::Done);
                }
                st.cells = out.cells;
                Ok(StepResult::Row)
            })();
            if result.is_err() && !s.reading.is_empty() {
                s.reading.clear();
            }
            return result;
        }
        PreparedBody::Data(program) => {
            let prog = &**program;
            if matches!(prog.body, ProgramBody::Select(_)) {
                let result: Result<_, Error> = (|| {
                    start_read(s, prog, &st.values, &st.plan.fragments)?;
                    st.reading = std::mem::take(&mut s.reading);
                    Ok(())
                })();
                if result.is_err() && !s.reading.is_empty() {
                    s.reading.clear();
                }
                result?;
            } else {
                if !skip_fast_dml
                    && s.pager.fast_paths
                    && let Some(fast) = &st.plan.fast
                {
                    if is_rollback_dynamic(&s.pager)
                        && writer_access(s.pager.lease.access)
                        && !matches!(s.pager.main_lock, MainLock::Exclusive)
                        && s.pager.files.main.is_some()
                        && in_transaction(&s.pager)
                    {
                        upgrade_rollback_write_lock(&mut s.pager)?;
                    }
                    if fast_dml(s, fast, prog, &st.values)? {
                        return Ok(StepResult::Done);
                    }
                }
                start_change(s, prog, &st.values, &st.plan.fragments, &st.plan.fast)?;
            }
        }
    }
    if kind == ActiveKind::Writer && !s.draining.is_empty() {
        return {
            let width = st.plan.columns.len() as u64;
            drain_row(s, &mut st.cells, width)
        };
    }
    if matches!(st.plan.body, PreparedBody::Select(_)) {
        return resume_stmt_plan(s, st);
    }
    resume_read_in(s, &mut st.reading, &mut st.cells)
}

#[inline]
pub fn resume_on_owner(
    s: &mut Session,
    st: &mut Statement,
    was_pull_read: bool,
) -> Result<StepResult, Error> {
    st.cells.clear();
    if !was_pull_read {
        return {
            let width = st.plan.columns.len() as u64;
            drain_row(s, &mut st.cells, width)
        };
    }
    if matches!(st.plan.body, PreparedBody::Select(_)) {
        return resume_stmt_plan_checked(s, st);
    }
    resume_read_in(s, &mut st.reading, &mut st.cells)
}

#[inline]
pub fn read_ended(s: &Session, st: &Statement) -> bool {
    if st.active_kind == ActiveKind::Writer && !s.draining.is_empty() {
        return false;
    }
    if matches!(st.plan.body, PreparedBody::Point(_)) {
        return true;
    }
    if matches!(st.plan.body, PreparedBody::Select(_)) {
        if s.frame_owner == st.serial {
            return s.frame.len() == 1 && matches!(s.frame[0].resume, ScanResume::End);
        }
        return st.frame.len() == 1 && matches!(st.frame[0].resume, ScanResume::End);
    }
    (st.active_kind == ActiveKind::Reader && st.eager_done && st.reading.is_empty())
        || (st.reading.len() == 1 && matches!(st.reading[0].cursor.resume, ScanResume::End))
}

#[inline]
pub fn step_checked(
    s: &mut Session,
    st: &mut Statement,
    kind: ActiveKind,
    maps: &[ShmMap],
    skip_fast_dml_in: bool,
) -> Result<StepResult, Error> {
    s.pager.stepped = true;
    let active = session_has_active(s);
    let saved_clock = save_sql_clock(&s.pager);
    let saved_real_clock = s.pager.real_clock;
    if !st.plan.uses_clock {
        s.pager.real_clock = false;
    }
    let result: Result<_, Error> = (|| {
        let mut pre_locked = false;
        let result: Result<_, Error> = (|| {
            // A resumed step crosses a client boundary, even after the last row.
            // End has no work between that check and returning Done.
            if matches!(
                st.state,
                StatementPhase::SingleRow | StatementPhase::BoundRow(_)
            ) {
                check_watch_lease(&s.pager)?;
                return Ok(StepResult::Done);
            }
            let mut was_pull_read = false;
            if matches!(st.state, StatementPhase::Pull) {
                check_watch_lease(&s.pager)?;
                was_pull_read = !(kind == ActiveKind::Writer && !s.draining.is_empty());
                if was_pull_read && st.eager_done && !catalog_current(s) {
                    st.eager_done = false;
                    s.pager.err_primary = ABI_BUSY;
                    return Err(Error::Busy);
                }
                if read_ended(s, st) {
                    st.eager_done = false;
                    return Ok(StepResult::Done);
                }
                if was_pull_read
                    && (matches!(st.plan.body, PreparedBody::Select(_)) || !st.reading.is_empty())
                    && !catalog_current(s)
                {
                    s.pager.err_primary = ABI_BUSY;
                    return Err(Error::Busy);
                }
                if let Some(clk) = st.clock {
                    restore_sql_clock(&mut s.pager, clk);
                }
            }
            let result = if matches!(st.state, StatementPhase::Ready) {
                // A prepared write outside a transaction takes the write lock before
                // refreshing and recompiling, so a schema change that won the wait is
                // observed and the plan is rebound against it.
                if !in_transaction(&s.pager) {
                    let eager_rb = st.plan.writes
                        || matches!(&st.plan.body, PreparedBody::Command(op) if control_needs_exclusive_start(op));
                    if st.plan.writes && matches!(s.pager.lease.access, Access::SharedWriter) {
                        acquire_wal_write_lock(&mut s.pager)?;
                        pre_locked = true;
                    } else if eager_rb
                        && is_rollback_dynamic(&s.pager)
                        && writer_access(s.pager.lease.access)
                        && s.pager.files.main.is_some()
                    {
                        ensure_rollback_write_in(s, maps)?;
                        pre_locked = true;
                    }
                }
                ensure_fresh_session_in(s, maps)?;
                let mut skip_fast_dml = skip_fast_dml_in;
                let stale = if is_trusted_schema_plan(&st.plan) {
                    st.plan.expire != s.expire
                } else {
                    st.plan.stamp != schema_stamp(s)
                };
                if stale || (!s.pager.fast_paths && has_fast_plan(&st.plan)) {
                    // Form switch also rebinds without a schema change (one harmless shim refresh).
                    let form = if s.pager.fast_paths {
                        ReadForm::Compact
                    } else {
                        ReadForm::Framed
                    };
                    rebind(s, st, form)?;
                    skip_fast_dml = false;
                    if st.plan.uses_clock {
                        s.pager.real_clock = saved_real_clock;
                    }
                }
                fresh_catalog(s)?;
                if !matches!(st.plan.body, PreparedBody::Command(_)) && !st.plan.writes {
                    fts_flush(s)?;
                }
                if st.plan.page_access {
                    ss_page_access(s);
                }
                if s.pager.fast_paths
                    && let PreparedBody::Single(fast) = &st.plan.body
                {
                    let direct = start_single(s, *fast, &st.values, &mut st.single, &mut st.state)?;
                    if let Some(row) = direct {
                        row
                    } else {
                        promote_read(s, st)?
                    }
                } else if s.pager.fast_paths
                    && let PreparedBody::Point(point) = &st.plan.body
                {
                    let direct = start_point(s, point, &st.values, &mut st.cells, &mut st.state)?;
                    if let Some(row) = direct {
                        row
                    } else {
                        promote_read(s, st)?
                    }
                } else {
                    start_on_owner(s, st, kind, skip_fast_dml)?
                }
            } else {
                resume_on_owner(s, st, was_pull_read)?
            };
            // A resumed non-draining pull already checked the watch lease at entry;
            // resume_plan_in/resume_read_in never change lease.guard, and every physical
            // page fill calls check_read_lease (check_lease for Watch/Absent).
            if !was_pull_read {
                check_watch_lease(&s.pager)?;
            } else if matches!(s.pager.phase, Phase::Poisoned) {
                return Err(Error::Io);
            }
            if matches!(result, StepResult::Row) {
                if was_pull_read {
                    if st.cells.len() as u64 != st.column_count() as u64 {
                        return Err(Error::Corrupt);
                    }
                } else {
                    let width = if matches!(
                        st.state,
                        StatementPhase::BoundRow(_) | StatementPhase::SingleRow
                    ) {
                        1u64
                    } else {
                        st.cells.len() as u64
                    };
                    if width != st.column_count() as u64 {
                        return Err(Error::Corrupt);
                    }
                    if matches!(st.state, StatementPhase::Ready) {
                        st.state = StatementPhase::Pull;
                        st.clock = Some(save_sql_clock(&s.pager));
                    }
                }
            }
            Ok(result)
        })();
        if matches!(s.pager.phase, Phase::Poisoned) {
            release_tx_locks(&mut s.pager);
        } else if pre_locked && !in_transaction(&s.pager) {
            release_session_locks(s);
        }
        result
    })();
    {
        if active {
            restore_sql_clock(&mut s.pager, saved_clock);
        }
        s.pager.real_clock = saved_real_clock;
        s.pager.stepped = false;
    }
    result
}

impl Statement {
    #[inline]
    pub fn step(&mut self, db: &mut Database) -> Result<StepResult, Error> {
        step_statement(self, db)
    }
}

#[inline]
pub fn step_statement(st: &mut Statement, db: &mut Database) -> Result<StepResult, Error> {
    if !statement_owner(st, db) {
        clear_pager_err(&mut db.session.pager);
        return Err(Error::Usage);
    }
    step_owned(st, db)
}

/// A step whose caller has already proved that `db` owns `st`.
#[inline]
pub fn step_owned(st: &mut Statement, db: &mut Database) -> Result<StepResult, Error> {
    step_owned_in(st, db, false)
}

pub fn step_owned_in(
    st: &mut Statement,
    db: &mut Database,
    skip_fast_dml: bool,
) -> Result<StepResult, Error> {
    let result: Result<_, Error> = (|| {
        clear_pager_err(&mut db.session.pager);
        flush_range_buf(&mut db.session, st);
        if let StatementPhase::Failed(e) = st.state {
            if matches!(e, Error::Constraint) {
                db.session.pager.err_ext = st.failed_ext;
            }
            if matches!(db.session.pager.phase, Phase::Poisoned)
                || !in_transaction(&db.session.pager)
            {
                release_session_locks(&mut db.session);
            }
            return Err(e);
        }
        if matches!(db.session.pager.phase, Phase::Poisoned)
            || matches!(st.state, StatementPhase::Spent)
        {
            release_tx_locks(&mut db.session.pager);
            return Err(Error::Io);
        }
        if matches!(st.state, StatementPhase::Done) {
            if !session_has_active(&db.session) && !in_transaction(&db.session.pager) {
                release_read_lock(&mut db.session.pager);
            }
            return Ok(StepResult::Done);
        }
        let was_ready = matches!(st.state, StatementPhase::Ready);
        let kind = if was_ready {
            if !st.plan.writes
                && !matches!(st.plan.body, PreparedBody::Command(_))
                && !in_transaction(&db.session.pager)
                && matches!(active_access(&db.session), ActiveAccess::Idle)
                && rollback_deferred_lease_check(&db.session.pager)
            {
                if db_synthetic_busy(db) {
                    db.session.pager.err_primary = ABI_BUSY;
                    return Err(Error::Busy);
                }
                if db.session.pager.files.main.is_none() {
                    return Err(Error::Io);
                }
            } else {
                if (st.plan.writes || matches!(st.plan.body, PreparedBody::Command(_)))
                    && writer_access(db.session.pager.lease.access)
                    && pinned_rollback_read(&db.session.pager)
                {
                    check_lease(&db.session.pager)?;
                }
                step_idle(db, &st.plan)?;
            }
            if plan_is_writer(&st.plan) {
                ActiveKind::Writer
            } else {
                if db.active_readers == u32::MAX {
                    return Err(Error::ResourceLimit);
                }
                ActiveKind::Reader
            }
        } else {
            if st.active_kind == ActiveKind::None {
                return Err(Error::Usage);
            }
            st.active_kind
        };
        // Register a fresh statement only once it parks on `.Row`, so internal
        // refresh/lock-release calls inside `step_checked` observe strictly other
        // already-active statements.
        let result = step_checked(&mut db.session, st, kind, &db.shm, skip_fast_dml);
        if ((matches!(st.plan.body, PreparedBody::Command(_)) || st.plan.writes)
            && (!db.shm.is_empty()
                || db.session.pager.files.shm.is_some()
                || db.shm_tried.is_some()))
            || (db.session.pager.files.shm.is_some() && db.shm.is_empty() && db.shm_tried.is_none())
        {
            sync_shm_map(db);
        }
        if matches!(result, Ok(StepResult::Row)) {
            if was_ready {
                enter_activity(db, st, kind);
            }
            clear_pager_err(&mut db.session.pager);
            return Ok(StepResult::Row);
        }
        if !matches!(
            st.state,
            StatementPhase::SingleRow | StatementPhase::BoundRow(_)
        ) && (!st.reading.is_empty()
            || db.session.frame_owner == st.serial
            || st.frame.len() == 1)
        {
            stop_stmt_read(&mut db.session, st);
        }
        if matches!(st.state, StatementPhase::SingleRow) {
            st.single = OwnedVal::Null;
        }
        if !st.cells.is_empty() {
            st.cells.clear();
        }
        st.clock = None;
        st.eager_done = false;
        if !was_ready {
            leave_activity(db, st);
        }
        if let Err(e) = result {
            let ext = if matches!(e, Error::Constraint) {
                db.session.pager.err_ext
            } else {
                0
            };
            st.state = StatementPhase::Failed(e);
            st.failed_ext = ext;
            if kind == ActiveKind::Writer && !db.session.draining.is_empty() {
                if let Err(undo) = cancel_change(&mut db.session) {
                    if !matches!(undo, Error::Constraint) {
                        clear_pager_err(&mut db.session.pager);
                    }
                    st.state = StatementPhase::Failed(undo);
                    st.failed_ext = if matches!(undo, Error::Constraint) {
                        db.session.pager.err_ext
                    } else {
                        0
                    };
                    if matches!(db.session.pager.phase, Phase::Poisoned)
                        || !in_transaction(&db.session.pager)
                    {
                        release_session_locks(&mut db.session);
                    }
                    return Err(undo);
                }
                if matches!(e, Error::Constraint) {
                    db.session.pager.err_ext = ext;
                }
            }
            if matches!(db.session.pager.phase, Phase::Poisoned)
                || !in_transaction(&db.session.pager)
            {
                release_session_locks(&mut db.session);
            }
            return Err(e);
        }
        if matches!(db.session.pager.phase, Phase::Poisoned) || !in_transaction(&db.session.pager) {
            release_session_locks(&mut db.session);
        }
        if matches!(db.session.pager.phase, Phase::Poisoned) {
            st.state = StatementPhase::Spent;
            return Err(Error::Io);
        }
        clear_pager_err(&mut db.session.pager);
        st.state = StatementPhase::Done;
        Ok(StepResult::Done)
    })();
    if result.is_err() {
        signal_poison(db);
    }
    result
}

impl Statement {
    #[inline]
    pub fn reset(&mut self, db: &mut Database) -> Result<(), Error> {
        reset_statement(self, db)
    }
}

#[inline]
pub fn reset_statement(st: &mut Statement, db: &mut Database) -> Result<(), Error> {
    if !statement_owner(st, db) {
        clear_pager_err(&mut db.session.pager);
        return Err(Error::Usage);
    }
    if matches!(st.state, StatementPhase::Done)
        && !matches!(db.session.pager.phase, Phase::Poisoned)
    {
        clear_pager_err(&mut db.session.pager);
        st.clock = None;
        st.eager_done = false;
        st.state = StatementPhase::Ready;
        return Ok(());
    }
    reset_on_owner(st, db)
}

pub fn reset_on_owner(st: &mut Statement, db: &mut Database) -> Result<(), Error> {
    flush_range_buf(&mut db.session, st);
    let previous = st.state;
    let prev_ext = st.failed_ext;
    st.failed_ext = 0;
    clear_pager_err(&mut db.session.pager);
    if matches!(st.state, StatementPhase::SingleRow) {
        st.single = OwnedVal::Null;
    }
    if !st.cells.is_empty() {
        st.cells.clear();
    }
    st.clock = None;
    st.eager_done = false;
    let completed = 'try_1: {
        if matches!(
            previous,
            StatementPhase::Pull | StatementPhase::SingleRow | StatementPhase::BoundRow(_)
        ) {
            let is_writer = st.active_kind == ActiveKind::Writer;
            if matches!(previous, StatementPhase::Pull) {
                stop_stmt_read(&mut db.session, st);
            }
            leave_activity(db, st);
            if is_writer && !db.session.draining.is_empty() {
                match complete_change(&mut db.session, st.plan.columns.len() as u64) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
            }
            match watch_lease(&db.session.pager) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            }
        }
        Ok(())
    };
    if matches!(db.session.pager.phase, Phase::Poisoned) || !in_transaction(&db.session.pager) {
        release_session_locks(&mut db.session);
    }
    if matches!(db.session.pager.phase, Phase::Poisoned) {
        st.state = StatementPhase::Spent;
        signal_poison(db);
    } else {
        st.state = StatementPhase::Ready;
    }
    if let StatementPhase::Failed(e) = previous {
        if matches!(e, Error::Constraint) {
            db.session.pager.err_ext = prev_ext;
        }
        return Err(e);
    }
    if let Err(e) = completed {
        return Err(e);
    }
    if matches!(st.state, StatementPhase::Spent) {
        return Err(Error::Io);
    };
    Ok(())
}

#[inline]
pub fn finish_on_owner(st: &mut Statement, db: &mut Database) -> Result<(), Error> {
    let result: Result<_, Error> = (|| {
        if !matches!(st.state, StatementPhase::Ready | StatementPhase::Done)
            || matches!(db.session.pager.phase, Phase::Poisoned)
        {
            reset_on_owner(st, db)?;
        }
        if matches!(db.session.pager.phase, Phase::Poisoned) || !in_transaction(&db.session.pager) {
            release_session_locks(&mut db.session);
        };
        Ok(())
    })();
    {
        if st.active_kind != ActiveKind::None {
            stop_stmt_read(&mut db.session, st);
            leave_activity(db, st);
        }
        retire_statement(&mut db.family);
    }
    result
}

impl Statement {
    pub fn finish(mut self, db: &mut Database) -> StatementEnd {
        if !statement_owner(&self, db) {
            clear_pager_err(&mut db.session.pager);
            return StatementEnd::WrongOwner(self);
        }
        let result = finish_on_owner(&mut self, db);
        release_statement(self);
        if let Err(e) = result {
            return StatementEnd::Failed(e);
        }
        StatementEnd::Closed
    }
}

pub fn cancel_draining_on_owner(st: &Statement, db: &mut Database) -> Result<(), Error> {
    if st.active_kind == ActiveKind::Writer && !db.session.draining.is_empty() {
        let result: Result<_, Error> = (|| cancel_change(&mut db.session))();
        if result.is_err() {
            signal_poison(db);
        }
        result?;
    };
    Ok(())
}

impl Statement {
    /// Finalize `st`, cancelling any pending draining `RETURNING` write boundary before closing
    /// instead of committing it (unlike `Statement.finish`). Safe on idle, done, or read-only
    /// statements; consumes `st` on `Closed` and `Failed`, returning `WrongOwner(st)` if `db` does
    /// not own `st`.
    pub fn cancel(mut self, db: &mut Database) -> StatementEnd {
        if !statement_owner(&self, db) {
            clear_pager_err(&mut db.session.pager);
            return StatementEnd::WrongOwner(self);
        }
        let cancelled = cancel_draining_on_owner(&self, db);
        let result = finish_on_owner(&mut self, db);
        release_statement(self);
        if let Err(e) = cancelled {
            return StatementEnd::Failed(e);
        }
        if let Err(e) = result {
            return StatementEnd::Failed(e);
        }
        StatementEnd::Closed
    }
}
