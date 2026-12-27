pub mod exec;
pub use exec::*;

use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepResult {
    Row,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrainBufKind {
    Int2,
    IndexInt2,
    OrderInt2,
    Range,
    Index,
}

/// Whether `kind` stores pre-decoded 2-column non-NULL integer rows in `rb_vals` guarded by
/// `rb_gate` (eligible for lock-free `try_pop_range_buf` and `drain_child` consumption).
/// Exhaustive match so any new variant fails compilation until classified.
#[inline]
pub fn drain_buf_is_int2(kind: DrainBufKind) -> bool {
    match kind {
        DrainBufKind::Int2 | DrainBufKind::IndexInt2 | DrainBufKind::OrderInt2 => true,
        DrainBufKind::Range | DrainBufKind::Index => false,
    }
}

/// A statement owns its SQL, program, bindings and current row. The shared
/// word identifies its owner, never a pointer to the file or the database.
#[derive(Debug)]
pub struct Statement {
    pub life: Arc<AtomicU64>,
    pub gate: Arc<AtomicU64>,
    pub owner: u64,
    pub serial: u64,
    pub retained: u64,
    pub state: StatementPhase,
    pub failed_ext: i32,
    pub values: Vec<OwnedVal>,
    pub cells: Vec<OwnedVal>,
    pub single: OwnedVal,
    pub active_kind: ActiveKind,
    // Deferred-advance batch buffer state. For `.Int2`, `.IndexInt2`, and
    // `.OrderInt2`, `rb_vals` holds pre-decoded 2-column non-NULL integer rows
    // valid while `gate == rb_gate`.
    // For `.IndexInt2`, `rb_rowids[k]` stores the index leaf `next_at` when
    // `!rb_has_keys` or `at | (off << 16) | (len << 40)` into `rb_keys` when
    // `rb_has_keys`. For `.OrderInt2`, the rows come from
    // `st.reading[0].cursor.order_rows` (when `.Flat`), leaving at least one row
    // before both `end` and `remaining == 0` for `pull_flat`; `flush_range_buf`
    // advances `order_rows.pos` and decrements `remaining` by `rb_pos` (outside
    // the `s.frame_owner` check because `.Flat` lives in `st.reading[0]`). For
    // `.Range` and `.Index`, `rb_gate` stays 1 (never matching the atomic gate)
    // and the rows themselves were written straight to the caller's batch
    // buffer; `rb_pos` rows have been consumed and `flush_range_buf` reconciles
    // the cursor before any subsequent read.
    pub rb_gate: u64,
    pub rb_pos: u32,
    pub rb_len: u32,
    pub res_miss: u8,
    pub res_skip: u8,
    pub rb_kind: DrainBufKind,
    pub rb_has_keys: bool,
    pub eager_done: bool,
    pub meta_rebound: bool,
    pub rb_start_rem: u64,
    pub rb_start_last: Option<i64>,
    pub rb_start_leaf: Option<CursorLeaf>,
    pub rb_start_at: u64,
    pub rb_vals: Vec<i64>,
    pub rb_rowids: Vec<i64>,
    pub rb_keys: Bytes,
    pub rb_segs: Vec<RangeLeafSeg>,
    pub rb_popped: Vec<PgNode>,
    // Overflow cursor and general-read state when this statement runs concurrently
    // with a sibling owning `Session.frame`.
    pub frame: Vec<ReadCursor>,
    pub reading: Vec<PendingRead>,
    pub clock: Option<SqlClock>,
    pub plan: PreparedSql,
}

#[derive(Debug)]
pub enum StatementEnd {
    Closed,
    Failed(Error),
    WrongOwner(Statement),
}

#[derive(Clone, Copy, Debug)]
pub struct ConnectionTag {
    pub marker: u8,
}

#[derive(Debug)]
pub struct StatementFamily {
    pub tag: u64,
    pub life: Arc<AtomicU64>,
    pub gate: Arc<AtomicU64>,
    pub last_serial: u64,
    pub children: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SchemaStamp {
    pub layout: Epoch,
    pub semantics: Epoch,
}

// Keep the large immutable programs in place across handle claims. Match
// the tag directly and borrow only the selected payload. A read the
// frame can serve is bound once as a `Select`; others rebind per execution.
#[derive(Debug)]
pub enum PreparedBody {
    Single(FastSelect),
    Point(Box<FastPoint>),
    Select(Box<SelectPlan>),
    Join(Vec<JoinPlan>),
    Data(Box<Program>),
    Command(Control),
    Schema(Box<SchemaEdit>),
}

pub const EXPIRED_EPOCH: Epoch = Epoch { raw: 0 };

pub const EXPIRED_STAMP: SchemaStamp = SchemaStamp {
    layout: EXPIRED_EPOCH,
    semantics: EXPIRED_EPOCH,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrepareMode {
    Normal,
    Quiet,
    QuietExpired,
}

#[derive(Debug)]
pub struct PreparedSql {
    pub arity: u32,
    pub page_access: bool,
    pub writes: bool,
    pub uses_clock: bool,
    pub trusted_snapshot: bool,
    pub stamp: SchemaStamp,
    pub expire: Epoch,
    pub body: PreparedBody,
    pub source: String,
    pub single_name: CompactString,
    pub single_decl: CompactString,
    pub columns: Vec<ColSpec>,
    pub fragments: Vec<ReadFragment>,
    pub fast: Option<FastDml>,
    pub range_sum: FastRangeSum,
    pub hash_key: SipKey,
}

#[derive(Clone, Copy, Debug)]
pub enum StatementPhase {
    Ready,
    Pull,
    SingleRow,
    BoundRow(u32),
    Done,
    Failed(Error),
    Spent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveKind {
    None,
    Reader,
    Writer,
}

/// Zero means closed. A live hot tag always has a nonzero generation, so
/// 1 can mark a close-only family without impersonating another owner.
/// Retain the original handle separately for reset and finish on poison.
pub const CLOSE_ONLY: u64 = 1;

pub fn signal_poison(db: &mut Database) {
    if !matches!(db.session.pager.phase, Phase::Poisoned) {
        return;
    }
    release_tx_locks(&mut db.session.pager);
    drop_db_maps(db);
    if let Some(f) = &db.family {
        f.life
            .store(CLOSE_ONLY, std::sync::atomic::Ordering::Release);
        gate_store(&f.gate, GATE_BUSY | GATE_NO_FAST | GATE_STEP_SLOW);
    }
}

#[inline]
pub fn statement_dead_err(tag: u64) -> Error {
    if tag == CLOSE_ONLY {
        Error::Io
    } else {
        Error::Usage
    }
}

#[inline]
pub fn live_statement(st: &Statement) -> Result<(), Error> {
    let tag = family_tag(st);
    if tag == st.owner {
        return Ok(());
    }
    Err(statement_dead_err(tag))
}

#[inline]
pub fn check_watch_lease(p: &Pager) -> Result<(), Error> {
    if matches!(p.phase, Phase::Poisoned) {
        return Err(Error::Io);
    }
    if matches!(p.lease.guard, Guard::Watch | Guard::Absent) {
        watch_lease(p)?;
    };
    Ok(())
}

#[inline]
pub fn family_tag(st: &Statement) -> u64 {
    st.life.load(std::sync::atomic::Ordering::Acquire)
}

pub fn retire_family(family: Option<StatementFamily>) {
    if let Some(f) = family {
        f.life.store(0, std::sync::atomic::Ordering::Release);
        gate_store(&f.gate, GATE_BUSY | GATE_NO_FAST | GATE_STEP_SLOW);
    }
}

#[inline]
pub fn statement_owner(st: &Statement, db: &Database) -> bool {
    let tag = family_tag(st);
    if tag == 0 || (tag != CLOSE_ONLY && tag != st.owner) {
        return false;
    }
    let Some(f) = &db.family else {
        return false;
    };
    f.tag == st.owner && st.serial != 0 && st.serial <= f.last_serial && f.children > 0
}

#[inline]
pub fn release_statement(st: Statement) {
    release_statement_inner(st);
}

#[inline]
pub fn release_statement_inner(st: Statement) {
    drop(st);
}

impl Statement {
    /// An orphan has no pager or file resource. A live child must go back to
    /// the owner, since completing its execution can still fail.
    pub fn release_closed(self) -> Option<Statement> {
        if family_tag(&self) != 0 {
            return Some(self);
        }
        release_statement(self);
        None
    }
}

pub fn schema_stamp(s: &Session) -> SchemaStamp {
    SchemaStamp {
        layout: s.layout,
        semantics: s.semantics,
    }
}

#[derive(Clone, Copy, Debug)]
pub enum ReadForm {
    Compact,
    Framed,
}

pub const EMPTY_SPAN: StrSpan = StrSpan { off: 0, len: 0 };

#[derive(Clone, Copy, Debug)]
pub struct PointSyntax {
    pub once: bool,
    pub star: bool,
    pub arity: u32,
    pub ncols: u8,
    pub table: StrSpan,
    pub key: StrSpan,
    pub cols: [StrSpan; 8],
}

#[derive(Debug)]
pub enum PointPlan {
    Single {
        fast: FastSelect,
        name: String,
        decl: String,
        arity: u32,
    },
    Point {
        point: Box<FastPoint>,
        cols: Vec<ColSpec>,
        arity: u32,
    },
}

#[inline]
pub fn tok_span(t: Token) -> StrSpan {
    StrSpan {
        off: t.off as u32,
        len: t.len as u32,
    }
}

#[inline]
pub fn span_eq_ci(b: &[u8], sp: StrSpan, s: &str) -> bool {
    let len = sp.len as u64;
    if len != s.len() as u64 {
        return false;
    }
    let off = sp.off as u64;
    for i in 0..len {
        if b[(off + i) as usize].to_ascii_uppercase()
            != s.as_bytes()[i as usize].to_ascii_uppercase()
        {
            return false;
        }
    }
    true
}

#[inline]
pub fn is_point_reserved(b: &[u8], t: Token) -> bool {
    if t.len < 3 {
        return false;
    }
    tok_is(b, t, "NOT")
        || tok_is(b, t, "NULL")
        || tok_is(b, t, "CASE")
        || tok_is(b, t, "EXISTS")
        || tok_is(b, t, "UNION")
        || tok_is(b, t, "EXCEPT")
        || tok_is(b, t, "INTERSECT")
        || tok_is(b, t, "CURRENT_DATE")
        || tok_is(b, t, "CURRENT_TIME")
        || tok_is(b, t, "CURRENT_TIMESTAMP")
}

#[inline]
pub fn point_stmt_end(b: &[u8], after: u64) -> Option<u64> {
    let tail = lex_at(b, after);
    if tok_punct(b, tail, b';') {
        if lex_at(b, tail.off + 1).kind != TK_END {
            return None;
        }
        return Some(tail.off);
    }
    if tail.kind == TK_END {
        return Some(tail.off);
    }
    None
}

/// Single-pass parse for `SELECT ?[N]` and `SELECT <1..8 bare cols | *> FROM
/// [main.]<table> WHERE <col> = ?[N]` (either operand order). Any other form
/// or error returns `false` so the full parser runs unchanged.
pub fn parse_point_syntax(b: &[u8], first: Token, out: &mut PointSyntax) -> bool {
    let t = lex_at(b, tok_after(first));
    if tok_punct(b, t, b'?') {
        let Some((arity, after_q)) = try_slot_number(b, t, 0) else {
            return false;
        };
        let Some(stmt_end) = point_stmt_end(b, after_q) else {
            return false;
        };
        if stmt_end > MAX_SQL_BYTES {
            return false;
        }
        let mut end = stmt_end;
        while end > after_q && is_space(b[(end - 1) as usize]) {
            end -= 1;
        }
        out.once = true;
        out.arity = arity;
        out.key = StrSpan {
            off: t.off as u32,
            len: (end - t.off) as u32,
        };
        return true;
    }
    let from_tok: Token;
    if tok_punct(b, t, b'*') {
        from_tok = lex_at(b, tok_after(t));
        if !tok_is(b, from_tok, "FROM") {
            return false;
        }
        out.star = true;
    } else {
        if t.kind != TK_IDENT
            || tok_is(b, t, "DISTINCT")
            || tok_is(b, t, "ALL")
            || is_point_reserved(b, t)
        {
            return false;
        }
        let mut count = 0u64;
        let mut cur = t;
        loop {
            out.cols[count as usize] = tok_span(cur);
            count += 1;
            let sep = lex_at(b, tok_after(cur));
            if tok_punct(b, sep, b',') {
                if count == 8 {
                    return false;
                }
                cur = lex_at(b, tok_after(sep));
                if cur.kind != TK_IDENT || is_point_reserved(b, cur) {
                    return false;
                }
                continue;
            }
            if !tok_is(b, sep, "FROM") {
                return false;
            }
            from_tok = sep;
            break;
        }
        out.ncols = count as u8;
    }
    let mut tbl = lex_at(b, tok_after(from_tok));
    if tbl.kind != TK_IDENT {
        return false;
    }
    let mut after_tbl = lex_at(b, tok_after(tbl));
    if tok_punct(b, after_tbl, b'.') {
        if !tok_is(b, tbl, "MAIN") {
            return false;
        }
        tbl = lex_at(b, tok_after(after_tbl));
        if tbl.kind != TK_IDENT {
            return false;
        }
        after_tbl = lex_at(b, tok_after(tbl));
    }
    if is_point_reserved(b, tbl) {
        return false;
    }
    if !tok_is(b, after_tbl, "WHERE") {
        return false;
    }
    let lhs = lex_at(b, tok_after(after_tbl));
    let (key, arity, after_pred) = if tok_punct(b, lhs, b'?') {
        let Some((n, aq)) = try_slot_number(b, lhs, 0) else {
            return false;
        };
        let eq = lex_at(b, aq);
        if !tok_punct(b, eq, b'=') {
            return false;
        }
        let rhs = lex_at(b, tok_after(eq));
        if rhs.kind != TK_IDENT || is_point_reserved(b, rhs) {
            return false;
        }
        (rhs, n, tok_after(rhs))
    } else if lhs.kind == TK_IDENT && !is_point_reserved(b, lhs) {
        let eq = lex_at(b, tok_after(lhs));
        if !tok_punct(b, eq, b'=') {
            return false;
        }
        let rhs = lex_at(b, tok_after(eq));
        if !tok_punct(b, rhs, b'?') {
            return false;
        }
        let Some((n, aq)) = try_slot_number(b, rhs, 0) else {
            return false;
        };
        (lhs, n, aq)
    } else {
        return false;
    };
    let Some(stmt_end) = point_stmt_end(b, after_pred) else {
        return false;
    };
    if stmt_end > MAX_SQL_BYTES {
        return false;
    }
    out.table = tok_span(tbl);
    out.key = tok_span(key);
    out.arity = arity;
    true
}

pub fn find_point_col(b: &[u8], sp: StrSpan, table: &Table) -> Option<u32> {
    let mut found: Option<u32> = None;
    for i in 0..table.cols.len() as u64 {
        if span_eq_ci(b, sp, &table.cols[i as usize].name) {
            if found.is_some() {
                return None;
            }
            found = Some(i as u32);
        }
    }
    if found.is_some() {
        return found;
    }
    if span_eq_ci(b, sp, "rowid") || span_eq_ci(b, sp, "oid") || span_eq_ci(b, sp, "_rowid_") {
        return Some(ROWID_COL);
    }
    None
}

pub fn point_col_label(table: &Table, ci: u32) -> CompactString {
    if ci == ROWID_COL {
        if let Some(a) = table.rowid_alias {
            table.cols[a as usize].name.clone()
        } else {
            "rowid".into()
        }
    } else {
        table.cols[ci as usize].name.clone()
    }
}

pub fn point_col_decl(table: &Table, ci: u32) -> CompactString {
    if ci == ROWID_COL {
        if let Some(a) = table.rowid_alias {
            table.cols[a as usize].decl.clone()
        } else {
            "INTEGER".into()
        }
    } else {
        table.cols[ci as usize].decl.clone()
    }
}

/// Bind and plan a fresh [[PointSyntax]] directly into `FastSelect` or
/// `FastPoint` without constructing a `Query` arena. Returns `.None` for any
/// schema detail the general planner must inspect (defaults, views, errors).
pub fn bind_point_syntax(
    pages: u64,
    cat: &Catalog,
    b: &[u8],
    syn: PointSyntax,
) -> Option<PointPlan> {
    let arity = syn.arity;
    let slot = arity - 1;
    if syn.once {
        let name = raw_text(
            b,
            Token {
                kind: TK_PUNCT,
                off: syn.key.off as u64,
                len: syn.key.len as u64,
            },
        );
        return Some(PointPlan::Single {
            fast: FastSelect {
                slot,
                budget: MAX_BUFFERED_RECORD,
                source: FastSource::Once,
            },
            name: name.into(),
            decl: String::new(),
            arity,
        });
    }
    if span_eq_ci(b, syn.table, "sqlite_schema") || span_eq_ci(b, syn.table, "sqlite_master") {
        return None;
    }
    let found_ti = 'find_1: {
        for ti in 0u64..cat.schema.tables.len() as u64 {
            if span_eq_ci(b, syn.table, &cat.schema.tables[ti as usize].name) {
                break 'find_1 Some(ti);
            }
        }
        None
    };
    let Some(ti) = found_ti else {
        return None;
    };
    let table = &cat.schema.tables[ti as usize];
    let ntable = table.cols.len() as u64;
    if ntable == 0 || table.root < 2 || table.root as u64 > pages {
        return None;
    }
    for dc in 0..ntable {
        if !matches!(table.cols[dc as usize].dflt, Dflt::None | Dflt::Null)
            || !matches!(table.cols[dc as usize].visibility, Visibility::Visible)
        {
            return None;
        }
    }
    let Some(ki) = find_point_col(b, syn.key, table) else {
        return None;
    };
    let mut idxs = [0u32; 8];
    let ncols: u64;
    let mut intern_bytes = syn.key.len as u64;
    if syn.star {
        if ntable > 8 {
            return None;
        }
        ncols = ntable;
        for k in 0..ncols {
            idxs[k as usize] = k as u32;
        }
    } else {
        ncols = syn.ncols as u64;
        if ncols == 0 || ncols > 8 {
            return None;
        }
        for k in 0..ncols {
            let Some(ci) = find_point_col(b, syn.cols[k as usize], table) else {
                return None;
            };
            idxs[k as usize] = ci;
            intern_bytes += syn.cols[k as usize].len as u64;
        }
    }
    let budget = MAX_BUFFERED_RECORD - intern_bytes.min(MAX_BUFFERED_RECORD);
    if table.without_rowid {
        if ki == ROWID_COL || ti >= cat.tables.len() as u64 {
            return None;
        }
        let Some(cl) = &table.cluster else {
            return None;
        };
        if !cl.ordered || cl.terms.len() != 1 {
            return None;
        }
        let term = cl.terms[0];
        if term.column != ki
            || !matches!(term.coll, Collation::Binary)
            || !matches!(table.cols[ki as usize].coll, Collation::Binary)
        {
            return None;
        }
        if !matches!(table.cols[ki as usize].affinity, Affinity::Text)
            || table.cols[ki as usize].generated_virtual
        {
            return None;
        }
        let primary = &cat.trees[cat.tables[ti as usize].primary.raw as usize];
        let pslots = &primary.slots;
        let mut fields = [PointField::Rowid; 8];
        let mut need = 0u64;
        let mut columns = Vec::with_capacity(ncols as usize);
        for k in 0..ncols {
            let ci = idxs[k as usize];
            if ci == ROWID_COL {
                return None;
            }
            let col = &table.cols[ci as usize];
            if matches!(col.coll, Collation::Unknown)
                || col.generated_virtual
                || !matches!(col.dflt, Dflt::None | Dflt::Null)
            {
                return None;
            }
            let found_fs = 'find_2: {
                for fs in 0u64..pslots.len() as u64 {
                    if let Field::Column(c) = pslots[fs as usize]
                        && c.raw == ci
                    {
                        break 'find_2 Some(fs);
                    }
                }
                None
            };
            let Some(fs) = found_fs else {
                return None;
            };
            if fs >= LOCAL_FIELDS {
                return None;
            }
            fields[k as usize] = PointField::Stored {
                slot: fs,
                affinity: col.affinity,
            };
            if fs + 1 > need {
                need = fs + 1;
            }
            let mut spec = result_column(col.name.clone(), col.affinity, col.coll, k);
            spec.decl = col.decl.clone();
            spec.has_coll = true;
            columns.push(spec);
        }
        let point = Box::new(FastPoint {
            slot,
            root: table.root,
            table: ti,
            budget,
            count: ncols,
            need,
            fields,
            key: PointKey::ClusterTextBin(term.desc),
        });
        return Some(PointPlan::Point {
            point,
            cols: columns,
            arity,
        });
    }
    if ki != ROWID_COL
        && (table.rowid_alias != Some(ki)
            || matches!(table.cols[ki as usize].coll, Collation::Unknown))
    {
        return None;
    }
    if ncols == 1 {
        let ci = idxs[0];
        let field = if ci == ROWID_COL || table.rowid_alias == Some(ci) {
            if ci != ROWID_COL && matches!(table.cols[ci as usize].coll, Collation::Unknown) {
                return None;
            }
            PointField::Rowid
        } else {
            let col = &table.cols[ci as usize];
            if matches!(col.coll, Collation::Unknown)
                || col.slot < 0
                || col.generated_virtual
                || !matches!(col.dflt, Dflt::None)
            {
                return None;
            }
            PointField::Stored {
                slot: col.slot as u64,
                affinity: col.affinity,
            }
        };
        let fast = FastSelect {
            slot,
            budget,
            source: FastSource::Point {
                root: table.root,
                table: ti,
                field,
            },
        };
        return Some(PointPlan::Single {
            fast,
            name: point_col_label(table, ci).into(),
            decl: point_col_decl(table, ci).into(),
            arity,
        });
    }
    let mut fields = [PointField::Rowid; 8];
    let mut need = 0u64;
    let mut columns = Vec::with_capacity(ncols as usize);
    for k in 0..ncols {
        let ci = idxs[k as usize];
        if ci == ROWID_COL || table.rowid_alias == Some(ci) {
            if ci != ROWID_COL && matches!(table.cols[ci as usize].coll, Collation::Unknown) {
                return None;
            }
            let coll = if ci == ROWID_COL {
                Collation::Binary
            } else {
                table.cols[ci as usize].coll
            };
            let mut spec = result_column(point_col_label(table, ci), Affinity::Integer, coll, k);
            spec.decl = point_col_decl(table, ci);
            spec.has_coll = ci != ROWID_COL;
            columns.push(spec);
        } else {
            let col = &table.cols[ci as usize];
            if matches!(col.coll, Collation::Unknown)
                || col.slot < 0
                || col.slot as u64 >= LOCAL_FIELDS
                || col.generated_virtual
                || !matches!(col.dflt, Dflt::None | Dflt::Null)
            {
                return None;
            }
            let fs = col.slot as u64;
            fields[k as usize] = PointField::Stored {
                slot: fs,
                affinity: col.affinity,
            };
            if fs + 1 > need {
                need = fs + 1;
            }
            let mut spec = result_column(col.name.clone(), col.affinity, col.coll, k);
            spec.decl = col.decl.clone();
            spec.has_coll = true;
            columns.push(spec);
        }
    }
    let point = Box::new(FastPoint {
        slot,
        root: table.root,
        table: ti,
        budget,
        count: ncols,
        need,
        fields,
        key: PointKey::Rowid,
    });
    Some(PointPlan::Point {
        point,
        cols: columns,
        arity,
    })
}

pub fn query_uses_clock(q: &Query) -> bool {
    for &node in q.exprs.iter() {
        if let ExprKind::Call(call) = node.kind
            && matches!(call.func, Scalar::Date(_))
        {
            return true;
        }
    }
    false
}

pub fn fragments_use_clock(fragments: &[ReadFragment]) -> bool {
    for frag in fragments.iter() {
        if query_uses_clock(&frag.query) {
            return true;
        }
    }
    false
}

pub fn target_uses_clock(cat: &Catalog, target: ChangeTarget) -> bool {
    let ChangeTarget::Table(tid) = target else {
        return true;
    };
    let t = &cat.schema.tables[tid.raw as usize];
    for col in t.cols.iter() {
        if matches!(
            col.dflt,
            Dflt::CurrentDate | Dflt::CurrentTime | Dflt::CurrentTimestamp
        ) {
            return true;
        }
    }
    for chk in cat.tables[tid.raw as usize].checks.iter() {
        if query_uses_clock(chk) {
            return true;
        }
    }
    for def in cat.tables[tid.raw as usize].defaults.iter() {
        if let CompiledDefault::Ready(dq) = &def.state
            && query_uses_clock(dq)
        {
            return true;
        }
    }
    if let Some(objects) = &cat.objects {
        for rule in objects.triggers.iter() {
            if name_eq(&rule.owner, &t.name) {
                return true;
            }
        }
        for ref_rule in objects.references.iter() {
            if let Some(key) = &ref_rule.resolved
                && key.table.raw == tid.raw
                && (!matches!(ref_rule.remove, RefAction::Restrict | RefAction::NoAction)
                    || !matches!(ref_rule.update, RefAction::Restrict | RefAction::NoAction))
            {
                return true;
            }
        }
    }
    false
}

pub fn program_uses_clock(cat: &Catalog, prog: &Program, fragments: &[ReadFragment]) -> bool {
    if fragments_use_clock(fragments) {
        return true;
    }
    match &prog.body {
        ProgramBody::Select(q) => query_uses_clock(q),
        ProgramBody::Update(m) | ProgramBody::Delete(m) => {
            if m.deferred || target_uses_clock(cat, m.target) || query_uses_clock(&m.query) {
                return true;
            }
            matches!(&m.returning, Some(rq) if query_uses_clock(rq))
        }
        ProgramBody::Insert(ins) => {
            if target_uses_clock(cat, ins.target) {
                return true;
            }
            if let Some(rq) = &ins.returning
                && query_uses_clock(rq)
            {
                return true;
            }
            if let InsertSource::Select(sq) = &ins.input
                && query_uses_clock(sq)
            {
                return true;
            }
            for eq in ins.tuples.expressions.iter() {
                if query_uses_clock(eq) {
                    return true;
                }
            }
            if let Some(up) = &ins.upsert {
                for arm in up.arms.iter() {
                    if let UpsertEffect::Assign(_, terms, _) = &arm.effect
                        && query_uses_clock(&terms.arena)
                    {
                        return true;
                    }
                }
            }
            false
        }
    }
}

pub fn prepare_sql(s: &mut Session, text: &str, form: ReadForm) -> Result<PreparedSql, Error> {
    if until_nul(text.as_bytes()).len() != text.len() {
        return Err(Error::Usage);
    }
    if text.len() as u64 > MAX_BUFFERED_RECORD {
        return Err(Error::ResourceLimit);
    }
    prepare_sql_checked(s, text, form)
}

#[derive(Debug)]
pub struct PreparedNext {
    pub plan: Option<PreparedSql>,
    pub end: u64,
    pub tail: u64,
}

/// Scan and prepare the first statement in `text`, returning `plan = .None` for
/// whitespace/comment-only input or an empty `;` statement.
pub fn prepare_sql_next(
    s: &mut Session,
    text: &str,
    form: ReadForm,
) -> Result<PreparedNext, Error> {
    if until_nul(text.as_bytes()).len() != text.len() {
        return Err(Error::Usage);
    }
    let first = lex_at(text.as_bytes(), 0);
    if first.kind == TK_BAD {
        return Err(Error::Sql(first.off));
    }
    if first.kind == TK_END {
        return Ok(PreparedNext {
            plan: None,
            end: text.len() as u64,
            tail: text.len() as u64,
        });
    }
    let extent = sql_extent(text.as_bytes(), 0)?;
    let next_tail = if extent.end < text.len() as u64 {
        extent.end + 1
    } else {
        text.len() as u64
    };
    if first.off >= extent.end {
        return Ok(PreparedNext {
            plan: None,
            end: extent.end,
            tail: next_tail,
        });
    }
    if extent.end > MAX_BUFFERED_RECORD {
        return Err(Error::ResourceLimit);
    }
    let plan = prepare_sql_checked(s, &text[..extent.end as usize], form)?;
    Ok(PreparedNext {
        plan: Some(plan),
        end: extent.end,
        tail: next_tail,
    })
}

#[inline]
pub fn has_fast_plan(plan: &PreparedSql) -> bool {
    if plan.fast.is_some() || plan.range_sum.root != 0 {
        return true;
    }
    match &plan.body {
        PreparedBody::Single(_) | PreparedBody::Point(_) | PreparedBody::Join(_) => true,
        PreparedBody::Select(rp) => rp.range.count != 0,
        _ => false,
    }
}

#[inline]
pub fn select_program_body(epoch: Epoch, arity: u32, query: Query) -> PreparedBody {
    PreparedBody::Data(Box::new(Program {
        epoch,
        key: Bytes::new(),
        holes: Vec::new(),
        parameter_count: arity,
        body: ProgramBody::Select(query),
    }))
}

pub fn prepare_sql_checked(
    s: &mut Session,
    text: &str,
    form: ReadForm,
) -> Result<PreparedSql, Error> {
    let saved_real_clock = s.pager.real_clock;
    s.pager.real_clock = false;
    let result: Result<_, Error> = (|| {
        let first = lex_at(text.as_bytes(), 0);
        if s.pager.fast_paths
            && matches!(form, ReadForm::Compact)
            && tok_is(text.as_bytes(), first, "SELECT")
        {
            let mut syn = PointSyntax {
                once: false,
                star: false,
                arity: 0,
                ncols: 0,
                table: EMPTY_SPAN,
                key: EMPTY_SPAN,
                cols: [EMPTY_SPAN; 8],
            };
            if parse_point_syntax(text.as_bytes(), first, &mut syn) {
                fresh_catalog(s)?;
                let built = {
                    let Some(held) = s.catalog.clone() else {
                        return Err(Error::Corrupt);
                    };
                    let cat = &*held;
                    bind_point_syntax(page_count(&s.pager), cat, text.as_bytes(), syn)
                };
                if let Some(hit) = built {
                    stamp_sql_clock_if(&mut s.pager, false);
                    check_watch_lease(&s.pager)?;
                    s.pager.observed.compiles += 1;
                    let stamp = schema_stamp(s);
                    let expire = s.expire;
                    return Ok(match hit {
                        PointPlan::Single {
                            fast,
                            name,
                            decl,
                            arity,
                        } => PreparedSql {
                            arity,
                            page_access: false,
                            writes: false,
                            uses_clock: false,
                            trusted_snapshot: false,
                            stamp,
                            expire,
                            body: PreparedBody::Single(fast),
                            source: String::new(),
                            single_name: CompactString::from(name),
                            single_decl: CompactString::from(decl),
                            columns: Vec::new(),
                            fragments: Vec::new(),
                            fast: None,
                            hash_key: s.hash_key,
                            range_sum: FastRangeSum {
                                table: 0,
                                lo_lit: i64::MIN,
                                hi_lit: i64::MAX,
                                root: 0,
                                lo_slot: 0,
                                hi_slot: 0,
                                slot: RANGE_ROWID,
                                need: 0,
                                flags: 0,
                            },
                        },
                        PointPlan::Point { point, cols, arity } => PreparedSql {
                            arity,
                            page_access: false,
                            writes: false,
                            uses_clock: false,
                            trusted_snapshot: false,
                            stamp,
                            expire,
                            body: PreparedBody::Point(point),
                            source: String::new(),
                            single_name: CompactString::default(),
                            single_decl: CompactString::default(),
                            columns: cols,
                            fragments: Vec::new(),
                            fast: None,
                            hash_key: s.hash_key,
                            range_sum: FastRangeSum {
                                table: 0,
                                lo_lit: i64::MIN,
                                hi_lit: i64::MAX,
                                root: 0,
                                lo_slot: 0,
                                hi_slot: 0,
                                slot: RANGE_ROWID,
                                need: 0,
                                flags: 0,
                            },
                        },
                    });
                }
            }
        }
        let read_stmt = is_read(text.as_bytes(), first);
        // Only a read parses the scanned tokens; other statements lex their own pieces.
        let mut scanned = TokenSink::new(text.as_bytes(), read_stmt);
        let extent = scan_extent(text.as_bytes(), first, &mut scanned)?;
        if extent.end < text.len() as u64 && lex_at(text.as_bytes(), extent.end + 1).kind != TK_END
        {
            return Err(Error::Usage);
        }
        if first.off >= extent.end {
            return Err(Error::Usage);
        }
        let raw = text.as_bytes();
        let sql = &raw[..extent.end as usize];
        let TokenSink {
            keep: has_tokens,
            toks: tokens,
        } = scanned;
        let mut columns: Vec<ColSpec> = Vec::new();
        let mut fragments: Vec<ReadFragment> = Vec::new();
        if read_stmt {
            let params = if has_tokens {
                inline_slots_from_tokens_with_key(sql, &tokens, s.hash_key)?
            } else {
                inline_number_slots_with_key(sql, s.hash_key)?
            };
            let arity = params.count;
            fresh_catalog(s)?;
            let Some(held) = s.catalog.clone() else {
                return Err(Error::Corrupt);
            };
            let cat = &*held;
            let slots = SlotSource {
                uses: params.view(),
                base: Some(0),
            };
            let mut q = empty_query();
            if has_tokens {
                read_syntax_into(sql, tokens, &[], Some(slots), SyntaxUse::Direct, &mut q)?;
            } else {
                read_syntax_into(
                    sql,
                    tokenize(sql)?,
                    &[],
                    Some(slots),
                    SyntaxUse::Direct,
                    &mut q,
                )?;
            }
            let mut uses_clock = query_uses_clock(&q);
            let mut range_sum = FastRangeSum {
                table: 0,
                lo_lit: i64::MIN,
                hi_lit: i64::MAX,
                root: 0,
                lo_slot: 0,
                hi_slot: 0,
                slot: RANGE_ROWID,
                need: 0,
                flags: 0,
            };
            let body = if !may_pull_plan(&q) {
                if s.pager.fast_paths && may_join_plan(&q, &cat.schema) {
                    let CompiledJoin {
                        columns: described,
                        plan,
                    } = compile_join_read(&s.pager, &cat.schema, q)?;
                    columns = described;
                    match plan {
                        Some(jp) => PreparedBody::Join(vec![jp]),
                        None => select_program_body(
                            cat.epoch,
                            arity,
                            parse_read(sql, &[], Some(slots))?,
                        ),
                    }
                } else {
                    if s.pager.fast_paths
                        && matches!(form, ReadForm::Compact)
                        && q.agg_args.len() == 1
                        && q.cols.len() == 1
                        && q.sources.len() == 1
                    {
                        let mut bq = q.clone();
                        columns = describe_bound_read(
                            &mut s.pager,
                            &cat.schema,
                            &mut bq,
                            slots.uses,
                            true,
                            &mut fragments,
                        )?;
                        if fragments.is_empty() {
                            range_sum = range_sum_projection(&bq, &cat.schema);
                        }
                    } else {
                        columns = describe_read_with(
                            &mut s.pager,
                            &cat.schema,
                            &q,
                            slots.uses,
                            true,
                            &mut fragments,
                        )?;
                    }
                    if !uses_clock {
                        uses_clock = fragments_use_clock(&fragments);
                    }
                    select_program_body(cat.epoch, arity, q)
                }
            } else {
                let CompiledRead {
                    columns: described,
                    plan,
                } = compile_read(
                    &mut s.pager,
                    &cat.schema,
                    &mut q,
                    slots.uses,
                    &mut fragments,
                )?;
                if !uses_clock {
                    uses_clock = fragments_use_clock(&fragments);
                }
                columns = described;
                match plan {
                    Some(bound) => {
                        let BoundPlan { head, storage } = bound;
                        if s.pager.fast_paths
                            && matches!(form, ReadForm::Compact)
                            && let Some(fast) =
                                single_projection(&q, head.narrow, &head.source, &cat.schema)
                        {
                            uses_clock = false;
                            PreparedBody::Single(fast)
                        } else if s.pager.fast_paths
                            && matches!(form, ReadForm::Compact)
                            && let Some(point) =
                                point_projection(&q, head.narrow, &head.source, &cat.schema)
                        {
                            uses_clock = false;
                            PreparedBody::Point(Box::new(point))
                        } else {
                            let range = if s.pager.fast_paths {
                                range_projection(&q, &head.source, &cat.schema)
                            } else {
                                FastRange {
                                    table: 0,
                                    root: 0,
                                    count: 0,
                                    need: 0,
                                    fields: [RangeField {
                                        slot: RANGE_ROWID,
                                        affinity: Affinity::Integer,
                                    }; 32],
                                }
                            };
                            strip_plan_query(&mut q);
                            PreparedBody::Select(Box::new(SelectPlan {
                                query: q,
                                narrow: head.narrow,
                                source: head.source,
                                storage,
                                access: head.access,
                                range,
                            }))
                        }
                    }
                    None => {
                        select_program_body(cat.epoch, arity, parse_read(sql, &[], Some(slots))?)
                    }
                }
            };
            // The compact projection exposes a name and decltype, not a full schema column.
            let (single_name, single_decl) = if matches!(body, PreparedBody::Single(_)) {
                if columns.len() != 1 {
                    return Err(Error::Corrupt);
                }
                let Ok(c) = columns.pop().ok_or(NotFound) else {
                    return Err(Error::Corrupt);
                };
                let ColSpec { name, decl, .. } = c;
                columns = Vec::new();
                (name, decl)
            } else {
                Default::default()
            };
            s.pager.observed.compiles += 1;
            return Ok(PreparedSql {
                arity,
                page_access: false,
                writes: false,
                uses_clock,
                trusted_snapshot: false,
                stamp: schema_stamp(s),
                expire: s.expire,
                body,
                source: String::new(),
                single_name,
                single_decl,
                columns,
                fragments,
                fast: None,
                range_sum,
                hash_key: s.hash_key,
            });
        }
        let params = number_slots_with_key(sql, s.hash_key)?;
        fresh_catalog(s)?;
        if tok_is(sql, first, "ALTER") {
            require_writer(s)?;
            prepare_names(s, &text[..extent.end as usize])?;
        }
        let Some(held) = s.catalog.clone() else {
            return Err(Error::Corrupt);
        };
        let cat = &*held;
        let page_access: bool;
        let mut writes = false;
        let uses_clock: bool;
        let mut trusted_snapshot = false;
        let mut fast: Option<FastDml> = None;
        let body = if is_dml(sql, first) {
            require_writer(s)?;
            page_access = true;
            writes = true;
            prepare_target(&mut s.pager, cat, sql, &mut s.rules.cache)?;
            let prog = prepare_change(
                &mut s.pager,
                cat,
                sql,
                first,
                insert_tail(extent, 0),
                &params,
                &s.rules.cache.views,
                &mut columns,
                &mut fragments,
            )?;
            if s.rules.foreign_keys {
                validate_references(cat, &prog, b"")?;
            }
            prepare_triggers(&mut s.pager, cat, &mut s.rules, &prog)?;
            uses_clock = program_uses_clock(cat, &prog, &fragments);
            if s.pager.fast_paths {
                fast = fast_dml_plan(cat, &prog, &s.rules.cache.units);
            }
            PreparedBody::Data(Box::new(prog))
        } else if tok_is(sql, first, "CREATE")
            || tok_is(sql, first, "DROP")
            || tok_is(sql, first, "ALTER")
        {
            require_writer(s)?;
            if params.count != 0 {
                return Err(Error::Usage);
            }
            page_access = true;
            writes = true;
            uses_clock = true;
            // The schema plan owns its replacement SQL, not a slice of text.
            let text_ddl = text[..extent.end as usize].to_string();
            let edit = match schema_edit(cat, s.layout, &text_ddl) {
                Ok(v) => v,
                Err(e) => {
                    if matches!(e, Error::Constraint) {
                        s.pager.err_ext = EXT_CONSTRAINT_UNIQUE;
                    }
                    return Err(e);
                }
            };
            if let SchemaEdit::Delta(delta) = &edit
                && let Some(rule) = &delta.alter
            {
                if rule.reference_default && s.rules.foreign_keys {
                    let message = "sqlite_fail('Cannot add a REFERENCES column with non-NULL default value', 1)";
                    columns.push(result_column(
                        CompactString::from(message),
                        Affinity::None,
                        Collation::Binary,
                        0,
                    ));
                } else if rule.non_constant_default
                    && !alter_table_empty(&mut s.pager, cat, rule.table)?
                {
                    let message = "sqlite_fail('Cannot add a column with non-constant default', 1)";
                    columns.push(result_column(
                        CompactString::from(message),
                        Affinity::None,
                        Collation::Binary,
                        0,
                    ));
                } else if rule.stored_added && !alter_table_empty(&mut s.pager, cat, rule.table)? {
                    let message = "sqlite_fail('cannot add a STORED column', 1)";
                    columns.push(result_column(
                        CompactString::from(message),
                        Affinity::None,
                        Collation::Binary,
                        0,
                    ));
                } else if let Some(label) = &rule.label {
                    columns.push(result_column(
                        CompactString::from(label),
                        Affinity::None,
                        Collation::Binary,
                        0,
                    ));
                }
            }
            PreparedBody::Schema(Box::new(edit))
        } else {
            let op = parse_control(sql)?;
            if params.count != 0 {
                return Err(Error::Usage);
            }
            page_access = ss_reads_pages(&op, sql, first);
            uses_clock = matches!(
                op,
                Control::Reindex(_)
                    | Control::Schema(_)
                    | Control::Vacuum
                    | Control::Commit
                    | Control::Release(_)
                    | Control::Pragma(
                        PragmaOp::ForeignKeyCheck
                            | PragmaOp::ForeignKeyCheckTable(_)
                            | PragmaOp::IntegrityCheck
                    )
            );
            if let Control::Pragma(request) = &op {
                if matches!(
                    request,
                    PragmaOp::ForeignKeyCheck
                        | PragmaOp::ForeignKeyCheckTable(_)
                        | PragmaOp::ForeignKeyList(_)
                ) {
                    prepare_foreign_report(s, request)?;
                } else if matches!(request, PragmaOp::TrustedSchema) {
                    trusted_snapshot = s.trusted_schema;
                }
                columns = pragma_columns(request);
            }
            PreparedBody::Command(op)
        };
        s.pager.observed.compiles += 1;
        Ok(PreparedSql {
            arity: params.count,
            page_access,
            writes,
            uses_clock,
            trusted_snapshot,
            stamp: schema_stamp(s),
            expire: s.expire,
            body,
            source: String::new(),
            single_name: CompactString::default(),
            single_decl: CompactString::default(),
            columns,
            fragments,
            fast,
            hash_key: s.hash_key,
            range_sum: FastRangeSum {
                table: 0,
                lo_lit: i64::MIN,
                hi_lit: i64::MAX,
                root: 0,
                lo_slot: 0,
                hi_slot: 0,
                slot: RANGE_ROWID,
                need: 0,
                flags: 0,
            },
        })
    })();
    s.pager.real_clock = saved_real_clock;
    result
}

#[inline]
pub fn prepare_check_lease(db: &Database, will_refresh: bool) -> Result<(), Error> {
    if will_refresh
        && !in_transaction(&db.session.pager)
        && rollback_deferred_lease_check(&db.session.pager)
    {
        if matches!(db.session.pager.phase, Phase::Poisoned)
            || db.session.pager.files.main.is_none()
        {
            return Err(Error::Io);
        }
        return Ok(());
    }
    db_check_lease(db)
}

#[inline]
pub fn prepare_unpinned_writer(db: &Database, active: bool) -> bool {
    let p = &db.session.pager;
    if !active || db.active_writer == 0 || db.active_readers != 0 || in_transaction(p) {
        return false;
    }
    if p.read_lock_held || p.tx_write_lock {
        return false;
    }
    if is_rollback_dynamic(p) && p.files.main.is_some() {
        return matches!(p.main_lock, MainLock::None);
    }
    (matches!(p.lease.access, Access::Reader) || matches!(p.lease.access, Access::SharedWriter))
        && matches!(p.lease.guard, Guard::Live(_))
}

/// What `prepare_enter` saw before compiling, so `prepare_leave` can restore the
/// connection SQL state and release the locks the prepare took.
#[derive(Debug)]
pub struct PrepareEntry {
    pub active: bool,
    pub unpinned_writer: bool,
    pub will_refresh: bool,
    pub saved_sql: SqlState,
    pub saved_live: Option<SqlState>,
}

#[inline]
pub fn prepare_enter(db: &mut Database) -> Result<PrepareEntry, Error> {
    clear_pager_err(&mut db.session.pager);
    if db_synthetic_busy(db) {
        db.session.pager.err_primary = ABI_BUSY;
        return Err(Error::Busy);
    }
    let active = db.active_readers != 0 || db.active_writer != 0;
    let saved_sql = db.session.pager.sql;
    let saved_live = db.session.pager.live_sql;
    if active {
        if matches!(db.session.pager.phase, Phase::Poisoned) {
            return Err(Error::Io);
        }
        if !catalog_current(&db.session) {
            db.session.pager.err_primary = ABI_BUSY;
            return Err(Error::Busy);
        }
    }
    let unpinned_writer = prepare_unpinned_writer(db, active);
    let will_refresh = !active || unpinned_writer;
    prepare_check_lease(db, will_refresh)?;
    Ok(PrepareEntry {
        active,
        unpinned_writer,
        will_refresh,
        saved_sql,
        saved_live,
    })
}

#[inline]
pub fn prepare_leave(db: &mut Database, entry: &PrepareEntry) {
    if entry.active {
        db.session.pager.sql = entry.saved_sql;
        db.session.pager.live_sql = entry.saved_live;
    }
    if entry.will_refresh
        && (matches!(db.session.pager.phase, Phase::Poisoned) || !in_transaction(&db.session.pager))
    {
        if entry.unpinned_writer && db.active_readers == 0 {
            release_tx_locks(&mut db.session.pager);
        } else {
            release_session_locks(&mut db.session);
        }
    }
}

/// Refreshes the session when `prepare_enter` asked for it; while another
/// statement is active, ALTER and PRAGMA fail Busy against the pinned catalog.
#[inline]
pub fn prepare_refresh(db: &mut Database, entry: &PrepareEntry, sql: &str) -> Result<(), Error> {
    if entry.will_refresh {
        ensure_fresh_session_in(&mut db.session, &db.shm)?;
        if db.session.pager.files.shm.is_some() && db.shm.is_empty() && db.shm_tried.is_none() {
            sync_shm_map(db);
        }
    }
    if entry.active {
        let first = lex_at(sql.as_bytes(), 0);
        if tok_is(sql.as_bytes(), first, "ALTER") || tok_is(sql.as_bytes(), first, "PRAGMA") {
            db.session.pager.err_primary = ABI_BUSY;
            return Err(Error::Busy);
        }
    };
    Ok(())
}

#[inline]
pub fn prepare_owned_with(
    db: &mut Database,
    sql: String,
    checked: bool,
) -> Result<Statement, Error> {
    let result: Result<_, Error> = (|| {
        let entry = prepare_enter(db)?;
        let result: Result<_, Error> = (|| {
            prepare_refresh(db, &entry, &sql)?;
            let mut plan = if checked {
                prepare_sql_checked(&mut db.session, &sql, ReadForm::Compact)?
            } else {
                prepare_sql(&mut db.session, &sql, ReadForm::Compact)?
            };
            plan.source = sql;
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
            apply_prepared_trusted_schema(&mut db.session, &st.plan);
            Ok(st)
        })();
        prepare_leave(db, &entry);
        result
    })();
    if result.is_err() {
        signal_poison(db);
    }
    result
}

pub fn is_trusted_schema_plan(plan: &PreparedSql) -> bool {
    matches!(
        plan.body,
        PreparedBody::Command(Control::Pragma(PragmaOp::TrustedSchema))
    ) || matches!(
        plan.body,
        PreparedBody::Command(Control::Pragma(PragmaOp::SetTrustedSchema(_)))
    )
}

pub fn prepared_trusted_schema(plan: &PreparedSql) -> Option<bool> {
    if let PreparedBody::Command(Control::Pragma(PragmaOp::SetTrustedSchema(on))) = &plan.body {
        return Some(*on);
    }
    None
}

pub fn statement_trusted_schema(st: &Statement) -> Option<bool> {
    prepared_trusted_schema(&st.plan)
}

pub fn apply_prepared_trusted_schema(s: &mut Session, plan: &PreparedSql) {
    if let Some(on) = prepared_trusted_schema(plan) {
        s.trusted_schema = on;
    }
}

pub fn prepare_owned(db: &mut Database, sql: String) -> Result<Statement, Error> {
    prepare_owned_with(db, sql, false)
}

#[inline]
pub fn prepare_owned_checked(db: &mut Database, sql: String) -> Result<Statement, Error> {
    prepare_owned_with(db, sql, true)
}
