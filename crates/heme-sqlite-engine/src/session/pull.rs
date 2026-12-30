pub mod batch;
pub mod cursor;
pub use batch::*;
pub use cursor::*;

use crate::*;

/// Captured by the regular binder only for a caller-driven row source. A
/// SELECT on an empty table and a non-SELECT control returning no columns
/// are distinct. Neither invents an initial row.
#[derive(Clone, Copy, Debug)]
pub struct ScanSpec {
    pub list_probe: RowidListProbe,
    pub table: Option<u64>,
    pub index: Option<IndexPlan>,
    pub root: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowidListProbe {
    Allow,
    Skip,
}

#[derive(Clone, Copy, Debug)]
pub enum ScanResume {
    Singleton,
    Ordered,
    Point(i64),
    Rowids,
    Index,
    End,
    Stored,
    Flat,
}

/// Where an ordered scan's current leaf bytes live. Pooled frames and
/// read-ahead window slices stay borrowed across steps under `active_serial`
/// and revalidate before each read; evicted or overflowing leaves live in `buf.page`.
#[derive(Clone, Copy, Debug)]
pub enum LeafBytes {
    Pooled(Ticket),
    Window(u32, Epoch, Span),
    Owned,
}

#[derive(Clone, Copy, Debug)]
pub struct CursorLeaf {
    pub layout: PageLayout,
    pub src: LeafBytes,
    pub end: u64,
    pub proven: bool,
    pub high: i64,
}

#[derive(Debug)]
pub struct RangeLeafSeg {
    pub leaf: CursorLeaf,
    pub first_at: u64,
    pub start_n: u32,
    pub end_n: u32,
    pub pop_count: u64,
}

/// A general read: a private bound program and the frame executing it, owned
/// by the connection for one execution. The family serial excludes mutation
/// and sibling scans.
#[derive(Debug)]
pub struct PendingRead {
    pub columns: Vec<ColSpec>,
    pub query: Option<Box<Query>>,
    pub cursor: ReadCursor,
}

/// One execution's working memory. Positions, borrowed leaf coordinates and
/// derived bounds expire at end, failure or reset. Buffers stay with the
/// connection for its next execution.
#[derive(Debug)]
pub struct ReadCursor {
    pub source: ScanSpec,
    pub resume: ScanResume,
    pub walk: TableCursor,
    pub leaf: Option<CursorLeaf>,
    pub at: u64,
    pub ordered: Vec<IndexCursor>,
    pub primary: Vec<IndexKey>,
    pub slots: Vec<u64>,
    pub target: Vec<OwnedVal>,
    pub buf: ScanBuffers,
    pub idx_key: Bytes,
    pub bound_lits: Bytes,
    pub use_bound_lits: bool,
    pub tmp: Bytes,
    pub rows: Vec<OutRow>,
    pub rowids: Vec<i64>,
    pub rowids_presence: RowidsPresence,
    pub order_rows: OrderRows,
    pub skip: u64,
    pub remaining: u64,
    pub cap: u64,
    pub usable: u64,
    pub schema_epoch: Option<Epoch>,
    pub mutation: Option<Epoch>,
    pub fast: FastRange,
    pub fields: LocalFields,
    pub clocked_query: Vec<Query>,
}

pub fn idle_walk() -> TableCursor {
    TableCursor {
        pending: Vec::new(),
        remaining: 0,
        reverse: false,
        range: RowRange {
            lo: i64::MIN,
            hi: i64::MAX,
        },
        last: None,
    }
}

pub fn empty_cursor(source: &ScanSpec) -> ReadCursor {
    ReadCursor {
        source: *source,
        resume: ScanResume::End,
        walk: idle_walk(),
        buf: ScanBuffers::empty(),
        leaf: None,
        at: 0,
        ordered: Vec::new(),
        primary: Vec::new(),
        slots: Vec::new(),
        target: Vec::new(),
        idx_key: Bytes::new(),
        bound_lits: Bytes::new(),
        use_bound_lits: false,
        tmp: Bytes::new(),
        rows: Vec::new(),
        rowids: Vec::new(),
        rowids_presence: RowidsPresence::Required,
        order_rows: OrderRows {
            vals: Vec::new(),
            arena: Vec::new(),
            slots: Vec::new(),
            width: 0,
            pos: 0,
            end: 0,
            retained: 0,
        },
        skip: 0,
        remaining: u64::MAX,
        cap: MAX_BUFFERED_RECORD,
        usable: 0,
        schema_epoch: None,
        mutation: None,
        fast: FastRange {
            table: 0,
            root: 0,
            count: 0,
            need: 0,
            fields: [RangeField {
                slot: RANGE_ROWID,
                affinity: Affinity::Integer,
            }; 32],
        },
        fields: LocalFields::empty(),
        clocked_query: Vec::new(),
    }
}

/// How a prepared plan reaches its rows. The value-dependent choice among a
/// point seek, a proven miss, a rowid range, an index and a table walk is
/// made per execution from the same bound filter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanAccess {
    Once,
    RowidEq,
    Walk,
}

/// A bound, at-most-one-row projection. Column slots and affinity are valid
/// only under the statement's schema stamp. Parameter slots are zero based.
#[derive(Clone, Copy, Debug)]
pub struct FastSelect {
    pub slot: u32,
    pub budget: u64,
    pub source: FastSource,
}

#[derive(Clone, Copy, Debug)]
pub enum FastSource {
    Once,
    Point {
        root: u32,
        table: u64,
        field: PointField,
    },
}

#[derive(Clone, Copy, Debug)]
pub enum PointField {
    Rowid,
    Stored { slot: u64, affinity: Affinity },
}

pub fn single_projection(
    q: &Query,
    narrow: Option<ExprId>,
    src: &ScanSpec,
    schema: &Schema,
) -> Option<FastSelect> {
    if q.cols.len() != 1 || q.operands.len() != 1 {
        return None;
    }
    if q.filter.is_some() || q.offset != 0 || matches!(q.limit, Some(0)) || !q.value_rows.is_empty()
    {
        return None;
    }
    let kind = q.exprs[q.cols[0].expr.raw as usize].kind;
    let slot = q.operands[0].slot.raw;
    let budget = MAX_BUFFERED_RECORD - (q.lits.len() as u64).min(MAX_BUFFERED_RECORD);
    if src.root == 0 {
        if narrow.is_none() && matches!(kind, ExprKind::Extension(0)) {
            return Some(FastSelect {
                slot,
                budget,
                source: FastSource::Once,
            });
        }
        return None;
    }
    let Some(id) = src.table else {
        return None;
    };
    let Some(e) = narrow else {
        return None;
    };
    let Ok(t) = cursor_table(schema, src, &[]) else {
        return None;
    };
    if !matches!(rowid_operand(q, t, e), Some(0)) {
        return None;
    }
    let field = if matches!(kind, ExprKind::Rowid) {
        PointField::Rowid
    } else {
        let ExprKind::Col(ci) = kind else {
            return None;
        };
        if is_rowid_col(t, ci) {
            PointField::Rowid
        } else {
            if ci as u64 >= t.cols.len() as u64 {
                return None;
            }
            let col = &t.cols[ci as usize];
            if col.slot < 0 || !matches!(col.dflt, Dflt::None) {
                return None;
            }
            PointField::Stored {
                slot: col.slot as u64,
                affinity: col.affinity,
            }
        }
    };
    Some(FastSelect {
        slot,
        budget,
        source: FastSource::Point {
            root: src.root,
            table: id,
            field,
        },
    })
}

