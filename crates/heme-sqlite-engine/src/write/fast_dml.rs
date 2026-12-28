pub mod insert_emit;
pub mod insert_stage;
pub mod update_checked;
pub use insert_emit::*;
pub use insert_stage::*;
pub use update_checked::*;

use crate::*;

// Prepared single-row DML that proves every obligation before the first page
// byte changes, inside an open write transaction and without a statement mark:
// INSERT at or below the right edge (mutation.blood), UPDATE or DELETE by
// rowid equality, and UPDATE of every row a local filter keeps, proved by one
// read-only walk before a second walk writes. A failure after the first page
// edit poisons the pager.
// A leaf that overflows or underflows rebalances in place exactly as
// change_cell would, and tracked class histograms take the same deltas as
// ordinary DML. Every row the plan cannot prove (an overflow cell, a
// constraint, a trigger, a stored field a later ADD COLUMN omits) returns
// false with nothing written, and ordinary DML decides it with its exact
// error and counters.
/// The fast plan a prepared DML statement carries.
#[derive(Debug)]
pub enum FastDml {
    Insert(FastInsert),
    WrInsert(FastWrInsert),
    Upsert(FastUpsert),
    Update(FastUpdate),
    UpdateChecked(Box<FastUpdateChecked>),
    UpdateScan(FastUpdateScan),
    Delete(FastDelete),
}

pub const FD_MAX_CHECKS: u64 = 4;

pub const FD_MAX_FKS: u64 = 4;

pub const FD_MAX_SEC_COLS: u64 = 8;

pub const FD_MAX_TRIG_COLS: u64 = 16;

#[derive(Clone, Copy, Debug)]
pub struct FastCheck {
    pub col: u32,
    pub op: u8,
    pub rhs: i64,
}

#[derive(Clone, Copy, Debug)]
pub struct FastFk {
    pub set_idx: u8,
    pub parent_tree: TreeId,
}

#[derive(Clone, Copy, Debug)]
pub enum FastTrigArg {
    Null,
    Int(i64),
    OldRowid,
    NewRowid,
    OldCol(u32),
    NewCol(u32),
}

#[derive(Debug)]
pub struct FastTrigInsert {
    pub active: bool,
    pub target: TableId,
    pub ncols: u64,
    pub autoinc: bool,
    pub args: [FastTrigArg; 16],
}

#[derive(Debug)]
pub struct FastUpdateChecked {
    pub table: TableId,
    pub key: FastValue,
    pub sets: Vec<FastSet>,
    pub nchecks: u8,
    pub checks: [FastCheck; 4],
    pub has_sec: bool,
    pub sec_tree: TreeId,
    pub sec_unique_terms: u32,
    pub sec_ncols: u8,
    pub sec_cols: [u32; 8],
    pub nfks: u8,
    pub fks: [FastFk; 4],
    pub trig: FastTrigInsert,
}

pub const FD_MAX_COLS: u64 = 32;

pub const FD_MAX_SECS: u64 = 4;

/// Prepared single-row INSERT into a WITHOUT ROWID table with 0..=4 simple secondaries.
#[derive(Debug)]
pub struct FastWrInsert {
    pub table: TableId,
    pub defaults: Vec<OwnedVal>,
    pub secondaries: Vec<TreeId>,
    pub has_unique_sec: bool,
}

/// Which unique constraint class a single-arm fast UPSERT arbitrates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpsertKind {
    Ipk,
    Unique,
    Wr,
}

/// One scalar operand in an UPSERT DO UPDATE expression.
#[derive(Clone, Copy, Debug)]
pub enum FastAtom {
    Null,
    Int(i64),
    Real(f64),
    Slot(u32),
    Excluded(u32),
    Stored(u32),
}

/// One DO UPDATE SET right-hand side: a scalar atom or `a op b` (`+`, `-`, `*`).
#[derive(Clone, Copy, Debug)]
pub enum FastUpsertRhs {
    Atom(FastAtom),
    Arith(FastAtom, u8, FastAtom),
}

/// Column `col` lives in primary record field `field`.
#[derive(Clone, Copy, Debug)]
pub struct FastUpsertSet {
    pub col: u32,
    pub field: u32,
    pub rhs: FastUpsertRhs,
    pub dst_aff: Affinity,
}

/// Single-arm UPSERT conflict action (no DO UPDATE WHERE clause).
#[derive(Debug)]
pub enum UpsertAction {
    Nothing,
    Assign(Vec<FastUpsertSet>),
}

