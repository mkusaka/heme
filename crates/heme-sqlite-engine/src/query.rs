pub mod aggregate;
pub mod compound;
pub mod ctes;
pub mod exec;
pub mod fast_scan;
pub mod group_scan;
pub mod index;
pub mod join;
pub mod local_scan;
pub mod pushdown;
pub mod relation;
pub mod results;
pub mod subquery;
pub mod topk;
pub mod window;
pub use aggregate::*;
pub use compound::*;
pub use ctes::*;
pub use exec::*;
pub use fast_scan::*;
pub use group_scan::*;
pub use index::*;
pub use join::*;
pub use local_scan::*;
pub use pushdown::*;
pub use relation::*;
pub use results::*;
pub use subquery::*;
pub use topk::*;
pub use window::*;

use crate::*;

/// A nested SELECT hands typed rows to its parent, never TSV. NULL, empty text,
/// embedded NULs, integer precision and BLOBs all survive this boundary.
#[derive(Debug)]
pub struct Relation {
    pub pull: Option<ScanSpec>,
    pub rowids: Vec<i64>,
    pub rowids_presence: RowidsPresence,
    pub storage: Vec<ColSpec>,
    pub outer: Option<u64>,
    pub cols: Vec<ColSpec>,
    pub set_coll: Vec<Option<Collation>>,
    pub in_coll: Vec<Collation>,
    pub in_explicit: Vec<bool>,
    pub in_agg_ep: Vec<bool>,
    pub in_aff: Vec<Affinity>,
    pub col_kind: Vec<ColAffKind>,
    pub values_shape: ValuesShape,
    pub values_merged_rows: Vec<bool>,
    pub values_later_coll: bool,
    pub is_multi_values: bool,
    pub is_compound: bool,
    pub rows: Vec<OutRow>,
    pub row_errs: Vec<RowErr>,
    pub poison_errs: Vec<KeyErr>,
    pub ordered: OrderRows,
    pub order_keys: Vec<CompoundOrderKey>,
    pub order_wrapped_values: bool,
    pub fts_missing: Vec<i64>,
    pub retained: u64,
    pub skipped: u64,
}