/// A pullable one-source read, bound once per schema stamp and never
/// written afterwards. Operand sites stay `.Extension`: a bare projected
/// operand is copied from the bindings, and the one top-level rowid
/// equality becomes an access bound instead of a per-row test.
#[derive(Debug)]
pub struct SelectPlan {
    pub query: Query,
    /// The original filter. `query.filter` holds only its residual.
    pub narrow: Option<ExprId>,
    pub source: ScanSpec,
    pub storage: Vec<ColSpec>,
    pub access: PlanAccess,
    pub range: FastRange,
}

#[inline]
pub fn cursor_table<'a>(
    schema: &'a Schema,
    src: &ScanSpec,
    cols: &'a [ColSpec],
) -> Result<TableRef<'a>, Error> {
    if let Some(id) = src.table {
        if id >= schema.tables.len() as u64 {
            return Err(Error::Corrupt);
        }
        let t = &schema.tables[id as usize];
        if t.root != src.root {
            return Err(Error::Corrupt);
        }
        return Ok(TableRef {
            cols: &t.cols,
            root: t.root,
            without_rowid: t.without_rowid,
            rowid_alias: t.rowid_alias,
            generated: Some(&t.generated),
        });
    }
    if src.root > 1 {
        return Err(Error::Corrupt);
    }
    Ok(TableRef {
        cols,
        root: src.root,
        rowid_alias: None,
        without_rowid: false,
        generated: None,
    })
}

pub fn strip_cursor_index_eq(
    schema: &Schema,
    src: &ScanSpec,
    cols: &[ColSpec],
    ix: &IndexPlan,
    q: &mut Query,
) -> Result<(), Error> {
    let Some(fe) = q.filter else {
        return Ok(());
    };
    let t = cursor_table(schema, src, cols)?;
    if !has_clock_defaults(q, t) {
        q.filter = strip_index_eq(q, t, ix, fe);
    };
    Ok(())
}

pub fn read_cursor(
    p: &Pager,
    schema: &Schema,
    mut q: Query,
    rel: Relation,
) -> Result<PendingRead, Error> {
    let src = rel.pull.unwrap_or_else(|| ScanSpec {
        list_probe: RowidListProbe::Allow,
        root: 0,
        index: None,
        table: None,
    });
    let mut c = empty_cursor(&src);
    if rel.pull.is_none() {
        if rel.ordered.pos < rel.ordered.end {
            c.order_rows = rel.ordered;
            c.resume = ScanResume::Flat;
        } else {
            c.rows = rel.rows;
            c.rows.reverse();
            c.resume = ScanResume::Stored;
        }
        return Ok(PendingRead {
            columns: Vec::new(),
            query: None,
            cursor: c,
        });
    }
    if !rel.rowids.is_empty() {
        c.rowids = rel.rowids;
        c.rowids_presence = rel.rowids_presence;
    }
    start_cursor(p, schema, &rel.storage, &q, q.filter, &[], &mut c)?;
    if matches!(c.resume, ScanResume::Index)
        && let Some(ix) = src.index
    {
        strip_cursor_index_eq(schema, &src, &rel.storage, &ix, &mut q)?;
        if p.fast_paths {
            c.fast = range_projection(&q, &src, schema);
        }
    }
    Ok(PendingRead {
        columns: rel.storage,
        query: Some(Box::new(q)),
        cursor: c,
    })
}

/// Wrap already-materialized typed rows as a `PendingRead` without allocating
/// or moving a `Query` or `Relation`.
pub fn read_stored_rows(mut rows: Vec<OutRow>) -> PendingRead {
    let mut c = empty_cursor(&ScanSpec {
        list_probe: RowidListProbe::Allow,
        root: 0,
        index: None,
        table: None,
    });
    rows.reverse();
    c.rows = rows;
    c.resume = ScanResume::Stored;
    PendingRead {
        columns: Vec::new(),
        query: None,
        cursor: c,
    }
}

pub fn start_cursor(
    p: &Pager,
    schema: &Schema,
    cols: &[ColSpec],
    q: &Query,
    narrow: Option<ExprId>,
    values: &[OwnedVal],
    c: &mut ReadCursor,
) -> Result<(), Error> {
    c.skip = q.offset;
    c.remaining = q.limit.unwrap_or(u64::MAX);
    c.usable = usable(p);
    c.mutation = Some(p.mutation);
    c.clocked_query = Vec::new();
    if c.source.root == 0 {
        c.resume = ScanResume::Singleton;
        Ok(())
    } else {
        open_scan(p, schema, cols, q, narrow, values, c)
    }
}

pub fn open_scan(
    p: &Pager,
    schema: &Schema,
    cols: &[ColSpec],
    q: &Query,
    narrow: Option<ExprId>,
    values: &[OwnedVal],
    c: &mut ReadCursor,
) -> Result<(), Error> {
    let src = c.source;
    let t = cursor_table(schema, &src, cols)?;
    let mut range = RowRange {
        lo: i64::MIN,
        hi: i64::MAX,
    };
    if !t.without_rowid
        && let Some(e) = narrow
    {
        narrow_bound(q, t, e, values, &mut range);
    }
    c.walk.range = range;
    let forced = matches!(q.sources[0].hint, IndexHint::Force(_));
    if range.lo > range.hi {
        c.resume = ScanResume::End;
        Ok(())
    } else if !forced && range.lo == range.hi {
        c.resume = ScanResume::Point(range.lo);
        Ok(())
    } else if !c.rowids.is_empty() {
        c.at = 0;
        c.resume = ScanResume::Rowids;
        Ok(())
    } else if !forced
        && !t.without_rowid
        && src.list_probe == RowidListProbe::Allow
        && let Some(e) = narrow
        && let Some(ids) = select_rowid_in_or(q, t, e, range, probe_budget(p), src.index.as_ref())
    {
        c.rowids = ids;
        c.rowids_presence = RowidsPresence::Optional;
        c.at = 0;
        c.resume = ScanResume::Rowids;
        Ok(())
    } else if let Some(plan) = src.index
        && (forced || q.row_order.is_none())
    {
        let active = if plan_has_params(&plan) {
            c.bound_lits.clear();
            c.use_bound_lits = false;
            let Some(resolved) = bind_index_plan(
                &plan,
                &q.lits,
                values,
                &mut c.bound_lits,
                &mut c.use_bound_lits,
            ) else {
                c.resume = ScanResume::End;
                return Ok(());
            };
            c.source.index = Some(resolved);
            resolved
        } else {
            plan
        };
        if let IndexTail::Primary(i) = active.tail {
            let Some(ti) = src.table else {
                return Err(Error::Corrupt);
            };
            let Some(k) = &schema.tables[ti as usize].cluster else {
                return Err(Error::Unsupported);
            };
            if !k.ordered {
                return Err(Error::Unsupported);
            }
            c.slots = locator_slots(&schema.indexes[i as usize].layout.keys, &k.terms)?;
            c.primary = k.terms.clone();
        }
        let eff = plan_for_phase(&active, 0);
        if c.ordered.is_empty() {
            c.ordered
                .push(IndexCursor::open_borrowed(p, active.root, Some(eff)));
        } else {
            c.ordered[0].reopen(p, active.root, Some(eff), true, 0);
        }
        c.idx_key.clear();
        c.resume = ScanResume::Index;
        Ok(())
    } else if t.without_rowid {
        if c.ordered.is_empty() {
            c.ordered.push(IndexCursor::open(p, t.root, None));
        } else {
            c.ordered[0].reopen(p, t.root, None, false, 0);
        }
        c.idx_key.clear();
        c.resume = ScanResume::Index;
        Ok(())
    } else {
        c.walk = TableCursor::open(p, src.root, q.row_order.unwrap_or(false));
        c.walk.range = range;
        c.resume = ScanResume::Ordered;
        Ok(())
    }
}

