use crate::*;

/// Maximum equality conjuncts pushed into one view or derived-table source.
pub const MAX_PUSHED_EQS: u64 = 8;

/// Maximum distinct target-source guard columns tracked ahead of pushed equalities.
pub const MAX_PUSH_GUARDS: u64 = 16;

/// Maximum byte length of a pushed TEXT or BLOB literal so pushdown never
/// duplicates oversized constants across compound arms.
pub const MAX_PUSHED_LIT_BYTES: u64 = 4_096;

/// Maximum byte length of an identifier inspected during optional pushdown
/// scans so long shared-prefix names cannot amplify linear comparisons.
pub const MAX_PUSH_IDENT_BYTES: u64 = 256;

/// Query-wide monotonic cap on optional pushdown probe work, kept separate
/// from `MAX_SPEC_WORK` and `MAX_TOTAL_SPEC_WORK` so probes back off silently
/// without starving mandatory subquery validation.
pub const MAX_PUSH_WORK: u64 = MAX_SPEC_WORK;

/// Per-call node and linear-lookup budget for optional pushdown scans.
/// Exhaustion fails closed (skips pushdown) without raising an error.
pub const MAX_PUSH_SCAN_STEPS: u64 = 4_096;

/// Charge one unit of `Scope.push_work` when a collection scan spends at least
/// this many steps so correlated loops cannot re-scan large filters indefinitely.
pub const PUSH_SCAN_CHARGE_STEPS: u64 = 256;

/// Maximum CTE list width scanned before treating a source name as potentially
/// shadowed by a CTE.
pub const MAX_PUSH_CTE_SCAN: u64 = 256;

/// Maximum subquery count scanned by `snapshot_filter_depth` before saturating.
pub const MAX_PUSH_SUB_DEPTH_SCAN: u64 = 128;

/// Score floor of a single-column unique equality in `access_score` (100 + 80).
pub const UNIQUE_EQ_SCORE: u64 = 180;

/// Subquery-bearing `ExprNode.hint` bits rejected during pushdown safety scans.
pub const PUSH_SUB_HINTS: u8 = EXPR_HINT_SCALAR_SUB | EXPR_HINT_LIFTED_IN | EXPR_HINT_EMPTY_IN_SUB;

/// One outer `col = lit` (or `lit = col`) equality candidate for a single
/// view or derived-table source. The outer predicate always stays intact;
/// pushed copies act strictly as conservative pre-filters.
#[derive(Debug)]
pub struct PushedEq {
    pub col: Str,
    pub val: OwnedVal,
    pub col_on_left: bool,
    pub lit_aff: Affinity,
    pub lit_coll: Option<Collation>,
    pub col_explicit: Option<Collation>,
    pub lit_explicit: Option<Collation>,
}

/// Whether a preceding guard column came from a single-source query (where a
/// row-dependent fallible projection may still be bypassed by a guaranteed
/// 1-row unique point seek) or a multi-source join (infallible only).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuardScope {
    SingleSource,
    Joined,
}

/// Ordered entry collected left to right from outer `WHERE` and `JOIN ... ON`.
#[derive(Debug)]
pub enum PushItem {
    Eq(PushedEq),
    Guard { col: Str, scope: GuardScope },
}