/// Prepared single-row, single-arm UPSERT (IPK, single UNIQUE secondary, or WITHOUT ROWID).
#[derive(Debug)]
pub struct FastUpsert {
    pub kind: UpsertKind,
    pub table: TableId,
    pub unique_tree: TreeId,
    pub defaults: Vec<OwnedVal>,
    pub action: UpsertAction,
    pub has_do_update_ops: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableShape {
    Rowid,
    Clustered,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtomMode {
    Value,
    Arith,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatchOutcome {
    Reject,
    Applied,
    Rebalanced,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InplaceKind {
    Program,
    Slice,
}

/// A bound slot, a numeric/NULL literal, or a query-arena text/blob literal.
#[derive(Clone, Copy, Debug)]
pub enum FastValue {
    Slot(u32),
    Int(i64),
    Real(f64),
    Null,
    LitText(u32, u32),
    LitBlob(u32, u32),
}

/// One SET right-hand side: a value, or `field op k` on the stored integer.
#[derive(Clone, Copy, Debug)]
pub enum FastRhs {
    Value(FastValue),
    Arith(u32, u8, FastValue),
}

/// Column `col` lives in record field `field`.
#[derive(Clone, Copy, Debug)]
pub struct FastSet {
    pub col: u32,
    pub field: u32,
    pub rhs: FastRhs,
}

#[derive(Debug)]
pub struct FastUpdate {
    pub table: TableId,
    pub key: FastValue,
    pub sets: Vec<FastSet>,
}

/// The SETs of every row in the walk's range that filter keeps.
#[derive(Debug)]
pub struct FastUpdateScan {
    pub table: TableId,
    pub sets: Vec<FastSet>,
    pub filter: LocalFilter,
}

#[derive(Clone, Copy, Debug)]
pub struct FastDelete {
    pub table: TableId,
    pub key: FastValue,
}

/// A coerced SET value. Text and blob stay in their binding slot or query literal arena.
#[derive(Clone, Copy, Debug)]
pub enum FastCell {
    Null,
    Int(i64),
    Real(f64),
    Text(u32),
    Blob(u32),
    LitText(u32, u32),
    LitBlob(u32, u32),
}

pub const FD_MAX_SETS: u64 = 8;

/// Decide once per prepared plan; the step repeats the cheap table tests.
pub fn fast_dml_plan(cat: &Catalog, prog: &Program, units: &[TriggerUnit]) -> Option<FastDml> {
    match &prog.body {
        ProgramBody::Insert(ins) => {
            if ins.upsert.is_some() {
                return fast_upsert_plan(cat, ins);
            }
            if let Some(plan) = fast_insert_plan(cat, prog) {
                return Some(FastDml::Insert(plan));
            }
            fast_wr_insert_plan(cat, ins)
        }
        ProgramBody::Update(m) => {
            if let Some(plan) = fast_update_plan(cat, m) {
                return Some(plan);
            }
            fast_update_checked_plan(cat, m, units)
        }
        ProgramBody::Delete(m) => fast_delete_plan(cat, m),
        ProgramBody::Select(_) => None,
    }
}

/// A plain table of the requested storage shape (no generated columns or CHECKs).
#[inline(always)]
pub fn fd_table_kind(cat: &Catalog, table: TableId, shape: TableShape) -> bool {
    if table.raw as u64 >= cat.tables.len() as u64 {
        return false;
    }
    let t = &cat.schema.tables[table.raw as usize];
    let rules = &cat.tables[table.raw as usize];
    if !t.generated.is_empty() || !rules.checks.is_empty() {
        return false;
    }
    let kind = cat.trees[rules.primary.raw as usize].kind;
    match shape {
        TableShape::Rowid => !t.without_rowid && matches!(kind, TreeKind::Rowids(_)),
        TableShape::Clustered => t.without_rowid && matches!(kind, TreeKind::Clustered(_)),
    }
}

/// A rowid table whose every edit is one leaf cell.
#[inline]
pub fn fd_table(cat: &Catalog, table: TableId) -> bool {
    fd_table_kind(cat, table, TableShape::Rowid)
}

/// Shapes every fast UPDATE and DELETE shares: a plain table target, no
/// RETURNING, no subquery and a conflict clause that never changes a decision.
pub fn fd_shape(cat: &Catalog, m: &Mutation) -> Option<TableId> {
    let ChangeTarget::Table(table) = m.target else {
        return None;
    };
    if !fd_table(cat, table)
        || m.returning.is_some()
        || m.deferred
        || !m.query.subqueries.is_empty()
    {
        return None;
    }
    if !(m.policy.is_none()
        || m.policy == Some(ConflictPolicy::Abort)
        || m.policy == Some(ConflictPolicy::Ignore))
    {
        return None;
    }
    Some(table)
}

pub fn fd_operand(q: &Query, e: ExprId) -> Option<FastValue> {
    match q.exprs[e.raw as usize].kind {
        ExprKind::Extension(k) => {
            if k as u64 >= q.operands.len() as u64 {
                return None;
            }
            let site = q.operands[k as usize];
            if site.node != e {
                return None;
            }
            Some(FastValue::Slot(site.slot.raw))
        }
        ExprKind::Lit(v) => match v {
            Val::Int(n) => Some(FastValue::Int(n)),
            Val::Real(f) => Some(FastValue::Real(f)),
            Val::Null => Some(FastValue::Null),
            Val::LitText { off, len } => {
                if (off as u64) <= q.lits.len() as u64
                    && (len as u64) <= q.lits.len() as u64 - off as u64
                {
                    Some(FastValue::LitText(off, len))
                } else {
                    None
                }
            }
            Val::LitBlob { off, len } => {
                if (off as u64) <= q.lits.len() as u64
                    && (len as u64) <= q.lits.len() as u64 - off as u64
                {
                    Some(FastValue::LitBlob(off, len))
                } else {
                    None
                }
            }
            _ => None,
        },
        _ => None,
    }
}

pub fn fd_rowid_side(t: &Table, kind: ExprKind) -> bool {
    match kind {
        ExprKind::Rowid => !t.without_rowid,
        ExprKind::Col(c) => is_rowid_col(writable_ref(t), c),
        _ => false,
    }
}

/// `WHERE rowid = k` as a bound slot, an integer or NULL.
pub fn fd_key(q: &Query, t: &Table) -> Option<FastValue> {
    let Some(expr) = q.filter else {
        return None;
    };
    match q.exprs[expr.raw as usize].kind {
        ExprKind::CmpCol(cmp) => {
            if cmp.op != CMP_EQ
                || !matches!(cmp.aff, Affinity::Integer)
                || !is_rowid_col(writable_ref(t), cmp.col)
            {
                return None;
            }
            match cmp.lit {
                Val::Int(n) => Some(FastValue::Int(n)),
                Val::Null => Some(FastValue::Null),
                _ => None,
            }
        }
        ExprKind::Bin(bn) => {
            if bn.op != CMP_EQ {
                return None;
            }
            let side = if fd_rowid_side(t, q.exprs[bn.lhs.raw as usize].kind) {
                bn.rhs
            } else if fd_rowid_side(t, q.exprs[bn.rhs.raw as usize].kind) {
                bn.lhs
            } else {
                return None;
            };
            let Some(key) = fd_operand(q, side) else {
                return None;
            };
            if !matches!(
                key,
                FastValue::Slot(_) | FastValue::Int(_) | FastValue::Null
            ) {
                return None;
            }
            Some(key)
        }
        _ => None,
    }
}

/// The record field storing a column, never the rowid alias.
pub fn fd_field(primary: &TreeSpec, col: u32) -> Option<u32> {
    for i in 0..primary.slots.len() as u64 {
        if let Field::Column(c) = primary.slots[i as usize]
            && c.raw == col
        {
            return Some(i as u32);
        }
    }
    None
}

/// A stored integer column of a non-REAL affinity reads as that integer.
pub fn fd_source(t: &Table, primary: &TreeSpec, kind: ExprKind) -> Option<u32> {
    let ExprKind::Col(c) = kind else {
        return None;
    };
    if c as u64 >= t.cols.len() as u64
        || t.rowid_alias == Some(c)
        || matches!(t.cols[c as usize].affinity, Affinity::Real)
    {
        return None;
    }
    fd_field(primary, c)
}

pub fn fd_rhs(q: &Query, t: &Table, primary: &TreeSpec, e: ExprId) -> Option<FastRhs> {
    let kind = q.exprs[e.raw as usize].kind;
    if let ExprKind::Bin(bn) = kind {
        if bn.op != OP_ADD && bn.op != OP_SUB && bn.op != OP_MUL {
            return None;
        }
        if let Some(field) = fd_source(t, primary, q.exprs[bn.lhs.raw as usize].kind) {
            let Some(k) = fd_operand(q, bn.rhs) else {
                return None;
            };
            if !matches!(k, FastValue::Slot(_) | FastValue::Int(_) | FastValue::Null) {
                return None;
            }
            return Some(FastRhs::Arith(field, bn.op, k));
        }
        if bn.op == OP_SUB {
            return None;
        }
        let Some(field) = fd_source(t, primary, q.exprs[bn.rhs.raw as usize].kind) else {
            return None;
        };
        let Some(k) = fd_operand(q, bn.lhs) else {
            return None;
        };
        if !matches!(k, FastValue::Slot(_) | FastValue::Int(_) | FastValue::Null) {
            return None;
        }
        return Some(FastRhs::Arith(field, bn.op, k));
    }
    let Some(v) = fd_operand(q, e) else {
        return None;
    };
    Some(FastRhs::Value(v))
}

/// `UPDATE t SET c = v, d = d + k ... WHERE rowid = k`: no secondary the SET
/// can reach, no generated column, no CHECK and no rowid assignment. Any
/// other WHERE a local filter decides is a scan when no SET writes a column
/// it reads, so no rewrite changes which rows match, and no OR IGNORE would
/// skip a row the proving walk refuses.
pub fn fast_update_plan(cat: &Catalog, m: &Mutation) -> Option<FastDml> {
    let Some(table) = fd_shape(cat, m) else {
        return None;
    };
    let q = &m.query;
    if !m.indexes.is_empty()
        || m.targets.is_empty()
        || m.targets.len() as u64 > FD_MAX_SETS
        || q.cols.len() != m.targets.len()
    {
        return None;
    }
    let t = &cat.schema.tables[table.raw as usize];
    let primary = &cat.trees[cat.tables[table.raw as usize].primary.raw as usize];
    let mut sets: Vec<FastSet> = Vec::new();
    for i in 0..m.targets.len() as u64 {
        let Target::Column(col) = m.targets[i as usize] else {
            return None;
        };
        if col.raw as u64 >= t.cols.len() as u64
            || t.rowid_alias == Some(col.raw)
            || t.cols[col.raw as usize].generated
        {
            return None;
        }
        let Some(field) = fd_field(primary, col.raw) else {
            return None;
        };
        let Some(rhs) = fd_rhs(q, t, primary, q.cols[i as usize].expr) else {
            return None;
        };
        sets.push(FastSet {
            col: col.raw,
            field,
            rhs,
        });
    }
    if let Some(key) = fd_key(q, t) {
        return Some(FastDml::Update(FastUpdate { table, key, sets }));
    }
    if m.policy == Some(ConflictPolicy::Ignore)
        || !q.order.is_empty()
        || q.limit.is_some()
        || q.offset != 0
        || !q.bounds.is_empty()
    {
        return None;
    }
    let tref = writable_ref(t);
    if let Some(fe) = q.filter
        && !cat.tables[table.raw as usize].secondaries.is_empty()
    {
        let mut range = RowRange {
            lo: i64::MIN,
            hi: i64::MAX,
        };
        narrow_rows(q, tref, fe, &mut range);
        if range.lo == i64::MIN
            && range.hi == i64::MAX
            && mu_find_index_prefix(cat, table, q, fe).is_some()
        {
            return None;
        }
    }
    let Some(filter) = local_filter(q, tref, q.filter) else {
        return None;
    };
    if !filter.sets.is_empty() {
        return None;
    }
    for &pr in filter.preds.iter() {
        let LocalCol::Field(i) = pr.col() else {
            continue;
        };
        for &set in sets.iter() {
            if t.cols[set.col as usize].slot as u64 == i {
                return None;
            }
        }
    }
    Some(FastDml::UpdateScan(FastUpdateScan {
        table,
        sets,
        filter,
    }))
}

/// `DELETE FROM t WHERE rowid = k` on a table with no secondary tree.
pub fn fast_delete_plan(cat: &Catalog, m: &Mutation) -> Option<FastDml> {
    let Some(table) = fd_shape(cat, m) else {
        return None;
    };
    if !cat.tables[table.raw as usize].secondaries.is_empty() {
        return None;
    }
    let Some(key) = fd_key(&m.query, &cat.schema.tables[table.raw as usize]) else {
        return None;
    };
    Some(FastDml::Delete(FastDelete { table, key }))
}

/// Run the prepared fast plan; false leaves the row to ordinary DML. An
/// error has poisoned the pager and reports no changes. No row values,
/// cells or oversized record stay pinned on the session afterwards.
pub fn fast_dml(
    s: &mut Session,
    fast: &FastDml,
    prog: &Program,
    values: &[OwnedVal],
) -> Result<bool, Error> {
    if !s.pager.fast_paths {
        return Ok(false);
    }
    let ran = fd_route(s, fast, prog, values);
    if !s.insert.row.vals.is_empty() {
        s.insert.row.vals.clear();
    }
    if !s.insert.cells.is_empty() {
        s.insert.cells.clear();
    }
    if !s.insert.record.bytes.is_empty()
        || !s.insert.record.ops.is_empty()
        || !s.insert.record.offsets.is_empty()
    {
        ss_clear_encoded(&mut s.insert.record);
    }
    match ran {
        Ok(done) => Ok(done),
        Err(e) => {
            s.pager.sql.changes = 0;
            Err(e)
        }
    }
}

pub fn fd_route(
    s: &mut Session,
    fast: &FastDml,
    prog: &Program,
    values: &[OwnedVal],
) -> Result<bool, Error> {
    match fast {
        FastDml::Insert(plan) => {
            let ProgramBody::Insert(ins) = &prog.body else {
                return Ok(false);
            };
            fast_append(s, plan, ins, values)
        }
        FastDml::WrInsert(plan) => {
            let ProgramBody::Insert(ins) = &prog.body else {
                return Ok(false);
            };
            fast_wr_insert(s, plan, ins, values)
        }
        FastDml::Upsert(plan) => {
            let ProgramBody::Insert(ins) = &prog.body else {
                return Ok(false);
            };
            fast_upsert(s, plan, ins, values)
        }
        FastDml::Update(plan) => {
            let ProgramBody::Update(m) = &prog.body else {
                return Ok(false);
            };
            if !fd_within_arena(&m.query, values) {
                return Ok(false);
            }
            fast_update(s, plan, &m.query.lits, values)
        }
        FastDml::UpdateChecked(plan) => {
            let ProgramBody::Update(m) = &prog.body else {
                return Ok(false);
            };
            if !fd_within_arena(&m.query, values) {
                return Ok(false);
            }
            fast_update_checked(s, plan, &m.query.lits, values)
        }
        FastDml::UpdateScan(plan) => {
            let ProgramBody::Update(m) = &prog.body else {
                return Ok(false);
            };
            if !fd_within_arena(&m.query, values) {
                return Ok(false);
            }
            fast_update_scan(s, plan, &m.query, values)
        }
        FastDml::Delete(plan) => {
            let ProgramBody::Delete(m) = &prog.body else {
                return Ok(false);
            };
            if !fd_within_arena(&m.query, values) {
                return Ok(false);
            }
            fast_delete(s, *plan, values)
        }
    }
}

/// Ordinary DML copies each distinct text or blob binding into the query's
/// literal arena (resolve_operands) and fails ResourceLimit past
/// MAX_BUFFERED_RECORD, even when no row matches; so does the fast plan.
#[inline]
pub fn fd_within_arena(q: &Query, values: &[OwnedVal]) -> bool {
    let mut total = q.lits.len() as u64;
    if total > MAX_BUFFERED_RECORD {
        return false;
    }
    for i in 0..q.operands.len() as u64 {
        let n = q.operands[i as usize].slot.raw;
        if n as u64 >= values.len() as u64 {
            return false;
        }
        let len = fd_len(values, n);
        if len == 0 {
            continue;
        }
        let seen = 'find_1: {
            for j in 0..i {
                if q.operands[j as usize].slot.raw == n {
                    break 'find_1 true;
                }
            }
            false
        };
        if !seen {
            if len > MAX_BUFFERED_RECORD - total {
                return false;
            }
            total += len;
        }
    }
    true
}

/// Fast writes omit the statement mark. A named private WAL writer can
/// lose its lease on a later page miss, so it needs ordinary DML's rollback.
#[inline(always)]
pub fn fd_ready_session(s: &Session) -> bool {
    if !s.draining.is_empty()
        || !in_transaction(&s.pager)
        || !matches!(s.pager.phase, Phase::Editing)
    {
        return false;
    }
    if !writer_access(s.pager.lease.access) {
        return false;
    }
    if matches!(s.pager.lease.access, Access::SharedWriter) && !s.pager.tx_write_lock {
        return false;
    }
    if s.rules.foreign_keys && s.rules.log.live.len() != 0 {
        return false;
    }
    private_edit_pinned(&s.pager)
        || matches!(s.pager.lease.guard, Guard::Live(_))
        || (exclusive_wal(&s.pager)
            && s.pager.files.main.is_some()
            && s.pager.files.shm.is_some()
            && s.pager.files.wal.is_some())
}

#[inline(always)]
pub fn fd_table_ready(cat: &Catalog, rules: &RuleState, table: TableId, shape: TableShape) -> bool {
    fd_table_kind(cat, table, shape) && !needs_events(cat, rules, table)
}

#[inline(always)]
pub fn fd_ready_kind(s: &Session, table: TableId, shape: TableShape) -> bool {
    if !fd_ready_session(s) {
        return false;
    }
    let Some(cat) = &s.catalog else {
        return false;
    };
    cat.epoch == s.pager.schema_epoch && fd_table_ready(cat, &s.rules, table, shape)
}

#[cold]
pub fn fd_ready_miss(s: &mut Session, table: TableId, epoch: Epoch, fk_mode: ReadyFkMode) -> bool {
    let Some(cat) = &s.catalog else {
        return false;
    };
    if !fd_table_ready(cat, &s.rules, table, TableShape::Rowid) {
        return false;
    }
    s.insert.ready = ReadyTableMemo {
        epoch,
        table,
        fk_mode,
    };
    true
}

/// Memoized rowid-table fast-DML readiness check. `fd_ready_session` and the
/// live `cat.epoch == s.pager.schema_epoch` check still run on every call;
/// only the positive `fd_table_ready(..., .Rowid)` result is cached across
/// calls at the same monotonic `schema_epoch`, `table`, and `foreign_keys` mode.
#[inline(always)]
pub fn fd_ready(s: &mut Session, table: TableId) -> bool {
    if !fd_ready_session(s) {
        return false;
    }
    let Some(cat) = &s.catalog else {
        return false;
    };
    let epoch = cat.epoch;
    if epoch != s.pager.schema_epoch {
        return false;
    }
    let fk_mode = if s.rules.foreign_keys {
        ReadyFkMode::On
    } else {
        ReadyFkMode::Off
    };
    let rm = s.insert.ready;
    if rm.epoch == epoch && rm.table == table && rm.fk_mode == fk_mode {
        return true;
    }
    fd_ready_miss(s, table, epoch, fk_mode)
}

/// The integer a key or an arithmetic operand names; .Some(.None) is NULL
/// (a NULL key matches no row). A value needing affinity (text, real) goes
/// to ordinary DML.
#[inline]
pub fn fd_integer(k: FastValue, values: &[OwnedVal]) -> Option<Option<i64>> {
    match k {
        FastValue::Int(n) => Some(Some(n)),
        FastValue::Null => Some(None),
        FastValue::Real(_) | FastValue::LitText(_, _) | FastValue::LitBlob(_, _) => None,
        FastValue::Slot(n) => {
            if n as u64 >= values.len() as u64 {
                return None;
            }
            match &values[n as usize] {
                OwnedVal::Int(i) => Some(Some(*i)),
                OwnedVal::Null => Some(None),
                _ => None,
            }
        }
    }
}

/// Whether a fast edit must keep a class histogram of table current: one on
/// a SET column, or (`all`, a DELETE) any column of the table.
#[inline(always)]
pub fn fd_tracked(facts: &Evidence, table: TableId, sets: &[FastSet], all: bool) -> bool {
    evidence_has_tracked(facts, table, |col| {
        all || 'find_2: {
            for &set in sets.iter() {
                if set.col == col {
                    break 'find_2 true;
                }
            }
            false
        }
    })
}

/// A value as a class histogram reads it. `mu_delta` counts an integer, skips
/// NULL and retires the histogram on any other class, so every other class
/// stands in as REAL without copying text or blob bytes.
pub fn fd_class_cell(c: FastCell) -> OwnedVal {
    match c {
        FastCell::Null => OwnedVal::Null,
        FastCell::Int(i) => OwnedVal::Int(i),
        _ => OwnedVal::Real(0.0),
    }
}

/// The stored fields of every tracked column of table, as mu_account reads
/// them, into row (other columns NULL). False (nothing written) needs
/// ordinary DML: a column the record does not store (a later ADD COLUMN).
pub fn fd_class_row(
    facts: &Evidence,
    t: &Table,
    primary: &TreeSpec,
    table: TableId,
    id: i64,
    record: &[u8],
    rec: &Rec,
    row: &mut WriteRow,
) -> Result<bool, Error> {
    row.id = id;
    row.vals.clear();
    for _ in 0..t.cols.len() as u64 {
        row.vals.push(OwnedVal::Null);
    }
    let count = match &facts.current {
        ClassWork::Active(c) => c.len() as u64,
        ClassWork::Same | ClassWork::Delta(_) | ClassWork::Unavailable => {
            facts.committed.len() as u64
        }
    };
    for i in 0..count {
        let (ct, col) = match &facts.current {
            ClassWork::Active(c) => (c[i as usize].table, c[i as usize].column.raw),
            ClassWork::Same | ClassWork::Delta(_) | ClassWork::Unavailable => (
                facts.committed[i as usize].table,
                facts.committed[i as usize].column.raw,
            ),
        };
        if ct != table || col as u64 >= t.cols.len() as u64 {
            continue;
        }
        if t.rowid_alias == Some(col) {
            row.vals[col as usize] = OwnedVal::Int(id);
            continue;
        }
        let Some(field) = fd_field(primary, col) else {
            return Ok(false);
        };
        if field as u64 >= rec.types.len() as u64 {
            return Ok(false);
        }
        let ty = rec.types[field as usize];
        row.vals[col as usize] = if ty == 0 {
            OwnedVal::Null
        } else if !serial_is_int(ty) {
            OwnedVal::Real(0.0)
        } else {
            let Val::Int(n) = val_from_serial(record, ty, rec.offs[field as usize])? else {
                return Err(Error::Corrupt);
            };
            OwnedVal::Int(n)
        };
    }
    Ok(true)
}

/// Publish one finished row: n changes, total_changes, last_insert_rowid unmoved.
#[inline]
pub fn fd_finish_nested(s: &mut Session, epoch: Epoch, before: Epoch, n: i64, nested: i64) {
    // A write after schema invalidation or ROLLBACK TO cannot resurrect the
    // base at commit (mu_account); every tracked count is unchanged.
    if (n != 0 || nested != 0) && matches!(s.facts.current, ClassWork::Unavailable) {
        s.facts.current = ClassWork::Active(Vec::new());
    }
    {
        let current = s.pager.mutation;
        mu_advance(&mut s.facts, epoch, before, current)
    };
    let base_total = s.pager.sql.total_changes;
    let aborted = base_total + nested;
    let total = aborted + n;
    s.pager.attempt = DmlAttempt {
        changes: n,
        total_changes: total,
        aborted_total: aborted,
        last_insert_rowid: s.pager.sql.last_insert_rowid,
    };
    s.pager.sql.changes = n;
    s.pager.sql.total_changes = total;
}

pub fn fd_finish(s: &mut Session, epoch: Epoch, before: Epoch, n: i64) {
    fd_finish_nested(s, epoch, before, n, 0);
}

/// mutation's coerce on one SET value, without copying a text or blob
/// binding. .None needs ordinary DML (a number rendered as TEXT).
#[inline]
pub fn fd_coerce(v: &OwnedVal, slot: u32, aff: Affinity) -> Option<FastCell> {
    match v {
        OwnedVal::Null => Some(FastCell::Null),
        OwnedVal::Blob(_) => Some(FastCell::Blob(slot)),
        OwnedVal::Int(i) => fd_number(Val::Int(*i), aff, AffinitySource::Real),
        OwnedVal::Real(r) => fd_number(Val::Real(*r), aff, AffinitySource::Real),
        OwnedVal::Text(b) => {
            if numeric_affinity(aff)
                && let Some(n) = parse_numeric(b, true)
            {
                return fd_number(n, aff, AffinitySource::Text);
            }
            Some(FastCell::Text(slot))
        }
    }
}

#[inline]
pub fn fd_number(n: Val, aff: Affinity, from: AffinitySource) -> Option<FastCell> {
    if matches!(aff, Affinity::Text) {
        return None;
    }
    let v = if matches!(aff, Affinity::Blob | Affinity::None) {
        n
    } else {
        affine_number(n, aff, from)
    };
    match v {
        Val::Int(i) => Some(FastCell::Int(i)),
        Val::Real(r) => Some(FastCell::Real(r)),
        _ => None,
    }
}

/// The integer of a stored field, or NULL; .None for any other class.
pub fn fd_stored(record: &[u8], rec: &Rec, field: u32) -> Result<Option<Option<i64>>, Error> {
    let ty = rec.types[field as usize];
    if ty == 0 {
        return Ok(Some(None));
    }
    if !serial_is_int(ty) {
        return Ok(None);
    }
    let Val::Int(n) = val_from_serial(record, ty, rec.offs[field as usize])? else {
        return Err(Error::Corrupt);
    };
    Ok(Some(Some(n)))
}

#[inline]
pub fn fd_lit_bytes(off: u32, len: u32, lits: &[u8]) -> &[u8] {
    let start = off as u64;
    &lits[start as usize..(start + len as u64) as usize]
}

#[inline]
pub fn fd_coerce_lit_text(off: u32, len: u32, lits: &[u8], aff: Affinity) -> Option<FastCell> {
    let start = off as u64;
    let n = len as u64;
    if start > lits.len() as u64 || n > lits.len() as u64 - start {
        return None;
    }
    if numeric_affinity(aff)
        && let Some(num) = parse_numeric(&lits[start as usize..(start + n) as usize], true)
    {
        return fd_number(num, aff, AffinitySource::Text);
    }
    Some(FastCell::LitText(off, len))
}

#[inline]
pub fn fd_coerce_lit_blob(off: u32, len: u32, lits: &[u8]) -> Option<FastCell> {
    let start = off as u64;
    if start > lits.len() as u64 || len as u64 > lits.len() as u64 - start {
        return None;
    }
    Some(FastCell::LitBlob(off, len))
}

/// The new value of one SET, read against the stored record.
pub fn fd_value(
    rhs: FastRhs,
    aff: Affinity,
    record: &[u8],
    rec: &Rec,
    values: &[OwnedVal],
    lits: &[u8],
) -> Result<Option<FastCell>, Error> {
    match rhs {
        FastRhs::Value(v) => match v {
            FastValue::Slot(n) => {
                if n as u64 >= values.len() as u64 {
                    return Ok(None);
                }
                Ok(fd_coerce(&values[n as usize], n, aff))
            }
            FastValue::Int(i) => Ok(fd_number(Val::Int(i), aff, AffinitySource::Real)),
            FastValue::Real(r) => Ok(fd_number(Val::Real(r), aff, AffinitySource::Real)),
            FastValue::Null => Ok(Some(FastCell::Null)),
            FastValue::LitText(off, len) => Ok(fd_coerce_lit_text(off, len, lits, aff)),
            FastValue::LitBlob(off, len) => Ok(fd_coerce_lit_blob(off, len, lits)),
        },
        FastRhs::Arith(field, op, k) => {
            let Some(stored) = fd_stored(record, rec, field)? else {
                return Ok(None);
            };
            let Some(operand) = fd_integer(k, values) else {
                return Ok(None);
            };
            let Some(a) = stored else {
                return Ok(Some(FastCell::Null));
            };
            let Some(b) = operand else {
                return Ok(Some(FastCell::Null));
            };
            // An integer overflow becomes REAL, which ordinary DML computes.
            let r = if op == OP_ADD {
                add_i(a, b)
            } else if op == OP_SUB {
                sub_i(a, b)
            } else {
                mul_i(a, b)
            };
            let Some(i) = r else {
                return Ok(None);
            };
            Ok(fd_number(Val::Int(i), aff, AffinitySource::Real))
        }
    }
}

#[inline]
pub fn fd_len(values: &[OwnedVal], slot: u32) -> u64 {
    match &values[slot as usize] {
        OwnedVal::Text(b) | OwnedVal::Blob(b) => b.len() as u64,
        _ => 0,
    }
}

/// put_record's serial type and body of a cell; text and blob read their slot.
#[inline]
pub fn fd_serial(c: FastCell, values: &[OwnedVal]) -> Result<u64, Error> {
    match c {
        FastCell::Null => Ok(0),
        FastCell::Int(i) => Ok(serial_int(i)),
        FastCell::Real(_) => Ok(7),
        FastCell::Text(n) | FastCell::Blob(n) => tr_serial(&values[n as usize]),
        FastCell::LitText(_, len) => {
            let n = len as u64;
            if n > 2_147_483_647 {
                return Err(Error::ResourceLimit);
            }
            Ok(13 + 2 * n)
        }
        FastCell::LitBlob(_, len) => {
            let n = len as u64;
            if n > 2_147_483_647 {
                return Err(Error::ResourceLimit);
            }
            Ok(12 + 2 * n)
        }
    }
}

#[inline]
pub fn fd_put_with(c: FastCell, ty: u64, values: &[OwnedVal], lits: &[u8], out: &mut Bytes) {
    match c {
        FastCell::Null => {}
        FastCell::Int(i) => tr_put_int(out, i, tr_int_width(ty)),
        FastCell::Real(f) => out.push_bytes(&f.to_bits().to_be_bytes()),
        FastCell::Text(n) | FastCell::Blob(n) => tr_put_body_as(&values[n as usize], ty, out),
        FastCell::LitText(off, len) | FastCell::LitBlob(off, len) => {
            fd_append_small(out, fd_lit_bytes(off, len, lits))
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum FdPlan {
    Reject,
    Same,
    SameWidth([u64; 8], [u32; 8]),
    Spliced,
}

/// Evaluate every SET once and decide whether the row patches in place
/// (Same serial types, or SameWidth with unchanged canonical header/body widths)
/// or needs a spliced record in `out` (copied in contiguous prefix/gap/suffix
/// spans when `emit` is true). Reject leaves `out` untouched for ordinary DML.
pub fn fd_splice(
    sets: &[FastSet],
    t: &Table,
    rules: &Rules,
    record: &[u8],
    rec: &Rec,
    values: &[OwnedVal],
    lits: &[u8],
    max_local: u64,
    emit: bool,
    cells: &mut Vec<FastCell>,
    out: &mut Bytes,
) -> Result<FdPlan, Error> {
    if sets.len() as u64 > FD_MAX_SETS
        || rec.types.len() > 256
        || record.len() as u64 > MAX_PAGE_SIZE
        || max_local > MAX_PAGE_SIZE
    {
        return Ok(FdPlan::Reject);
    }
    let (n, mut new_tys, mut order, mut k, mut dup, mut same_types, mut same_widths) = (
        rec.types.len() as u64,
        [0u64; 8],
        [0u64; 8],
        0u64,
        false,
        true,
        true,
    );
    cells.clear();
    for j in 0..sets.len() as u64 {
        let (set, f) = (sets[j as usize], sets[j as usize].field as u64);
        if f >= n {
            return Ok(FdPlan::Reject);
        }
        let Some(c) = fd_value(
            set.rhs,
            t.cols[set.col as usize].affinity,
            record,
            rec,
            values,
            lits,
        )?
        else {
            return Ok(FdPlan::Reject);
        };
        if matches!(c, FastCell::Null) && rules.required[set.col as usize] {
            return Ok(FdPlan::Reject);
        }
        let ty = fd_serial(c, values)?;
        if !rules.strict.is_empty() && !strict_admits(rules.strict[set.col as usize], ty) {
            return Ok(FdPlan::Reject);
        }
        cells.push(c);
        new_tys[j as usize] = ty;
        let dup_j = 'find_3: {
            for prev in 0..j {
                if sets[prev as usize].field == set.field {
                    break 'find_3 true;
                }
            }
            false
        };
        if dup_j {
            dup = true;
            same_types = false;
            same_widths = false;
        } else {
            let old_ty = rec.types[f as usize];
            if ty != old_ty {
                same_types = false;
                if varint_len(ty) != varint_len(old_ty) || serial_len(ty)? != serial_len(old_ty)? {
                    same_widths = false;
                }
            }
            let mut pos = k;
            while pos > 0 && sets[order[pos.wrapping_sub(1) as usize] as usize].field > set.field {
                order[pos as usize] = order[pos.wrapping_sub(1) as usize];
                pos = pos.wrapping_sub(1);
            }
            order[pos as usize] = j;
            k = k.wrapping_add(1);
        }
    }
    if same_types {
        return Ok(FdPlan::Same);
    }
    let first_hdr = if !record.is_empty() && record[0] < 0x80 {
        1u64
    } else {
        page_varint(record, 0).1
    };
    let (mut serials, mut hoffs, mut p) = (0u64, [0u32; 8], 0u64);
    for i in 0..n {
        if p < k && sets[order[p as usize] as usize].field as u64 == i {
            let j = order[p as usize];
            hoffs[j as usize] = first_hdr.wrapping_add(serials) as u32;
            serials = serials.wrapping_add(varint_len(new_tys[j as usize]));
            p = p.wrapping_add(1);
        } else {
            serials = serials.wrapping_add(varint_len(rec.types[i as usize]));
        }
    }
    let h = serial_header_len(serials);
    if same_widths
        && !dup
        && first_hdr != 0
        && first_hdr.wrapping_add(serials) == rec.body
        && h == rec.body
    {
        return Ok(FdPlan::SameWidth(new_tys, hoffs));
    }
    let (mut removed, mut added) = (0u64, 0u64);
    for r in 0..k {
        let (ot, nt) = (
            rec.types[sets[order[r as usize] as usize].field as usize],
            new_tys[order[r as usize] as usize],
        );
        let rl = if ot < 0x80 && ot != 10 && ot != 11 {
            fast_serial_len(ot as u8)
        } else {
            serial_len(ot)?
        };
        let al = if nt < 0x80 && nt != 10 && nt != 11 {
            fast_serial_len(nt as u8)
        } else {
            serial_len(nt)?
        };
        if rl > record.len() as u64 || al > max_local {
            return Ok(FdPlan::Reject);
        }
        removed = removed.wrapping_add(rl);
        added = added.wrapping_add(al);
    }
    let kept = (record.len() as u64)
        .wrapping_sub(rec.body)
        .wrapping_sub(removed);
    if added > max_local || kept > max_local.wrapping_sub(added) {
        return Ok(FdPlan::Reject);
    }
    let body = kept.wrapping_add(added);
    if h > max_local.wrapping_sub(body) {
        return Ok(FdPlan::Reject);
    }
    if !emit {
        return Ok(FdPlan::Spliced);
    }
    out.clear();
    out.make_room(h.wrapping_add(body));
    put_varint(out, h);
    let mut hp = 0u64;
    for i in 0..n {
        if hp < k && sets[order[hp as usize] as usize].field as u64 == i {
            put_varint(out, new_tys[order[hp as usize] as usize]);
            hp = hp.wrapping_add(1);
        } else {
            put_varint(out, rec.types[i as usize]);
        }
    }
    let mut cursor = rec.body;
    for r in 0..k {
        let j = order[r as usize];
        let f = sets[j as usize].field as u64;
        let at = rec.offs[f as usize];
        if at > cursor {
            out.push_bytes(&record[cursor as usize..at as usize]);
        }
        fd_put_with(cells[j as usize], new_tys[j as usize], values, lits, out);
        cursor = at.wrapping_add(serial_len(rec.types[f as usize])?);
    }
    if record.len() as u64 > cursor {
        out.push_bytes(&record[cursor as usize..record.len()]);
    }
    Ok(FdPlan::Spliced)
}

/// Append one Copy op per changed header varint (for SameWidth) and body span.
pub fn fd_emit_same(
    sets: &[FastSet],
    cells: &[FastCell],
    rec: &Rec,
    record: &[u8],
    payload_off: u64,
    plan: FdPlan,
    values: &[OwnedVal],
    lits: &[u8],
    out: &mut Encoded,
) -> Result<(), Error> {
    for j in 0..sets.len() as u64 {
        let field = sets[j as usize].field;
        let old_ty = rec.types[field as usize];
        let ty = match plan {
            FdPlan::SameWidth(tys, hoffs) => {
                let nt = tys[j as usize];
                if nt != old_ty {
                    let src = out.bytes.len() as u64;
                    put_varint(&mut out.bytes, nt);
                    out.ops.push(Op::Copy(
                        (payload_off + hoffs[j as usize] as u64) as u32,
                        src as u32,
                        (out.bytes.len() as u64 - src) as u32,
                    ));
                }
                nt
            }
            _ => old_ty,
        };
        let w = serial_len(ty)?;
        if w == 0 {
            continue;
        }
        let at = rec.offs[field as usize];
        match cells[j as usize] {
            FastCell::Text(slot) | FastCell::Blob(slot) => match &values[slot as usize] {
                OwnedVal::Text(b) | OwnedVal::Blob(b) => {
                    let raw = b;
                    if !matches!(
                        cmp_bytes(&record[at as usize..(at + w) as usize], raw),
                        Ordering::Equal
                    ) {
                        let src = out.bytes.len() as u64;
                        out.bytes.push_bytes(raw);
                        out.ops
                            .push(Op::Copy((payload_off + at) as u32, src as u32, w as u32));
                    }
                }
                _ => {}
            },
            FastCell::LitText(off, len) | FastCell::LitBlob(off, len) => {
                let raw = fd_lit_bytes(off, len, lits);
                if !matches!(
                    cmp_bytes(&record[at as usize..(at + w) as usize], raw),
                    Ordering::Equal
                ) {
                    let src = out.bytes.len() as u64;
                    fd_append_small(&mut out.bytes, raw);
                    out.ops
                        .push(Op::Copy((payload_off + at) as u32, src as u32, w as u32));
                }
            }
            c => {
                let src = out.bytes.len() as u64;
                fd_put_with(c, ty, values, lits, &mut out.bytes);
                if matches!(
                    cmp_bytes(
                        &record[at as usize..(at + w) as usize],
                        &out.bytes[src as usize..(src + w) as usize]
                    ),
                    Ordering::Equal
                ) {
                    out.bytes.truncate(src as usize);
                } else {
                    out.ops
                        .push(Op::Copy((payload_off + at) as u32, src as u32, w as u32));
                }
            }
        }
    }
    Ok(())
}

/// The first and last differing byte of an equal-length rewrite, if any.
pub fn fd_diff(old: &[u8], next: &[u8]) -> Option<(u64, u64)> {
    let mut first = 0u64;
    while first < next.len() as u64 && old[first as usize] == next[first as usize] {
        first += 1;
    }
    if first == next.len() as u64 {
        return None;
    }
    let mut last = next.len() as u64 - 1;
    while old[last as usize] == next[last as usize] {
        last -= 1;
    }
    Some((first, last))
}

/// Fast UPDATE of one rowid.
pub fn fast_update(
    s: &mut Session,
    fast: &FastUpdate,
    lits: &[u8],
    values: &[OwnedVal],
) -> Result<bool, Error> {
    if !fd_ready(s, fast.table) {
        return Ok(false);
    }
    s.rules.schema_used = true;
    let Some(cat) = &s.catalog else {
        return Ok(false);
    };
    let epoch = cat.epoch;
    let tracked = fd_tracked(&s.facts, fast.table, &fast.sets, false);
    let Some(key) = fd_integer(fast.key, values) else {
        return Ok(false);
    };
    // Without a statement mark, a failure after the first page edit cannot
    // be undone row by row: the transaction is lost.
    let before = s.pager.mutation;
    let result: Result<_, Error> = (|| {
        let mut n = 0i64;
        if let Some(id) = key {
            let Some(hit) = fd_update_row(s, fast.table, &fast.sets, id, values, lits, tracked)?
            else {
                return Ok(false);
            };
            n = hit;
        }
        fd_finish(s, epoch, before, n);
        Ok(true)
    })();
    if result.is_err() && s.pager.mutation != before {
        s.pager.phase = Phase::Poisoned;
    }
    result
}

/// Decode a signed big-endian SQLite integer of serial type `ty` at `page[at..]`.
#[inline]
pub fn fd_int_be(page: &[u8], at: u64, ty: u64) -> i64 {
    if ty == 4 {
        return load_u32_be(page, at) as i32 as i64;
    }
    if ty == 2 {
        return load_u16_be(page, at) as i16 as i64;
    }
    if ty == 1 {
        return page[at as usize] as i8 as i64;
    }
    if ty == 8 {
        return 0;
    }
    if ty == 9 {
        return 1;
    }
    if ty == 6 {
        return load_u64_be(page, at) as i64;
    }
    page_int(page, at, ty as u8)
}

/// Overwrite exactly `w` big-endian bytes of `v` at `dst[at..at + w]` for
/// SQLite integer widths `{0, 1, 2, 3, 4, 6, 8}` without touching trailing bytes.
/// Returns `false` for unsupported widths without writing.
#[inline(always)]
pub fn put_int_be_slice(dst: &mut [u8], at: u64, v: i64, w: u64) -> bool {
    let bits = v as u64;
    if w == 4 {
        store_u32_be(dst, at, (bits & 0xffff_ffff) as u32);
        return true;
    }
    if w == 2 {
        store_u16_be(dst, at, (bits & 0xffff) as u16);
        return true;
    }
    if w == 1 {
        dst[at as usize] = (bits & 0xff) as u8;
        return true;
    }
    if w == 8 {
        store_u64_be(dst, at, bits);
        return true;
    }
    if w == 3 {
        dst[at as usize] = ((bits >> 16) & 0xff) as u8;
        store_u16_be(dst, at.wrapping_add(1), (bits & 0xffff) as u16);
        return true;
    }
    if w == 6 {
        store_u16_be(dst, at, ((bits >> 32) & 0xffff) as u16);
        store_u32_be(dst, at.wrapping_add(2), (bits & 0xffff_ffff) as u32);
        return true;
    }
    w == 0
}

/// Overwrite a `w`-byte big-endian integer directly at `b[at..at + w]`.
#[inline]
pub fn fd_put_int_at(b: &mut Bytes, at: u64, v: i64, w: u64) {
    if w == 0 {
        return;
    }
    let dst = &mut b[at as usize..(at + w) as usize];
    let _ = put_int_be_slice(dst, 0, v, w);
}

/// Splice a single resized integer column into `dst` (length `total - old_width + new_width`).
#[inline(always)]
pub fn splice_int_record(
    dst: &mut [u8],
    page: &[u8],
    off: u64,
    total: u64,
    header_index: u64,
    value_index: u64,
    old_width: u64,
    new_type: u8,
    new_value: i64,
    new_width: u64,
) {
    copy_bytes_exact(
        &mut dst[..value_index as usize],
        &page[off as usize..off.wrapping_add(value_index) as usize],
    );
    dst[header_index as usize] = new_type;
    if new_width != 0 {
        let _ = put_int_be_slice(dst, value_index, new_value, new_width);
    }
    let tail_at = value_index.wrapping_add(old_width);
    if tail_at < total {
        let new_total = dst.len() as u64;
        copy_bytes_exact(
            &mut dst[value_index.wrapping_add(new_width) as usize..new_total as usize],
            &page[off.wrapping_add(tail_at) as usize..off.wrapping_add(total) as usize],
        );
    }
}

/// Append `src` into `out`, using `slab_copy_bytes` for short slices (<= 32 B).
#[inline]
pub fn fd_append_small(out: &mut Bytes, src: &[u8]) {
    if src.is_empty() {
        return;
    }
    if src.len() <= 32 {
        let base = out.len() as u64;
        out.resize((base + src.len() as u64) as usize, 0);
        slab_copy_bytes(out, base, src);
        return;
    }
    out.push_bytes(src);
}

/// Body width of a single-byte SQLite serial type (`b < 0x80`, `b != 10`, `b != 11`).
#[inline]
pub fn fd_small_serial_len(b: u64) -> u64 {
    serial_width_1b(b as u8)
}

/// Validated coordinates and replacement bytes for an in-place 1-to-3-byte integer column shrink.
#[derive(Clone, Copy, Debug)]
pub struct IntShrinkPatch {
    pub value: i64,
    pub slot_index: u32,
    pub begin: u32,
    pub header_offset: u32,
    pub value_offset: u32,
    pub tail_length: u8,
    pub new_total: u8,
    pub new_type: u8,
    pub old_width: u8,
    pub new_width: u8,
    pub new_frags: u8,
}

/// Applies an in-place 1-to-3-byte shrink of a single integer column in a
/// private table-leaf cell approved by `slab_shrink_in_place_frags`, with
/// a canonical 1-byte payload-length varint and a canonical rowid varint of
/// any width. Produces the exact same
/// page bytes as `tr_local_leaf_swap` taking `.SelfUnlink` without staging a
/// record copy or rewriting the unchanged rowid, prefix, or cell pointer.
#[inline(always)]
pub fn shrink_int_cell_slot(
    p: &mut Pager,
    leaf: PageId,
    ticket: Ticket,
    patch: IntShrinkPatch,
) -> Result<Ticket, Error> {
    let result: Result<_, Error> = (|| {
        let low = page_header_off(leaf.raw);
        let usable = p.pool.geometry.usable;
        let slot_index = patch.slot_index as u64;
        let begin = patch.begin as u64;
        let header_offset = patch.header_offset as u64;
        let value_offset = patch.value_offset as u64;
        let tail_length = patch.tail_length as u64;
        let old_width = patch.old_width as u64;
        let new_width = patch.new_width as u64;
        if usable > p.pool.slabs[slot_index as usize].len() as u64
            || usable < 8
            || low > usable.wrapping_sub(8)
            || new_width >= old_width
            || patch.new_frags as u64 > MAX_FRAG_BYTES
        {
            return Err(Error::Corrupt);
        }
        checked_range(begin, 1, low.wrapping_add(8), usable)?;
        checked_range(header_offset, 1, low.wrapping_add(8), usable)?;
        checked_range(
            value_offset,
            old_width.wrapping_add(tail_length),
            low.wrapping_add(8),
            usable,
        )?;
        let stamp = tr_stamp_private(p, leaf)?;
        {
            let dst = &mut p.pool.slabs[slot_index as usize][..usable as usize];
            dst[low.wrapping_add(7) as usize] = patch.new_frags;
            dst[begin as usize] = patch.new_total;
            dst[header_offset as usize] = patch.new_type;
            if new_width != 0 {
                let _ = put_int_be_slice(dst, value_offset, patch.value, new_width);
            }
        }
        if tail_length != 0 {
            copy_within(
                &mut p.pool.slabs[slot_index as usize],
                value_offset.wrapping_add(new_width),
                value_offset.wrapping_add(old_width),
                tail_length,
            );
        }
        commit_private_slot(p, slot_index, ticket, stamp)
    })();
    if result.is_err() {
        p.phase = Phase::Poisoned;
    }
    result
}

#[inline]
pub fn fd_replace_int_slot(
    p: &mut Pager,
    leaf: PageId,
    sidx: u64,
    ticket: Ticket,
    at: u64,
    val: i64,
    w: u64,
) -> Result<Ticket, Error> {
    let result: Result<_, Error> = (|| {
        let usable = p.pool.geometry.usable;
        checked_range(at, w, page_header_off(leaf.raw), usable)?;
        if usable > p.pool.slabs[sidx as usize].len() as u64 {
            return Err(Error::Corrupt);
        }
        let stamp = tr_stamp_private(p, leaf)?;
        fd_put_int_at(&mut p.pool.slabs[sidx as usize], at, val, w);
        commit_private_slot(p, sidx, ticket, stamp)
    })();
    if result.is_err() {
        p.phase = Phase::Poisoned;
    }
    result
}

pub fn fd_replace_bytes_slot(
    p: &mut Pager,
    leaf: PageId,
    sidx: u64,
    ticket: Ticket,
    at: u64,
    bytes: &[u8],
) -> Result<Ticket, Error> {
    let result: Result<_, Error> = (|| {
        let usable = p.pool.geometry.usable;
        checked_range(at, bytes.len() as u64, page_header_off(leaf.raw), usable)?;
        if usable > p.pool.slabs[sidx as usize].len() as u64 {
            return Err(Error::Corrupt);
        }
        let stamp = tr_stamp_private(p, leaf)?;
        copy_patch_bytes(
            &mut p.pool.slabs[sidx as usize],
            at,
            bytes,
            0,
            bytes.len() as u64,
        );
        commit_private_slot(p, sidx, ticket, stamp)
    })();
    if result.is_err() {
        p.phase = Phase::Poisoned;
    }
    result
}

#[cold]
pub fn fd_replace_page_slow(
    p: &mut Pager,
    leaf: PageId,
    ticket: Ticket,
    at: u32,
    bytes: &[u8],
) -> Result<Option<Ticket>, Error> {
    tr_maybe_materialize(p)?;
    let permit = permit_page(p, leaf, WriteCause::Existing)?;
    let before_heads = p.edits.heads.count;
    let single_level = leaf.raw != 1 && !bytes.is_empty() && p.edits.levels.len() == 1;
    let w = writable_known(p, permit, ticket)?;
    let (ws, wt, wi, wv) = (w.frame.slot, w.frame.tag, w.frame.incarnation, w.version);
    patch_page(p, w, Patch::Replace(at, bytes))?;
    if single_level && p.edits.heads.count == before_heads + 1 {
        set_proven_changed(p, leaf, wv);
    }
    Ok(tr_ticket_after_patch(p, ws, wt, wi))
}

/// Apply a `Patch.Replace` on `leaf` and return the refreshed ticket for `LeafCache`.
pub fn fd_replace_page(
    p: &mut Pager,
    leaf: PageId,
    ticket: Ticket,
    at: u32,
    bytes: &[u8],
) -> Result<Option<Ticket>, Error> {
    let fs = private_known_slot(p, leaf, ticket);
    if fs >= 0 {
        return Ok(Some(fd_replace_bytes_slot(
            p, leaf, fs as u64, ticket, at as u64, bytes,
        )?));
    }
    fd_replace_page_slow(p, leaf, ticket, at, bytes)
}

#[inline]
pub fn fd_lc_finish(
    tmp: &mut TreeWork,
    leaf: PageId,
    next_t: Option<Ticket>,
    was_virtual: bool,
    free: Option<u32>,
    mutation: Epoch,
) {
    if was_virtual {
        return;
    }
    if leaf.raw == tmp.rt2_root {
        tmp.rt2_gen = 0;
    }
    if leaf.raw == tmp.ir_root {
        tmp.ir_gen = 0;
    }
    let (fv, fb) = match free {
        Some(f) => (true, f),
        None => (false, 0),
    };
    match next_t {
        Some(nt) => tr_lc_update(tmp, leaf, nt, fv, fb, mutation),
        None => tr_lc_drop(tmp, leaf, mutation),
    }
}

/// Rewrite the row `id`: .Some(0) when there is none, .None (nothing written)
/// for ordinary DML. One descent lands on the leaf slot; an equal-size record
/// overwrites just its changed bytes, any other size swaps the cell in place
/// on the same leaf, or rebalances the leaf as change_cell does.
pub fn fd_update_row(
    s: &mut Session,
    table: TableId,
    sets: &[FastSet],
    id: i64,
    values: &[OwnedVal],
    lits: &[u8],
    tracked: bool,
) -> Result<Option<i64>, Error> {
    let Some(cat) = &s.catalog else {
        return Ok(None);
    };
    let t = &cat.schema.tables[table.raw as usize];
    let rules = &cat.tables[table.raw as usize];
    let primary = &cat.trees[rules.primary.raw as usize];
    let mut hit = empty_rowid_hit();
    let Some(ticket) = tr_rowid_lookup(&mut s.pager, primary, id, &mut s.tree, &mut hit)? else {
        return Ok(Some(0));
    };
    // An overflow chain must be retired with the cell: ordinary DML.
    if hit.has_overflow {
        return Ok(None);
    }
    let usable = s.pager.pool.geometry.usable;
    if usable < 35 || usable > MAX_PAGE_SIZE || hit.end < hit.begin {
        return Err(Error::Corrupt);
    }
    let off = hit.off as u64;
    let total = hit.total;
    if total > usable {
        return Err(Error::Corrupt);
    }
    let ncols = primary.slots.len() as u64;
    let leaf = hit.leaf;
    let slot = hit.slot;
    let node = hit.node;
    let was_virtual =
        matches!(s.pager.edits.live, Some(lv) if matches!(lv.extent, Extent::Virtual));
    let keep_free = if hit.has_free {
        Some(hit.free_bytes)
    } else {
        None
    };
    // Single-SET integer fast path: inline 1-byte header scan, zero Vec/FdPlan sret.
    // kind: 0 = fallback, 1 = reject, 2 = noop, 3 = same-type replace, 4 = 0-width header replace, 5 = splice (stack <= 96 B, else record.bytes)
    if !tracked && sets.len() == 1 && ncols <= 32 {
        let set = sets[0];
        let f = set.field as u64;
        if f >= ncols {
            return Ok(None);
        }
        let aff = t.cols[set.col as usize].affinity;
        if !matches!(aff, Affinity::Text) && !matches!(aff, Affinity::Real) {
            let (mut kind, mut patch_off, mut patch_w, mut patch_val, mut patch_ty) =
                (0u64, 0u64, 0u64, 0i64, 0u8);
            let (mut splice_hdr, mut splice_ow, mut splice_len) = (0u64, 0u64, 0u64);
            let mut shrink_patch: Option<IntShrinkPatch> = None;
            {
                let page = slot_bytes(&s.pager.pool, ticket.slot);
                if off > page.len() as u64 || total > (page.len() as u64).wrapping_sub(off) {
                    return Err(Error::Corrupt);
                }
                if total != 0 && page[off as usize] >= 1 && page[off as usize] < 0x80 {
                    let hdr_len = page[off as usize] as u64;
                    if hdr_len > total {
                        return Err(Error::Corrupt);
                    }
                    let sf = match set.rhs {
                        FastRhs::Arith(src_f, _, _) => src_f as u64,
                        _ => f,
                    };
                    let (mut body, mut col, mut f_ty, mut f_off, mut f_hdr, mut sf_ty, mut sf_off) =
                        (hdr_len, 0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
                    let all_small = 'find_4: {
                        for k in 1..hdr_len {
                            let b = page[off.wrapping_add(k) as usize] as u64;
                            if b >= 0x80 {
                                break 'find_4 false;
                            }
                            if b == 10 || b == 11 {
                                return Err(Error::Unsupported);
                            }
                            let w = fd_small_serial_len(b);
                            if w > total.wrapping_sub(body) {
                                return Err(Error::Corrupt);
                            }
                            if col == f {
                                f_ty = b;
                                f_off = body;
                                f_hdr = k;
                            }
                            if col == sf {
                                sf_ty = b;
                                sf_off = body;
                            }
                            body = body.wrapping_add(w);
                            col = col.wrapping_add(1);
                        }
                        true
                    };
                    if all_small {
                        if body != total {
                            return Err(Error::Corrupt);
                        }
                        if col != ncols {
                            kind = 1;
                        } else {
                            let (mut got, mut nv) = (false, 0i64);
                            match set.rhs {
                                FastRhs::Value(v) => match v {
                                    FastValue::Slot(n) => {
                                        if (n as u64) < values.len() as u64
                                            && let OwnedVal::Int(iv) = &values[n as usize]
                                        {
                                            got = true;
                                            nv = *iv;
                                        }
                                    }
                                    FastValue::Int(iv) => {
                                        got = true;
                                        nv = iv;
                                    }
                                    _ => {}
                                },
                                FastRhs::Arith(_, op, kv) => {
                                    if serial_is_int(sf_ty)
                                        && let Some(Some(bv)) = fd_integer(kv, values)
                                    {
                                        let av = fd_int_be(page, off.wrapping_add(sf_off), sf_ty);
                                        let r = if op == OP_ADD {
                                            add_i(av, bv)
                                        } else if op == OP_SUB {
                                            sub_i(av, bv)
                                        } else {
                                            mul_i(av, bv)
                                        };
                                        if let Some(iv) = r {
                                            got = true;
                                            nv = iv;
                                        }
                                    }
                                }
                            }
                            if got {
                                let nt = serial_int(nv);
                                if !rules.strict.is_empty()
                                    && !strict_admits(rules.strict[set.col as usize], nt)
                                {
                                    kind = 1;
                                } else if nt == f_ty {
                                    let nw = tr_int_width(nt);
                                    if nw == 0
                                        || fd_int_be(page, off.wrapping_add(f_off), f_ty) == nv
                                    {
                                        kind = 2;
                                    } else {
                                        kind = 3;
                                        patch_off = off.wrapping_add(f_off);
                                        patch_w = nw;
                                        patch_val = nv;
                                    }
                                } else {
                                    let ow = fd_small_serial_len(f_ty);
                                    let nw = tr_int_width(nt);
                                    if nw == ow && nw == 0 {
                                        kind = 4;
                                        patch_off = off.wrapping_add(f_hdr);
                                        patch_ty = nt as u8;
                                    } else if nw != ow {
                                        let new_total = total.wrapping_sub(ow).wrapping_add(nw);
                                        if new_total > usable.wrapping_sub(35) {
                                            kind = 1;
                                        } else {
                                            if nw < ow
                                                && total < 0x80
                                                && matches!(
                                                    ticket.tag.version,
                                                    VersionKey::Private(_)
                                                )
                                            {
                                                let begin = hit.begin as u64;
                                                let old_len =
                                                    hit.end.wrapping_sub(hit.begin) as u64;
                                                let delta = ow.wrapping_sub(nw);
                                                if off > begin
                                                    && off.wrapping_add(total)
                                                        == begin.wrapping_add(old_len)
                                                    && off.wrapping_sub(begin)
                                                        == 1u64.wrapping_add(varint_len(id as u64))
                                                    && page[begin as usize] == total as u8
                                                {
                                                    let low = page_header_off(leaf.raw);
                                                    if let Some(new_frags) =
                                                        slab_shrink_in_place_frags(
                                                            page,
                                                            low,
                                                            usable,
                                                            node.count as u64,
                                                            node.content as u64,
                                                            begin,
                                                            old_len,
                                                            old_len.wrapping_sub(delta),
                                                        )
                                                    {
                                                        let fs = private_known_slot(
                                                            &s.pager, leaf, ticket,
                                                        );
                                                        if fs >= 0 {
                                                            shrink_patch = Some(IntShrinkPatch {
                                                                value: nv,
                                                                slot_index: fs as u32,
                                                                begin: begin as u32,
                                                                header_offset: off
                                                                    .wrapping_add(f_hdr)
                                                                    as u32,
                                                                value_offset: off
                                                                    .wrapping_add(f_off)
                                                                    as u32,
                                                                tail_length: total.wrapping_sub(
                                                                    f_off.wrapping_add(ow),
                                                                )
                                                                    as u8,
                                                                new_total: new_total as u8,
                                                                new_type: nt as u8,
                                                                old_width: ow as u8,
                                                                new_width: nw as u8,
                                                                new_frags,
                                                            });
                                                        }
                                                    }
                                                }
                                            }
                                            if shrink_patch.is_none() {
                                                splice_hdr = f_hdr;
                                                splice_ow = ow;
                                                splice_len = new_total;
                                                patch_off = f_off;
                                                patch_w = nw;
                                                patch_val = nv;
                                                patch_ty = nt as u8;
                                                kind = 5;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if kind == 1 {
                return Ok(None);
            }
            if kind == 2 {
                s.insert.mark = None;
                return Ok(Some(1));
            }
            if kind == 3 {
                s.insert.mark = None;
                let fs = private_known_slot(&s.pager, leaf, ticket);
                let nt = if fs >= 0 {
                    Some(fd_replace_int_slot(
                        &mut s.pager,
                        leaf,
                        fs as u64,
                        ticket,
                        patch_off,
                        patch_val,
                        patch_w,
                    )?)
                } else {
                    s.tree.out.bytes.clear();
                    tr_put_int(&mut s.tree.out.bytes, patch_val, patch_w);
                    fd_replace_page_slow(
                        &mut s.pager,
                        leaf,
                        ticket,
                        patch_off as u32,
                        &s.tree.out.bytes,
                    )?
                };
                {
                    let mutation = s.pager.mutation;
                    fd_lc_finish(&mut s.tree, leaf, nt, was_virtual, keep_free, mutation)
                };
                return Ok(Some(1));
            }
            if kind == 4 {
                s.insert.mark = None;
                let fs = private_known_slot(&s.pager, leaf, ticket);
                let nt = if fs >= 0 {
                    Some(fd_replace_int_slot(
                        &mut s.pager,
                        leaf,
                        fs as u64,
                        ticket,
                        patch_off,
                        patch_ty as u64 as i64,
                        1,
                    )?)
                } else {
                    s.tree.out.bytes.clear();
                    s.tree.out.bytes.push_byte(patch_ty);
                    fd_replace_page_slow(
                        &mut s.pager,
                        leaf,
                        ticket,
                        patch_off as u32,
                        &s.tree.out.bytes,
                    )?
                };
                {
                    let mutation = s.pager.mutation;
                    fd_lc_finish(&mut s.tree, leaf, nt, was_virtual, keep_free, mutation)
                };
                return Ok(Some(1));
            }
            if let Some(patch) = shrink_patch {
                s.insert.mark = None;
                let nt = shrink_int_cell_slot(&mut s.pager, leaf, ticket, patch)?;
                let delta = patch.old_width.wrapping_sub(patch.new_width) as u32;
                let next_free = match keep_free {
                    Some(fb) => {
                        if fb <= MAX_PAGE_SIZE as u32 {
                            Some(fb.wrapping_add(delta))
                        } else {
                            None
                        }
                    }
                    None => None,
                };
                {
                    let mutation = s.pager.mutation;
                    fd_lc_finish(
                        &mut s.tree,
                        leaf,
                        Some(nt),
                        was_virtual,
                        next_free,
                        mutation,
                    )
                };
                return Ok(Some(1));
            }
            if kind == 5 {
                s.insert.mark = None;
                let mut stack_rec = [0u8; 96];
                let use_stack = splice_len <= stack_rec.len() as u64;
                {
                    let page = slot_bytes(&s.pager.pool, ticket.slot);
                    if use_stack {
                        splice_int_record(
                            &mut stack_rec[..splice_len as usize],
                            page,
                            off,
                            total,
                            splice_hdr,
                            patch_off,
                            splice_ow,
                            patch_ty,
                            patch_val,
                            patch_w,
                        );
                    } else {
                        s.insert.record.bytes.clear();
                        s.insert.record.bytes.resize(splice_len as usize, 0);
                        let dst = &mut s.insert.record.bytes[..splice_len as usize];
                        splice_int_record(
                            dst, page, off, total, splice_hdr, patch_off, splice_ow, patch_ty,
                            patch_val, patch_w,
                        );
                    }
                }
                let payload = if use_stack {
                    &stack_rec[..splice_len as usize]
                } else {
                    &s.insert.record.bytes
                };
                let before_heads = s.pager.edits.heads.count;
                let single_level = leaf.raw != 1
                    && !was_virtual
                    && payload.len() as u64 != total
                    && s.pager.edits.levels.len() == 1;
                let mut next_t: Option<Ticket> = None;
                if tr_local_leaf_swap(
                    &mut s.pager,
                    primary,
                    leaf,
                    ticket,
                    node,
                    slot,
                    hit.begin as u64,
                    hit.end.wrapping_sub(hit.begin) as u64,
                    id,
                    payload,
                    &mut s.tree,
                    &mut next_t,
                )? {
                    if single_level
                        && s.pager.edits.heads.count == before_heads.wrapping_add(1)
                        && let Some(nt) = next_t
                        && let VersionKey::Private(wv) = nt.tag.version
                    {
                        set_proven_changed(&mut s.pager, leaf, wv);
                    }
                    {
                        let mutation = s.pager.mutation;
                        fd_lc_finish(&mut s.tree, leaf, next_t, was_virtual, None, mutation)
                    };
                } else {
                    cell_body(
                        NodeKind::TableLeaf,
                        Some(id),
                        payload,
                        None,
                        usable,
                        &mut s.tree.cell,
                    )?;
                    s.tree.pending_replace = None;
                    tr_regroup(&mut s.pager, primary, leaf, slot, Some(id), &mut s.tree)?;
                    balance(&mut s.pager, primary, hit.depth, None, &mut s.tree)?;
                }
                return Ok(Some(1));
            }
        }
    }
    let page = page_view(&s.pager, ticket)?;
    if off > page.len() as u64 || total > (page.len() as u64).wrapping_sub(off) {
        return Err(Error::Corrupt);
    }
    let record = &page[off as usize..off.wrapping_add(total) as usize];
    checked_record(record, total, &mut s.exec.decode.left)?;
    if s.exec.decode.left.types.len() as u64 != ncols {
        return Ok(None);
    }
    let plan = fd_splice(
        sets,
        t,
        rules,
        record,
        &s.exec.decode.left,
        values,
        lits,
        usable.wrapping_sub(35),
        true,
        &mut s.insert.cells,
        &mut s.insert.record.bytes,
    )?;
    if matches!(plan, FdPlan::Reject) {
        return Ok(None);
    }
    if tracked
        && !fd_class_row(
            &s.facts,
            t,
            primary,
            table,
            id,
            record,
            &s.exec.decode.left,
            &mut s.insert.row,
        )?
    {
        return Ok(None);
    }
    s.insert.mark = None;
    if !matches!(plan, FdPlan::Spliced) {
        s.tree.out.ops.clear();
        s.tree.out.bytes.clear();
        fd_emit_same(
            sets,
            &s.insert.cells,
            &s.exec.decode.left,
            record,
            off,
            plan,
            values,
            lits,
            &mut s.tree.out,
        )?;
        if !s.tree.out.ops.is_empty() {
            tr_maybe_materialize(&mut s.pager)?;
            let before_heads = s.pager.edits.heads.count;
            let single_level = leaf.raw != 1 && sets.len() == 1 && s.pager.edits.levels.len() == 1;
            let w = {
                let permit = permit_page(&s.pager, leaf, WriteCause::Existing)?;
                writable_known(&mut s.pager, permit, ticket)
            }?;
            let (ws, wt, wi, wv) = (w.frame.slot, w.frame.tag, w.frame.incarnation, w.version);
            {
                let patch = Patch::Program(&s.tree.out.ops, &s.tree.out.bytes);
                patch_page(&mut s.pager, w, patch)
            }?;
            if single_level && s.pager.edits.heads.count == before_heads.wrapping_add(1) {
                set_proven_changed(&mut s.pager, leaf, wv);
            }
            if !was_virtual {
                match tr_ticket_after_patch(&s.pager, ws, wt, wi) {
                    Some(nt) => {
                        let mutation = s.pager.mutation;
                        tr_lc_update(
                            &mut s.tree,
                            leaf,
                            nt,
                            hit.has_free,
                            hit.free_bytes,
                            mutation,
                        )
                    }
                    None => {
                        let mutation = s.pager.mutation;
                        tr_lc_drop(&mut s.tree, leaf, mutation)
                    }
                }
            }
        }
    } else if s.insert.record.bytes.len() as u64 == total {
        let next = &s.insert.record.bytes;
        // The cell keeps its extent: SQLite's equal-size overwrite.
        if let Some((first, last)) = fd_diff(record, next) {
            let nt = fd_replace_page(
                &mut s.pager,
                leaf,
                ticket,
                off.wrapping_add(first) as u32,
                &next[first as usize..last.wrapping_add(1) as usize],
            )?;
            {
                let mutation = s.pager.mutation;
                fd_lc_finish(&mut s.tree, leaf, nt, was_virtual, keep_free, mutation)
            };
        }
    } else {
        let payload = &s.insert.record.bytes;
        let before_heads = s.pager.edits.heads.count;
        let single_level = leaf.raw != 1
            && !was_virtual
            && payload.len() as u64 != total
            && s.pager.edits.levels.len() == 1;
        let mut next_t: Option<Ticket> = None;
        if tr_local_leaf_swap(
            &mut s.pager,
            primary,
            leaf,
            ticket,
            node,
            slot,
            hit.begin as u64,
            hit.end.wrapping_sub(hit.begin) as u64,
            id,
            payload,
            &mut s.tree,
            &mut next_t,
        )? {
            if single_level
                && s.pager.edits.heads.count == before_heads.wrapping_add(1)
                && let Some(nt) = next_t
                && let VersionKey::Private(wv) = nt.tag.version
            {
                set_proven_changed(&mut s.pager, leaf, wv);
            }
            {
                let mutation = s.pager.mutation;
                fd_lc_finish(&mut s.tree, leaf, next_t, was_virtual, None, mutation)
            };
        } else {
            cell_body(
                NodeKind::TableLeaf,
                Some(id),
                payload,
                None,
                usable,
                &mut s.tree.cell,
            )?;
            // change_cell's Replace: the leaf no longer holds the cell.
            s.tree.pending_replace = None;
            tr_regroup(&mut s.pager, primary, leaf, slot, Some(id), &mut s.tree)?;
            balance(&mut s.pager, primary, hit.depth, None, &mut s.tree)?;
        }
    }
    if tracked {
        fd_account(
            &mut s.facts,
            table,
            sets,
            &s.insert.cells,
            &mut s.insert.row,
        );
    }
    Ok(Some(1))
}

/// Move a rewritten row's tracked classes from its stored fields (row) to
/// its SET values, as ordinary DML's mu_account pair does.
pub fn fd_account(
    facts: &mut Evidence,
    table: TableId,
    sets: &[FastSet],
    cells: &[FastCell],
    row: &mut WriteRow,
) {
    mu_account(facts, table, row, false);
    for j in 0..sets.len() as u64 {
        let col = sets[j as usize].col;
        if (col as u64) < row.vals.len() as u64 {
            row.vals[col as usize] = fd_class_cell(cells[j as usize]);
        }
    }
    mu_account(facts, table, row, true);
}

/// Fast UPDATE of every row the filter keeps. A proving walk reads every
/// candidate (an overflow cell, a short record or a refused value anywhere
/// leaves the statement to ordinary DML untouched); the writing walk then
/// patches each leaf once and rewrites a resized row through fd_update_row,
/// resuming past it. changes counts every matched row, rewritten or not.
pub fn fast_update_scan(
    s: &mut Session,
    fast: &FastUpdateScan,
    q: &Query,
    values: &[OwnedVal],
) -> Result<bool, Error> {
    if !fd_ready(s, fast.table) {
        return Ok(false);
    }
    let Some(held) = s.catalog.clone() else {
        return Ok(false);
    };
    let cat = &*held;
    let before = s.pager.mutation;
    let Some(n) = run_update_scan(s, cat, fast, q, values, before, true)? else {
        return Ok(false);
    };
    fd_finish(s, cat.epoch, before, n);
    Ok(true)
}
