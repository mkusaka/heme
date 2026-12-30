pub mod control;
pub mod gate;
pub mod pragma;
pub mod pull;
pub mod schema_exec;
pub mod statement;
pub mod writer;
pub use control::*;
pub use gate::*;
pub use pragma::*;
pub use pull::*;
pub use schema_exec::*;
pub use statement::*;
pub use writer::*;

use crate::*;

// One script against one database: the writer lease, transaction controls,
// schema changes, the compiled-program cache and the statement scratch that
// every DML statement shares. Readers and writers run the same programs.
// ---- program shapes -----------------------------------------------------------
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Conflict {
    Abort,
    Ignore,
    Replace,
}

/// SQL can prescribe the extent of an undo as well as a row decision.
/// No clause is distinct from explicit ABORT: the former lets a trigger
/// supply its own policy. Only the statement owner can unwind a mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictPolicy {
    Abort,
    Fail,
    Rollback,
    Ignore,
    Replace,
}

pub fn conflict_policy(p: &mut Parser<'_>) -> Result<Option<ConflictPolicy>, Error> {
    if !p.consume("OR") {
        return Ok(None);
    }
    if p.consume("IGNORE") {
        return Ok(Some(ConflictPolicy::Ignore));
    }
    if p.consume("FAIL") {
        return Ok(Some(ConflictPolicy::Fail));
    }
    if p.consume("ROLLBACK") {
        return Ok(Some(ConflictPolicy::Rollback));
    }
    if p.consume("REPLACE") {
        return Ok(Some(ConflictPolicy::Replace));
    }
    p.expect("ABORT")?;
    Ok(Some(ConflictPolicy::Abort))
}

pub fn row_policy(mode: Option<ConflictPolicy>) -> Conflict {
    if mode == Some(ConflictPolicy::Replace) {
        return Conflict::Replace;
    }
    if mode == Some(ConflictPolicy::Ignore) {
        return Conflict::Ignore;
    }
    Conflict::Abort
}