pub fn start_read(
    s: &mut Session,
    prog: &Program,
    values: &[OwnedVal],
    fragments: &[ReadFragment],
) -> Result<(), Error> {
    let ProgramBody::Select(src) = &prog.body else {
        return Err(Error::Usage);
    };
    let Some(cat) = &s.catalog else {
        return Err(Error::Corrupt);
    };
    if !s.reading.is_empty() {
        return Err(Error::Corrupt);
    }
    // hand: a private expression arena while binding resolves names and
    // specializes comparisons. The parsed plan never sees execution values.
    let mut q = src.clone();
    resolve_operands(&mut q, values)?;
    let mut env = Scope {
        tables: Vec::new(),
        retained: 0,
        statements: 0,
        params: values,
        pass: ReadPass::Execute(fragments),
        hash_key: s.hash_key,
        bindings: Vec::new(),
        visible: None,
        view_stack: Vec::new(),
        describe_only: false,
        no_values_merge: false,
        no_cte_cache: false,
        cte_cache_floor: 0,
        temp_desc: Vec::new(),
        outer: None,
        outer_extra: Vec::new(),
        used_outer: false,
        used_nondet: false,
        spec_work: 0,
        total_spec_work: 0,
        push_work: 0,
        correlated_execs: 0,
        min_non_trig_depth: u32::MAX,
        min_outer_depth: u32::MAX,
        outer_refs: Vec::new(),
        fragments: Vec::new(),
        tracking: false,
        resolved: Vec::new(),
        fts_plans: Vec::new(),
        schema_trust: SchemaTrust::Trusted,
        trust_check: TrustCheck::Enforce,
        saw_untrusted: false,
        trust_rejected: false,
    };
    let mut rel = relation();
    let mut sink = Output::memory();
    let result = run_query(
        &mut s.pager,
        &mut q,
        &cat.schema,
        &mut env,
        Run {
            destination: Destination::Typed,
            pull: true,
            header: false,
            exists_only: false,
            trusted_indexes: false,
            depth: 0,
            key_proj: KeyProj::None,
            pushed: PushedRef::Absent,
        },
        &mut rel,
        &mut sink,
    )?;
    let read = read_cursor(&s.pager, &cat.schema, q, rel)?;
    s.reading.push(read);
    finish_read_rules(s, result);
    if !matches!(result.plan, Plan::NoTable) {
        ss_page_access(s);
    };
    Ok(())
}

pub fn restore_join_plan(jp: &mut JoinPlan) {
    let nops = jp.query.operands.len() as u64;
    for i in 0..nops {
        jp.query.exprs[jp.query.operands[i as usize].node.raw as usize].kind =
            ExprKind::Extension(i as u32);
    }
    if jp.query.lits.len() as u64 != jp.base_lits_len {
        jp.query.lits.truncate(jp.base_lits_len as usize);
    }
    jp.query.skip_proj = jp.base_skip_proj;
    if !jp.query.bounds.is_empty() {
        jp.query.limit = jp.base_limit;
        jp.query.offset = jp.base_offset;
        jp.query.bad_limit = jp.base_bad_limit;
        jp.query.bad_limit_zero = jp.base_bad_limit_zero;
    }
    for value in jp.tuple.values.iter_mut() {
        *value = Val::Null;
    }
    jp.tuple.bytes.clear();
    jp.tuple.key.clear();
    jp.tuple.steps = 0;
    jp.outer_walk.pending.clear();
    for probe in jp.probes.iter_mut() {
        probe.ic.park();
        probe.key_buf.clear();
        probe.cell_tmp.clear();
        probe.target.clear();
    }
}