/// Borrowed outer pushdown items and optional view output column names passed
/// by value into a `UNION ALL` compound source. Separate `Derived` and `View`
/// variants keep `Run` within 64 bytes without an extra empty `[str]` borrow.
#[derive(Clone, Copy, Debug)]
pub enum PushedRef<'a> {
    Absent,
    Derived(&'a [PushItem]),
    View(&'a [PushItem], &'a [Str]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PushSourceKind {
    Derived,
    MainView,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PushMode {
    Always,
    UncontestedSeek,
    SeekOnly,
}

/// Source shape of a candidate `SELECT` arm before `run_query` consumes `q.ctes`.
/// `FilterGuarded` covers `sqlite_schema`/`sqlite_master` (scanned at root 1),
/// FTS5 sources (whose `rowid` predicates are extracted ahead of `WHERE`), and
/// any non-view/unresolved/over-budget single-source name so fallible inner
/// filters always fail closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArmSource {
    Other,
    Base(u64),
    FilterGuarded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjSafety {
    Infallible,
    RowFallible,
    ConstFallible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColRefCheck {
    FilterRead,
    GuardLeaf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CteMatch {
    Yes,
    No,
    Unknown,
}

/// Target-source context when scanning a conjunct for runtime fallibility.
#[derive(Clone, Copy, Debug)]
pub struct GuardTarget {
    pub src_idx: u64,
    pub kind: PushSourceKind,
    pub scope: GuardScope,
}

/// Expression-binding context for `scan_conj_safe`.
#[derive(Clone, Copy, Debug)]
pub enum ScanMode {
    Unbound,
    Collect(GuardTarget),
    BoundBase(u64),
}

/// Described output-column metadata for one `SELECT` arm before `name_relation`.
#[derive(Debug)]
pub struct PushColMeta {
    pub raw_name: Str,
    pub affinity: Affinity,
    pub coll: Collation,
    pub has_coll: bool,
    pub set_coll: Option<Collation>,
    pub local_col: bool,
    pub base_col: Option<u32>,
    pub safety: ProjSafety,
}

/// Single-base-table facts needed to prove a 1-row unique point seek wins in
/// both `choose_index`/`probe_physical_index` and SQLite 3.55.0.
#[derive(Debug)]
pub struct ArmSeekInfo {
    pub table_idx: u64,
    pub allow_sec_unique: bool,
    pub no_prior_index: bool,
    pub uses_rowid: bool,
    pub used_cols: Vec<bool>,
}

/// One resolved `(output_col_idx, item_idx)` assignment for a `SELECT` arm.
#[derive(Clone, Copy, Debug)]
pub struct ArmPushHit {
    pub col_idx: u64,
    pub item_idx: u64,
}

/// Described metadata and matched pushdown hits for one `SELECT` query or
/// `UNION ALL` arm.
#[derive(Debug)]
pub struct PushArmMeta {
    pub cols: Vec<PushColMeta>,
    pub filter_depth: u32,
    pub can_push: bool,
    pub init_mode: PushMode,
    pub seek: Option<ArmSeekInfo>,
    pub hits: Vec<ArmPushHit>,
}

/// Saved state for an optional pushdown probe. `MAX_SPEC_WORK` and
/// `MAX_TOTAL_SPEC_WORK` stay enforced during the probe, then the probe's
/// delta moves into `Scope.push_work` so mandatory admission is unaffected.
#[derive(Debug)]
pub struct PushProbeGuard {
    pub desc: SpecDescribeGuard,
    pub saved_spec: u64,
    pub saved_total: u64,
}

/// Mutable state shared while walking outer `WHERE` and `JOIN ... ON` clauses.
#[derive(Debug)]
pub struct CollectState {
    pub spare: u64,
    pub budget: u64,
    pub eqs: u64,
    pub guards: u64,
    pub items: Vec<PushItem>,
}

pub fn spend_push_step(budget: &mut u64, cost: u64) -> bool {
    if cost > *budget {
        *budget = 0;
        return false;
    }
    *budget -= cost;
    true
}

pub fn push_budget_exhausted(env: &Scope<'_>, depth: u64) -> bool {
    depth > 16
        || env.statements >= 128
        || env.push_work >= MAX_PUSH_WORK
        || spec_work_exhausted(env)
}

pub fn enter_push_probe(env: &mut Scope<'_>) -> PushProbeGuard {
    let saved_spec = env.spec_work;
    let saved_total = env.total_spec_work;
    let rem = MAX_PUSH_WORK.saturating_sub(env.push_work);
    if rem < MAX_SPEC_WORK {
        env.spec_work = env.spec_work.max(MAX_SPEC_WORK - rem);
    }
    let desc = enter_spec_describe(env);
    PushProbeGuard {
        desc,
        saved_spec,
        saved_total,
    }
}

pub fn leave_push_probe(env: &mut Scope<'_>, guard: PushProbeGuard) {
    let saved_spec = guard.saved_spec;
    let saved_total = guard.saved_total;
    leave_spec_describe(env, guard.desc);
    let delta = env.total_spec_work.saturating_sub(saved_total);
    env.spec_work = saved_spec;
    env.total_spec_work = saved_total;
    env.push_work = env.push_work.saturating_add(delta);
}

pub fn push_probe_exhausted(env: &Scope<'_>, guard: &PushProbeGuard) -> bool {
    let used_stmts = env.statements.saturating_sub(guard.desc.snap.statements);
    let spec_delta = env.total_spec_work.saturating_sub(guard.saved_total);
    let spent = spec_delta.saturating_add(used_stmts);
    env.push_work.saturating_add(spent) >= MAX_PUSH_WORK
        || env.spec_work.saturating_add(used_stmts) >= MAX_SPEC_WORK
        || env.total_spec_work.saturating_add(used_stmts) >= MAX_TOTAL_SPEC_WORK
}

/// Classify whether `src` resolves to a CTE in `q.ctes` or `env.visible`,
/// returning `.Unknown` past `MAX_PUSH_CTE_SCAN` or budget exhaustion so every
/// caller fails closed in its own direction.
pub fn source_cte_match(env: &Scope<'_>, q: &Query, src: &Source, budget: &mut u64) -> CteMatch {
    if src.in_main {
        return CteMatch::No;
    }
    if q.ctes.len() as u64 > MAX_PUSH_CTE_SCAN || env.bindings.len() as u64 > MAX_PUSH_CTE_SCAN {
        return CteMatch::Unknown;
    }
    if !spend_push_step(budget, q.ctes.len() as u64 + env.bindings.len() as u64) {
        return CteMatch::Unknown;
    }
    for cte in q.ctes.iter() {
        if name_eq(&cte.name, &src.name) {
            return CteMatch::Yes;
        }
    }
    if lookup_cte(env, &src.name).is_some() {
        CteMatch::Yes
    } else {
        CteMatch::No
    }
}

/// Classify whether `q` can hoist an appended `WHERE` equality ahead of its
/// existing filter (single base table or any FTS5 source). Call before
/// `run_query` consumes `q.ctes`.
pub fn classify_arm_source(s: &Schema, env: &Scope<'_>, q: &Query) -> ArmSource {
    let mut budget = MAX_PUSH_SCAN_STEPS;
    if q.sources.len() == 1 {
        let src = &q.sources[0];
        if !src.sql.is_empty() || !matches!(src.tvf_kind, TvfKind::None) {
            return ArmSource::Other;
        }
        if src.name.len() as u64 > MAX_PUSH_IDENT_BYTES {
            return ArmSource::FilterGuarded;
        }
        match source_cte_match(env, q, src, &mut budget) {
            CteMatch::Unknown => return ArmSource::FilterGuarded,
            CteMatch::Yes => return ArmSource::Other,
            CteMatch::No => {}
        }
        if name_eq(&src.name, "sqlite_schema") || name_eq(&src.name, "sqlite_master") {
            return ArmSource::FilterGuarded;
        }
        if !spend_push_step(&mut budget, s.tables.len() as u64) {
            return ArmSource::FilterGuarded;
        }
        if let Some(ti) = s.table_index(&src.name) {
            return ArmSource::Base(ti);
        }
        if !s.fts.is_empty()
            && (!spend_push_step(&mut budget, s.fts.len() as u64)
                || s.fts_index(&src.name).is_some())
        {
            return ArmSource::FilterGuarded;
        }
        if !spend_push_step(&mut budget, s.views.len() as u64) || s.view_index(&src.name).is_none()
        {
            return ArmSource::FilterGuarded;
        }
        return ArmSource::Other;
    }
    if s.fts.is_empty() || q.filter.is_none() {
        return ArmSource::Other;
    }
    for src in q.sources.iter() {
        if !spend_push_step(&mut budget, 1) {
            return ArmSource::FilterGuarded;
        }
        if !src.sql.is_empty() || !matches!(src.tvf_kind, TvfKind::None) {
            continue;
        }
        if src.name.len() as u64 > MAX_PUSH_IDENT_BYTES {
            return ArmSource::FilterGuarded;
        }
        match source_cte_match(env, q, src, &mut budget) {
            CteMatch::Unknown => return ArmSource::FilterGuarded,
            CteMatch::Yes => continue,
            CteMatch::No => {}
        }
        if !spend_push_step(&mut budget, s.fts.len() as u64) || s.fts_index(&src.name).is_some() {
            return ArmSource::FilterGuarded;
        }
    }
    ArmSource::Other
}

/// Classify whether `src` is a derived table or persisted view eligible for
/// equality pushdown without inspecting base tables, CTEs, FTS5, or TVFs.
pub fn push_source_kind(s: &Schema, env: &Scope<'_>, src: &Source) -> Option<PushSourceKind> {
    if !matches!(src.tvf_kind, TvfKind::None) {
        return None;
    }
    if !src.sql.is_empty() {
        return Some(PushSourceKind::Derived);
    }
    if src.name.len() as u64 > MAX_PUSH_IDENT_BYTES {
        return None;
    }
    if !src.in_main {
        if env.bindings.len() as u64 > MAX_PUSH_CTE_SCAN {
            return None;
        }
        if lookup_cte(env, &src.name).is_some() {
            return None;
        }
    }
    if s.table_index(&src.name).is_some() || s.fts_index(&src.name).is_some() {
        return None;
    }
    if s.view_index(&src.name).is_some() {
        return Some(PushSourceKind::MainView);
    }
    None
}

pub fn has_inner_on(q: &Query) -> bool {
    for src in q.sources.iter() {
        if matches!(src.join, JoinKind::Inner) && src.on.is_some() {
            return true;
        }
    }
    false
}

pub fn to_pushed_lit(q: &Query, v: Val, max_bytes: u64) -> Option<OwnedVal> {
    let lits = &q.lits;
    match v {
        Val::Null | Val::Int(_) | Val::Real(_) => {}
        Val::LitText { off, len } | Val::LitBlob { off, len } => {
            let start = off as u64;
            let count = len as u64;
            if count > max_bytes || start > lits.len() as u64 || count > lits.len() as u64 - start {
                return None;
            }
        }
        _ => return None,
    }
    Some(owned_of(
        v,
        Buf {
            row: b"",
            lits,
            agg: b"",
        },
    ))
}

pub fn unique_source_qualifier(q: &Query, src_idx: u64, qual: &str, budget: &mut u64) -> bool {
    if qual.len() as u64 > MAX_PUSH_IDENT_BYTES || !spend_push_step(budget, q.sources.len() as u64)
    {
        return false;
    }
    if !qualifier_matches(&q.sources[src_idx as usize], qual) {
        return false;
    }
    for j in 0..q.sources.len() as u64 {
        if j != src_idx && qualifier_matches(&q.sources[j as usize], qual) {
            return false;
        }
    }
    true
}

pub fn record_guard(st: &mut CollectState, name: &str, scope: GuardScope) -> bool {
    for item in st.items.iter() {
        if let PushItem::Guard { col, .. } = item
            && name_eq(col, name)
        {
            return true;
        }
    }
    if st.guards >= MAX_PUSH_GUARDS {
        return false;
    }
    st.guards += 1;
    st.items.push(PushItem::Guard {
        col: name.to_text(),
        scope,
    });
    true
}

/// True when `name` (with optional `qual`) is unsafe for the requested check.
/// - `FilterRead`: reading an already-prepared source column in `child.filter`
///   (rejects virtual generated cols, negative slots, unsupported short-row
///   defaults, `json_each`/`json_tree` `value`, and external-content FTS5
///   declared cols; views, derived tables, and CTEs are already materialized).
/// - `GuardLeaf`: proving a preceding conjunct or `JOIN ... ON` cannot hide a
///   fallible projection, `SELECT` alias, or outer reference (requires every
///   matching source to be a non-CTE base table with safe columns, and at least
///   one matching visible column or rowid alias so `bind_names` never falls
///   through to a `SELECT` alias or outer scope).
pub fn is_unsafe_col(
    s: &Schema,
    env: &Scope<'_>,
    q: &Query,
    name: &str,
    qual: Option<StrSpan>,
    check: ColRefCheck,
    budget: &mut u64,
) -> bool {
    if name.len() as u64 > MAX_PUSH_IDENT_BYTES {
        return true;
    }
    let qstr = match qual {
        Some(qs) => {
            let qs_val = span_str(&q.lits, qs);
            if qs_val.len() as u64 > MAX_PUSH_IDENT_BYTES {
                return true;
            }
            Some(qs_val)
        }
        None => None,
    };
    let mut found_base = false;
    for src in q.sources.iter() {
        if !spend_push_step(budget, 1) {
            return true;
        }
        if let Some(qv) = &qstr
            && !qualifier_matches(src, qv)
        {
            continue;
        }
        if !matches!(src.tvf_kind, TvfKind::None) {
            if matches!(check, ColRefCheck::GuardLeaf) || name_eq(name, "value") {
                return true;
            }
            continue;
        }
        if !src.sql.is_empty() {
            if matches!(check, ColRefCheck::GuardLeaf) {
                return true;
            }
            continue;
        }
        if src.name.len() as u64 > MAX_PUSH_IDENT_BYTES {
            return true;
        }
        match source_cte_match(env, q, src, budget) {
            CteMatch::Unknown => return true,
            CteMatch::Yes => {
                if matches!(check, ColRefCheck::GuardLeaf) {
                    return true;
                }
                continue;
            }
            CteMatch::No => {}
        }
        if !spend_push_step(budget, s.tables.len() as u64) {
            return true;
        }
        if let Some(ti) = s.table_index(&src.name) {
            let table = &s.tables[ti as usize];
            if !spend_push_step(budget, table.cols.len() as u64) {
                return true;
            }
            if let Some(ci) = table.col_index(name) {
                if !fast_col_safe(table_ref_of(table), ci as u32)
                    || (matches!(check, ColRefCheck::GuardLeaf)
                        && matches!(table.cols[ci as usize].coll, Collation::Unknown))
                {
                    return true;
                }
                if matches!(table.cols[ci as usize].visibility, Visibility::Visible) {
                    found_base = true;
                }
            } else if matches!(check, ColRefCheck::GuardLeaf)
                && !table.without_rowid
                && is_rowid_alias(name)
            {
                found_base = true;
            }
            continue;
        }
        if matches!(check, ColRefCheck::GuardLeaf) {
            return true;
        }
        if !spend_push_step(budget, s.fts.len() as u64) {
            return true;
        }
        if let Some(fi) = s.fts_index(&src.name) {
            let ft = &s.fts[fi as usize];
            if matches!(ft.content, FtsContent::External(_)) {
                if !spend_push_step(budget, ft.cols.len() as u64) {
                    return true;
                }
                for cname in ft.cols.iter() {
                    if name_eq(cname, name) {
                        return true;
                    }
                }
            }
        }
    }
    matches!(check, ColRefCheck::GuardLeaf) && !found_base
}

pub fn scan_name_safe(
    s: &Schema,
    env: &Scope<'_>,
    q: &Query,
    node: ExprNode,
    span: StrSpan,
    target: Option<GuardTarget>,
    st: &mut CollectState,
) -> bool {
    let name = span_str(&q.lits, span);
    if name.len() as u64 > MAX_PUSH_IDENT_BYTES {
        return false;
    }
    if is_trigger_qual(q, node.qualifier, node.in_main) {
        return false;
    }
    if let Some(tg) = target {
        let is_target = match node.qualifier {
            Some(qs) => {
                let qual = span_str(&q.lits, qs);
                unique_source_qualifier(q, tg.src_idx, &qual, &mut st.budget)
            }
            None => q.sources.len() == 1 && !node.in_main,
        };
        if is_target {
            if node.in_main && !matches!(tg.kind, PushSourceKind::MainView) {
                return false;
            }
            return record_guard(st, &name, tg.scope);
        }
    }
    !is_unsafe_col(
        s,
        env,
        q,
        &name,
        node.qualifier,
        ColRefCheck::GuardLeaf,
        &mut st.budget,
    )
}

pub fn bound_col_safe(table: &Table, ci: u32) -> bool {
    if !fast_col_safe(table_ref_of(table), ci) {
        return false;
    }
    ci == ROWID_COL
        || ((ci as u64) < table.cols.len() as u64
            && !matches!(table.cols[ci as usize].coll, Collation::Unknown))
}

pub fn scan_args_safe(
    s: &Schema,
    env: &Scope<'_>,
    q: &Query,
    first: u32,
    count: u32,
    mode: ScanMode,
    depth: u32,
    st: &mut CollectState,
) -> bool {
    let base = first as u64;
    let n = count as u64;
    if !expr_args_in_bounds(q.args.len() as u64, base, n) {
        return false;
    }
    for k in 0..n {
        if !scan_conj_safe(s, env, q, q.args[(base + k) as usize], mode, depth, st) {
            return false;
        }
    }
    true
}

/// Single-pass, budgeted check that an expression `e` cannot raise a runtime
/// error on its own. Mirrors `expr_may_fail` (plus `coalesce`/`ifnull`, which
/// only evaluates its arguments and returns the first non-NULL) and
/// conservatively rejects all subquery-bearing nodes via `PUSH_SUB_HINTS` and
/// binary-searched `find_sub_by_target`. Under `.Collect(tg)`, references to
/// the target source are recorded as ordered `PushItem.Guard` entries; under
/// `.BoundBase(ti)`, bound local `.Col`/`.CmpCol` leaves are checked against
/// `s.tables[ti]`.
pub fn scan_conj_safe(
    s: &Schema,
    env: &Scope<'_>,
    q: &Query,
    e: ExprId,
    mode: ScanMode,
    depth: u32,
    st: &mut CollectState,
) -> bool {
    if depth >= MAX_EXPR_DEPTH || e.raw as u64 >= q.exprs.len() as u64 {
        return false;
    }
    if !spend_push_step(&mut st.budget, 1) {
        return false;
    }
    let node = q.exprs[e.raw as usize];
    if (node.hint & PUSH_SUB_HINTS) != 0 || matches!(node.collate, Some(Collation::Unknown)) {
        return false;
    }
    if find_sub_by_target(q, e).is_some() {
        return false;
    }
    let next = depth + 1;
    match node.kind {
        ExprKind::Lit(v) => {
            !(matches!(node.json_lit, JsonLit::Tvf | JsonLit::Fn)
                && matches!(v, Val::LitText { .. }))
        }
        ExprKind::Truth(_) | ExprKind::Rowid => true,
        ExprKind::Name(span) => match mode {
            ScanMode::Unbound => scan_name_safe(s, env, q, node, span, None, st),
            ScanMode::Collect(tg) => scan_name_safe(s, env, q, node, span, Some(tg), st),
            ScanMode::BoundBase(_) => false,
        },
        ExprKind::Col(ci) => match mode {
            ScanMode::BoundBase(ti) => {
                !node.from_outer && bound_col_safe(&s.tables[ti as usize], ci)
            }
            _ => false,
        },
        ExprKind::CmpCol(x) => match mode {
            ScanMode::BoundBase(ti) => {
                !matches!(x.coll, Collation::Unknown)
                    && bound_col_safe(&s.tables[ti as usize], x.col)
            }
            _ => false,
        },
        ExprKind::Alias(x) | ExprKind::Positive(x) | ExprKind::Neg(x) | ExprKind::Not(x) => {
            scan_conj_safe(s, env, q, x, mode, next, st)
        }
        ExprKind::IsNull(x) => scan_conj_safe(s, env, q, x.operand, mode, next, st),
        ExprKind::And(a, b) | ExprKind::Or(a, b) => {
            scan_conj_safe(s, env, q, a, mode, next, st)
                && scan_conj_safe(s, env, q, b, mode, next, st)
        }
        ExprKind::Bin(x) => {
            x.op != OP_CONCAT
                && x.op != OP_ARROW
                && x.op != OP_ARROW2
                && scan_conj_safe(s, env, q, x.lhs, mode, next, st)
                && scan_conj_safe(s, env, q, x.rhs, mode, next, st)
        }
        ExprKind::Between(x) => {
            scan_conj_safe(s, env, q, x.operand, mode, next, st)
                && scan_conj_safe(s, env, q, x.lo, mode, next, st)
                && scan_conj_safe(s, env, q, x.hi, mode, next, st)
        }
        ExprKind::InList(x) => {
            scan_conj_safe(s, env, q, x.operand, mode, next, st)
                && scan_args_safe(s, env, q, x.first, x.count, mode, next, st)
        }
        ExprKind::Call(c) if matches!(c.func, Scalar::Coalesce) => {
            scan_args_safe(s, env, q, c.first, c.count, mode, next, st)
        }
        _ => false,
    }
}

pub fn push_eq_conjunct(q: &Query, node: ExprNode, tg: GuardTarget, st: &mut CollectState) {
    let ExprKind::Bin(bn) = node.kind else {
        return;
    };
    if bn.op != CMP_EQ || node.collate.is_some() {
        return;
    }
    if bn.lhs.raw as u64 >= q.exprs.len() as u64 || bn.rhs.raw as u64 >= q.exprs.len() as u64 {
        return;
    }
    let (col_id, lit_id, col_on_left) =
        if matches!(q.exprs[bn.lhs.raw as usize].kind, ExprKind::Name(_)) {
            (bn.lhs, bn.rhs, true)
        } else if matches!(q.exprs[bn.rhs.raw as usize].kind, ExprKind::Name(_)) {
            (bn.rhs, bn.lhs, false)
        } else {
            return;
        };
    let col_node = q.exprs[col_id.raw as usize];
    let lit_node = q.exprs[lit_id.raw as usize];
    let ExprKind::Name(span) = col_node.kind else {
        return;
    };
    let ExprKind::Lit(val) = lit_node.kind else {
        return;
    };
    if span.len as u64 > MAX_PUSH_IDENT_BYTES {
        return;
    }
    if (col_node.hint & (PUSH_SUB_HINTS | EXPR_HINT_STRIP_DECL_COLL)) != 0 {
        return;
    }
    if (lit_node.hint & PUSH_SUB_HINTS) != 0 {
        return;
    }
    if find_sub_by_target(q, col_id).is_some() || find_sub_by_target(q, lit_id).is_some() {
        return;
    }
    if matches!(col_node.collate, Some(Collation::Unknown))
        || matches!(lit_node.collate, Some(Collation::Unknown))
    {
        return;
    }
    if matches!(lit_node.register_coll, Some(Collation::Unknown)) {
        return;
    }
    if is_trigger_qual(q, col_node.qualifier, col_node.in_main) {
        return;
    }
    if col_node.in_main && !matches!(tg.kind, PushSourceKind::MainView) {
        return;
    }
    match col_node.qualifier {
        Some(qs) => {
            let qual = span_str(&q.lits, qs);
            if !unique_source_qualifier(q, tg.src_idx, &qual, &mut st.budget) {
                return;
            }
        }
        None => {
            // Unqualified names stay restricted to single-source queries so
            // USING merges with differing collations cannot narrow the wrong side.
            if q.sources.len() != 1 {
                return;
            }
        }
    }
    let max_bytes = MAX_PUSHED_LIT_BYTES.min(st.spare);
    let Some(owned) = to_pushed_lit(q, val, max_bytes) else {
        return;
    };
    st.spare -= binding_bytes(&owned);
    st.eqs += 1;
    st.items.push(PushItem::Eq(PushedEq {
        col: span_str(&q.lits, span).to_text(),
        val: owned,
        col_on_left,
        lit_aff: lit_node.affinity,
        lit_coll: lit_node.register_coll,
        col_explicit: col_node.collate,
        lit_explicit: lit_node.collate,
    }));
}

/// Collect `col = lit` conjuncts and preceding target-column guards from `e`
/// left to right. Returns `false` once a conjunct may fail at runtime or a
/// depth/count/step cap is hit so later equalities are never hoisted past it.
pub fn collect_eq_conjuncts(
    s: &Schema,
    env: &Scope<'_>,
    q: &Query,
    e: ExprId,
    tg: GuardTarget,
    depth: u32,
    st: &mut CollectState,
) -> bool {
    if depth >= MAX_EXPR_DEPTH || st.eqs >= MAX_PUSHED_EQS {
        return false;
    }
    if e.raw as u64 >= q.exprs.len() as u64 {
        return false;
    }
    let node = q.exprs[e.raw as usize];
    if (node.hint & PUSH_SUB_HINTS) != 0 {
        return false;
    }
    if let ExprKind::And(lhs, rhs) = node.kind {
        if !spend_push_step(&mut st.budget, 1) {
            return false;
        }
        if !collect_eq_conjuncts(s, env, q, lhs, tg, depth + 1, st) {
            return false;
        }
        return collect_eq_conjuncts(s, env, q, rhs, tg, depth + 1, st);
    }
    push_eq_conjunct(q, node, tg, st);
    scan_conj_safe(s, env, q, e, ScanMode::Collect(tg), depth, st)
}

/// Collect outer equality predicates (and preceding target-column guards)
/// targeting `q.sources[src_idx]` from `WHERE` and `INNER JOIN ... ON` clauses
/// during row execution. Right-hand `LEFT JOIN` sources are skipped because
/// pruning them without rewriting to `INNER JOIN` can fabricate NULL-extended
/// rows seen by fallible outer `WHERE` conjuncts. A fallible `LEFT JOIN ... ON`
/// stops collection before any subsequent `INNER JOIN ... ON`.
pub fn collect_source_pushdown(
    q: &Query,
    s: &Schema,
    env: &mut Scope<'_>,
    src_idx: u64,
    depth: u64,
) -> Vec<PushItem> {
    if matches!(env.pass, ReadPass::Describe(_)) || env.describe_only || env.tracking {
        return Vec::new();
    }
    if push_budget_exhausted(env, depth) {
        return Vec::new();
    }
    if !q.arms.is_empty() || matches!(q.sources[src_idx as usize].join, JoinKind::Left) {
        return Vec::new();
    }
    let inner_on = has_inner_on(q);
    if q.filter.is_none() && !inner_on {
        return Vec::new();
    }
    let Some(kind) = push_source_kind(s, env, &q.sources[src_idx as usize]) else {
        return Vec::new();
    };
    let scope = if q.sources.len() == 1 {
        GuardScope::SingleSource
    } else {
        GuardScope::Joined
    };
    let tg = GuardTarget {
        src_idx,
        kind,
        scope,
    };
    let mut st = CollectState {
        spare: MAX_RETAINED.saturating_sub(env.retained),
        budget: MAX_PUSH_SCAN_STEPS,
        eqs: 0,
        guards: 0,
        items: Vec::new(),
    };
    let mut keep = true;
    if let Some(fe) = q.filter {
        keep = collect_eq_conjuncts(s, env, q, fe, tg, 0, &mut st);
    }
    if keep && inner_on {
        for src in q.sources.iter() {
            if has_unsafe_using(s, env, q, src, &mut st.budget) {
                break;
            }
            let Some(oe) = src.on else {
                continue;
            };
            if matches!(src.join, JoinKind::Inner) {
                if !collect_eq_conjuncts(s, env, q, oe, tg, 0, &mut st) {
                    break;
                }
            } else if matches!(src.join, JoinKind::Left)
                && !scan_conj_safe(s, env, q, oe, ScanMode::Collect(tg), 0, &mut st)
            {
                break;
            }
        }
    }
    if MAX_PUSH_SCAN_STEPS - st.budget >= PUSH_SCAN_CHARGE_STEPS {
        env.push_work = env.push_work.saturating_add(1);
    }
    if st.eqs == 0 {
        return Vec::new();
    }
    while !st.items.is_empty() && matches!(st.items[st.items.len() - 1], PushItem::Guard { .. }) {
        st.items.truncate(st.items.len() - 1);
    }
    st.items
}

/// True when a single-source query forces a partial index via `INDEXED BY`,
/// where wrapping `WHERE` in an extra `.And` could push `partial_index_implied`
/// past `PARTIAL_CONJ_BUDGET`.
pub fn has_forced_partial_index(s: &Schema, q: &Query) -> bool {
    if q.sources.len() != 1 {
        return false;
    }
    let src = &q.sources[0];
    if !src.sql.is_empty() || !matches!(src.tvf_kind, TvfKind::None) {
        return false;
    }
    let IndexHint::Force(name) = &src.hint else {
        return false;
    };
    if s.indexes.len() as u64 > MAX_PUSH_SCAN_STEPS {
        return true;
    }
    for ix in s.indexes.iter() {
        if !ix.predicate.is_empty() && name_eq(&ix.table, &src.name) && name_eq(&ix.name, name) {
            return true;
        }
    }
    false
}

/// True when any unlowered `JOIN ... USING (...)` column on `src` cannot be
/// proven a safe stored base-table column (runs before `lower_using`).
pub fn has_unsafe_using(
    s: &Schema,
    env: &Scope<'_>,
    q: &Query,
    src: &Source,
    budget: &mut u64,
) -> bool {
    for uc in src.using_cols.iter() {
        if is_unsafe_col(s, env, q, uc, None, ColRefCheck::GuardLeaf, budget) {
            return true;
        }
    }
    false
}

pub fn has_fallible_join_on(s: &Schema, env: &Scope<'_>, q: &Query) -> bool {
    let mut st = CollectState {
        spare: 0,
        budget: MAX_PUSH_SCAN_STEPS,
        eqs: 0,
        guards: 0,
        items: Vec::new(),
    };
    for src in q.sources.iter() {
        if has_unsafe_using(s, env, q, src, &mut st.budget) {
            return true;
        }
        if let Some(oe) = src.on
            && !scan_conj_safe(s, env, q, oe, ScanMode::Unbound, 0, &mut st)
        {
            return true;
        }
    }
    false
}

pub fn can_push_select_shape(s: &Schema, q: &Query) -> bool {
    q.arms.is_empty()
        && !q.sources.is_empty()
        && q.value_rows.is_empty()
        && !q.distinct
        && !q.has_limit
        && !q.has_offset
        && q.limit.is_none()
        && q.offset == 0
        && q.bad_limit.is_none()
        && q.group_by.is_empty()
        && q.having.is_none()
        && q.agg_args.is_empty()
        && !has_win(q)
        && !has_forced_partial_index(s, q)
}

pub fn can_push_compound(q: &Query) -> bool {
    if q.arms.is_empty() {
        return false;
    }
    if q.distinct
        || q.has_limit
        || q.has_offset
        || q.limit.is_some()
        || q.offset != 0
        || q.bad_limit.is_some()
    {
        return false;
    }
    for i in 1..q.arms.len() as u64 {
        if !matches!(q.arms[i as usize].op, SetOp::UnionAll) {
            return false;
        }
    }
    true
}

/// Upper bound on `probe.filter`'s real-execution `ExprFacts.depth`. Because
/// `describe_only` yields zero rows, `outer_result` collapses lifted `IN` and
/// lifted scalar subqueries to depth-1 literals (and `bind_deferred_err` can
/// turn a literal target into `SetTest(probe)`), so add each collapsed
/// target's worst-case depth growth and saturate at `MAX_EXPR_DEPTH`.
pub fn snapshot_filter_depth(probe: &Query) -> u32 {
    let Some(fe) = probe.filter else {
        return 0;
    };
    if fe.raw as u64 >= probe.facts.len() as u64 {
        return MAX_EXPR_DEPTH;
    }
    if probe.subqueries.len() as u64 > MAX_PUSH_SUB_DEPTH_SCAN {
        return MAX_EXPR_DEPTH;
    }
    let mut depth = probe.facts[fe.raw as usize].depth;
    for sub in probe.subqueries.iter() {
        if sub.target.raw as u64 >= probe.exprs.len() as u64 {
            return MAX_EXPR_DEPTH;
        }
        let tnode = probe.exprs[sub.target.raw as usize];
        if !matches!(tnode.kind, ExprKind::Lit(_)) {
            continue;
        }
        let p_depth = if (sub.probe.raw as u64) < probe.facts.len() as u64 {
            probe.facts[sub.probe.raw as usize].depth
        } else {
            MAX_EXPR_DEPTH
        };
        let extra: u32 = if (tnode.hint & EXPR_HINT_LIFTED_IN) != 0
            && let SubqueryKind::Membership(e, _) = sub.kind
        {
            let e_depth = if (e.raw as u64) < probe.facts.len() as u64 {
                probe.facts[e.raw as usize].depth
            } else {
                MAX_EXPR_DEPTH
            };
            e_depth.max(p_depth)
        } else if ((tnode.hint & EXPR_HINT_SCALAR_SUB) != 0
            && matches!(sub.kind, SubqueryKind::ScalarValue))
            || matches!(sub.kind, SubqueryKind::Exists)
        {
            p_depth
        } else {
            0
        };
        if extra >= MAX_EXPR_DEPTH || depth >= MAX_EXPR_DEPTH - extra {
            return MAX_EXPR_DEPTH;
        }
        depth += extra;
    }
    depth
}

pub fn mark_col_flag(flags: &mut Vec<bool>, rowid_alias: Option<u32>, ci: u32) {
    if ci == ROWID_COL {
        if let Some(ra) = rowid_alias
            && (ra as u64) < flags.len() as u64
        {
            flags[ra as usize] = true;
        }
    } else if (ci as u64) < flags.len() as u64 {
        flags[ci as usize] = true;
    }
}

pub fn unwrap_alias_col(q: &Query, e: ExprId) -> Option<u32> {
    let mut cur = e;
    let mut hops: u32 = 0;
    while hops < MAX_EXPR_DEPTH && (cur.raw as u64) < q.exprs.len() as u64 {
        let node = q.exprs[cur.raw as usize];
        if node.from_outer {
            return None;
        }
        match node.kind {
            ExprKind::Alias(next) => {
                cur = next;
                hops += 1;
            }
            ExprKind::Col(ci) => return Some(ci),
            ExprKind::Rowid => return Some(ROWID_COL),
            _ => return None,
        }
    }
    None
}

/// Mark columns in top-level `AND` conjuncts of `probe.filter` that SQLite's
/// `propagateConstants` could replace with a constant. Returns `false` when the
/// scan must conservatively treat every column as pinned.
pub fn mark_pinned_cols(
    q: &Query,
    e: ExprId,
    rowid_alias: Option<u32>,
    depth: u32,
    pinned: &mut Vec<bool>,
    budget: &mut u64,
) -> bool {
    if depth >= MAX_EXPR_DEPTH || e.raw as u64 >= q.exprs.len() as u64 {
        return false;
    }
    if !spend_push_step(budget, 1) {
        return false;
    }
    match q.exprs[e.raw as usize].kind {
        ExprKind::And(a, b) => {
            mark_pinned_cols(q, a, rowid_alias, depth + 1, pinned, budget)
                && mark_pinned_cols(q, b, rowid_alias, depth + 1, pinned, budget)
        }
        ExprKind::Alias(x) => mark_pinned_cols(q, x, rowid_alias, depth + 1, pinned, budget),
        ExprKind::CmpCol(x) => {
            if x.op == CMP_EQ {
                mark_col_flag(pinned, rowid_alias, x.col);
            }
            true
        }
        ExprKind::Bin(x) => {
            if x.op == CMP_EQ || x.op == CMP_IS {
                if let Some(ci) = unwrap_alias_col(q, x.lhs) {
                    mark_col_flag(pinned, rowid_alias, ci);
                }
                if let Some(ci) = unwrap_alias_col(q, x.rhs) {
                    mark_col_flag(pinned, rowid_alias, ci);
                }
            }
            true
        }
        ExprKind::IsNull(x) => {
            if !x.negated
                && let Some(ci) = unwrap_alias_col(q, x.operand)
            {
                mark_col_flag(pinned, rowid_alias, ci);
            }
            true
        }
        ExprKind::InList(x) => {
            if !x.negated
                && x.count == 1
                && let Some(ci) = unwrap_alias_col(q, x.operand)
            {
                mark_col_flag(pinned, rowid_alias, ci);
            }
            true
        }
        ExprKind::SetTest(_) => false,
        _ => true,
    }
}

pub fn col_is_unpinned(tref: TableRef<'_>, ci: u32, blocked: &[bool]) -> bool {
    ci != ROWID_COL
        && (ci as u64) < blocked.len() as u64
        && !blocked[ci as usize]
        && fast_col_safe(tref, ci)
}

pub fn args_have_unpinned_col(
    q: &Query,
    tref: TableRef<'_>,
    first: u32,
    count: u32,
    blocked: &[bool],
    depth: u32,
    budget: &mut u64,
) -> bool {
    let base = first as u64;
    let n = count as u64;
    if !expr_args_in_bounds(q.args.len() as u64, base, n) {
        return false;
    }
    for k in 0..n {
        if expr_has_unpinned_col(q, tref, q.args[(base + k) as usize], blocked, depth, budget) {
            return true;
        }
    }
    false
}

/// True when `e` reduces (through `.Alias` and unary `+`/`-`) to a column,
/// `rowid`, or literal, or hits a depth/bounds/budget limit. SQLite's
/// `sqlite3ExprCanBeNull` strips unary `+`/`-` and folds `e IS [NOT] NULL` to
/// 0/1 in `WHERE` for `NOT NULL` columns (including `WITHOUT ROWID` and `STRICT`
/// primary keys), so such operands cannot prove row dependence.
pub fn is_foldable_null_operand(q: &Query, e: ExprId, depth: u32, budget: &mut u64) -> bool {
    let mut cur = e;
    let mut d = depth;
    while d < MAX_EXPR_DEPTH && (cur.raw as u64) < q.exprs.len() as u64 {
        if !spend_push_step(budget, 1) {
            return true;
        }
        let node = q.exprs[cur.raw as usize];
        if (node.hint & PUSH_SUB_HINTS) != 0 || find_sub_by_target(q, cur).is_some() {
            return true;
        }
        match node.kind {
            ExprKind::Alias(x) | ExprKind::Positive(x) | ExprKind::Neg(x) => {
                cur = x;
                d += 1;
            }
            ExprKind::Col(_) | ExprKind::Rowid | ExprKind::Lit(_) | ExprKind::Truth(_) => {
                return true;
            }
            _ => return false,
        }
    }
    true
}

pub fn is_null_rhs(q: &Query, e: ExprId, depth: u32, budget: &mut u64) -> bool {
    let mut cur = e;
    let mut d = depth;
    while d < MAX_EXPR_DEPTH && (cur.raw as u64) < q.exprs.len() as u64 {
        if !spend_push_step(budget, 1) {
            return true;
        }
        match q.exprs[cur.raw as usize].kind {
            ExprKind::Alias(x) => {
                cur = x;
                d += 1;
            }
            ExprKind::Lit(Val::Null) => return true,
            _ => return false,
        }
    }
    true
}

/// True when `e` references at least one stored, non-virtual local column that
/// is neither bare-projected (so no outer `col = const` can propagate into it)
/// nor pinned in `probe.filter`, and cannot be dropped by SQLite's `0 AND x`,
/// `1 OR x`, `x IN ()`, or `NOT NULL` `IS [NOT] NULL` folding. Such an
/// expression cannot be hoisted as a 0-column `WHERE` constant ahead of a seek.
pub fn expr_has_unpinned_col(
    q: &Query,
    tref: TableRef<'_>,
    e: ExprId,
    blocked: &[bool],
    depth: u32,
    budget: &mut u64,
) -> bool {
    if depth >= MAX_EXPR_DEPTH || e.raw as u64 >= q.exprs.len() as u64 {
        return false;
    }
    if !spend_push_step(budget, 1) {
        return false;
    }
    let node = q.exprs[e.raw as usize];
    if (node.hint & PUSH_SUB_HINTS) != 0 || find_sub_by_target(q, e).is_some() {
        return false;
    }
    let next = depth + 1;
    match node.kind {
        ExprKind::Col(ci) => !node.from_outer && col_is_unpinned(tref, ci, blocked),
        ExprKind::CmpCol(x) => col_is_unpinned(tref, x.col, blocked),
        ExprKind::Alias(x) | ExprKind::Positive(x) | ExprKind::Neg(x) | ExprKind::Not(x) => {
            expr_has_unpinned_col(q, tref, x, blocked, next, budget)
        }
        ExprKind::IsNull(x) => {
            !is_foldable_null_operand(q, x.operand, next, budget)
                && expr_has_unpinned_col(q, tref, x.operand, blocked, next, budget)
        }
        ExprKind::And(a, b) | ExprKind::Or(a, b) => {
            expr_has_unpinned_col(q, tref, a, blocked, next, budget)
                && expr_has_unpinned_col(q, tref, b, blocked, next, budget)
        }
        ExprKind::Bin(x) => {
            if (x.op == CMP_IS || x.op == CMP_IS_NOT) && is_null_rhs(q, x.rhs, next, budget) {
                return !is_foldable_null_operand(q, x.lhs, next, budget)
                    && expr_has_unpinned_col(q, tref, x.lhs, blocked, next, budget);
            }
            expr_has_unpinned_col(q, tref, x.lhs, blocked, next, budget)
                || expr_has_unpinned_col(q, tref, x.rhs, blocked, next, budget)
        }
        ExprKind::Between(x) => {
            expr_has_unpinned_col(q, tref, x.operand, blocked, next, budget)
                || expr_has_unpinned_col(q, tref, x.lo, blocked, next, budget)
                || expr_has_unpinned_col(q, tref, x.hi, blocked, next, budget)
        }
        ExprKind::Like(x) => {
            expr_has_unpinned_col(q, tref, x.operand, blocked, next, budget)
                || expr_has_unpinned_col(q, tref, x.pattern, blocked, next, budget)
                || matches!(x.escape, Some(es) if expr_has_unpinned_col(q, tref, es, blocked, next, budget))
        }
        ExprKind::InList(x) => {
            if x.count == 0 {
                return false;
            }
            expr_has_unpinned_col(q, tref, x.operand, blocked, next, budget)
                || args_have_unpinned_col(q, tref, x.first, x.count, blocked, next, budget)
        }
        ExprKind::Call(c) => {
            args_have_unpinned_col(q, tref, c.first, c.count, blocked, next, budget)
        }
        _ => false,
    }
}

pub fn build_arm_seek_info(
    s: &Schema,
    probe: &Query,
    ti: u64,
    budget: &mut u64,
) -> Option<(ArmSeekInfo, Vec<bool>)> {
    if !matches!(probe.sources[0].hint, IndexHint::Auto) {
        return None;
    }
    let table = &s.tables[ti as usize];
    if table.root < 2
        || table.cols.len() as u64 > MAX_PUSH_SCAN_STEPS
        || s.indexes.len() as u64 > MAX_PUSH_SCAN_STEPS
    {
        return None;
    }
    if !spend_push_step(budget, probe.exprs.len() as u64 + probe.cols.len() as u64) {
        return None;
    }
    let tref = table_ref_of(table);
    let (allow_sec_unique, no_prior_index) = match choose_index(s, probe, tref) {
        Ok(None) => (true, true),
        Ok(Some(plan)) => (
            !plan.unique_eq
                && access_score(
                    &plan.access,
                    matches!(plan.tail, IndexTail::Clustered(_)),
                    false,
                    1,
                ) < UNIQUE_EQ_SCORE,
            false,
        ),
        Err(_) => return None,
    };
    let mut used_cols = vec![false; table.cols.len()];
    let mut uses_rowid = false;
    for &node in probe.exprs.iter() {
        match node.kind {
            ExprKind::Rowid => {
                uses_rowid = true;
            }
            ExprKind::Col(ci) if !node.from_outer => {
                if is_rowid_col(tref, ci) {
                    uses_rowid = true;
                }
                if (ci as u64) < used_cols.len() as u64 {
                    used_cols[ci as usize] = true;
                }
            }
            ExprKind::CmpCol(x) => {
                if is_rowid_col(tref, x.col) {
                    uses_rowid = true;
                }
                if (x.col as u64) < used_cols.len() as u64 {
                    used_cols[x.col as usize] = true;
                }
            }
            _ => {}
        }
    }
    let mut blocked = vec![false; table.cols.len()];
    for pc in probe.cols.iter() {
        if let Some(ci) = unwrap_alias_col(probe, pc.expr) {
            mark_col_flag(&mut blocked, table.rowid_alias, ci);
        }
    }
    if let Some(fe) = probe.filter
        && !mark_pinned_cols(probe, fe, table.rowid_alias, 0, &mut blocked, budget)
    {
        for b in blocked.iter_mut() {
            *b = true;
        }
    }
    Some((
        ArmSeekInfo {
            table_idx: ti,
            allow_sec_unique,
            no_prior_index,
            uses_rowid,
            used_cols,
        },
        blocked,
    ))
}

pub fn classify_proj_safety(
    probe: &Query,
    e: ExprId,
    base_tref: Option<TableRef<'_>>,
    blocked: &[bool],
    budget: &mut u64,
) -> ProjSafety {
    let node = probe.exprs[e.raw as usize];
    if (node.hint & PUSH_SUB_HINTS) != 0 || find_sub_by_target(probe, e).is_some() {
        return ProjSafety::ConstFallible;
    }
    match node.kind {
        ExprKind::Lit(v) => {
            if matches!(node.json_lit, JsonLit::Tvf | JsonLit::Fn)
                && matches!(v, Val::LitText { .. })
            {
                ProjSafety::ConstFallible
            } else {
                ProjSafety::Infallible
            }
        }
        ExprKind::Truth(_) | ExprKind::Rowid => ProjSafety::Infallible,
        ExprKind::Col(ci) if !node.from_outer => {
            if let Some(tref) = base_tref
                && fast_col_safe(tref, ci)
            {
                ProjSafety::Infallible
            } else {
                ProjSafety::ConstFallible
            }
        }
        _ => {
            if !blocked.is_empty()
                && let Some(tref) = base_tref
                && expr_has_unpinned_col(probe, tref, e, blocked, 0, budget)
            {
                ProjSafety::RowFallible
            } else {
                ProjSafety::ConstFallible
            }
        }
    }
}

pub fn items_guard_flags(items: &[PushItem]) -> (bool, bool) {
    let mut any_guard = false;
    let mut single_guard = false;
    for item in items.iter() {
        if let PushItem::Guard { scope, .. } = item {
            any_guard = true;
            if matches!(*scope, GuardScope::SingleSource) {
                single_guard = true;
            }
        }
    }
    (any_guard, single_guard)
}

/// Classify every top-level `AND` conjunct of a bound single-base-table
/// `probe.filter` so an appended equality cannot seek past a 0-column (or
/// constant-pinned) fallible predicate.
pub fn classify_filter_safety(
    s: &Schema,
    env: &Scope<'_>,
    probe: &Query,
    ti: u64,
    e: ExprId,
    blocked: &[bool],
    depth: u32,
    st: &mut CollectState,
) -> ProjSafety {
    if depth >= MAX_EXPR_DEPTH || e.raw as u64 >= probe.exprs.len() as u64 {
        return ProjSafety::ConstFallible;
    }
    if !spend_push_step(&mut st.budget, 1) {
        return ProjSafety::ConstFallible;
    }
    let node = probe.exprs[e.raw as usize];
    if (node.hint & PUSH_SUB_HINTS) != 0
        || matches!(node.collate, Some(Collation::Unknown))
        || find_sub_by_target(probe, e).is_some()
    {
        return ProjSafety::ConstFallible;
    }
    match node.kind {
        ExprKind::And(a, b) => {
            let la = classify_filter_safety(s, env, probe, ti, a, blocked, depth + 1, st);
            if matches!(la, ProjSafety::ConstFallible) {
                return ProjSafety::ConstFallible;
            }
            let lb = classify_filter_safety(s, env, probe, ti, b, blocked, depth + 1, st);
            if matches!(lb, ProjSafety::ConstFallible) {
                ProjSafety::ConstFallible
            } else if matches!(la, ProjSafety::RowFallible) || matches!(lb, ProjSafety::RowFallible)
            {
                ProjSafety::RowFallible
            } else {
                ProjSafety::Infallible
            }
        }
        ExprKind::Alias(x) => classify_filter_safety(s, env, probe, ti, x, blocked, depth + 1, st),
        _ => {
            if scan_conj_safe(s, env, probe, e, ScanMode::BoundBase(ti), depth, st) {
                ProjSafety::Infallible
            } else if !blocked.is_empty()
                && expr_has_unpinned_col(
                    probe,
                    table_ref_of(&s.tables[ti as usize]),
                    e,
                    blocked,
                    depth,
                    &mut st.budget,
                )
            {
                ProjSafety::RowFallible
            } else {
                ProjSafety::ConstFallible
            }
        }
    }
}

pub fn snapshot_arm_meta(
    s: &Schema,
    env: &Scope<'_>,
    probe: &Query,
    rel: &Relation,
    arm_src: ArmSource,
    can_push: bool,
    items: &[PushItem],
) -> PushArmMeta {
    let (any_guard, single_guard) = items_guard_flags(items);
    let mut st = CollectState {
        spare: 0,
        budget: MAX_PUSH_SCAN_STEPS,
        eqs: 0,
        guards: 0,
        items: Vec::new(),
    };
    let base_ti = if let ArmSource::Base(ti) = arm_src {
        Some(ti)
    } else {
        None
    };
    let filter_safe = if can_push && let Some(fe) = probe.filter {
        match arm_src {
            ArmSource::Base(ti) => {
                scan_conj_safe(s, env, probe, fe, ScanMode::BoundBase(ti), 0, &mut st)
            }
            ArmSource::FilterGuarded => {
                scan_conj_safe(s, env, probe, fe, ScanMode::Unbound, 0, &mut st)
            }
            ArmSource::Other => true,
        }
    } else {
        true
    };
    let mut arm_can_push = can_push && (filter_safe || base_ti.is_some());
    let (seek, blocked) = if arm_can_push
        && (single_guard || !filter_safe)
        && let Some(ti) = base_ti
    {
        match build_arm_seek_info(s, probe, ti, &mut st.budget) {
            Some((info, blk)) => (Some(info), blk),
            None => (None, Vec::new()),
        }
    } else {
        (None, Vec::new())
    };
    let mut init_mode: PushMode = PushMode::Always;
    if arm_can_push && !filter_safe {
        if let Some(ti) = base_ti
            && let Some(fe) = probe.filter
            && seek.is_some()
        {
            match classify_filter_safety(s, env, probe, ti, fe, &blocked, 0, &mut st) {
                ProjSafety::Infallible => {}
                ProjSafety::RowFallible => {
                    init_mode = PushMode::UncontestedSeek;
                }
                ProjSafety::ConstFallible => {
                    arm_can_push = false;
                }
            }
        } else {
            arm_can_push = false;
        }
    }
    let base_tref = match base_ti {
        Some(ti) => Some(table_ref_of(&s.tables[ti as usize])),
        None => None,
    };
    let mut cols = Vec::with_capacity(rel.cols.len());
    for k in 0..rel.cols.len() as u64 {
        let c = &rel.cols[k as usize];
        let sc = if k < rel.set_coll.len() as u64 {
            rel.set_coll[k as usize]
        } else {
            None
        };
        let (local_col, base_col, safety) = if k < probe.cols.len() as u64 {
            let pe = probe.cols[k as usize].expr;
            if (pe.raw as u64) < probe.exprs.len() as u64 {
                let pnode = probe.exprs[pe.raw as usize];
                let bc = if pnode.from_outer {
                    None
                } else {
                    match pnode.kind {
                        ExprKind::Col(ci) => Some(ci),
                        ExprKind::Rowid => Some(ROWID_COL),
                        _ => None,
                    }
                };
                let saf = if any_guard && arm_can_push {
                    classify_proj_safety(probe, pe, base_tref, &blocked, &mut st.budget)
                } else {
                    ProjSafety::ConstFallible
                };
                (bc.is_some(), if base_ti.is_some() { bc } else { None }, saf)
            } else {
                (false, None, ProjSafety::ConstFallible)
            }
        } else {
            (false, None, ProjSafety::ConstFallible)
        };
        cols.push(PushColMeta {
            raw_name: c.name.to_text(),
            affinity: c.affinity,
            coll: c.coll,
            has_coll: c.has_coll,
            set_coll: sc,
            local_col,
            base_col,
            safety,
        });
    }
    PushArmMeta {
        cols,
        filter_depth: snapshot_filter_depth(probe),
        can_push: arm_can_push,
        init_mode,
        seek,
        hits: Vec::new(),
    }
}

pub fn effective_push_coll(col_decl: Option<Collation>, pred: &PushedEq) -> Collation {
    let (l_exp, r_exp, l_decl, r_decl) = if pred.col_on_left {
        (
            pred.col_explicit,
            pred.lit_explicit,
            col_decl,
            pred.lit_coll,
        )
    } else {
        (
            pred.lit_explicit,
            pred.col_explicit,
            pred.lit_coll,
            col_decl,
        )
    };
    l_exp.unwrap_or_else(|| {
        r_exp.unwrap_or_else(|| l_decl.unwrap_or_else(|| r_decl.unwrap_or(Collation::Binary)))
    })
}

pub fn key_matches(k: IndexKey, ci: u32, eff_coll: Collation) -> bool {
    k.column == ci && k.coll == eff_coll
}

pub fn keys_compete(keys: &[IndexKey], ci: u32, eff_coll: Collation, used: &[bool]) -> bool {
    for &k in keys.iter() {
        if key_matches(k, ci, eff_coll) {
            return false;
        }
    }
    for &k in keys.iter() {
        if k.column as u64 >= used.len() as u64 || !used[k.column as usize] {
            return false;
        }
    }
    true
}

pub fn lead_competes(keys: &[IndexKey], ci: u32, eff_coll: Collation, used: &[bool]) -> bool {
    if keys.is_empty() {
        return true;
    }
    let k = keys[0];
    !key_matches(k, ci, eff_coll)
        && (k.column as u64) < used.len() as u64
        && used[k.column as usize]
}

/// True when `col = pred.val` is guaranteed to win index selection in both
/// `bsqlite` and SQLite 3.55.0:
/// - IPK/`rowid` with `BINARY` collation and `INTEGER` comparison affinity.
/// - Non-IPK `SeekOnly`: 1-column non-partial `UNIQUE` index or 1-column
///   `WITHOUT ROWID` clustered PK, no `rowid` reference, and no competing
///   unique key whose full layout omits `(col, eff_coll)` and is referenced in
///   the arm (on `WITHOUT ROWID` tables, `secondary_keys` appends the PK
///   suffix, which SQLite filters before reading the table row).
/// - `UncontestedSeek`: also accepts a non-unique non-partial index (or ordered
///   `WITHOUT ROWID` PK) leading with `(col, eff_coll)` when no prior index was
///   chosen, `sqlite_stat1` is absent, and no other index or clustered PK is
///   unparsed or leads with a referenced column other than `(col, eff_coll)`.
pub fn can_seek_eq(
    s: &Schema,
    seek: &ArmSeekInfo,
    meta: &PushColMeta,
    pred: &PushedEq,
    mode: PushMode,
) -> bool {
    let Some(ci) = meta.base_col else {
        return false;
    };
    let table = &s.tables[seek.table_idx as usize];
    let is_ipk = !table.without_rowid && (ci == ROWID_COL || table.rowid_alias == Some(ci));
    if is_ipk {
        let decl = if ci == ROWID_COL {
            None
        } else {
            Some(table.cols[ci as usize].coll)
        };
        return matches!(effective_push_coll(decl, pred), Collation::Binary)
            && folded_comparison_affinity(Affinity::Integer, pred.lit_aff)
                == Some(Affinity::Integer);
    }
    if ci == ROWID_COL || ci as u64 >= table.cols.len() as u64 {
        return false;
    }
    if !seek.allow_sec_unique || seek.uses_rowid {
        return false;
    }
    if s.indexes.len() as u64 > MAX_PUSH_SCAN_STEPS {
        return false;
    }
    let col = &table.cols[ci as usize];
    let Some(ea) = folded_comparison_affinity(col.affinity, pred.lit_aff) else {
        return false;
    };
    if ea != col.affinity
        && !(matches!(col.affinity, Affinity::Text) && matches!(ea, Affinity::Blob))
    {
        return false;
    }
    let eff_coll = effective_push_coll(Some(col.coll), pred);
    let used = &seek.used_cols;
    let mut uniq_match = false;
    let mut uniq_blocked = false;
    let mut any_match = false;
    let mut any_blocked = !matches!(mode, PushMode::UncontestedSeek) || !seek.no_prior_index;
    if table.without_rowid {
        let Some(cl) = &table.cluster else {
            return false;
        };
        let terms = &cl.terms;
        if cl.ordered && terms.len() == 1 && key_matches(terms[0], ci, eff_coll) {
            uniq_match = true;
            any_match = true;
        } else {
            if terms.is_empty() || keys_compete(terms, ci, eff_coll, used) {
                uniq_blocked = true;
            }
            if cl.ordered && !terms.is_empty() && key_matches(terms[0], ci, eff_coll) {
                any_match = true;
            } else if lead_competes(terms, ci, eff_coll, used) {
                any_blocked = true;
            }
        }
    }
    for ix in s.indexes.iter() {
        if !name_eq(&ix.table, &table.name) {
            continue;
        }
        let keys = &ix.layout.keys;
        let parsed = !keys.is_empty() && keys.len() as u64 == ix.layout.arity;
        let usable = usable_table_index(ix, table);
        if ix.unique {
            if usable
                && ix.layout.arity == 1
                && keys.len() == 1
                && key_matches(keys[0], ci, eff_coll)
            {
                uniq_match = true;
            } else if !parsed || keys_compete(keys, ci, eff_coll, used) {
                uniq_blocked = true;
            }
        }
        if !any_blocked {
            if !parsed {
                any_blocked = true;
            } else if usable && key_matches(keys[0], ci, eff_coll) {
                any_match = true;
            } else if lead_competes(keys, ci, eff_coll, used) {
                any_blocked = true;
            }
        }
        if uniq_blocked && any_blocked {
            return false;
        }
    }
    if uniq_match && !uniq_blocked {
        return true;
    }
    any_match
        && !any_blocked
        && (s.tables.len() as u64) <= MAX_PUSH_SCAN_STEPS
        && s.table_index("sqlite_stat1").is_none()
}

pub fn find_named_col(cols: &[ColSpec], name: &str) -> Option<u64> {
    let mut found: Option<u64> = None;
    for k in 0..cols.len() as u64 {
        if matches!(cols[k as usize].visibility, Visibility::Visible)
            && name_eq(&cols[k as usize].name, name)
        {
            if found.is_some() {
                return None;
            }
            found = Some(k);
        }
    }
    found
}

/// Resolve ordered `items` against one described arm (and, for `UNION ALL`,
/// the merged output relation's affinity/collation), enforcing `Guard`
/// visibility and `ProjSafety` transitions before each subsequent `Eq`.
pub fn resolve_arm_hits(
    s: &Schema,
    named_cols: &[ColSpec],
    merged_set_coll: Option<&[Option<Collation>]>,
    items: &[PushItem],
    arm: &mut PushArmMeta,
) -> bool {
    if !arm.can_push {
        return false;
    }
    let mut mode = arm.init_mode;
    for ii in 0..items.len() as u64 {
        match &items[ii as usize] {
            PushItem::Guard { col, scope } => {
                // Missing from the source's own output columns means the name
                // could bind to a SELECT-list alias or outer scope; stop.
                let Some(k) = find_named_col(named_cols, col) else {
                    break;
                };
                if k >= arm.cols.len() as u64 {
                    break;
                }
                match arm.cols[k as usize].safety {
                    ProjSafety::Infallible => {}
                    ProjSafety::RowFallible => {
                        if !matches!(*scope, GuardScope::SingleSource) {
                            break;
                        }
                        mode = PushMode::SeekOnly;
                    }
                    ProjSafety::ConstFallible => break,
                }
            }
            PushItem::Eq(pred) => {
                let Some(k) = find_named_col(named_cols, &pred.col) else {
                    continue;
                };
                if k >= arm.cols.len() as u64 {
                    continue;
                }
                let ac = &arm.cols[k as usize];
                if !ac.local_col
                    || matches!(ac.affinity, Affinity::Real)
                    || matches!(ac.coll, Collation::Unknown)
                {
                    continue;
                }
                if let Some(msc) = merged_set_coll {
                    let mc = &named_cols[k as usize];
                    if matches!(mc.affinity, Affinity::Real)
                        || matches!(mc.coll, Collation::Unknown)
                    {
                        continue;
                    }
                    let m_set = if k < msc.len() as u64 {
                        msc[k as usize].unwrap_or(Collation::Binary)
                    } else {
                        Collation::Binary
                    };
                    if matches!(m_set, Collation::Unknown) {
                        continue;
                    }
                    let a_set = ac.set_coll.unwrap_or(Collation::Binary);
                    if ac.affinity != mc.affinity
                        || ac.coll != mc.coll
                        || ac.has_coll != mc.has_coll
                        || a_set != m_set
                    {
                        continue;
                    }
                }
                if !matches!(mode, PushMode::Always) {
                    let Some(seek) = &arm.seek else {
                        continue;
                    };
                    if !can_seek_eq(s, seek, ac, pred, mode) {
                        continue;
                    }
                }
                arm.hits.push(ArmPushHit {
                    col_idx: k,
                    item_idx: ii,
                });
            }
        }
    }
    !arm.hits.is_empty()
}

/// Append one pushed equality conjunct after `child.filter` for output column
/// `k`. Returns silently when the projection cannot be mirrored as a safe bare
/// local name or when depth or literal-arena limits would be reached.
pub fn apply_pushed_eq_at(
    s: &Schema,
    env: &Scope<'_>,
    child: &mut Query,
    k: u64,
    meta: &PushColMeta,
    pred: &PushedEq,
    cur_depth: &mut u32,
) {
    if !meta.local_col
        || matches!(meta.affinity, Affinity::Real)
        || matches!(meta.coll, Collation::Unknown)
    {
        return;
    }
    if child.filter.is_some() && *cur_depth >= MAX_EXPR_DEPTH {
        return;
    }
    let next_depth: u32 = if child.filter.is_some() {
        (*cur_depth).max(2) + 1
    } else {
        2
    };
    if next_depth >= MAX_EXPR_DEPTH {
        return;
    }
    let lit_len = binding_bytes(&pred.val);
    let mut budget = MAX_PUSH_SCAN_STEPS;
    let single_star = child.cols.len() == 1
        && child.cols[0].is_star
        && child.sources.len() == 1
        && matches!(child.sources[0].tvf_kind, TvfKind::None);
    let col_node = if single_star {
        if meta.raw_name.is_empty() {
            return;
        }
        if is_unsafe_col(
            s,
            env,
            child,
            &meta.raw_name,
            None,
            ColRefCheck::FilterRead,
            &mut budget,
        ) {
            return;
        }
        if child.lits.len() as u64 > MAX_BUFFERED_RECORD {
            return;
        }
        let rem = MAX_BUFFERED_RECORD - child.lits.len() as u64;
        if meta.raw_name.len() as u64 > rem || lit_len > rem - meta.raw_name.len() as u64 {
            return;
        }
        let span = intern(child, &meta.raw_name);
        ExprNode {
            kind: ExprKind::Name(span),
            no_alias: true,
            hint: EXPR_HINT_QUOTED,
            collate: pred.col_explicit,
            qualifier: None,
            outer_col: NO_TRIGGER_OUTER_COL,
            in_main: false,
            from_outer: false,
            json_lit: JsonLit::None,
            affinity: Affinity::None,
            register_coll: None,
        }
    } else {
        if k >= child.cols.len() as u64 {
            return;
        }
        for j in 0..(k + 1) {
            if child.cols[j as usize].is_star
                || matches!(
                    child.exprs[child.cols[j as usize].expr.raw as usize].kind,
                    ExprKind::Star
                )
            {
                return;
            }
        }
        let proj = child.exprs[child.cols[k as usize].expr.raw as usize];
        let ExprKind::Name(span) = proj.kind else {
            return;
        };
        if proj.collate.is_some()
            || !matches!(proj.affinity, Affinity::None)
            || proj.register_coll.is_some()
            || proj.from_outer
        {
            return;
        }
        if (proj.hint & (PUSH_SUB_HINTS | EXPR_HINT_STRIP_DECL_COLL)) != 0 {
            return;
        }
        let col_name = span_str(&child.lits, span);
        if proj.qualifier.is_none()
            && !proj.in_main
            && (proj.hint & EXPR_HINT_QUOTED) == 0
            && is_truth_name(&col_name)
        {
            return;
        }
        if is_unsafe_col(
            s,
            env,
            child,
            &col_name,
            proj.qualifier,
            ColRefCheck::FilterRead,
            &mut budget,
        ) {
            return;
        }
        if child.lits.len() as u64 > MAX_BUFFERED_RECORD
            || lit_len > MAX_BUFFERED_RECORD - child.lits.len() as u64
        {
            return;
        }
        ExprNode {
            kind: ExprKind::Name(span),
            qualifier: proj.qualifier,
            in_main: proj.in_main,
            no_alias: true,
            hint: proj.hint & EXPR_HINT_QUOTED,
            collate: pred.col_explicit,
            outer_col: NO_TRIGGER_OUTER_COL,
            from_outer: false,
            json_lit: JsonLit::None,
            affinity: Affinity::None,
            register_coll: None,
        }
    };
    let Ok(lit_val) = subquery_value(&pred.val, &mut child.lits) else {
        return;
    };
    let col_id = push_node(child, col_node.kind);
    child.exprs[col_id.raw as usize] = col_node;
    let lit_id = push_node(child, ExprKind::Lit(lit_val));
    child.exprs[lit_id.raw as usize].affinity = pred.lit_aff;
    child.exprs[lit_id.raw as usize].register_coll = pred.lit_coll;
    child.exprs[lit_id.raw as usize].collate = pred.lit_explicit;
    let (lhs, rhs) = if pred.col_on_left {
        (col_id, lit_id)
    } else {
        (lit_id, col_id)
    };
    let eq_id = push_node(
        child,
        ExprKind::Bin(ExprBin {
            op: CMP_EQ,
            lhs,
            rhs,
        }),
    );
    match child.filter {
        None => {
            child.filter = Some(eq_id);
        }
        Some(old) => {
            child.filter = Some(push_node(child, ExprKind::And(old, eq_id)));
        }
    }
    *cur_depth = next_depth;
}

pub fn apply_arm_hits(
    s: &Schema,
    env: &Scope<'_>,
    child: &mut Query,
    arm: &PushArmMeta,
    items: &[PushItem],
) {
    let mut cur_depth = arm.filter_depth;
    for &hit in arm.hits.iter() {
        if let PushItem::Eq(pred) = &items[hit.item_idx as usize] {
            apply_pushed_eq_at(
                s,
                env,
                child,
                hit.col_idx,
                &arm.cols[hit.col_idx as usize],
                pred,
                &mut cur_depth,
            );
        }
    }
}

/// Prepare outer equality predicates for a derived-table or view `child` query.
/// Returns `true` when the caller should forward `items` into an eligible
/// `UNION ALL` compound; otherwise rewrites a single `SELECT`'s `WHERE` in place.
pub fn prepare_source_pushdown(
    p: &mut Pager,
    s: &Schema,
    env: &mut Scope<'_>,
    child: &mut Query,
    col_names: &[Str],
    items: &[PushItem],
    kind: PushSourceKind,
    depth: u64,
) -> bool {
    if items.is_empty() || push_budget_exhausted(env, depth) {
        return false;
    }
    if can_push_compound(child) {
        return true;
    }
    push_into_select(p, s, env, child, col_names, items, kind, depth);
    false
}

/// Speculatively describe a single `SELECT` child and push matching outer
/// equality predicates into `child.filter` before execution.
pub fn push_into_select(
    p: &mut Pager,
    s: &Schema,
    env: &mut Scope<'_>,
    child: &mut Query,
    col_names: &[Str],
    items: &[PushItem],
    kind: PushSourceKind,
    depth: u64,
) {
    if items.is_empty() || push_budget_exhausted(env, depth) {
        return;
    }
    if !can_push_select_shape(s, child) {
        return;
    }
    if has_fallible_join_on(s, env, child) {
        env.push_work = env.push_work.saturating_add(1);
        return;
    }
    let arm_src = classify_arm_source(s, env, child);
    let guard = enter_push_probe(env);
    charge_spec_work(env, 1);
    let described: Result<(PushArmMeta, Vec<ColSpec>), Error> = 'try_1: {
        let mut probe = child.clone();
        if matches!(kind, PushSourceKind::Derived) {
            probe.derived = true;
            if probe.outer.is_none() {
                let (co, ce, _ob) = match charge_clone_outer_pair(
                    &mut env.retained,
                    &env.outer,
                    &env.outer_extra,
                    depth,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                probe.outer = co;
                probe.outer_extra = ce;
            }
        }
        let mut rel = relation();
        let mut sink = Output::memory();
        let _ = match run_query(
            p,
            &mut probe,
            s,
            env,
            Run {
                destination: Destination::Typed,
                depth,
                header: false,
                pull: false,
                exists_only: false,
                trusted_indexes: false,
                key_proj: KeyProj::None,
                pushed: PushedRef::Absent,
            },
            &mut rel,
            &mut sink,
        ) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        let meta = snapshot_arm_meta(s, env, &probe, &rel, arm_src, true, items);
        match name_relation(&mut rel, col_names, env.hash_key) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok((meta, rel.cols))
    };
    leave_push_probe(env, guard);
    let Ok((mut meta, named_cols)) = described else {
        return;
    };
    if resolve_arm_hits(s, &named_cols, None, items, &mut meta) {
        apply_arm_hits(s, env, child, &meta, items);
    }
}

/// Speculatively describe every arm of a `UNION ALL` compound, merge their
/// column metadata through `combine_rows`, and record hits only for arms whose
/// affinity and collation match the merged output column. Returns an empty
/// vector when pushdown cannot apply or no arm matches.
pub fn plan_compound_pushdown(
    p: &mut Pager,
    q: &mut Query,
    s: &Schema,
    env: &mut Scope<'_>,
    depth: u64,
    items: &[PushItem],
    col_names: &[Str],
) -> Vec<PushArmMeta> {
    if items.is_empty() || push_budget_exhausted(env, depth) {
        return Vec::new();
    }
    if !can_push_compound(q) {
        return Vec::new();
    }
    let n_arms = q.arms.len() as u64;
    if n_arms > (MAX_PUSH_WORK - env.push_work) / 2 {
        return Vec::new();
    }
    let guard = enter_push_probe(env);
    let described: Result<(Vec<PushArmMeta>, Relation), Error> = 'try_2: {
        let mut arms = Vec::with_capacity(n_arms as usize);
        let mut merged = relation();
        for ai in 0..n_arms {
            if push_probe_exhausted(env, &guard) {
                break 'try_2 Err(Error::ResourceLimit);
            }
            charge_spec_work(env, 1);
            let arm = &q.arms[ai as usize];
            if arm.after_with {
                env.no_values_merge = true;
            }
            let mut probe = match child_query(env, &arm.sql, arm.base) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            if q.derived && ai == 0 {
                probe.derived = true;
            }
            let can_push =
                can_push_select_shape(s, &probe) && !has_fallible_join_on(s, env, &probe);
            let arm_src = if can_push {
                classify_arm_source(s, env, &probe)
            } else {
                ArmSource::Other
            };
            let (co, ce, ob) = if q.outer.is_some() {
                match charge_clone_outer_pair(&mut env.retained, &q.outer, &q.outer_extra, depth) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }
            } else {
                match charge_clone_outer_pair(
                    &mut env.retained,
                    &env.outer,
                    &env.outer_extra,
                    depth,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }
            };
            probe.outer = co;
            probe.outer_extra = ce;
            let mut rows = relation();
            let arm_res = run_compound_arm(
                p,
                &mut q.outer,
                &mut q.outer_extra,
                &mut probe,
                s,
                env,
                depth,
                false,
                &mut rows,
            );
            env.retained -= ob;
            if let Err(err) = arm_res {
                break 'try_2 Err(err);
            }
            arms.push(snapshot_arm_meta(
                s, env, &probe, &rows, arm_src, can_push, items,
            ));
            if matches!(arm.op, SetOp::Start) {
                merged = rows;
            } else {
                match combine_rows(&mut merged, rows, arm.op, false) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
            }
        }
        match name_relation(&mut merged, col_names, env.hash_key) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok((arms, merged))
    };
    leave_push_probe(env, guard);
    let Ok((mut arms, merged)) = described else {
        return Vec::new();
    };
    let mut any_hit = false;
    let msc = &merged.set_coll;
    let mcols = &merged.cols;
    for ai in 0..n_arms {
        if resolve_arm_hits(s, mcols, Some(msc), items, &mut arms[ai as usize]) {
            any_hit = true;
        }
    }
    if !any_hit {
        return Vec::new();
    }
    arms
}

pub fn apply_compound_arm_pushdown(
    child: &mut Query,
    s: &Schema,
    env: &Scope<'_>,
    arms: &[PushArmMeta],
    items: &[PushItem],
    ai: u64,
) {
    if ai >= arms.len() as u64 || arms[ai as usize].hits.is_empty() {
        return;
    }
    apply_arm_hits(s, env, child, &arms[ai as usize], items);
}