pub fn statement_policy(mode: Option<ConflictPolicy>) -> bool {
    mode == Some(ConflictPolicy::Fail) || mode == Some(ConflictPolicy::Rollback)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Column(ColumnId),
    Rowid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoleKind {
    Int,
    Real,
    Text,
    Blob,
    Null,
    Parameter,
}

/// One rebindable value: a parameter slot or a literal of the SQL skeleton.
#[derive(Clone, Copy, Debug)]
pub struct Hole {
    pub param: ParamId,
    pub expr: ExprId,
    pub kind: HoleKind,
}

#[derive(Clone, Copy, Debug)]
pub enum IndexSet<'a> {
    All,
    Selected(&'a [TreeId]),
}

/// UPDATE or DELETE: query.cols are the SET expressions in target order,
/// query.filter the WHERE clause, both bound to the table. indexes is the
/// compiled set of secondaries an UPDATE can touch (empty for DELETE).
#[derive(Clone, Debug)]
pub struct Mutation {
    pub target: ChangeTarget,
    pub policy: Option<ConflictPolicy>,
    pub alias: Option<Str>,
    pub targets: Vec<Target>,
    pub query: Query,
    pub returning: Option<Query>,
    pub indexes: Vec<TreeId>,
    pub mentioned: Vec<Str>,
    pub deferred: bool,
    pub validated: bool,
    pub correlated: Vec<bool>,
}

#[derive(Debug)]
pub enum InsertSource {
    Defaults,
    Values,
    Select(Query),
}

#[derive(Debug)]
pub struct InsertProgram {
    pub target: ChangeTarget,
    pub policy: Option<ConflictPolicy>,
    pub targets: Vec<Target>,
    pub input: InsertSource,
    pub returning: Option<Query>,
    pub tuples: ValueList,
    pub upsert: Option<UpsertPlan>,
    pub suffix_bytes: u64,
}

#[derive(Debug)]
pub enum ProgramBody {
    Select(Query),
    Update(Mutation),
    Delete(Mutation),
    Insert(InsertProgram),
}

#[derive(Debug)]
pub struct Program {
    pub epoch: Epoch,
    pub key: Bytes,
    pub holes: Vec<Hole>,
    pub parameter_count: u32,
    pub body: ProgramBody,
}

#[derive(Debug)]
pub struct Programs {
    pub entries: Vec<Option<Program>>,
    pub hand: u32,
    pub retained: u64,
    pub probe: Bytes,
}

/// The all-zero `SipKey` behind every `Database.open*` that takes no key. For
/// untrusted data, use the `*_with_key` versions. Non-test code that still uses it:
/// - the 7 unkeyed `Database.open*` wrappers (`database.blood` x5, `memory.blood` x2);
/// - `open_session` (`session/schema_exec.blood`, via `open_script` for `execute_script`,
///   `execute_script_in`, and `execute_script_stdio`), which calls `writer_session`,
///   `write_session`, and `read_session` directly;
/// - `open_memory_v2` read-only branch (`ffi/ext.blood`), via `physical_catalog` and `session_of`;
/// - 21 unkeyed internal wrappers delegating to keyed `*_with_key` / `*_with` helpers
///   (5 used by the non-test entry points above; 16 currently test-only, including `write_table`);
/// - `ExecScratch.hash_key` and `exec_scratch()` (this file; all 5 `exec_scratch()` callers
///   overwrite `.hash_key` directly) and `opening_pager` (`storage/pager.blood`, overwritten
///   during session construction in `session_of_with_key`, not by `Pager.open` directly);
/// - `ddl_table_constraint` (`schema/ddl.blood`, immutable empty map for `ALTER`);
/// - `IntSet`/`Membership` initializers in `query/subquery.blood`,
///   `query/subquery/bind.blood`, `query/subquery/row_set.blood`, and `write/subquery.blood`
///   (re-stamped before indexing).
#[inline(always)]
pub fn default_hash_key() -> SipKey {
    SipKey::from_bytes([0; 16])
}

#[derive(Debug)]
pub struct ExecScratch {
    pub values: Vec<OwnedVal>,
    pub cursor: Option<Cursor>,
    pub decode: Decode,
    pub row: Bytes,
    pub result: Bytes,
    pub hash_key: SipKey,
}

/// A closed script aborts its whole pending transaction on error. An open
/// connection needs an undo level below the caller's savepoints instead.
#[derive(Clone, Copy, Debug)]
pub enum ErrorBoundary {
    Script,
    Statement,
}

#[derive(Debug)]
pub struct Session {
    pub rules: RuleState,
    pub semantics: Epoch,
    pub expire: Epoch,
    pub reading: Vec<PendingRead>,
    /// The hot reusable execution frame for bound plans, shared across
    /// sequential single-statement executions without reallocation. While
    /// `frame_owner != 0`, concurrent sibling statements use their own frame.
    pub frame: Vec<ReadCursor>,
    pub frame_owner: u64,
    pub active_readers: u32,
    pub active_writer: u64,
    pub draining: Vec<ResultDrain>,
    pub boundary: ErrorBoundary,
    pub layout: Epoch,
    /// Caller-vouched integrity mode (set only by `Database.open_writer_trusted`).
    /// Independent of `PRAGMA trusted_schema`: skips full-database admission
    /// walks and trusts secondary indexes to stay consistent with their tables.
    pub trusted: bool,
    /// Per-connection SipHash-1-3 key for internal custom hash tables (supplied explicitly by every `Session` constructor; a `Database.open*` that takes no key passes an all-zero one).
    pub hash_key: SipKey,
    pub pager: Pager,
    // Shared so that a statement can read it while it edits the session.
    pub catalog: Option<Arc<Catalog>>,
    pub settings: Settings,
    pub programs: Programs,
    pub facts: Evidence,
    pub tree: TreeWork,
    pub exec: ExecScratch,
    pub work: StatementWork,
    pub insert: InsertScratch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeginMode {
    Deferred,
    Immediate,
    Exclusive,
}

#[derive(Clone, Debug)]
pub enum Control {
    Begin(BeginMode),
    Commit,
    Rollback,
    Save(Str),
    Release(Str),
    RollbackTo(Str),
    Pragma(PragmaOp),
    Schema(Str),
    Vacuum,
    Reindex(Option<Str>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchProof {
    Primary,
    Complete(TreeId),
    Bounded(TreeId, u64),
}

#[derive(Debug)]
pub enum RowChange {
    Insert(WriteRow),
    Update(WriteRow, WriteRow),
    Delete(WriteRow),
}

#[derive(Debug)]
pub struct StatementWork {
    pub targets: Spool,
    pub changes: Sorter,
    pub conflicts: Vec<SavedKey>,
    pub affected: u64,
    pub key_buf: Encoded,
    pub val_buf: Encoded,
    pub view_rows: u64,
    pub nested_total: u64,
    pub last_rowid: i64,
    pub has_insert: bool,
    pub record_last: bool,
    pub fts: FtsPending,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Apply,
    Skip,
}

/// Eight reusable programs share one budget of keys, syntax and labels.
pub const SS_SLOTS: u64 = 8;

pub const SS_BUDGET: u64 = 262_144;

/// Only short statements are keyed; longer text compiles afresh.
pub const SS_KEY_TEXT: u64 = 4096;

pub const SS_KEY_TOKENS: u64 = 128;

/// Outsized one-off statement storage is dropped at reset.
pub const SS_KEEP_BYTES: u64 = 1_048_576;

pub const SS_SELECT: u8 = b'S';

pub const SS_POINT: u8 = b'P';

pub const SS_CHANGE: u8 = b'C';

pub const SS_OPERAND: u8 = b'O';

pub const SS_INSERT: u8 = b'I';

pub fn statement_work() -> StatementWork {
    StatementWork {
        targets: spool_new(),
        changes: sort_new(StreamKind::SecondaryChanges),
        conflicts: Vec::new(),
        affected: 0,
        key_buf: encoded_new(),
        val_buf: encoded_new(),
        nested_total: 0,
        last_rowid: 0,
        has_insert: false,
        record_last: true,
        view_rows: 0,
        fts: FtsPending {
            prior: FtsBatch {
                slot: 0,
                setup: None,
                avg: FtsAvg {
                    n_row: 0,
                    sums: Vec::new(),
                },
                terms: FtsTerms {
                    ids: SecureMap::with_key(default_hash_key()),
                    posts: Vec::new(),
                    positions: Bytes::new(),
                    delete: false,
                },
                bytes: 0,
            },
            mark: None,
            saved: None,
            batch: FtsBatchPhase::Off,
        },
    }
}

pub fn exec_scratch() -> ExecScratch {
    ExecScratch {
        values: Vec::new(),
        cursor: None,
        decode: decode_new(),
        row: Bytes::new(),
        result: Bytes::new(),
        hash_key: default_hash_key(),
    }
}

pub fn programs_new() -> Programs {
    Programs {
        entries: Vec::new(),
        hand: 0,
        retained: 0,
        probe: Bytes::new(),
    }
}

/// Clear every statement-local length, head, count and range and rewind the
/// spool top. Capacity and the unlinked spool file stay with the workspace.
pub fn reset_work(w: &mut Workspace, work: &mut StatementWork) {
    reset_work_to(w, work, 0);
}

pub fn reset_work_to(w: &mut Workspace, work: &mut StatementWork, floor: u64) {
    if work.targets.memory.capacity() as u64 > SS_KEEP_BYTES {
        work.targets.memory = Bytes::new();
    }
    work.targets.memory.clear();
    work.targets.span = None;
    work.targets.pos = 0;
    if work.changes.data.capacity() as u64 > SS_KEEP_BYTES {
        work.changes.data = Bytes::new();
    }
    work.changes.data.clear();
    work.changes.items.clear();
    work.changes.input = bk_stream();
    work.changes.output = bk_stream();
    work.changes.heads.clear();
    work.changes.position = 0;
    work.conflicts.clear();
    work.affected = 0;
    work.view_rows = 0;
    work.nested_total = 0;
    work.last_rowid = 0;
    work.has_insert = false;
    work.record_last = true;
    ss_clear_encoded(&mut work.key_buf);
    ss_clear_encoded(&mut work.val_buf);
    rewind_spool(w, floor);
}

pub fn ss_clear_encoded(e: &mut Encoded) {
    if e.bytes.capacity() as u64 > SS_KEEP_BYTES {
        e.bytes = Bytes::new();
    }
    e.bytes.clear();
    e.offsets.clear();
    e.ops.clear();
}

// ---- statement text -----------------------------------------------------------
pub fn end_statement(p: &Parser<'_>) -> Result<(), Error> {
    if p.peek().kind != TK_END {
        return Err(Error::Sql(p.peek().off));
    };
    Ok(())
}

pub fn main_name(p: &mut Parser<'_>) -> Result<Str, Error> {
    let name = p.ident()?;
    if !p.punct(b'.') {
        return Ok(name);
    }
    if !name_eq(&name, "main") {
        return Err(Error::Unsupported);
    }
    p.pos += 1;
    p.ident()
}

pub fn is_read(b: &[u8], t: Token) -> bool {
    tok_is(b, t, "SELECT") || tok_is(b, t, "WITH") || tok_is(b, t, "VALUES")
}

pub fn is_dml(b: &[u8], t: Token) -> bool {
    tok_is(b, t, "INSERT")
        || tok_is(b, t, "REPLACE")
        || tok_is(b, t, "UPDATE")
        || tok_is(b, t, "DELETE")
}

/// Preserve statement-relative coordinates in cached compilers. The scanner
/// never tokenizes a whole streamed VALUES list just to split its tail.
#[derive(Clone, Copy, Debug)]
pub struct SqlExtent {
    pub end: u64,
    pub returning: Option<u64>,
    pub main_verb: Token,
    pub conflict: Option<u64>,
}

#[derive(Clone, Copy, Debug)]
pub struct InsertTail {
    pub values_end: u64,
    pub returning: u64,
}

pub fn insert_tail(extent: SqlExtent, base: u64) -> InsertTail {
    let ret = extent.returning.unwrap_or(extent.end);
    InsertTail {
        values_end: extent.conflict.unwrap_or(ret) - base,
        returning: ret - base,
    }
}

pub fn sql_extent(sql: &[u8], start: u64) -> Result<SqlExtent, Error> {
    let mut skip = TokenSink {
        keep: false,
        toks: Vec::new(),
    };
    scan_extent(sql, lex_at(sql, start), &mut skip)
}

/// Lex once from `main` to the statement's `;` or EOF, handing each token
/// of the statement to `out`.
pub fn scan_extent(sql: &[u8], main: Token, out: &mut TokenSink) -> Result<SqlExtent, Error> {
    if tok_is(sql, main, "CREATE") {
        let next = lex_at(sql, tok_after(main));
        if tok_is(sql, next, "TRIGGER") {
            out.push(main);
            let end = trigger_end(sql, next, out)?;
            return Ok(SqlExtent {
                end,
                returning: None,
                main_verb: main,
                conflict: None,
            });
        }
    }
    let mut t = main;
    let mut ret: Option<u64> = None;
    let mut conflict: Option<u64> = None;
    let mut depth = 0u64;
    loop {
        if t.kind == TK_BAD {
            return Err(Error::Sql(t.off));
        }
        if t.kind == TK_END || tok_punct(sql, t, b';') {
            return Ok(SqlExtent {
                end: t.off,
                returning: ret,
                main_verb: main,
                conflict,
            });
        }
        out.push(t);
        if tok_punct(sql, t, b'(') {
            depth += 1;
        }
        if tok_punct(sql, t, b')') && depth > 0 {
            depth -= 1;
        }
        if depth == 0 && t.kind == TK_IDENT && ret.is_none() {
            if tok_is(sql, t, "RETURNING") {
                ret = Some(t.off);
            } else if conflict.is_none() && tok_is(sql, t, "ON") {
                let word = lex_at(sql, tok_after(t));
                if tok_is(sql, word, "CONFLICT") {
                    let next = lex_at(sql, tok_after(word));
                    if tok_punct(sql, next, b'(') || tok_is(sql, next, "DO") {
                        conflict = Some(t.off);
                    }
                }
            }
        }
        t = lex_at(sql, tok_after(t));
    }
}

#[inline]
pub fn next_sql(b: &[u8], start: u64) -> Result<(u64, u64), Error> {
    next_sql_inner(b, start)
}

pub fn next_sql_inner(b: &[u8], start: u64) -> Result<(u64, u64), Error> {
    let extent = sql_extent(b, start)?;
    Ok((extent.end, extent.returning.unwrap_or(extent.end)))
}

pub fn target_column(t: &Table, name: &str) -> Result<Target, Error> {
    if let Some(i) = t.col_index(name) {
        if t.rowid_alias == Some(i as u32) {
            return Ok(Target::Rowid);
        }
        return Ok(Target::Column(ColumnId { raw: i as u32 }));
    }
    if !t.without_rowid
        && (name_eq(name, "rowid") || name_eq(name, "_rowid_") || name_eq(name, "oid"))
    {
        return Ok(Target::Rowid);
    }
    Err(Error::NotFound)
}

/// The executor's view of a stored table; the root is irrelevant to binding.
pub fn writable_ref(t: &Table) -> TableRef<'_> {
    TableRef {
        cols: &t.cols,
        without_rowid: t.without_rowid,
        rowid_alias: t.rowid_alias,
        root: 2,
        generated: Some(&t.generated),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteScope {
    MainTable,
    NoMain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteSubqueries {
    Reject,
    Resolved,
}

/// Bind a mutation query's expression arena against one target `t`.
/// `MainTable` enables `main.`-qualified references (`is_main_table: true`);
/// `NoMain` leaves `is_main_table: false` (used by `RETURNING` and by
/// distinctly aliased view `UPDATE` statements).
pub fn bind_write_with(
    q: &mut Query,
    t: &Table,
    alias: &Option<Str>,
    scope: WriteScope,
    subs: WriteSubqueries,
) -> Result<(), Error> {
    if !q.agg_args.is_empty()
        || has_win_syntax(q)
        || (matches!(subs, WriteSubqueries::Reject) && !q.subqueries.is_empty())
    {
        return Err(Error::Unsupported);
    }
    q.sources.push(Source {
        name: t.name.to_text(),
        alias: alias.clone(),
        sql: Str::new(),
        is_main_table: matches!(scope, WriteScope::MainTable),
        join: JoinKind::First,
        on: None,
        using_cols: Vec::new(),
        tvf_kind: TvfKind::None,
        tvf_args: Vec::new(),
        tvf_lateral: false,
        tvf_need_json: false,
        tvf_need_root: false,
        base: None,
        uses: Vec::new(),
        values: Vec::new(),
        hint: IndexHint::Auto,
        in_main: false,
        is_base_table: false,
        after_with: false,
        cross: false,
    });
    bind_query(q, writable_ref(t))
}

/// Bind a statement-local expression arena against one `main` mutation target.
pub fn bind_write(q: &mut Query, t: &Table, alias: &Option<Str>) -> Result<(), Error> {
    bind_write_with(q, t, alias, WriteScope::MainTable, WriteSubqueries::Reject)
}

/// Bind a mutation query after its subqueries have been resolved to literals.
pub fn bind_write_resolved(q: &mut Query, t: &Table, alias: &Option<Str>) -> Result<(), Error> {
    bind_write_with(
        q,
        t,
        alias,
        WriteScope::MainTable,
        WriteSubqueries::Resolved,
    )
}

pub fn returning_query(p: &mut Parser<'_>, t: &Table) -> Result<Option<Query>, Error> {
    if !p.consume("RETURNING") {
        end_statement(p)?;
        return Ok(None);
    }
    let mut q = empty_query();
    parse_projection(p, &mut q)?;
    bind_write_with(
        &mut q,
        t,
        &None,
        WriteScope::NoMain,
        WriteSubqueries::Reject,
    )?;
    end_statement(p)?;
    Ok(Some(q))
}

// ---- compile ------------------------------------------------------------------
/// The single-occurrence integer parameter of a one-table rowid point query.
pub fn ss_point_hole(sql: &str, params: &[OwnedVal], q: &Query) -> Option<ExprId> {
    if params.len() != 1
        || !matches!(params[0], OwnedVal::Int(_))
        || sql.len() as u64 > SS_KEY_TEXT
        || !point_filter(q)
    {
        return None;
    }
    q.parameter
}

/// The checked shape of an UPDATE/DELETE whose last token is the integer
/// operand of its bound filter comparison: that literal becomes a hole.
pub fn ss_operand(p: &Parser<'_>, q: &Query) -> Option<u64> {
    let n = p.toks.len() as u64;
    if p.pos != n || n < 3 || n > SS_KEY_TOKENS || p.b.len() as u64 > SS_KEY_TEXT {
        return None;
    }
    // Binding can copy defaults or a rowid alias longer than the SQL.
    if q.defaults.len() as u64 > SS_KEY_TOKENS || q.lits.len() as u64 > SS_KEY_TEXT {
        return None;
    }
    let Some(e) = q.filter else {
        return None;
    };
    let ExprKind::CmpCol(cmp) = q.exprs[e.raw as usize].kind else {
        return None;
    };
    if !matches!(cmp.lit, Val::Int(_)) || p.toks[(n - 1) as usize].kind != TK_NUM {
        return None;
    }
    let at = if tok_punct(p.b, p.toks[(n - 2) as usize], b'-') {
        n - 2
    } else {
        n - 1
    };
    if punct_op(p.b, p.toks[(at - 1) as usize]) != cmp.op {
        return None;
    }
    Some(tok_after(p.toks[(at - 1) as usize]))
}

pub fn ss_key(kind: u8, text: &[u8]) -> Bytes {
    let mut key = Bytes::with_capacity(text.len() + 1);
    key.push_byte(kind);
    key.push_bytes(text);
    key
}

pub fn ss_table(cat: &Catalog, name: &str) -> Result<u64, Error> {
    let Some(ti) = cat.schema.table_index(name) else {
        return Err(Error::NotFound);
    };
    if ti >= cat.tables.len() as u64 {
        return Err(Error::Corrupt);
    }
    Ok(ti)
}

/// Slot skipping: every secondary whose physical slots (including its
/// locator suffix) or partial predicate read a target column, a generated
/// column, the rowid or a changed PK term.
pub fn dependent_indexes(cat: &Catalog, ti: u64, targets: &[Target]) -> Result<Vec<TreeId>, Error> {
    let mut out: Vec<TreeId> = Vec::new();
    let t = &cat.schema.tables[ti as usize];
    let rules = &cat.tables[ti as usize];
    let mut changed = vec![false; t.cols.len()];
    let mut rowid_changed = false;
    for &target in targets.iter() {
        match target {
            Target::Column(x) => {
                if (x.raw as u64) < changed.len() as u64 {
                    changed[x.raw as usize] = true;
                }
            }
            Target::Rowid => {
                rowid_changed = true;
                if let Some(a) = t.rowid_alias {
                    changed[a as u64 as usize] = true;
                }
            }
        }
    }
    // UPDATE recomputes every generated column via compute_generated_row, so
    // any generated column's value or storage class may change even when none
    // of its referenced inputs are targeted.
    for g in t.generated.iter() {
        if (g.col as u64) < changed.len() as u64 {
            changed[g.col as u64 as usize] = true;
        }
    }
    for &tree in rules.secondaries.iter() {
        if tree.raw as u64 >= cat.trees.len() as u64 {
            return Err(Error::Corrupt);
        }
        let spec = &cat.trees[tree.raw as usize];
        let mut hit = false;
        for &slot in spec.slots.iter() {
            match slot {
                Field::Rowid => {
                    if rowid_changed {
                        hit = true;
                    }
                }
                Field::NullAlias => {
                    if rowid_changed {
                        hit = true;
                    }
                }
                Field::Column(c) => {
                    if changed[c.raw as u64 as usize] {
                        hit = true;
                    }
                }
            }
        }
        if !hit && let Some(pq) = &spec.partial {
            for c in 0..t.cols.len() as u64 {
                if changed[c as usize] && query_reads_col(pq, c as u32) {
                    hit = true;
                    break;
                }
            }
        }
        // A WITHOUT ROWID locator is the primary key: moving it moves every entry.
        if !hit && t.without_rowid {
            for &target in targets.iter() {
                if let Target::Column(x) = target
                    && (x.raw as u64) < t.cols.len() as u64
                    && t.cols[x.raw as usize].pk
                {
                    hit = true;
                }
            }
        }
        if hit {
            out.push(tree);
        }
    }
    Ok(out)
}

/// Return one expression per SET target. A row subquery fills its literal
/// slots together when the deferred mutation resolves the child query.
pub fn parse_assign_rhs(
    p: &mut Parser<'_>,
    q: &mut Query,
    count: usize,
) -> Result<Vec<ExprId>, Error> {
    if count == 1 {
        return Ok(vec![parse_expr(p, q, 0)?]);
    }
    let at = p.peek().off;
    if p.punct(b'(') {
        let info = paren_subquery_info(p.b, &p.toks, p.pos);
        if info.multi != SUB_NONE {
            let raw = parse_raw_sub(p, info.extra)?;
            let first = q.args.len() as u32;
            let mut out = Vec::with_capacity(count);
            for _ in 0..count {
                let slot = push_node(q, ExprKind::Lit(Val::Null));
                q.args.push(slot);
                out.push(slot);
            }
            let spec = RowSubSpec {
                first,
                count: count as u32,
                op: ROW_OP_ASSIGN,
                negated: false,
                swapped: false,
                pair: 0,
                arms: 0,
            };
            push_row_sub(q, raw, out[0], spec);
            return Ok(out);
        }
    }
    let elems = parse_row_tuple(p, q)?;
    if elems.len() != count {
        return Err(Error::Sql(at));
    }
    Ok(elems)
}

pub fn assignments(
    p: &mut Parser<'_>,
    table: &Table,
    q: &mut Query,
    targets: &mut Vec<Target>,
    mentioned: &mut Vec<Str>,
) -> Result<(), Error> {
    p.expect("SET")?;
    loop {
        let cols = if p.punct(b'(') {
            ident_list(p)?
        } else {
            let column = p.ident()?;
            if p.punct(b'.') {
                return Err(Error::Sql(p.peek().off));
            }
            vec![column]
        };
        let mut lhs = Vec::with_capacity(cols.len());
        for column in cols {
            let target = target_column(table, &column)?;
            if let Target::Column(c) = target
                && table.cols[c.raw as usize].generated
            {
                return Err(Error::Sql(0));
            }
            mentioned.push(column);
            lhs.push(target);
        }
        p.expect_punct(b'=')?;
        let exprs = parse_assign_rhs(p, q, lhs.len())?;
        // Only the rightmost assignment to a target is evaluated,
        // including different spellings of the same rowid alias.
        for (target, expr) in lhs.into_iter().zip(exprs) {
            if let Some(slot) = targets.iter().position(|&other| other == target) {
                q.cols[slot].expr = expr;
            } else {
                targets.push(target);
                q.cols.push(ProjCol {
                    expr,
                    alias: None,
                    is_star: false,
                    label: Str::new(),
                });
            }
        }
        if !p.punct(b',') {
            break;
        }
        p.pos += 1;
    }
    Ok(())
}

pub fn compile_change(
    sql: &[u8],
    cat: &Catalog,
    update: bool,
    slots: Option<SlotSource<'_>>,
    views: &[ViewSource],
) -> Result<Program, Error> {
    let mut p = Parser {
        b: sql,
        toks: tokenize(sql)?,
        params: &[],
        pos: 0,
        slots,
        depth: 0,
        parameter_uses: 0,
        syntax: SyntaxUse::Direct,
        seen_with: false,
    };
    if update {
        p.expect("UPDATE")?;
    } else {
        p.expect("DELETE")?;
        p.expect("FROM")?;
    }
    let policy = if update {
        conflict_policy(&mut p)?
    } else {
        None
    };
    let name = main_name(&mut p)?;
    let dest = resolve_target(cat, &name)?;
    if let ChangeTarget::Virtual(vid) = dest
        && update
    {
        fts_require_updatable(cat, vid)?;
    }
    let alias = if update && p.consume("AS") {
        let tok = p.peek();
        if ddl_word_in(p.b, tok, &DDL_NAME_WORDS) {
            return Err(Error::Sql(tok.off));
        }
        Some(p.ident()?)
    } else {
        None
    };
    let table = target_meta(cat, views, dest)?;
    let mut q = empty_query();
    let mut targets: Vec<Target> = Vec::new();
    let mut mentioned: Vec<Str> = Vec::new();
    if update {
        assignments(&mut p, table, &mut q, &mut targets, &mut mentioned)?;
    }
    q.projected = q.exprs.len() as u64;
    if p.consume("WHERE") {
        q.filter = Some(parse_expr(&mut p, &mut q, 0)?);
    }
    let deferred = !q.subqueries.is_empty()
        && (matches!(dest, ChangeTarget::Table(_)) || matches!(dest, ChangeTarget::Virtual(_)));
    // Keep distinctly aliased view UPDATEs at `is_main_table: false` until
    // materialized-view WHERE resolution and pre-binding operand folding land.
    let scope = if matches!(dest, ChangeTarget::View(_))
        && let Some(a) = &alias
        && !name_eq(a, &table.name)
    {
        WriteScope::NoMain
    } else {
        WriteScope::MainTable
    };
    if !deferred {
        bind_write_with(&mut q, table, &alias, scope, WriteSubqueries::Reject)?;
    }
    let operand = if !deferred && slots.is_none() && matches!(dest, ChangeTarget::Table(_)) {
        ss_operand(&p, &q)
    } else {
        None
    };
    let returning = returning_query(&mut p, table)?;
    if matches!(dest, ChangeTarget::Virtual(_)) && returning.is_some() {
        return Err(Error::Unsupported);
    }
    let indexes = if update && let ChangeTarget::Table(ti) = dest {
        dependent_indexes(cat, ti.raw as u64, &targets)?
    } else {
        Vec::new()
    };
    let mut holes: Vec<Hole> = Vec::new();
    let b = sql;
    let key = match operand {
        Some(end) => {
            let Some(e) = q.filter else {
                return Err(Error::Corrupt);
            };
            holes.push(Hole {
                param: ParamId { raw: 0 },
                expr: e,
                kind: HoleKind::Int,
            });
            ss_key(SS_OPERAND, &b[..end as usize])
        }
        None => {
            if slots.is_none() {
                ss_key(SS_CHANGE, b)
            } else {
                Bytes::new()
            }
        }
    };
    let change = Mutation {
        target: dest,
        policy,
        alias,
        targets,
        query: q,
        returning,
        indexes,
        mentioned,
        deferred,
        validated: false,
        correlated: Vec::new(),
    };
    let body = if update {
        ProgramBody::Update(change)
    } else {
        ProgramBody::Delete(change)
    };
    Ok(Program {
        epoch: cat.epoch,
        key,
        holes,
        parameter_count: 0,
        body,
    })
}

/// The first token of an INSERT's row source (VALUES, DEFAULT, SELECT or
/// WITH), found after the INTO target and its column list: a column may be
/// named with, values or select.
pub fn ss_source(b: &[u8]) -> Token {
    let mut t = lex_at(b, 0);
    while t.kind != TK_END && !tok_is(b, t, "INTO") {
        t = lex_at(b, tok_after(t));
    }
    if t.kind == TK_END {
        return t;
    }
    t = lex_at(b, tok_after(t));
    if !is_ident_token(t) {
        return t;
    }
    t = lex_at(b, tok_after(t));
    if tok_punct(b, t, b'.') {
        t = lex_at(b, tok_after(t));
        if !is_ident_token(t) {
            return t;
        }
        t = lex_at(b, tok_after(t));
    }
    if tok_is(b, t, "AS") {
        t = lex_at(b, tok_after(t));
        if !is_ident_token(t) {
            return t;
        }
        t = lex_at(b, tok_after(t));
    }
    if tok_punct(b, t, b'(') {
        let mut depth: u64 = 1;
        t = lex_at(b, tok_after(t));
        while t.kind != TK_END && t.kind != TK_BAD {
            if tok_punct(b, t, b'(') {
                depth += 1;
            }
            if tok_punct(b, t, b')') {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            t = lex_at(b, tok_after(t));
        }
        if t.kind == TK_END || t.kind == TK_BAD {
            return t;
        }
        t = lex_at(b, tok_after(t));
    }
    t
}

/// ASCII case-insensitive prefix test on raw bytes.
pub fn ss_prefix_ci(b: &[u8], word: &str) -> bool {
    let w = word.as_bytes();
    if b.len() < w.len() {
        return false;
    }
    for i in 0..w.len() as u64 {
        let c = b[i as usize];
        let lower = if c >= b'A' && c <= b'Z' { c + 32 } else { c };
        if lower != w[i as usize] {
            return false;
        }
    }
    true
}

/// The VALUES skeleton is the header through VALUES plus the conflict/RETURNING
/// tail: run_sql_dml reads every tuple from the current SQL, never the cache.
pub fn ss_write_insert_key(b: &[u8], key: &mut Bytes) -> bool {
    if b.len() as u64 > SS_KEY_TEXT {
        return false;
    }
    let source = ss_source(b);
    if source.kind == TK_END {
        return false;
    }
    let Some(extent) = sql_extent(b, 0).ok() else {
        return false;
    };
    let ret = insert_tail(extent, 0).values_end;
    if extent.end != b.len() as u64 || ret < tok_after(source) {
        return false;
    }
    key.clear();
    key.push_byte(SS_INSERT);
    if !tok_is(b, source, "VALUES") {
        key.push_bytes(b);
        return true;
    }
    key.push_bytes(&b[..tok_after(source) as usize]);
    key.push_byte(0);
    key.push_bytes(&b[ret as usize..b.len()]);
    true
}

pub fn ss_insert_key(b: &[u8]) -> Option<Bytes> {
    let mut key = Bytes::new();
    if !ss_write_insert_key(b, &mut key) {
        return None;
    }
    Some(key)
}

pub fn compile_insert(
    b: &[u8],
    cat: &Catalog,
    scanned: Option<InsertTail>,
    slots: Option<SlotSource<'_>>,
    views: &[ViewSource],
) -> Result<Program, Error> {
    let source = ss_source(b);
    let split = if let Some(at) = scanned {
        at
    } else {
        let extent = sql_extent(b, 0)?;
        if extent.end != b.len() as u64 {
            return Err(Error::Sql(extent.end));
        }
        insert_tail(extent, 0)
    };
    let stop = split.values_end;
    let ret = split.returning;
    if source.kind == TK_END {
        return Err(Error::Sql(source.off));
    }
    if stop < tok_after(source) || stop > ret || ret > b.len() as u64 {
        return Err(Error::Sql(ret));
    }
    let head = &b[..source.off as usize];
    let mut p = Parser {
        b: head,
        toks: tokenize(head)?,
        params: &[],
        pos: 0,
        depth: 0,
        parameter_uses: 0,
        syntax: SyntaxUse::Direct,
        slots: None,
        seen_with: false,
    };
    let policy = if p.consume("REPLACE") {
        Some(ConflictPolicy::Replace)
    } else {
        p.expect("INSERT")?;
        conflict_policy(&mut p)?
    };
    p.expect("INTO")?;
    let name = main_name(&mut p)?;
    let dest = resolve_target(cat, &name)?;
    let table = target_meta(cat, views, dest)?;
    let alias = if p.consume("AS") {
        p.ident()?
    } else {
        name.to_text()
    };
    let mut targets: Vec<Target> = Vec::new();
    let defaults = tok_is(b, source, "DEFAULT");
    if p.punct(b'(') {
        if defaults {
            return Err(Error::Sql(p.peek().off));
        }
        let names = ident_list(&mut p)?;
        for column in names.iter() {
            let target = target_column(table, column)?;
            if let Target::Column(c) = target
                && table.cols[c.raw as usize].generated
            {
                return Err(Error::Sql(0));
            }
            for &seen in targets.iter() {
                if seen == target {
                    return Err(Error::Unsupported);
                }
            }
            targets.push(target);
        }
    } else if !defaults {
        let lim = if let ChangeTarget::Virtual(vid) = dest {
            cat.schema.fts[fts_slot(cat, vid)? as usize].cols.len() as u64
        } else {
            table.cols.len() as u64
        };
        for i in 0..lim {
            if table.cols[i as usize].generated {
                continue;
            }
            let target = if table.rowid_alias == Some(i as u32) {
                Target::Rowid
            } else {
                Target::Column(ColumnId { raw: i as u32 })
            };
            targets.push(target);
        }
    }
    end_statement(&p)?;
    let upsert = if stop < ret {
        let ChangeTarget::Table(id) = dest else {
            return Err(Error::Sql(stop));
        };
        if defaults {
            return Err(Error::Sql(stop));
        }
        let plan = tail_slots(slots, stop, ret);
        Some(plan_upsert(
            cat,
            id,
            &alias,
            &b[stop as usize..ret as usize],
            &plan,
        )?)
    } else {
        None
    };
    let mut tuples = ValueList {
        fields: Vec::new(),
        expressions: Vec::new(),
    };
    let input = if defaults {
        let next = lex_at(b, tok_after(source));
        if !tok_is(b, next, "VALUES")
            || tok_after(next) > ret
            || lex_at(b, tok_after(next)).off != ret
        {
            return Err(Error::Sql(next.off));
        }
        InsertSource::Defaults
    } else if tok_is(b, source, "VALUES") {
        if let Some(src) = slots {
            tuples = plan_values(
                &b[..stop as usize],
                tok_after(source),
                targets.len() as u64,
                src.uses,
                true,
            )?;
        }
        InsertSource::Values
    } else {
        let select = &b[source.off as usize..stop as usize];
        if upsert.is_some() && ambiguous_join(select) {
            return Err(Error::Sql(stop));
        }
        InsertSource::Select(parse_read(select, &[], slot_source(slots, source.off))?)
    };
    let tail = &b[ret as usize..b.len()];
    let mut rp = Parser {
        b: tail,
        toks: tokenize(tail)?,
        params: &[],
        pos: 0,
        slots: slot_source(slots, ret),
        depth: 0,
        parameter_uses: 0,
        syntax: SyntaxUse::Direct,
        seen_with: false,
    };
    let returning = returning_query(&mut rp, table)?;
    if matches!(dest, ChangeTarget::Virtual(_)) && returning.is_some() {
        return Err(Error::Unsupported);
    }
    let key = if slots.is_some() || b.len() as u64 > SS_KEY_TEXT {
        Bytes::new()
    } else {
        ss_insert_key(b).unwrap_or_else(|| ss_key(SS_INSERT, b))
    };
    let body: ProgramBody = ProgramBody::Insert(InsertProgram {
        target: dest,
        policy,
        targets,
        input,
        returning,
        tuples,
        upsert,
        suffix_bytes: b.len() as u64 - stop,
    });
    Ok(Program {
        epoch: cat.epoch,
        key,
        holes: Vec::new(),
        parameter_count: 0,
        body,
    })
}

/// Compile one statement against one catalog epoch. A SELECT keeps its
/// unbound syntax: each execution binds a private copy, so a fresh compile
/// and a cache hit run the same interpreter. DML is bound here once.
pub fn compile(sql: &str, cat: &Catalog, params: &[OwnedVal]) -> Result<Program, Error> {
    compile_session(sql, cat, params, &[])
}

pub fn compile_session(
    sql: &str,
    cat: &Catalog,
    params: &[OwnedVal],
    views: &[ViewSource],
) -> Result<Program, Error> {
    let b = sql.as_bytes();
    let t = lex_at(b, 0);
    if is_read(b, t) {
        let q = statement_with_key(sql, params, cat.schema.hash_key)?;
        let mut holes: Vec<Hole> = Vec::new();
        let mut kind = SS_SELECT;
        if let Some(e) = ss_point_hole(sql, params, &q) {
            holes.push(Hole {
                param: ParamId { raw: 0 },
                expr: e,
                kind: HoleKind::Parameter,
            });
            kind = SS_POINT;
        }
        return Ok(Program {
            epoch: cat.epoch,
            key: ss_key(kind, b),
            holes,
            parameter_count: params.len() as u64 as u32,
            body: ProgramBody::Select(q),
        });
    }
    if !params.is_empty() {
        return Err(Error::Usage);
    }
    if tok_is(b, t, "INSERT") || tok_is(b, t, "REPLACE") {
        return compile_insert(sql.as_bytes(), cat, None, None, views);
    }
    if tok_is(b, t, "UPDATE") {
        return compile_change(sql.as_bytes(), cat, true, None, views);
    }
    if tok_is(b, t, "DELETE") {
        return compile_change(sql.as_bytes(), cat, false, None, views);
    }
    Err(Error::Sql(t.off))
}

// ---- the program cache --------------------------------------------------------
/// Retained bytes charged to a cached program: key, syntax, literals, labels.
pub fn ss_query_bytes(q: &Query) -> u64 {
    let mut n = q.exprs.len() as u64 * 64
        + q.lits.len() as u64
        + q.cols.len() as u64 * 48
        + q.windows.len() as u64 * 128
        + q.window_defs.len() as u64 * 48
        + q.win_parts.len() as u64 * 4
        + q.win_orders.len() as u64 * 24
        + q.dup_coll_exprs.len() as u64 * 4;
    for c in q.cols.iter() {
        n += c.label.len() as u64;
    }
    n
}

pub fn ss_program_bytes(prog: &Program) -> u64 {
    let mut n = 256 + prog.key.len() as u64 + prog.holes.len() as u64 * 16;
    match &prog.body {
        ProgramBody::Select(q) => {
            n += ss_query_bytes(q);
        }
        ProgramBody::Update(m) | ProgramBody::Delete(m) => {
            n += ss_query_bytes(&m.query) + m.targets.len() as u64 * 8 + m.indexes.len() as u64 * 4;
            if let Some(a) = &m.alias {
                n += a.len() as u64;
            }
            for name in m.mentioned.iter() {
                n += name.len() as u64 + 32;
            }
            if let Some(r) = &m.returning {
                n += ss_query_bytes(r);
            }
        }
        ProgramBody::Insert(i) => {
            n += i.targets.len() as u64 * 8;
            if let Some(plan) = &i.upsert {
                n += upsert_bytes(plan);
            }
            if let InsertSource::Select(q) = &i.input {
                n += ss_query_bytes(q);
            }
            if let Some(r) = &i.returning {
                n += ss_query_bytes(r);
            }
        }
    }
    n
}

/// A statement can be valid and uncacheable: long text, an unbound
/// parameter outside the point shape, or a key over the budget.
pub fn ss_cacheable(prog: &Program) -> bool {
    if prog.key.is_empty() || prog.key.len() as u64 > SS_KEY_TEXT + 1 {
        return false;
    }
    if prog.parameter_count != 0 && prog.holes.is_empty() {
        return false;
    }
    ss_program_bytes(prog) <= SS_BUDGET / 4
}

/// The candidate keys of the current SQL in each form a program can carry.
pub fn ss_probe(sql: &str, params: &[OwnedVal], kind: u8, key: &mut Bytes) -> Result<bool, Error> {
    let b = sql.as_bytes();
    key.clear();
    if b.len() as u64 > SS_KEY_TEXT {
        return Ok(false);
    }
    if kind == SS_SELECT || kind == SS_CHANGE {
        if kind == SS_SELECT && !params.is_empty() {
            return Ok(false);
        }
        key.push_byte(kind);
        key.push_bytes(b);
        return Ok(true);
    }
    if kind == SS_POINT {
        if params.len() != 1 || !matches!(params[0], OwnedVal::Int(_)) {
            return Ok(false);
        }
        key.push_byte(kind);
        key.push_bytes(b);
        return Ok(true);
    }
    if kind == SS_INSERT {
        return Ok(ss_write_insert_key(b, key));
    }
    // An operand skeleton: [-]NUMBER closes the statement after an operator.
    let toks = tokenize(sql.as_bytes())?;
    let n = toks.len() as u64;
    if n < 3 || n > SS_KEY_TOKENS || toks[(n - 1) as usize].kind != TK_NUM {
        return Ok(false);
    }
    let at = if tok_punct(b, toks[(n - 2) as usize], b'-') {
        n - 2
    } else {
        n - 1
    };
    if at == 0 || punct_op(b, toks[(at - 1) as usize]) == 0 {
        return Ok(false);
    }
    // Only an integer operand can rebind an integer hole: 5.0, 5.5 and 1e20
    // miss here and compile afresh.
    if ss_last_integer(b, &toks).is_err() {
        return Ok(false);
    }
    key.push_byte(SS_OPERAND);
    key.push_bytes(&b[..tok_after(toks[(at - 1) as usize]) as usize]);
    Ok(true)
}

pub fn ss_match_kind(
    cache: &Programs,
    sql: &str,
    epoch: Epoch,
    params: &[OwnedVal],
    kind: u8,
    key: &mut Bytes,
) -> Result<Option<ProgramId>, Error> {
    if kind == 0 || !ss_probe(sql, params, kind, key)? {
        return Ok(None);
    }
    let want = key;
    for i in 0..cache.entries.len() as u64 {
        if let Some(prog) = &cache.entries[i as usize]
            && prog.epoch == epoch
            && prog.parameter_count as u64 == params.len() as u64
            && &prog.key == want
        {
            return Ok(Some(ProgramId { raw: i as u32 }));
        }
    }
    Ok(None)
}

pub fn cache_match_with(
    cache: &Programs,
    sql: &str,
    epoch: Epoch,
    params: &[OwnedVal],
    key: &mut Bytes,
) -> Result<Option<ProgramId>, Error> {
    if cache.entries.is_empty() || sql.len() as u64 > SS_KEY_TEXT {
        return Ok(None);
    }
    let b = sql.as_bytes();
    let t = lex_at(b, 0);
    let mut first: u8 = 0;
    let mut second: u8 = 0;
    if is_read(b, t) {
        first = SS_SELECT;
        second = SS_POINT;
    } else if tok_is(b, t, "INSERT") || tok_is(b, t, "REPLACE") {
        first = SS_INSERT;
    } else if tok_is(b, t, "UPDATE") || tok_is(b, t, "DELETE") {
        first = SS_CHANGE;
        second = SS_OPERAND;
    }
    if let Some(id) = ss_match_kind(cache, sql, epoch, params, first, key)? {
        return Ok(Some(id));
    }
    ss_match_kind(cache, sql, epoch, params, second, key)
}

pub fn cache_find(
    cache: &mut Programs,
    sql: &str,
    epoch: Epoch,
    params: &[OwnedVal],
) -> Result<Option<ProgramId>, Error> {
    if cache.entries.is_empty() || sql.len() as u64 > SS_KEY_TEXT {
        return Ok(None);
    }
    let mut key = std::mem::take(&mut cache.probe);
    let found = cache_match_with(cache, sql, epoch, params, &mut key);
    let _ = std::mem::replace(&mut cache.probe, key);
    match found {
        Ok(v) => Ok(v),
        Err(e) => Err(e),
    }
}

/// Exact token/text equality of a stored key, the epoch and the parameter
/// shape. A hash or prefix alone never selects a program.
pub fn cache_match(
    cache: &Programs,
    sql: &str,
    epoch: Epoch,
    params: &[OwnedVal],
) -> Result<Option<ProgramId>, Error> {
    let mut key = Bytes::new();
    cache_match_with(cache, sql, epoch, params, &mut key)
}

/// Keep a program. A clock hand evicts in slot order until eight entries
/// and the shared budget both hold; stale epochs are dropped first.
pub fn cache_put(cache: &mut Programs, epoch: Epoch, prog: Program) {
    for i in 0..cache.entries.len() as u64 {
        let stale = match &cache.entries[i as usize] {
            Some(old) => old.epoch != epoch,
            None => false,
        };
        if stale {
            if let Some(old) = &cache.entries[i as usize] {
                cache.retained -= cache.retained.min(ss_program_bytes(old));
            }
            cache.entries[i as usize] = None;
        }
    }
    let size = ss_program_bytes(&prog);
    let mut rounds = 0u64;
    while cache.retained + size > SS_BUDGET && rounds < SS_SLOTS {
        ss_evict(cache);
        rounds += 1;
    }
    for entry in cache.entries.iter_mut() {
        if entry.is_none() {
            *entry = Some(prog);
            cache.retained += size;
            return;
        }
    }
    if (cache.entries.len() as u64) < SS_SLOTS {
        cache.entries.push(Some(prog));
        cache.retained += size;
        return;
    }
    ss_evict(cache);
    let at = if cache.hand == 0 {
        SS_SLOTS - 1
    } else {
        cache.hand as u64 - 1
    };
    cache.entries[at as usize] = Some(prog);
    cache.retained += size;
}

pub fn ss_evict(cache: &mut Programs) {
    if cache.entries.is_empty() {
        return;
    }
    let at = cache.hand as u64 % cache.entries.len() as u64;
    if let Some(old) = &cache.entries[at as usize] {
        cache.retained -= cache.retained.min(ss_program_bytes(old));
    }
    cache.entries[at as usize] = None;
    cache.hand = ((at + 1) % SS_SLOTS) as u32;
}

/// Forget every program, e.g. after a schema change was rolled back.
pub fn cache_clear(cache: &mut Programs) {
    cache.entries.clear();
    cache.hand = 0;
    cache.retained = 0;
    cache.probe.clear();
}