pub fn start_join(
    s: &mut Session,
    jp: &mut JoinPlan,
    values: &[OwnedVal],
    reading: &mut Vec<PendingRead>,
) -> Result<(), Error> {
    let Some(held) = s.catalog.clone() else {
        return Err(Error::Corrupt);
    };
    let cat = &*held;
    if !s.reading.is_empty() {
        return Err(Error::Corrupt);
    }
    let schema = &cat.schema;
    let pages = page_count(&s.pager);
    let n = jp.table_idxs.len() as u64;
    for i in 0..n {
        let tidx = jp.table_idxs[i as usize];
        let root = jp.table_roots[i as usize];
        if tidx >= schema.tables.len() as u64
            || schema.tables[tidx as usize].root != root
            || root as u64 > pages
        {
            return Err(Error::Corrupt);
        }
    }
    let result: Result<_, Error> = (|| {
        if !jp.query.operands.is_empty() || !jp.query.bounds.is_empty() {
            resolve_operands_unfolded(&mut jp.query, values)?;
        }
        stamp_sql_clock(&mut s.pager);
        jp.query.sql = live_sql(&s.pager);
        if jp.query.bounds.first().is_some_and(limit_plan_has_random) {
            let plan = jp.query.bounds[0].clone();
            apply_limit_plan(&mut jp.query, &plan, values)?;
        }
        if let Some(at) = jp.query.bad_limit {
            return Err(Error::Sql(at));
        }
        if jp.query.limit == Some(0) {
            if !(s.pager.stepped && matches!(s.pager.lease.access, Access::Reader)) {
                watch_lease(&s.pager)?;
            }
            finish_read_rules(
                s,
                Outcome {
                    rows: 0,
                    plan: Plan::LimitZero,
                    peak_rows: 0,
                    changes: 0,
                    total_changes: 0,
                    last_insert_rowid: 0,
                    used_outer: false,
                    used_non_trig_outer: false,
                    ran: false,
                },
            );
            ss_page_access(s);
            return Ok(());
        }
        let live = live_sql(&s.pager);
        jp.query.sql = live;
        jp.tuple.sql = live;
        jp.tuple.steps = 0;
        for i in 0..n {
            jp.scans[i as usize].scan.sql = live;
            if jp.has_clock_default {
                {
                    let t = table_ref_of(&schema.tables[jp.table_idxs[i as usize] as usize]);
                    refresh_defaults(&mut jp.scans[i as usize].scan, t, live.now_ns)
                };
            }
        }
        if jp.query.order.is_empty()
            && !jp.query.distinct
            && jp.query.offset > 0
            && jp.query.skip_proj == 0
        {
            jp.query.skip_proj = jp.query.offset;
        }
        let simple = !jp.query.stream
            && !jp.query.has_agg
            && jp.query.order.is_empty()
            && !jp.query.distinct
            && jp.query.offset == 0
            && jp.query.limit.is_none();
        let mut sink = Output::memory();
        let mut result = Outcome {
            plan: Plan::Join,
            rows: 0,
            peak_rows: 0,
            changes: 0,
            total_changes: 0,
            last_insert_rowid: 0,
            used_outer: false,
            used_non_trig_outer: false,
            ran: false,
        };
        if simple {
            let mut acc_vec = std::mem::take(&mut jp.acc);
            if acc_vec.is_empty() {
                acc_vec.push(accumulator_with_key(&jp.query, false, s.hash_key));
            }
            let result: Result<_, Error> = (|| {
                let (plan, built_cache) =
                    run_cached_join(&mut s.pager, jp, schema, &mut acc_vec[0], &mut sink)?;
                let mut retained_chk = 0u64;
                charge(&mut retained_chk, acc_vec[0].results.retained)?;
                let rows = std::mem::take(&mut acc_vec[0].results.rows);
                let shown = rows.len() as u64;
                let peak = acc_vec[0].results.peak;
                result = Outcome {
                    plan,
                    rows: shown,
                    peak_rows: peak,
                    changes: 0,
                    total_changes: 0,
                    last_insert_rowid: 0,
                    used_outer: false,
                    used_non_trig_outer: false,
                    ran: false,
                };
                if !(s.pager.stepped && matches!(s.pager.lease.access, Access::Reader)) {
                    watch_lease(&s.pager)?;
                }
                if shown > 0 {
                    let read = read_stored_rows(rows);
                    reading.push(read);
                }
                if let Some(cs) = built_cache {
                    if jp.cached.is_none() {
                        jp.cached = Some(cs);
                    } else {
                        jp.cached_alt = Some(cs);
                    }
                };
                Ok(())
            })();
            {
                if !acc_vec.is_empty() {
                    acc_vec[0].results.rows.clear();
                    acc_vec[0].results.retained = 0;
                    acc_vec[0].results.skipped = 0;
                    acc_vec[0].results.peak = 0;
                    acc_vec[0].seen = 0;
                    acc_vec[0].visible = 0;
                    acc_vec[0].stopped = false;
                    if !acc_vec[0].tmp.is_empty() {
                        acc_vec[0].tmp.clear();
                    }
                    if !acc_vec[0].num.is_empty() {
                        acc_vec[0].num.clear();
                    }
                }
                jp.acc = acc_vec;
            }
            result?;
        } else {
            let mut acc = accumulator_with_key(&jp.query, false, s.hash_key);
            let mut rel = relation();
            let (plan, built_cache) =
                run_cached_join(&mut s.pager, jp, schema, &mut acc, &mut sink)?;
            let t = TableRef {
                cols: &jp.cols,
                rowid_alias: None,
                root: 0,
                without_rowid: false,
                generated: None,
            };
            result = finish(
                &jp.query,
                t,
                plan,
                Run {
                    destination: Destination::Typed,
                    pull: true,
                    header: false,
                    exists_only: false,
                    trusted_indexes: false,
                    depth: 0,
                    key_proj: KeyProj::None,
                    pushed: PushedRef::Absent,
                },
                acc,
                &mut rel,
                &mut sink,
            )?;
            if !(s.pager.stepped && matches!(s.pager.lease.access, Access::Reader)) {
                watch_lease(&s.pager)?;
            }
            if rel.ordered.pos < rel.ordered.end || !rel.rows.is_empty() {
                let read = read_cursor(&s.pager, schema, empty_query(), rel)?;
                reading.push(read);
            }
            if let Some(cs) = built_cache {
                if jp.cached.is_none() {
                    jp.cached = Some(cs);
                } else {
                    jp.cached_alt = Some(cs);
                }
            }
        }
        finish_read_rules(s, result);
        if !matches!(result.plan, Plan::NoTable) {
            ss_page_access(s);
        };
        Ok(())
    })();
    restore_join_plan(jp);
    result
}

// ---- prepared plans ------------------------------------------------------------
/// Whether an expression can reach an operand. Unknown forms count as yes.
pub fn mentions_operand(q: &Query, e: ExprId) -> bool {
    match q.exprs[e.raw as usize].kind {
        ExprKind::Extension(_) => true,
        ExprKind::Lit(_)
        | ExprKind::Truth(_)
        | ExprKind::Col(_)
        | ExprKind::Rowid
        | ExprKind::CmpCol(_)
        | ExprKind::Star => false,
        ExprKind::Neg(x) | ExprKind::Not(x) | ExprKind::Alias(x) | ExprKind::Positive(x) => {
            mentions_operand(q, x)
        }
        ExprKind::Bin(b) => mentions_operand(q, b.lhs) || mentions_operand(q, b.rhs),
        ExprKind::And(a, b) | ExprKind::Or(a, b) => {
            mentions_operand(q, a) || mentions_operand(q, b)
        }
        ExprKind::IsNull(x) => mentions_operand(q, x.operand),
        ExprKind::Between(x) => {
            mentions_operand(q, x.operand) || mentions_operand(q, x.lo) || mentions_operand(q, x.hi)
        }
        ExprKind::Like(x) => {
            if mentions_operand(q, x.operand) || mentions_operand(q, x.pattern) {
                return true;
            }
            if let Some(esc) = x.escape {
                return mentions_operand(q, esc);
            }
            false
        }
        ExprKind::InList(x) => {
            if mentions_operand(q, x.operand) {
                return true;
            }
            for k in 0..x.count as u64 {
                if mentions_operand(q, q.args[(x.first as u64 + k) as usize]) {
                    return true;
                }
            }
            false
        }
        ExprKind::Call(x) => {
            for k in 0..x.count as u64 {
                if mentions_operand(q, q.args[(x.first as u64 + k) as usize]) {
                    return true;
                }
            }
            false
        }
        _ => true,
    }
}

/// `rowid op operand` in either order for a `rowid_op`, before any coercion:
/// the comparison as seen from the rowid, and the operand's site.
pub fn rowid_cmp_operand(q: &Query, t: TableRef<'_>, e: ExprId) -> Option<(u8, u32)> {
    let ExprKind::Bin(b) = q.exprs[e.raw as usize].kind else {
        return None;
    };
    if !rowid_op(b.op) {
        return None;
    }
    let (key, other, op) = if matches!(q.exprs[b.rhs.raw as usize].kind, ExprKind::Extension(_)) {
        (b.lhs, b.rhs, b.op)
    } else {
        (b.rhs, b.lhs, flip_cmp(b.op))
    };
    let ExprKind::Extension(site) = q.exprs[other.raw as usize].kind else {
        return None;
    };
    if !matches!(q.facts[other.raw as usize].aff, Affinity::None)
        || !is_rowid_expr(q, t, key)
        || site as u64 >= q.operands.len() as u64
    {
        return None;
    }
    Some((op, site))
}