#[inline]
pub fn relation() -> Relation {
    Relation {
        cols: Vec::new(),
        set_coll: Vec::new(),
        in_coll: Vec::new(),
        rows: Vec::new(),
        pull: None,
        rowids: Vec::new(),
        rowids_presence: RowidsPresence::Required,
        storage: Vec::new(),
        outer: None,
        in_explicit: Vec::new(),
        in_agg_ep: Vec::new(),
        in_aff: Vec::new(),
        col_kind: Vec::new(),
        values_shape: ValuesShape::None,
        values_merged_rows: Vec::new(),
        values_later_coll: false,
        is_multi_values: false,
        is_compound: false,
        row_errs: Vec::new(),
        poison_errs: Vec::new(),
        ordered: OrderRows {
            vals: Vec::new(),
            arena: Vec::new(),
            slots: Vec::new(),
            width: 0,
            pos: 0,
            end: 0,
            retained: 0,
        },
        order_keys: Vec::new(),
        order_wrapped_values: false,
        fts_missing: Vec::new(),
        retained: 0,
        skipped: 0,
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Destination {
    Tsv,
    Typed,
    Discard,
}

#[derive(Clone, Copy, Debug)]
pub enum KeyProj {
    None,
    Replace(ExprId),
    Append(ExprId),
}

#[derive(Clone, Copy, Debug)]
pub struct Run<'a> {
    pub destination: Destination,
    pub header: bool,
    pub pull: bool,
    pub exists_only: bool,
    /// Caller-vouched secondary-index consistency (only from trusted writer sessions).
    pub trusted_indexes: bool,
    pub depth: u64,
    /// For decorrelated subqueries, replace (`Exists`/`SelfIn`) or append
    /// (`Scalar`/`RowScalar`) the correlation key column after `bind_query` so star
    /// expansion, projection aliases, and `ORDER BY` ordinals validate against the
    /// original projection width first.
    pub key_proj: KeyProj,
    /// Outer equality predicates forwarded into a `UNION ALL` compound source.
    pub pushed: PushedRef<'a>,
}

pub fn column_label(c: &ProjCol) -> Str {
    if let Some(name) = &c.alias {
        Str::from(name.as_str())
    } else {
        Str::from(c.label.as_str())
    }
}

pub fn result_column(name: Str, aff: Affinity, coll: Collation, slot: u64) -> ColSpec {
    ColSpec {
        name,
        decl: Str::default(),
        affinity: aff,
        coll,
        slot: slot as i64,
        dflt: Dflt::None,
        pk: false,
        integer_pk: false,
        generated_virtual: false,
        has_coll: true,
        source: 0,
        visibility: Visibility::Visible,
        not_null: false,
        dflt_text: None,
        generated: false,
        generated_expr: Str::new(),
        autoincrement: false,
        is_json_tvf_val: false,
    }
}

pub fn schema_columns() -> Vec<ColSpec> {
    let mut cols: Vec<ColSpec> = Vec::new();
    for &name in ["type", "name", "tbl_name", "rootpage", "sql"].iter() {
        let numeric = cols.len() == 3;
        let mut col = result_column(
            Str::from(name),
            if numeric {
                Affinity::Integer
            } else {
                Affinity::Text
            },
            Collation::Binary,
            cols.len() as u64,
        );
        col.decl = if numeric { "INT" } else { "TEXT" }.into();
        cols.push(col);
    }
    cols
}

// The CLI emits a header with the first row, never for an empty result.
pub fn put_header(q: &Query, out: &mut Output) -> Result<(), Error> {
    for i in 0..q.cols.len() as u64 {
        if i > 0 {
            put_byte(out, b'\t')?;
        }
        put_bytes(out, column_label(&q.cols[i as usize]).as_bytes())?;
    }
    put_byte(out, b'\n')
}

pub fn describe(q: &Query, t: TableRef<'_>, rel: &mut Relation) {
    for i in 0..q.cols.len() as u64 {
        let c = &q.cols[i as usize];
        let node = q.exprs[c.expr.raw as usize];
        let f = q.facts[c.expr.raw as usize];
        let def = if f.explicit.is_some() {
            f.explicit
        } else {
            f.declared
        };
        let col_coll = def.unwrap_or(Collation::Binary);
        let mut spec = result_column(column_label(c), f.aff, col_coll, i);
        spec.has_coll = def.is_some();
        if node.collate.is_none() {
            match node.kind {
                ExprKind::Col(ci) if (ci as u64) < t.cols.len() as u64 => {
                    spec.decl = t.cols[ci as usize].decl.clone();
                }
                ExprKind::Rowid => {
                    spec.decl = if let Some(ci) = t.rowid_alias
                        && (ci as u64) < t.cols.len() as u64
                    {
                        t.cols[ci as usize].decl.clone()
                    } else {
                        "INTEGER".into()
                    };
                }
                _ => {}
            }
        }
        rel.cols.push(spec);
        rel.col_kind.push(col_aff_kind_of(q, c.expr, 0));
    }
}

/// Combine multi-row `VALUES` column affinities and record `rel.values_shape`.
/// Outside views and prior to any `WITH` clause in the statement, SQLite collapses
/// adjacent plain rows (`k >= 2`) into one `SCAN k-ROW VALUES CLAUSE` arm whose
/// column kind is untyped (`None`, `Blob`) rather than the literals' runtime category.
/// Returns the final arm's row index.
pub fn describe_values(q: &Query, merge_runs: bool, rel: &mut Relation) -> u64 {
    let m = q.value_rows.len() as u64;
    rel.values_merged_rows = vec![false; m as usize];
    let mut i: u64 = 0;
    let mut last_meta: u64 = 0;
    let mut last_merged = false;
    let mut arms: u64 = 0;
    while i < m {
        let j: u64 = if merge_runs && i < q.values_no_merge_from {
            values_next_run(q, i)
        } else {
            i + 1
        };
        let merged = j > i + 1;
        if merged {
            for r in i..j {
                rel.values_merged_rows[r as usize] = true;
            }
        }
        for k in 0..rel.cols.len() as u64 {
            let (ra, rk) = if merged {
                (Affinity::None, ColAffKind::Blob)
            } else if k < q.value_rows[i as usize].len() as u64 {
                let e = q.value_rows[i as usize][k as usize];
                (q.facts[e.raw as usize].aff, col_aff_kind_of(q, e, 0))
            } else {
                continue;
            };
            if arms == 0 {
                rel.cols[k as usize].affinity = ra;
                rel.col_kind[k as usize] = rk;
            } else {
                let (aff, kind) = merge_col_affinity(
                    rel.cols[k as usize].affinity,
                    rel.col_kind[k as usize],
                    ra,
                    rk,
                );
                rel.cols[k as usize].affinity = aff;
                rel.col_kind[k as usize] = kind;
            }
        }
        last_meta = i;
        last_merged = merged;
        i = j;
        arms += 1;
    }
    rel.values_shape = if arms == 1 {
        if last_merged {
            ValuesShape::SingleRun
        } else {
            ValuesShape::MultiArm
        }
    } else if last_merged {
        ValuesShape::MultiArmTailRun
    } else {
        ValuesShape::MultiArm
    };
    last_meta
}

pub fn finish(
    q: &Query,
    t: TableRef<'_>,
    plan: Plan,
    mode: Run<'_>,
    mut acc: Acc,
    rel: &mut Relation,
    out: &mut Output,
) -> Result<Outcome, Error> {
    if q.stream {
        return Ok(Outcome {
            plan,
            rows: acc.visible,
            peak_rows: 0,
            changes: 0,
            total_changes: 0,
            last_insert_rowid: 0,
            used_outer: false,
            used_non_trig_outer: false,
            ran: false,
        });
    }
    if q.has_agg {
        finish_groups(q, t, &mut acc.buckets, &mut acc.results)?;
    }
    if has_win(q) {
        finish_windows(q, t, &mut acc.tmp, &mut acc.results)?;
    }
    let peak: u64 = acc.buckets.groups.len() as u64 + acc.results.peak;
    if !q.order.is_empty() {
        sort_results(q, &mut acc.results.rows)?;
    }
    let retained = acc.results.retained;
    let skipped = acc.results.skipped;
    let row_errs = acc.results.row_errs;
    let poison_errs = acc.results.poison_errs;
    let shown = deliver(
        q,
        mode,
        acc.results.rows,
        retained,
        skipped,
        !q.order.is_empty(),
        rel,
        out,
    )?;
    if matches!(mode.destination, Destination::Typed) && q.defer_key_err {
        rel.row_errs = row_errs;
        rel.poison_errs = poison_errs;
    }
    Ok(Outcome {
        plan,
        rows: shown,
        peak_rows: peak,
        changes: 0,
        total_changes: 0,
        last_insert_rowid: 0,
        used_outer: false,
        used_non_trig_outer: false,
        ran: false,
    })
}

/// Hand the window OFFSET and LIMIT select from finished `rows` to the
/// caller, moving typed rows rather than copying them. `keyed` rows carry
/// sort keys, which a typed row sheds; `retained` is the sum of row charges,
/// and `skipped` counts leading rows elided by `skip_proj`.
pub fn deliver(
    q: &Query,
    mode: Run<'_>,
    mut rows: Vec<OutRow>,
    retained: u64,
    skipped: u64,
    keyed: bool,
    rel: &mut Relation,
    out: &mut Output,
) -> Result<u64, Error> {
    let n = rows.len() as u64;
    let consumed: u64 = if skipped < q.offset {
        skipped
    } else {
        q.offset
    };
    let rem_offset: u64 = q.offset - consumed;
    let mut pass_skip: u64 = skipped - consumed;
    let start: u64 = if rem_offset < n { rem_offset } else { n };
    let mut end = n;
    if let Some(want) = q.limit {
        if want <= pass_skip {
            pass_skip = want;
            end = start;
        } else if want - pass_skip < n - start {
            end = start + (want - pass_skip);
        }
    }
    if matches!(mode.destination, Destination::Typed) {
        rel.skipped += pass_skip;
    }
    if matches!(mode.destination, Destination::Typed)
        && start == 0
        && end == n
        && !q.distinct
        && !keyed
    {
        // With no DISTINCT keys, retained is precisely the sum of row charges.
        charge(&mut rel.retained, retained)?;
        heme_rt::append_move(&mut rel.rows, rows);
    } else if matches!(mode.destination, Destination::Typed) {
        rows.truncate(end as usize);
        while rows.len() as u64 > start {
            let Some(mut row) = rows.pop().ok_or(NotFound {}).ok() else {
                return Err(Error::Corrupt);
            };
            charge(&mut rel.retained, row.bytes)?;
            row.keys.clear();
            rel.rows.push(row);
        }
        rel.rows.reverse();
    } else {
        if mode.header && end > start {
            put_header(q, out)?;
        }
        for i in start..end {
            render_row_vals(&rows[i as usize], out)?;
        }
    }
    let shown: u64 = end - start;
    if matches!(mode.destination, Destination::Typed) {
        return Ok(pass_skip + shown);
    }
    Ok(shown)
}

/// Deliver the OFFSET/LIMIT window of flat sorted `rows` in `slots` order.
/// Pulled typed reads adopt `rows` directly; other typed callers materialize
/// only the kept window; TSV callers render cells straight from `rows.arena`.
pub fn deliver_flat(
    q: &Query,
    mode: Run<'_>,
    mut rows: OrderRows,
    rel: &mut Relation,
    out: &mut Output,
) -> Result<u64, Error> {
    let n = rows.slots.len() as u64;
    let start = if q.offset < n { q.offset } else { n };
    let mut end = n;
    if let Some(want) = q.limit
        && want < n - start
    {
        end = start + want;
    }
    let w = rows.width;
    if matches!(mode.destination, Destination::Typed) {
        if mode.pull && mode.depth == 0 {
            if start == 0 && end == n {
                charge(&mut rel.retained, rows.retained)?;
            } else {
                for i in start..end {
                    let base = rows.slots[i as usize].idx as u64 * w;
                    let mut bytes = 112u64;
                    for j in 0..w {
                        charge(
                            &mut bytes,
                            32 + order_cell_extra_bytes(rows.vals[(base + j) as usize]),
                        )?;
                    }
                    charge(&mut rel.retained, bytes)?;
                }
            }
            rows.pos = start;
            rows.end = end;
            rel.ordered = rows;
        } else {
            let arena = &rows.arena;
            rel.rows.reserve((end - start) as usize);
            for i in start..end {
                let base = rows.slots[i as usize].idx as u64 * w;
                let mut vals = Vec::with_capacity(w as usize);
                let mut bytes = 112u64;
                for j in 0..w {
                    let v = order_cell_to_owned(rows.vals[(base + j) as usize], arena);
                    charge(&mut bytes, 32 + binding_bytes(&v))?;
                    vals.push(v);
                }
                charge(&mut rel.retained, bytes)?;
                rel.rows.push(OutRow {
                    vals,
                    keys: Vec::new(),
                    ord: 0,
                    bytes,
                    col0_json: false,
                });
            }
        }
    } else {
        let arena = &rows.arena;
        if mode.header && end > start {
            put_header(q, out)?;
        }
        for i in start..end {
            let base = rows.slots[i as usize].idx as u64 * w;
            for j in 0..w {
                if j > 0 {
                    put_byte(out, b'\t')?;
                }
                push_order_cell(rows.vals[(base + j) as usize], arena, out)?;
            }
            put_byte(out, b'\n')?;
        }
    }
    Ok(end - start)
}

pub fn emit_count_star(
    q: &Query,
    mode: Run<'_>,
    n: u64,
    rel: &mut Relation,
    out: &mut Output,
) -> Result<Outcome, Error> {
    if matches!(mode.destination, Destination::Typed) {
        let mut row = bare_row();
        row.vals.push(OwnedVal::Int(n as i64));
        charge(&mut row.bytes, 32)?;
        charge(&mut rel.retained, row.bytes)?;
        rel.rows.push(row);
        return Ok(Outcome {
            rows: 1,
            plan: Plan::CountStar,
            peak_rows: 1,
            changes: 0,
            total_changes: 0,
            last_insert_rowid: 0,
            used_outer: false,
            used_non_trig_outer: false,
            ran: false,
        });
    }
    if mode.header {
        put_header(q, out)?;
    }
    let at = out.buf.len() as u64;
    push_u64_text(&mut out.buf, n);
    out.settle_number(at)?;
    put_byte(out, b'\n')?;
    Ok(Outcome {
        rows: 1,
        plan: Plan::CountStar,
        peak_rows: 0,
        changes: 0,
        total_changes: 0,
        last_insert_rowid: 0,
        used_outer: false,
        used_non_trig_outer: false,
        ran: false,
    })
}

pub fn pick_count_index(s: &Schema, q: &Query, t: TableRef<'_>) -> u32 {
    let mut ix_root: u32 = 0;
    let mut best_rank: u64 = 0;
    for ix in s.indexes.iter() {
        if !name_eq(&ix.table, &q.sources[0].name) || !ix.predicate.is_empty() || ix.root < 2 {
            continue;
        }
        if ix.layout.arity == 0 || ix.layout.keys.len() as u64 != ix.layout.arity {
            continue;
        }
        let rank: u64 = if ix.layout.keys.len() == 1
            && (ix.layout.keys[0].column as u64) < t.cols.len() as u64
        {
            if matches!(
                column_affinity(t, ix.layout.keys[0].column),
                Affinity::Integer
            ) {
                3
            } else {
                2
            }
        } else {
            1
        };
        if rank > best_rank {
            best_rank = rank;
            ix_root = ix.root;
        }
    }
    ix_root
}

pub fn run_bound(
    p: &mut Pager,
    q: &mut Query,
    t: TableRef<'_>,
    s: &Schema,
    env: &mut Scope<'_>,
    ids: &[u64],
    mode: Run<'_>,
    rel: &mut Relation,
    out: &mut Output,
) -> Result<Outcome, Error> {
    fts_reject_unlowered_pre(q, s, env)?;
    if q.has_per_row_sub || q.has_empty_in_sub {
        validate_per_row_subs(p, q, t, s, env, mode.depth + 1)?;
    }
    for set in q.sets.iter_mut() {
        set.hash_key = env.hash_key;
    }
    bind_query(q, t)?;
    if !env.used_nondet && query_exprs_nondet(q) {
        env.used_nondet = true;
    }
    if !rel.order_keys.is_empty() {
        {
            let wrapped_values = rel.order_wrapped_values;
            match_compound_order(q, s, t, wrapped_values, &mut rel.order_keys)
        }?;
    }
    match mode.key_proj {
        KeyProj::Replace(key_expr) => {
            if mode.exists_only {
                q.order.clear();
                q.row_order = None;
            }
            q.cols.clear();
            q.cols.push(ProjCol {
                expr: key_expr,
                alias: None,
                is_star: false,
                label: Str::new(),
            });
            record_need(q, key_expr, false);
        }
        KeyProj::Append(key_expr) => {
            q.cols.push(ProjCol {
                expr: key_expr,
                alias: None,
                is_star: false,
                label: Str::new(),
            });
            {
                let sample = q.has_agg;
                record_need(q, key_expr, sample)
            };
        }
        KeyProj::None => {
            if mode.exists_only {
                suppress_exists_projection(q);
            }
        }
    }
    reject_indexed_between(t, q)?;
    if q.defer_key_err
        && let Some(fe) = q.filter
        && expr_may_fail_mode(q, fe, t.cols, 0, false)
    {
        q.defer_filter = Some(fe);
        q.filter = None;
    }
    let mut index = choose_index(s, q, t)?;
    // Drop an unforced order-only secondary scan whose LIMIT + OFFSET exceeds
    // probe_budget so we neither waste index probes nor bypass fast_topk.
    if let Some(ix) = index
        && matches!(ix.access, IndexAccess::All)
        && !matches!(ix.tail, IndexTail::Clustered(_))
        && !matches!(q.sources[0].hint, IndexHint::Force(_))
        && trim_index_order(s, q, t, &ix, probe_budget(p)).is_none()
    {
        index = None;
    }
    let last_vr = q.value_rows.len() as u64;
    let mut tail_row: u64 = 0;
    if matches!(mode.destination, Destination::Typed) {
        describe(q, t, rel);
        if last_vr > 1 {
            tail_row = describe_values(q, !env.no_values_merge, rel);
        }
    }
    // Only a nested result needs the extra comparison vectors for sets and IN.
    if matches!(mode.destination, Destination::Typed) && mode.depth > 0 {
        let single_run = last_vr > 1 && matches!(rel.values_shape, ValuesShape::SingleRun);
        if last_vr > 1 {
            rel.is_compound = !single_run;
            rel.is_multi_values = true;
        }
        for i in 0..rel.cols.len() as u64 {
            let c = &rel.cols[i as usize];
            rel.set_coll
                .push(if c.has_coll { Some(c.coll) } else { None });
            if single_run {
                rel.in_aff.push(Affinity::None);
                rel.in_coll.push(Collation::Binary);
                rel.in_explicit.push(false);
                rel.in_agg_ep.push(false);
            } else if last_vr > 1 && i < q.value_rows[tail_row as usize].len() as u64 {
                let vf = q.facts[q.value_rows[tail_row as usize][i as usize].raw as usize];
                rel.in_aff.push(vf.aff);
                rel.in_coll.push(
                    vf.explicit
                        .unwrap_or_else(|| vf.declared.unwrap_or(Collation::Binary)),
                );
                rel.in_explicit.push(vf.ep_collate);
                rel.in_agg_ep.push(false);
            } else {
                let is_exp = i < q.cols.len() as u64
                    && q.facts[q.cols[i as usize].expr.raw as usize].ep_collate;
                let agg_ep = i < q.cols.len() as u64
                    && q.facts[q.cols[i as usize].expr.raw as usize].aggregate
                    && {
                        let e = q.cols[i as usize].expr;
                        expr_has_ep_coll_incl_agg(q, e, 0)
                    };
                rel.in_aff.push(c.affinity);
                rel.in_coll.push(c.coll);
                rel.in_explicit.push(is_exp);
                rel.in_agg_ep.push(agg_ep);
            }
        }
        if last_vr > 1 {
            for r in 0..last_vr {
                for i in 0..rel.cols.len() as u64 {
                    if i < q.value_rows[r as usize].len() as u64 {
                        let vf = q.facts[q.value_rows[r as usize][i as usize].raw as usize];
                        if matches!(vf.explicit, Some(ec) if !matches!(ec, Collation::Binary))
                            || matches!(vf.declared, Some(dc) if !matches!(dc, Collation::Binary))
                            || (r > 0 && (vf.explicit.is_some() || vf.ep_collate))
                        {
                            rel.values_later_coll = true;
                        }
                    }
                }
            }
        }
    }
    // `open_scan` skips unforced secondary indexes when `row_order` is set and
    // cannot reorder index entries by rowid, so keep rowid-ordered indexed reads
    // off the direct pull path and let `probe_physical_index` hand sorted,
    // deduplicated rowids to the pull cursor (falling back to a lazy table pull
    // if an unforced probe hits `probe_budget`), avoiding eager `MAX_RETAINED` buffering.
    let want_pull =
        mode.pull && mode.depth == 0 && q.stream && ids.is_empty() && !q.has_per_row_sub;
    let row_ord_ix = q.row_order.is_some() && index.is_some();
    let disj_pull = !matches!(env.pass, ReadPass::Describe(_))
        && want_pull
        && !row_ord_ix
        && t.root != 0
        && !t.without_rowid
        && q.filter
            .is_some_and(|fe| has_disjunctive_conjunct(q, fe, 0));
    let can_pull = want_pull && !row_ord_ix && !disj_pull;
    // A prepared read binds its cursor source once. Nested results still
    // need the execution scope, so they describe only.
    if matches!(env.pass, ReadPass::Describe(_))
        && (!can_pull || !q.subqueries.is_empty() || !q.ctes.is_empty() || !q.arms.is_empty())
    {
        return Ok(ss_none());
    }
    q.stepped = matches!(env.pass, ReadPass::Execute(_));
    if q.limit == Some(0) {
        return Ok(Outcome {
            rows: 0,
            plan: Plan::LimitZero,
            peak_rows: 0,
            changes: 0,
            total_changes: 0,
            last_insert_rowid: 0,
            used_outer: false,
            used_non_trig_outer: false,
            ran: false,
        });
    }
    if env.describe_only {
        return Ok(ss_none());
    }
    let mut empty_ids: Vec<u64> = Vec::new();
    if !ids.is_empty() && !eval_eager_tvfs(q, t, env, ids)? {
        empty_ids.reserve(ids.len());
        for &id in ids.iter() {
            let mut er = relation();
            er.cols = env.tables[id as usize].cols.clone();
            empty_ids.push(store_table(env, er)?);
        }
    }
    let run_ids = if !empty_ids.is_empty() {
        &empty_ids
    } else {
        ids
    };
    if can_pull {
        let table = if t.root > 1 {
            s.table_index(&q.sources[0].name)
        } else {
            None
        };
        rel.pull = Some(ScanSpec {
            list_probe: RowidListProbe::Allow,
            root: t.root,
            table,
            index,
        });
        q.stream = false;
        q.need_cmp = q.need;
        apply_slot_demand(q, t);
        return Ok(Outcome {
            rows: 0,
            plan: if t.root == 0 {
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
        });
    }
    if matches!(mode.destination, Destination::Typed) {
        q.stream = false;
        q.need_cmp = q.need;
    }
    if p.fast_paths
        && mode.trusted_indexes
        && mode.depth == 0
        && t.root >= 2
        && !t.without_rowid
        && !q.has_per_row_sub
        && let Some(ix) = index
        && is_count_star_eq(q, &ix)
    {
        let n: u64 = count_index_eq(p, &ix, &q.lits)?;
        return emit_count_star(q, mode, n, rel, out);
    }
    if p.fast_paths
        && t.root != 0
        && !t.without_rowid
        && index.is_none()
        && !q.has_per_row_sub
        && is_count_star(q)
    {
        let ix_root: u32 = if mode.trusted_indexes
            && mode.depth == 0
            && t.root >= 2
            && q.defer_filter.is_none()
            && !q.defer_key_err
            && !matches!(q.sources[0].hint, IndexHint::Table)
        {
            pick_count_index(s, q, t)
        } else {
            0
        };
        let n: u64 = if ix_root >= 2 {
            count_index_cells(p, ix_root)?
        } else {
            count_cells(p, t.root)?
        };
        return emit_count_star(q, mode, n, rel, out);
    }
    apply_slot_demand(q, t);
    if want_pull && !can_pull && t.root != 0 && !t.without_rowid {
        let table = if t.root > 1 {
            s.table_index(&q.sources[0].name)
        } else {
            None
        };
        let fb = if row_ord_ix {
            ProbeFallback::ProbeIndex
        } else {
            ProbeFallback::StreamIndex
        };
        let probed = probe_physical_index(p, q, t, s, index, fb)?;
        match probed {
            IndexProbeResult::Empty(range) => {
                return Ok(Outcome {
                    rows: 0,
                    plan: Plan::RowidRange(range),
                    peak_rows: 0,
                    changes: 0,
                    total_changes: 0,
                    last_insert_rowid: 0,
                    used_outer: false,
                    used_non_trig_outer: false,
                    ran: false,
                });
            }
            IndexProbeResult::Point(key) => {
                rel.pull = Some(ScanSpec {
                    list_probe: RowidListProbe::Allow,
                    root: t.root,
                    table,
                    index: None,
                });
                return Ok(Outcome {
                    rows: 0,
                    plan: Plan::RowidSeek(key),
                    peak_rows: 0,
                    changes: 0,
                    total_changes: 0,
                    last_insert_rowid: 0,
                    used_outer: false,
                    used_non_trig_outer: false,
                    ran: false,
                });
            }
            IndexProbeResult::Rowids {
                ids: probed_ids,
                plan,
                presence,
                ..
            } => {
                rel.rowids_presence = presence;
                if probed_ids.is_empty() {
                    return Ok(Outcome {
                        rows: 0,
                        plan,
                        peak_rows: 0,
                        changes: 0,
                        total_changes: 0,
                        last_insert_rowid: 0,
                        used_outer: false,
                        used_non_trig_outer: false,
                        ran: false,
                    });
                }
                rel.pull = Some(ScanSpec {
                    root: t.root,
                    table,
                    index: None,
                    list_probe: RowidListProbe::Allow,
                });
                rel.rowids = probed_ids;
                return Ok(Outcome {
                    rows: 0,
                    plan,
                    peak_rows: 0,
                    changes: 0,
                    total_changes: 0,
                    last_insert_rowid: 0,
                    used_outer: false,
                    used_non_trig_outer: false,
                    ran: false,
                });
            }
            IndexProbeResult::Fallback(_) => {
                rel.pull = Some(ScanSpec {
                    root: t.root,
                    table,
                    list_probe: RowidListProbe::Skip,
                    index: if row_ord_ix { None } else { index },
                });
                return Ok(Outcome {
                    rows: 0,
                    plan: Plan::TableScan,
                    peak_rows: 0,
                    changes: 0,
                    total_changes: 0,
                    last_insert_rowid: 0,
                    used_outer: false,
                    used_non_trig_outer: false,
                    ran: false,
                });
            }
        }
    }
    if q.order.is_empty() && !q.distinct && !has_win(q) && q.offset > 0 && q.skip_proj == 0 {
        q.skip_proj = q.offset;
    }
    if q.value_rows.len() > 1 && !matches!(mode.destination, Destination::Typed) {
        q.skip_proj = 0;
    }
    if q.has_per_row_sub {
        return run_correlated_rows(p, q, t, s, env, run_ids, index, mode, rel, out);
    }
    run_plan(p, q, t, s, env, run_ids, index, mode, rel, out)
}

pub fn try_fast_agg(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    mode: Run<'_>,
    hash_key: SipKey,
    rel: &mut Relation,
    out: &mut Output,
) -> Result<Option<Outcome>, Error> {
    if has_win_syntax(q) {
        return Ok(None);
    }
    match fast_agg_with_key(p, q, t, mode, hash_key, rel, out)? {
        FastAggRun::Done(done) => Ok(Some(done)),
        FastAggRun::Ineligible => group_scan_with_key(p, q, t, mode, hash_key, rel, out),
        FastAggRun::BailToGeneric => Ok(None),
    }
}

pub fn run_plan(
    p: &mut Pager,
    q: &mut Query,
    t: TableRef<'_>,
    s: &Schema,
    env: &mut Scope<'_>,
    ids: &[u64],
    index: Option<IndexPlan>,
    mode: Run<'_>,
    rel: &mut Relation,
    out: &mut Output,
) -> Result<Outcome, Error> {
    // Both execution modes seek the rightmost rowid before trying fast aggregation.
    if q.has_agg
        && index.is_none()
        && ids.is_empty()
        && t.root != 0
        && !t.without_rowid
        && matches!(single_max_target(q, t), Some(MaxTarget::Rowid))
        && !matches!(q.sources[0].hint, IndexHint::Force(_))
    {
        let mut acc = accumulator_with_key(q, mode.header, env.hash_key);
        let spec = if t.root == 1 {
            schema_tree()
        } else {
            TreeSpec {
                id: TreeId { raw: 0 },
                root: PageId { raw: t.root },
                kind: TreeKind::Rowids(TableId { raw: 0 }),
                slots: Vec::new(),
                order: Vec::new(),
                unique: UniquePrefix::None,
                partial: None,
            }
        };
        let plan = if let Some(rid) = tr_max_rowid(p, &spec)? {
            let row = RowView {
                table: t,
                payload: b"",
                types: &[],
                offsets: &[],
                values: &[],
                aggs: &[],
                rowid: rid,
                sql: live_sql(p),
                wins: None,
                missing: false,
            };
            emit(p, q, &row, no_tail(), &mut acc, out)?;
            Plan::RowidSeek(rid)
        } else {
            Plan::RowidRange(RowRange { lo: 1, hi: 0 })
        };
        return finish(q, t, plan, mode, acc, rel, out);
    }
    // A plain numeric ORDER BY with a bounded LIMIT compares unboxed keys and
    // materializes only the winners; any shape it cannot prove falls through.
    if p.fast_paths && !q.defer_key_err && index.is_none() && t.root != 0 && !t.without_rowid {
        if let Some(done) = fast_topk(p, q, t, mode, rel, out)? {
            return Ok(done);
        }
        // Aggregation may accelerate a table walk (or a table-walk fallback after
        // an unforced index probe exhausts `probe_budget`), never override an index.
        // A late bail from the register scan goes straight to the general executor.
        if q.has_agg
            && let Some(done) = try_fast_agg(p, q, t, mode, env.hash_key, rel, out)?
        {
            return Ok(done);
        }
    }
    let mut acc = accumulator_with_key(q, mode.header, env.hash_key);
    let mut wr_disj = None;
    if t.without_rowid && q.filter.is_some_and(|e| has_disjunctive_conjunct(q, e, 0)) {
        let forced = q
            .sources
            .first()
            .is_some_and(|s| matches!(s.hint, IndexHint::Force(_)));
        let max_keys = if forced {
            MAX_INDEX_IDS
        } else {
            probe_budget(p)
        };
        choose_index_with(
            s,
            q,
            t,
            Some(DisjunctiveLimit {
                max_keys,
                dedup: KeyDedup::UniqueLiteralClass,
            }),
            index,
            &mut wr_disj,
        )?;
    }
    let plan = if let Some(d) = wr_disj {
        let mut reported = Plan::IndexEq;
        for i in 0..d.values.len() {
            if acc.stopped {
                break;
            }
            let got = scan_secondary(p, q, t, s, &disjunctive_subplan(&d, i), &mut acc, out)?;
            if i == 0 {
                reported = got
            }
        }
        reported
    } else if t.without_rowid
        && let Some(ix) = index
    {
        match scan_secondary(p, q, t, s, &ix, &mut acc, out) {
            Err(Error::Unsupported)
                if !matches!(q.sources[0].hint, IndexHint::Force(_))
                    && q.has_agg
                    && matches!(ix.access, IndexAccess::All)
                    && !matches!(ix.tail, IndexTail::Clustered(_))
                    && acc.seen == 0 =>
            {
                scan_primary(p, q, t, &mut acc, out)?;
                Plan::PrimaryIndex
            }
            result => result?,
        }
    } else if t.without_rowid {
        let mut trimmed_primary = false;
        if t.root >= 2
            && q.filter.is_none()
            && q.sources.len() == 1
            && !matches!(q.sources[0].hint, IndexHint::Table)
            && let Some(ti) = s.table_index(&q.sources[0].name)
            && let Some(cluster) = &s.tables[ti as usize].cluster
            && cluster.ordered
            && !cluster.terms.is_empty()
        {
            let cplan = IndexPlan {
                tail: IndexTail::Clustered(ti),
                root: t.root,
                arity: cluster.terms.len() as u64,
                access: IndexAccess::All,
                all_stripped: true,
                unique_eq: false,
            };
            if trim_index_order(s, q, t, &cplan, u64::MAX).is_some() {
                let _ = scan_clustered(p, q, t, s, &cplan, &mut acc, out)?;
                trimmed_primary = true;
            }
        }
        if !trimmed_primary {
            scan_primary(p, q, t, &mut acc, out)?;
        }
        Plan::PrimaryIndex
    } else if t.root != 0 {
        let fast_agg_ok = p.fast_paths && !q.defer_key_err && q.has_agg && index.is_some();
        match scan_physical_probe(p, q, t, s, index, &mut acc, out)? {
            PhysicalIndex::Done(done) => done,
            PhysicalIndex::ListDone(done) => {
                rel.rowids_presence = RowidsPresence::Optional;
                done
            }
            PhysicalIndex::Fallback(range) => {
                if fast_agg_ok
                    && range.lo == i64::MIN
                    && range.hi == i64::MAX
                    && q.group_by.is_empty()
                    && !q.needs_sample
                    && q.row_order.is_none()
                    && let Some(done) = try_fast_agg(p, q, t, mode, env.hash_key, rel, out)?
                {
                    return Ok(done);
                }
                scan_physical_table(p, q, t, range, &mut acc, out)?
            }
        }
    } else if !ids.is_empty() {
        fts_guard_missing(q, &env.tables, ids)?;
        scan_relations(p, q, t, s, env, ids, &mut acc, out)?
    } else {
        let row = RowView {
            table: t,
            payload: b"",
            types: &[],
            offsets: &[],
            values: &[],
            aggs: &[],
            rowid: 0,
            sql: live_sql(p),
            wins: None,
            missing: false,
        };
        if !q.value_rows.is_empty() {
            let base_skip = q.skip_proj;
            for i in 0..q.value_rows.len() as u64 {
                if acc.stopped {
                    break;
                }
                q.skip_proj = if i < rel.values_merged_rows.len() as u64
                    && rel.values_merged_rows[i as usize]
                {
                    0
                } else {
                    base_skip
                };
                if !mode.exists_only || q.value_rows.len() != 1 {
                    for k in 0..q.cols.len() as u64 {
                        q.cols[k as usize].expr = q.value_rows[i as usize][k as usize];
                    }
                }
                emit(p, q, &row, no_tail(), &mut acc, out)?;
            }
            q.skip_proj = base_skip;
        } else {
            emit(p, q, &row, no_tail(), &mut acc, out)?;
        }
        Plan::NoTable
    };
    finish(q, t, plan, mode, acc, rel, out)
}

pub fn run_query(
    p: &mut Pager,
    q: &mut Query,
    s: &Schema,
    env: &mut Scope<'_>,
    mode: Run<'_>,
    rel: &mut Relation,
    out: &mut Output,
) -> Result<Outcome, Error> {
    if mode.depth > 16 || env.statements >= 128 {
        return Err(Error::ResourceLimit);
    }
    env.schema_trust = schema_trust(p);
    let gated = view_trust_gated(env.trust_check, env.view_stack.len() as u64);
    if ((!p.trusted_schema && gated) || matches!(env.pass, ReadPass::Describe(_)))
        && query_has_untrusted(q)
    {
        env.saw_untrusted = true;
        if !p.trusted_schema && gated {
            env.trust_rejected = true;
            return Err(Error::Sql(0));
        }
    }
    let mut base_outer: u64 = 0;
    if mode.depth == 1 {
        let ob: u64 = match &env.outer {
            Some(o) => {
                if o.require_qualifier {
                    outer_scope_bytes(o)
                } else {
                    0
                }
            }
            None => 0,
        };
        if ob > MAX_RETAINED / 4 {
            return Err(Error::ResourceLimit);
        }
        let need: u64 = ob * 4;
        if need > 0 {
            charge(&mut env.retained, need)?;
        }
        base_outer = need;
    }
    let result: Result<_, Error> = (|| {
        env.statements += 1;
        if mode.depth == 0 && !matches!(env.pass, ReadPass::Describe(_)) {
            stamp_sql_clock(p);
        }
        q.sql = live_sql(p);
        // A describe pass must not consume a nonce. Execute the deferred
        // bound only after the live SQL state and trust gates are in place.
        if !env.describe_only
            && !matches!(env.pass, ReadPass::Describe(_))
            && q.bounds.first().is_some_and(limit_plan_has_random)
        {
            let bounds = std::mem::take(&mut q.bounds);
            apply_limit_plan(q, &bounds[0], env.params)?;
            env.used_nondet = true;
        }
        let start = env.tables.len() as u64;
        let first_cte = env.bindings.len() as u64;
        let saved_vis = env.visible;
        let saved_desc = env.describe_only;
        let saved_orefs = env.outer_refs.len() as u64;
        let saved_nvm = env.no_values_merge;
        let saved_used = env.used_outer;
        let saved_min_nt = env.min_non_trig_depth;
        let saved_min_d = env.min_outer_depth;
        if let Some(at) = q.bad_limit
            && !env.describe_only
            && !matches!(env.pass, ReadPass::Describe(_))
        {
            return Err(Error::Sql(at));
        }
        if q.limit == Some(0) {
            env.describe_only = true;
        }
        if !q.ctes.is_empty() {
            env.no_values_merge = true;
        }
        env.used_outer = false;
        env.min_non_trig_depth = u32::MAX;
        env.min_outer_depth = u32::MAX;
        let saved_fts = std::mem::take(&mut env.fts_plans);
        // A nested read can fill a CTE owned by an outer scope. Restore CTE bindings
        // and release only tables and charges pushed in this frame, including on error.
        let result: Result<_, Error> = (|| {
            declare_ctes(q, env)?;
            prepare_nested_mode(p, q, s, env, mode.depth + 1, mode.exists_only)?;
            let mut cols: Vec<ColSpec> = Vec::new();
            let mut ids: Vec<u64> = Vec::new();
            let t = if q.sources.is_empty() {
                TableRef {
                    cols: &[],
                    rowid_alias: None,
                    root: 0,
                    without_rowid: false,
                    generated: None,
                }
            } else if q.arms.is_empty()
                && q.sources.len() == 1
                && q.sources[0].sql.is_empty()
                && matches!(q.sources[0].tvf_kind, TvfKind::None)
                && (q.sources[0].in_main || lookup_cte(env, &q.sources[0].name).is_none())
                && (name_eq(&q.sources[0].name, "sqlite_schema")
                    || name_eq(&q.sources[0].name, "sqlite_master")
                    || s.table_index(&q.sources[0].name).is_some())
            {
                q.sources[0].is_main_table = true;
                let name = &q.sources[0].name;
                if name_eq(name, "sqlite_schema") || name_eq(name, "sqlite_master") {
                    cols = schema_columns();
                    TableRef {
                        cols: &cols,
                        rowid_alias: None,
                        root: 1,
                        without_rowid: false,
                        generated: None,
                    }
                } else {
                    let Some(i) = s.table_index(name) else {
                        return Err(Error::NotFound);
                    };
                    let table = &s.tables[i as usize];
                    if table.cols.is_empty() {
                        return Err(Error::Unsupported);
                    }
                    if table.root < 2 || table.root as u64 > page_count(p) {
                        return Err(Error::Corrupt);
                    }
                    TableRef {
                        cols: &table.cols,
                        without_rowid: table.without_rowid,
                        rowid_alias: table.rowid_alias,
                        root: table.root,
                        generated: Some(&table.generated),
                    }
                }
            } else {
                if !s.fts.is_empty() {
                    env.fts_plans = fts_prepare_query(p, q, s, env, mode.depth + 1)?;
                }
                prepare_sources(
                    p,
                    q,
                    s,
                    env,
                    mode.depth + 1,
                    mode.exists_only,
                    mode.pushed,
                    &mut cols,
                    &mut ids,
                )?;
                if !env.fts_plans.is_empty() {
                    fts_bind_bm25_slots(q, &cols, &env.fts_plans)?;
                }
                TableRef {
                    cols: &cols,
                    rowid_alias: None,
                    root: 0,
                    without_rowid: false,
                    generated: None,
                }
            };
            let result = run_bound(p, q, t, s, env, &ids, mode, rel, out)?;
            if env.tracking {
                resolve_sites(q, s, t, &mut env.resolved)?;
                if !q.outer_track.is_empty() {
                    for &site in q.sites.iter() {
                        match site.role {
                            TokenRole::Field(e) => {
                                for &ot in q.outer_track.iter() {
                                    if ot.expr == e.raw
                                        && let Some(ci) = ot.col
                                    {
                                        env.resolved.push(BoundUse {
                                            table: TableId { raw: ot.table },
                                            part: RefPart::Column(ColumnId { raw: ci }),
                                            span: site.span,
                                        });
                                        break;
                                    }
                                }
                            }
                            TokenRole::Qualifier(e) => {
                                for &ot in q.outer_track.iter() {
                                    if ot.expr == e.raw && !ot.aliased {
                                        env.resolved.push(BoundUse {
                                            table: TableId { raw: ot.table },
                                            part: RefPart::Object,
                                            span: site.span,
                                        });
                                        break;
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
            if !q.arms.is_empty()
                && matches!(mode.destination, Destination::Typed)
                && ids.len() == 1
            {
                let arm_rel = &env.tables[ids[0] as usize];
                let wrapped = compound_wraps_order(q);
                rel.set_coll.clear();
                rel.in_coll.clear();
                rel.in_explicit.clear();
                rel.in_agg_ep.clear();
                rel.in_aff.clear();
                rel.col_kind = arm_rel.col_kind.clone();
                rel.is_compound = !wrapped;
                for k in 0..rel.cols.len() as u64 {
                    rel.cols[k as usize].coll = arm_rel.cols[k as usize].coll;
                    rel.cols[k as usize].has_coll = arm_rel.cols[k as usize].has_coll;
                    rel.cols[k as usize].affinity = arm_rel.cols[k as usize].affinity;
                    rel.set_coll.push(arm_rel.set_coll[k as usize]);
                    if wrapped {
                        rel.in_coll.push(arm_rel.cols[k as usize].coll);
                        rel.in_explicit.push(false);
                        rel.in_agg_ep.push(false);
                        rel.in_aff.push(arm_rel.cols[k as usize].affinity);
                    } else {
                        rel.in_coll.push(arm_rel.in_coll[k as usize]);
                        rel.in_explicit
                            .push(if k < arm_rel.in_explicit.len() as u64 {
                                arm_rel.in_explicit[k as usize]
                            } else {
                                false
                            });
                        rel.in_agg_ep.push(if k < arm_rel.in_agg_ep.len() as u64 {
                            arm_rel.in_agg_ep[k as usize]
                        } else {
                            false
                        });
                        rel.in_aff.push(if k < arm_rel.in_aff.len() as u64 {
                            arm_rel.in_aff[k as usize]
                        } else {
                            arm_rel.cols[k as usize].affinity
                        });
                    }
                }
            }
            if let Some(src) = rel.pull
                && src.root == 1
            {
                rel.storage = cols;
            }
            leave_ctes(env, first_cte, mode.depth + 1)?;
            // Pulling a prepared result creates a cursor, not a client-visible row.
            // step_checked validates the lease after pulling, before returning ROW or DONE.
            if mode.depth == 0
                && !(mode.pull && p.stepped && matches!(p.lease.access, Access::Reader))
            {
                watch_lease(p)?;
            }
            let mut stamped = result;
            stamped.changes = q.sql.changes;
            stamped.total_changes = q.sql.total_changes;
            stamped.last_insert_rowid = q.sql.last_insert_rowid;
            let used = q.uses_outer || env.used_outer;
            let min_nt_d = q.min_non_trig_depth.min(env.min_non_trig_depth);
            let min_d = q.min_outer_depth.min(env.min_outer_depth);
            q.uses_outer = used;
            q.min_non_trig_depth = min_nt_d;
            q.min_outer_depth = min_d;
            env.used_outer = saved_used || used;
            env.min_non_trig_depth = saved_min_nt.min(min_nt_d);
            env.min_outer_depth = saved_min_d.min(min_d);
            if saved_desc && !q.outer_refs.is_empty() {
                let pre_orefs = env.outer_refs.len() as u64;
                let oref_res = 'try_1: {
                    for &r in q.outer_refs.iter() {
                        match push_outer_ref(env, r) {
                            Ok(v) => v,
                            Err(e) => break 'try_1 Err(e),
                        };
                    }
                    Ok(())
                };
                if let Err(e) = oref_res {
                    truncate_outer_refs(env, pre_orefs);
                    return Err(e);
                }
            }
            stamped.used_outer = used;
            stamped.used_non_trig_outer = min_nt_d != u32::MAX;
            Ok(stamped)
        })();
        {
            env.describe_only = saved_desc;
            if !saved_desc {
                truncate_outer_refs(env, saved_orefs);
            }
            env.no_values_merge = saved_nvm;
            if saved_used {
                env.used_outer = true;
            }
            env.min_non_trig_depth = saved_min_nt.min(env.min_non_trig_depth);
            env.min_outer_depth = saved_min_d.min(env.min_outer_depth);
            env.visible = saved_vis;
            env.bindings.truncate(first_cte as usize);
            for i in start..env.tables.len() as u64 {
                env.retained -= env.tables[i as usize].retained;
            }
            env.tables.truncate(start as usize);
            if !env.fts_plans.is_empty() {
                env.retained -= env.fts_plans[0].query_retained;
            }
            env.fts_plans = saved_fts;
        }
        result
    })();
    env.retained -= base_outer;
    result
}

pub fn run(
    p: &mut Pager,
    q: &mut Query,
    s: &Schema,
    mode: Run<'_>,
    out: &mut Output,
) -> Result<Outcome, Error> {
    let mut env = Scope {
        tables: Vec::new(),
        retained: 0,
        statements: 0,
        params: &[],
        hash_key: s.hash_key,
        bindings: Vec::new(),
        visible: None,
        view_stack: Vec::new(),
        pass: ReadPass::Direct,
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
    run_query(p, q, s, &mut env, mode, &mut rel, out)
}

/// Bind and execute one parsed statement. Only append complete TSV to the caller's buffer.
pub fn execute(
    p: &mut Pager,
    q: &mut Query,
    s: &Schema,
    out: &mut Bytes,
) -> Result<Outcome, Error> {
    let mut batch = Output::memory();
    let result = run(
        p,
        q,
        s,
        Run {
            destination: Destination::Tsv,
            header: false,
            pull: false,
            exists_only: false,
            trusted_indexes: false,
            depth: 0,
            key_proj: KeyProj::None,
            pushed: PushedRef::Absent,
        },
        &mut batch,
    )?;
    if out.is_empty() {
        *out = batch.buf;
    } else {
        out.push_bytes(&batch.buf);
    }
    Ok(result)
}