/// `rowid = operand` in either order: the site of the one key it seeks.
pub fn rowid_operand(q: &Query, t: TableRef<'_>, e: ExprId) -> Option<u32> {
    if let Some((op, site)) = rowid_cmp_operand(q, t, e)
        && op == CMP_EQ
    {
        Some(site)
    } else {
        None
    }
}

/// Where a plan's operands may occur: rowid bounds among the conjuncts,
/// which become access bounds, and bare projected columns.
#[derive(Clone, Copy, Debug)]
pub struct PlanShape {
    pub served: bool,
    pub access: PlanAccess,
    pub residual: Option<ExprId>,
}

pub fn rebuild_and(
    q: &mut Query,
    e: ExprId,
    a: ExprId,
    b: ExprId,
    left: Option<ExprId>,
    right: Option<ExprId>,
) -> Option<ExprId> {
    let Some(x) = left else {
        return right;
    };
    let Some(y) = right else {
        return left;
    };
    if x == a && y == b {
        return Some(e);
    }
    let facts = q.facts[e.raw as usize];
    q.exprs.push(ExprNode {
        kind: ExprKind::And(x, y),
        qualifier: None,
        outer_col: NO_TRIGGER_OUTER_COL,
        in_main: false,
        no_alias: false,
        from_outer: false,
        hint: 0,
        json_lit: JsonLit::None,
        affinity: Affinity::None,
        register_coll: None,
        collate: None,
    });
    q.facts.push(facts);
    Some(expr_id(q.exprs.len() as u64 - 1))
}

/// Drop every `exact_rowid_bound` conjunct: the derived range enforces each
/// one exactly. `found` marks a `rowid = operand` key. A rebuilt
/// conjunction is a new node of this plan's own arena.
pub fn strip_keys(q: &mut Query, t: TableRef<'_>, e: ExprId, found: &mut bool) -> Option<ExprId> {
    if exact_rowid_bound(q, t, e) {
        if rowid_operand(q, t, e).is_some() {
            *found = true;
        }
        return None;
    }
    let ExprKind::And(a, b) = q.exprs[e.raw as usize].kind else {
        return Some(e);
    };
    let left = strip_keys(q, t, a, found);
    let right = strip_keys(q, t, b, found);
    rebuild_and(q, e, a, b, left, right)
}

/// Drop every conjunct identical to a non-NULL equality key enforced
/// by `ix`. Callers only strip when `open_scan` is guaranteed to enter `.Index`.
pub fn strip_index_eq(q: &mut Query, t: TableRef<'_>, ix: &IndexPlan, e: ExprId) -> Option<ExprId> {
    if exact_index_eq(q, t, ix, e) {
        return None;
    }
    let ExprKind::And(a, b) = q.exprs[e.raw as usize].kind else {
        return Some(e);
    };
    let left = strip_index_eq(q, t, ix, a);
    let right = strip_index_eq(q, t, ix, b);
    rebuild_and(q, e, a, b, left, right)
}

/// Drop only the exact `ExprId` conjuncts recorded in `strip`.
pub fn strip_expr_set(q: &mut Query, strip: &ExprStripSet, e: ExprId) -> Option<ExprId> {
    if expr_strip_set_contains(strip, e) {
        return None;
    }
    let ExprKind::And(a, b) = q.exprs[e.raw as usize].kind else {
        return Some(e);
    };
    let left = strip_expr_set(q, strip, a);
    let right = strip_expr_set(q, strip, b);
    rebuild_and(q, e, a, b, left, right)
}

pub fn operand_shape(
    q: &mut Query,
    schema: &Schema,
    source: &ScanSpec,
    storage: &[ColSpec],
) -> Result<PlanShape, Error> {
    let mut shape = PlanShape {
        served: false,
        access: PlanAccess::Walk,
        residual: q.filter,
    };
    if !q.value_rows.is_empty() {
        return Ok(shape);
    }
    if q.sources.len() == 1
        && (q.sources[0].on.is_some() || matches!(q.sources[0].hint, IndexHint::Force(_)))
    {
        return Ok(shape);
    }
    let t = cursor_table(schema, source, storage)?;
    let filter = q.filter;
    if let Some(f) = filter {
        let mut found = false;
        shape.residual = strip_keys(q, t, f, &mut found);
        if found {
            shape.access = PlanAccess::RowidEq;
        }
        if let Some(r) = shape.residual
            && mentions_operand(q, r)
        {
            return Ok(shape);
        }
    }
    for col in q.cols.iter() {
        if !matches!(q.exprs[col.expr.raw as usize].kind, ExprKind::Extension(_))
            && mentions_operand(q, col.expr)
        {
            return Ok(shape);
        }
    }
    shape.served = true;
    Ok(shape)
}

#[derive(Clone, Copy, Debug)]
pub struct PlanHead {
    pub narrow: Option<ExprId>,
    pub source: ScanSpec,
    pub access: PlanAccess,
}

/// Accept only operand sites the frame can serve without writing the tree.
/// Every other prepared read keeps the general per-execution binder.
pub fn select_plan(
    q: &mut Query,
    pull: Option<ScanSpec>,
    storage: &[ColSpec],
    schema: &Schema,
) -> Result<Option<PlanHead>, Error> {
    let Some(mut source) = pull else {
        return Ok(None);
    };
    if !q.subqueries.is_empty() || !q.ctes.is_empty() || !q.arms.is_empty() || !q.bounds.is_empty()
    {
        return Ok(None);
    }
    if q.has_agg || has_win(q) || !q.order.is_empty() || q.having.is_some() || q.sources.len() > 1 {
        return Ok(None);
    }
    let narrow = q.filter;
    let mut access = if source.root == 0 {
        PlanAccess::Once
    } else {
        PlanAccess::Walk
    };
    let mut param_indexed = false;
    let mut next_filter = q.filter;
    if !q.operands.is_empty() {
        let shape = operand_shape(q, schema, &source, storage)?;
        if shape.served {
            if source.root != 0
                && source.index.is_none()
                && matches!(shape.access, PlanAccess::Walk)
                && !(q.sources.len() == 1 && matches!(q.sources[0].hint, IndexHint::Table))
                && let Some(nf) = narrow
                && mentions_operand(q, nf)
                && has_disjunctive_conjunct(q, nf, 0)
                && let Some(table) = source.table.and_then(|i| schema.tables.get(i as usize))
                && !table.without_rowid
                && table.rowid_alias.is_some()
                && schema.indexes.iter().any(|ix| {
                    usable_table_index(ix, table)
                        && is_rowid_col(table_ref_of(table), ix.layout.keys[0].column)
                })
            {
                return Ok(None);
            }
            if source.root != 0 {
                access = shape.access;
            }
            next_filter = shape.residual;
        } else {
            if source.root == 0
                || q.row_order.is_some()
                || !matches!(shape.access, PlanAccess::Walk)
            {
                return Ok(None);
            }
            if !q.value_rows.is_empty()
                || q.sources.len() != 1
                || q.sources[0].on.is_some()
                || matches!(q.sources[0].hint, IndexHint::Force(_) | IndexHint::Table)
            {
                return Ok(None);
            }
            let Some(nf) = narrow else {
                return Ok(None);
            };
            if shape.residual != Some(nf) {
                return Ok(None);
            }
            for col in q.cols.iter() {
                if !matches!(q.exprs[col.expr.raw as usize].kind, ExprKind::Extension(_))
                    && mentions_operand(q, col.expr)
                {
                    return Ok(None);
                }
            }
            let t = cursor_table(schema, &source, storage)?;
            if has_clock_defaults(q, t) {
                return Ok(None);
            }
            if !t.without_rowid {
                let mut r = RowRange {
                    lo: i64::MIN,
                    hi: i64::MAX,
                };
                narrow_bound(q, t, nf, &[], &mut r);
                if r.lo != i64::MIN || r.hi != i64::MAX {
                    return Ok(None);
                }
            }
            let Some((ix, strip)) = plan_param_index(schema, q, t, nf) else {
                return Ok(None);
            };
            if has_rowid_disjunction(
                q,
                t,
                nf,
                RowRange {
                    lo: i64::MIN,
                    hi: i64::MAX,
                },
                &ix,
            ) || param_index_has_disjunction(schema, q, t, &ix, nf)
            {
                return Ok(None);
            }
            let rem = strip_expr_set(q, &strip, nf);
            if let Some(r) = rem
                && mentions_operand(q, r)
            {
                return Ok(None);
            }
            source.index = Some(ix);
            source.list_probe = RowidListProbe::Skip;
            next_filter = rem;
            access = PlanAccess::Walk;
            param_indexed = true;
        }
    }
    if !param_indexed
        && source.root != 0
        && !matches!(access, PlanAccess::RowidEq)
        && q.value_rows.is_empty()
        && q.sources.len() == 1
        && narrow.is_some_and(|e| has_disjunctive_conjunct(q, e, 0))
    {
        let t = cursor_table(schema, &source, storage)?;
        if select_secondary_disjunction(schema, q, t, source.index, MAX_INDEX_IDS)?.is_some() {
            return Ok(None);
        }
    }
    q.filter = next_filter;
    if q.operands.is_empty()
        && source.root != 0
        && let Some(f) = q.filter
        && q.value_rows.is_empty()
        && !(q.sources.len() == 1
            && (q.sources[0].on.is_some() || matches!(q.sources[0].hint, IndexHint::Force(_))))
    {
        let t = cursor_table(schema, &source, storage)?;
        let mut found = false;
        q.filter = strip_keys(q, t, f, &mut found);
    }
    if !param_indexed
        && source.root != 0
        && let Some(ix) = source.index
        && let Some(fe) = q.filter
        && q.value_rows.is_empty()
        && q.sources.len() == 1
        && q.sources[0].on.is_none()
    {
        let forced = matches!(q.sources[0].hint, IndexHint::Force(_));
        if forced || q.row_order.is_none() {
            let t = cursor_table(schema, &source, storage)?;
            let always_index = if t.without_rowid || forced {
                true
            } else if let Some(nf) = narrow
                && mentions_operand(q, nf)
            {
                false
            } else {
                let mut r = RowRange {
                    lo: i64::MIN,
                    hi: i64::MAX,
                };
                if let Some(nf) = narrow {
                    narrow_bound(q, t, nf, &[], &mut r);
                }
                r.lo != r.hi && !narrow.is_some_and(|nf| has_rowid_disjunction(q, t, nf, r, &ix))
            };
            if always_index && !has_clock_defaults(q, t) {
                q.filter = strip_index_eq(q, t, &ix, fe);
            }
        }
    }
    q.stepped = true;
    Ok(Some(PlanHead {
        narrow,
        source,
        access,
    }))
}

/// Drop names and token sites used only for binding and description so a
/// retained [[SelectPlan]] has less to tear down.
pub fn strip_plan_query(q: &mut Query) {
    q.sites = Vec::new();
    for col in q.cols.iter_mut() {
        col.label = Str::new();
        col.alias = None;
    }
    for source in q.sources.iter_mut() {
        source.name = Str::new();
        source.alias = None;
        source.using_cols = Vec::new();
    }
}

/// A general execution copies each distinct bound value once into its
/// literal pool. Keep that limit and its timing, before any page is read.
pub fn operand_budget(q: &Query, values: &[OwnedVal]) -> Result<(), Error> {
    let count = q.operands.len() as u64;
    if count == 0 {
        return Ok(());
    }
    let mut total = q.lits.len() as u64;
    let mut seen_lo: u64 = 0;
    let mut seen_hi: Vec<u64> = Vec::new();
    for i in 0..count {
        let slot = q.operands[i as usize].slot.raw as u64;
        if slot >= values.len() as u64 {
            return Err(Error::Corrupt);
        }
        let n = binding_bytes(&values[slot as usize]);
        if n == 0 {
            continue;
        }
        if count > 1 {
            if slot < 64 {
                let bit: u64 = 1 << slot;
                if (seen_lo & bit) != 0 {
                    continue;
                }
                seen_lo |= bit;
            } else {
                let hi: u64 = slot - 64;
                let word: u64 = hi >> 6u64;
                let bit: u64 = 1 << (hi & 63);
                if seen_hi.is_empty() {
                    seen_hi = vec![0; (((values.len() as u64 - 65) >> 6u64) + 1) as usize];
                }
                if (seen_hi[word as usize] & bit) != 0 {
                    continue;
                }
                seen_hi[word as usize] |= bit;
            }
        }
        if n > MAX_BUFFERED_RECORD - total.min(MAX_BUFFERED_RECORD) {
            return Err(Error::ResourceLimit);
        }
        total += n;
    }
    Ok(())
}

/// Derive this execution's bounds from the bindings. Nothing in the plan
/// changes, and `stop_frame` discards everything derived here.
pub fn start_frame(
    p: &Pager,
    schema: &Schema,
    plan: &SelectPlan,
    values: &[OwnedVal],
    c: &mut ReadCursor,
) -> Result<(), Error> {
    operand_budget(&plan.query, values)?;
    c.source.table = plan.source.table;
    c.source.list_probe = plan.source.list_probe;
    c.rowids_presence = RowidsPresence::Required;
    c.source.root = plan.source.root;
    if plan.source.index.is_some() {
        c.source.index = plan.source.index;
    } else if c.source.index.is_some() {
        c.source.index = None;
    }
    c.leaf = None;
    c.at = 0;
    c.schema_epoch = None;
    c.use_bound_lits = false;
    c.bound_lits.clear();
    if !c.rowids.is_empty() {
        c.rowids.clear();
    }
    c.fast = if p.fast_paths {
        plan.range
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
    start_cursor(
        p,
        schema,
        &plan.storage,
        &plan.query,
        plan.narrow,
        values,
        c,
    )
}

/// Reset keeps the buffers and the bindings, never a position or bound.
pub fn stop_frame(c: &mut ReadCursor) {
    c.resume = ScanResume::End;
    c.leaf = None;
    c.at = 0;
    c.schema_epoch = None;
    c.mutation = None;
    c.fast = FastRange {
        table: 0,
        root: 0,
        count: 0,
        need: 0,
        fields: [RangeField {
            slot: RANGE_ROWID,
            affinity: Affinity::Integer,
        }; 32],
    };
    if !c.ordered.is_empty() {
        c.ordered[0].park();
    }
    c.idx_key.clear();
    c.use_bound_lits = false;
    c.bound_lits.clear();
    c.primary.clear();
    c.slots.clear();
    c.target.clear();
    c.rows.clear();
    c.rowids.clear();
    c.order_rows.vals.clear();
    c.order_rows.arena.clear();
    c.order_rows.slots.clear();
    c.order_rows.width = 0;
    c.order_rows.pos = 0;
    c.order_rows.end = 0;
    c.order_rows.retained = 0;
    c.clocked_query = Vec::new();
}

/// The connection's frame, created by its first bound execution.
pub fn session_frame(frame: &mut Vec<ReadCursor>, source: &ScanSpec, cap: u64) {
    if frame.is_empty() {
        frame.push(empty_cursor(source));
    }
    frame[0].cap = cap;
}

/// Keep the read boundary identical for framed and frameless executions.
/// Stepped readers validate at delivery; writers also check before reading.
#[inline]
pub fn plan_rules(s: &mut Session, root: u32) -> Result<(), Error> {
    if !(s.pager.stepped && matches!(s.pager.lease.access, Access::Reader)) {
        watch_lease(&s.pager)?;
    }
    settle_plan_rules(s, root);
    Ok(())
}

/// The rules a frameless read of `root` (zero: no table) ends with.
#[inline]
pub fn settle_plan_rules(s: &mut Session, root: u32) {
    let result = Outcome {
        rows: 0,
        plan: if root == 0 {
            Plan::NoTable
        } else {
            Plan::TableScan
        },
        peak_rows: 0,
        changes: 0,
        total_changes: 0,
        last_insert_rowid: 0,
        used_outer: false,
        used_non_trig_outer: false,
        ran: false,
    };
    finish_read_rules(s, result);
    if root != 0 {
        ss_page_access(s);
    }
}

pub fn start_plan_in(
    p: &mut Pager,
    cat: &Catalog,
    plan: &SelectPlan,
    values: &[OwnedVal],
    frame: &mut Vec<ReadCursor>,
) -> Result<(), Error> {
    stamp_sql_clock(p);
    if plan.source.root > 1 && plan.source.root as u64 > page_count(p) {
        return Err(Error::Corrupt);
    }
    session_frame(frame, &plan.source, MAX_BUFFERED_RECORD);
    let started = start_frame(p, &cat.schema, plan, values, &mut frame[0]);
    if let Err(e) = started {
        stop_frame(&mut frame[0]);
        return Err(e);
    }
    frame[0].schema_epoch = Some(cat.epoch);
    Ok(())
}

pub fn start_plan(s: &mut Session, plan: &SelectPlan, values: &[OwnedVal]) -> Result<(), Error> {
    let Some(cat) = &s.catalog else {
        return Err(Error::Corrupt);
    };
    if !s.reading.is_empty() {
        return Err(Error::Corrupt);
    }
    start_plan_in(&mut s.pager, cat, plan, values, &mut s.frame)
}

/// A single bound site uses the literal budget computed by the binder.
/// Return None only when a full cursor is needed.
#[inline]
pub fn start_single(
    s: &mut Session,
    plan: FastSelect,
    values: &[OwnedVal],
    cell: &mut OwnedVal,
    phase: &mut StatementPhase,
) -> Result<Option<StepResult>, Error> {
    stamp_sql_clock(&mut s.pager);
    let Some(cat) = &s.catalog else {
        return Err(Error::Corrupt);
    };
    if !s.reading.is_empty() || plan.slot as u64 >= values.len() as u64 {
        return Err(Error::Corrupt);
    }
    let arg = &values[plan.slot as usize];
    let n = binding_bytes(arg);
    match plan.source {
        FastSource::Once => {
            if n > plan.budget {
                return Err(Error::ResourceLimit);
            }
            plan_rules(s, 0)?;
            // Bindings are immutable through ROW and already normalize NaNs.
            let mut bytes = 0u64;
            charge(&mut bytes, 32 + n)?;
            *phase = StatementPhase::BoundRow(plan.slot);
            Ok(Some(StepResult::Row))
        }
        FastSource::Point { root, table, field } => {
            if !point_root_current(&s.pager, &cat.schema, root, table) {
                return Err(Error::Corrupt);
            }
            if n > plan.budget {
                return Err(Error::ResourceLimit);
            }
            let key = rowid_seek(arg);
            plan_rules(s, root)?;
            let Some(k) = key else {
                *phase = StatementPhase::SingleRow;
                return Ok(Some(StepResult::Done));
            };
            match point_answer(field, k, &seek_local_rowid(&mut s.pager, root, k)?)? {
                PointAnswer::Row(v) => {
                    *cell = v;
                    *phase = StatementPhase::SingleRow;
                    Ok(Some(StepResult::Row))
                }
                PointAnswer::Absent => {
                    *phase = StatementPhase::SingleRow;
                    Ok(Some(StepResult::Done))
                }
                PointAnswer::Spilled => Ok(None),
            }
        }
    }
}

/// Whether a point plan still names its table's root inside the file.
#[inline]
pub fn point_root_current(p: &Pager, schema: &Schema, root: u32, table: u64) -> bool {
    (root as u64) <= page_count(p)
        && table < schema.tables.len() as u64
        && schema.tables[table as usize].root == root
}

/// What a point read answers from its seek. Spilled: the projected column
/// lies past the leaf, so only the full cursor can read it.
#[derive(Debug)]
pub enum PointAnswer {
    Row(OwnedVal),
    Absent,
    Spilled,
}

pub fn point_answer(field: PointField, k: i64, found: &LocalRow<'_>) -> Result<PointAnswer, Error> {
    match found {
        LocalRow::Missing => Ok(PointAnswer::Absent),
        LocalRow::Overflow(_) => {
            if matches!(field, PointField::Rowid) {
                Ok(PointAnswer::Row(OwnedVal::Int(k)))
            } else {
                Ok(PointAnswer::Spilled)
            }
        }
        LocalRow::Local(payload) => match field {
            PointField::Rowid => Ok(PointAnswer::Row(OwnedVal::Int(k))),
            PointField::Stored { slot, affinity } => {
                let v = decode_local_col(payload, slot, affinity, Val::Null)?;
                let buf = Buf {
                    row: payload,
                    lits: &[],
                    agg: &[],
                };
                let mut bytes = 0u64;
                charge(&mut bytes, 32 + val_bytes(v, buf).len() as u64)?;
                Ok(PointAnswer::Row(owned_of(v, buf)))
            }
        },
    }
}

pub fn resume_plan_in(
    p: &mut Pager,
    cat: &Catalog,
    plan: &SelectPlan,
    values: &[OwnedVal],
    frame: &mut Vec<ReadCursor>,
    cells: &mut Vec<OwnedVal>,
) -> Result<StepResult, Error> {
    if frame.len() != 1 {
        return Err(Error::Corrupt);
    }
    if frame[0].remaining == 0 || matches!(frame[0].resume, ScanResume::End) {
        frame[0].resume = ScanResume::End;
        return Ok(StepResult::Done);
    }
    if p.fast_paths && plan.range.count != 0 {
        if matches!(frame[0].resume, ScanResume::Ordered) {
            return pull_range_plan(p, cat, plan, values, &mut frame[0], cells);
        }
        if matches!(frame[0].resume, ScanResume::Index)
            && frame[0].schema_epoch == Some(cat.epoch)
            && frame[0].skip == 0
            && let Some(ix) = frame[0].source.index
            && matches!(ix.tail, IndexTail::Rowid)
        {
            return pull_index_plan(p, &cat.schema, plan, &ix, values, &mut frame[0], cells);
        }
    }
    let t = cursor_table(&cat.schema, &plan.source, &plan.storage)?;
    pull_next(p, &cat.schema, &plan.query, values, t, &mut frame[0], cells)
}

// ---- rows ---------------------------------------------------------------------
/// A bound operand projects as the value the caller bound, with the same
/// NaN rule and the same charge as a literal copy.
pub fn operand_cell(q: &Query, site: u32, values: &[OwnedVal]) -> Result<OwnedVal, Error> {
    if site as u64 >= q.operands.len() as u64 {
        return Err(Error::Corrupt);
    }
    let slot = q.operands[site as usize].slot.raw as u64;
    if slot >= values.len() as u64 {
        return Err(Error::Corrupt);
    }
    if let OwnedVal::Real(f) = &values[slot as usize]
        && (*f).is_nan()
    {
        return Ok(OwnedVal::Null);
    }
    Ok(values[slot as usize].clone())
}

/// The same resident projections serve point seeks, table scans and index
/// cursors. Charge each value before copying and never stringify it.
pub fn freeze_projection(
    q: &Query,
    row: &RowView<'_>,
    tmp: &mut Bytes,
    cap: u64,
    cells: &mut Vec<OwnedVal>,
) -> Result<u64, Error> {
    freeze_cells(q, row, &[], None, tmp, cap, cells)
}

pub fn freeze_cells(
    q: &Query,
    row: &RowView<'_>,
    values: &[OwnedVal],
    line: Option<u64>,
    tmp: &mut Bytes,
    cap: u64,
    cells: &mut Vec<OwnedVal>,
) -> Result<u64, Error> {
    let mut bytes = 0u64;
    let mut data = 0u64;
    for k in 0..q.cols.len() as u64 {
        let e = if let Some(i) = line {
            q.value_rows[i as usize][k as usize]
        } else {
            q.cols[k as usize].expr
        };
        let kind = q.exprs[e.raw as usize].kind;
        if let ExprKind::Extension(site) = kind {
            let cell = operand_cell(q, site, values)?;
            let n = binding_bytes(&cell);
            if n > cap - data {
                return Err(Error::ResourceLimit);
            }
            data += n;
            charge(&mut bytes, 32 + n)?;
            cells.push(cell);
            continue;
        }
        let v = if let ExprKind::Col(ci) = kind {
            read_col(q, row, ci, tmp)?
        } else {
            eval_expr(q, row, e, tmp)?
        };
        let buf = row.buf(q, tmp);
        let n = val_bytes(v, buf).len() as u64;
        if n > cap - data {
            return Err(Error::ResourceLimit);
        }
        data += n;
        charge(&mut bytes, 32 + n)?;
        cells.push(owned_of(v, buf));
    }
    Ok(bytes)
}

/// What one pulled row needs besides its storage: the bindings, the
/// position among VALUES rows, OFFSET still to skip and the value budget.
#[derive(Clone, Copy, Debug)]
pub struct RowArgs<'a> {
    pub values: &'a [OwnedVal],
    pub line: Option<u64>,
    pub cap: u64,
}

pub fn pull_row(
    q: &Query,
    row: &RowView<'_>,
    args: RowArgs<'_>,
    skip: &mut u64,
    tmp: &mut Bytes,
    cells: &mut Vec<OwnedVal>,
) -> Result<bool, Error> {
    tmp.clear();
    if let Some(e) = q.filter
        && !matches!(predicate(q, row, e, tmp)?, Tri::True)
    {
        return Ok(false);
    }
    if *skip > 0 {
        *skip -= 1;
        return Ok(false);
    }
    let _ = freeze_cells(q, row, args.values, args.line, tmp, args.cap, cells)?;
    Ok(true)
}

pub fn pull_local(
    q: &Query,
    args: RowArgs<'_>,
    t: TableRef<'_>,
    rowid: i64,
    payload: &[u8],
    rec: &mut Rec,
    fields: &mut LocalFields,
    skip: &mut u64,
    tmp: &mut Bytes,
    cells: &mut Vec<OwnedVal>,
    sql: SqlState,
) -> Result<bool, Error> {
    if q.need == 0 {
        let row = RowView {
            table: t,
            payload,
            rowid,
            types: &[],
            offsets: &[],
            aggs: &[],
            values: &[],
            sql,
            wins: None,
            missing: false,
        };
        return pull_row(q, &row, args, skip, tmp, cells);
    }
    if q.need <= LOCAL_FIELDS {
        fields.read(payload, q.need)?;
        let row = RowView {
            table: t,
            payload,
            rowid,
            types: &fields.types[..fields.count as usize],
            offsets: &fields.offs[..fields.count as usize],
            aggs: &[],
            values: &[],
            sql,
            wins: None,
            missing: false,
        };
        return pull_row(q, &row, args, skip, tmp, cells);
    }
    rec_fill(payload, q.need, rec)?;
    let row = RowView {
        table: t,
        payload,
        rowid,
        types: &rec.types,
        offsets: &rec.offs,
        aggs: &[],
        values: &[],
        sql,
        wins: None,
        missing: false,
    };
    pull_row(q, &row, args, skip, tmp, cells)
}

pub fn pull_record(
    p: &mut Pager,
    q: &Query,
    args: RowArgs<'_>,
    t: TableRef<'_>,
    page: &[u8],
    cell: TableCell,
    rec: &mut Rec,
    bytes: &mut Bytes,
    skip: &mut u64,
    tmp: &mut Bytes,
    cells: &mut Vec<OwnedVal>,
    sql: SqlState,
) -> Result<bool, Error> {
    let tail = load_row(p, page, cell, q, rec, bytes)?;
    let row = RowView {
        table: t,
        payload: row_payload(page, cell, tail, bytes),
        rowid: cell.rowid,
        types: &rec.types,
        offsets: &rec.offs,
        aggs: &[],
        values: &[],
        sql,
        wins: None,
        missing: false,
    };
    pull_row(q, &row, args, skip, tmp, cells)
}

pub fn index_record_cmp(
    payload: &[u8],
    keys: &[IndexKey],
    target: &[OwnedVal],
    rec: &mut Rec,
) -> Result<Ordering, Error> {
    rec_fill(payload, keys.len() as u64, rec)?;
    let buf = Buf {
        row: payload,
        lits: b"",
        agg: b"",
    };
    for j in 0..keys.len() as u64 {
        let v = rec_val(payload, rec, j)?;
        let ord = compare_val_owned(v, buf, &target[j as usize], keys[j as usize].coll);
        if !matches!(ord, Ordering::Equal) {
            return Ok(if keys[j as usize].desc {
                flip_ord(ord)
            } else {
                ord
            });
        }
    }
    Ok(Ordering::Equal)
}
