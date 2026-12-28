use crate::*;

/// The declared DEFAULT of one column, materialized for a short record.
pub fn col_default(q: &Query, ci: u32) -> Val {
    let mut i: u64 = 0;
    while i < q.defaults.len() as u64 {
        if q.defaults[i as usize].col == ci {
            return q.defaults[i as usize].val;
        }
        i += 1;
    }
    Val::Null
}

pub fn span_str(lits: &[u8], span: StrSpan) -> Str {
    let off = span.off as u64;
    let len = span.len as u64;
    bytes_to_str(&lits[off as usize..(off + len) as usize]).unwrap_or_default()
}

pub fn find_select_alias(cols: &[ProjCol], name: &str) -> Option<ExprId> {
    let mut i: u64 = 0;
    while i < cols.len() as u64 {
        if let Some(alias) = &cols[i as usize].alias
            && name_eq(alias, name)
        {
            return Some(cols[i as usize].expr);
        }
        i += 1;
    }
    None
}

pub fn push_lit_bytes(lits: &mut Vec<u8>, bytes: &[u8]) -> Result<Val, Error> {
    let off = lits.len() as u64;
    if off + bytes.len() as u64 > MAX_BUFFERED_RECORD {
        return Err(Error::ResourceLimit);
    }
    lits.extend_from_slice(bytes);
    Ok(Val::LitText {
        off: off as u32,
        len: bytes.len() as u64 as u32,
    })
}

pub fn real_as_exact_int(f: f64) -> Option<i64> {
    if f >= -9223372036854775808.0 && f < 9223372036854775808.0 {
        let i = f.trunc() as i64;
        if i as f64 == f {
            return Some(i);
        }
    }
    None
}

#[derive(Clone, Copy, Debug)]
pub enum AffinitySource {
    Text,
    Real,
}

/// Storage keeps the sign of a REAL zero. The minimum signed integer is
/// exact as a REAL, but a decimal string outside i64 can round to it too.
pub fn affinity_integer(f: f64, source: AffinitySource) -> Option<i64> {
    if f.to_bits() == (1u64 << 63) {
        return None;
    }
    if matches!(source, AffinitySource::Text) && f == -9223372036854775808.0 {
        return None;
    }
    real_as_exact_int(f)
}

/// Materializes a text `DEFAULT` literal with SQLite column affinity applied.
pub fn default_text_val(lits: &mut Vec<u8>, s: &str, aff: Affinity) -> Result<Val, Error> {
    let b = s.as_bytes();
    if matches!(aff, Affinity::Integer | Affinity::Numeric) && numeric_text_like(b) {
        let num = text_to_num(b);
        if let Val::Real(f) = num
            && let Some(i) = affinity_integer(f, AffinitySource::Text)
        {
            return Ok(Val::Int(i));
        }
        return Ok(num);
    }
    if matches!(aff, Affinity::Real) && numeric_text_like(b) {
        return Ok(Val::Real(real_of(text_to_num(b))));
    }
    push_lit_bytes(lits, b)
}

/// Materializes an integer `DEFAULT` literal with SQLite column affinity applied.
pub fn default_int_val(lits: &mut Vec<u8>, n: i64, aff: Affinity) -> Result<Val, Error> {
    if matches!(aff, Affinity::Real) {
        return Ok(Val::Real(n as f64));
    }
    if matches!(aff, Affinity::Text) {
        let mut sb = [0; 24];
        let slen = write_i64(&mut sb, 0, n);
        return push_lit_bytes(lits, &sb[..slen as usize]);
    }
    Ok(Val::Int(n))
}

/// Materializes a real `DEFAULT` literal with SQLite column affinity applied.
pub fn default_real_val(lits: &mut Vec<u8>, f: f64, aff: Affinity) -> Result<Val, Error> {
    if matches!(aff, Affinity::Integer | Affinity::Numeric) {
        if let Some(i) = affinity_integer(f, AffinitySource::Real) {
            return Ok(Val::Int(i));
        }
        return Ok(Val::Real(f));
    }
    if matches!(aff, Affinity::Text) {
        let mut tmp = Bytes::with_capacity(32);
        fmt_real(f, &mut tmp);
        return push_lit_bytes(lits, &tmp);
    }
    Ok(Val::Real(f))
}

/// The physical slot `+ 1` of one column (0 when it stores no field of its own).
pub fn tree_slot(t: TableRef<'_>, ci: u32) -> u64 {
    if is_rowid_col(t, ci) {
        return 0;
    }
    let idx = ci as u64;
    if idx >= t.cols.len() as u64 {
        return 0;
    }
    let slot = t.cols[idx as usize].slot;
    if slot < 0 {
        return 0;
    }
    slot as u64 + 1
}

pub fn bind_defaults(q: &mut Query, t: TableRef<'_>) -> Result<(), Error> {
    {
        let now_ns = state_now_ns(q.sql);
        bind_defaults_at(q, t, now_ns)
    }
}

pub fn has_clock_defaults(q: &Query, t: TableRef<'_>) -> bool {
    for i in 0..q.defaults.len() as u64 {
        let col = q.defaults[i as usize].col;
        if (col as u64) < t.cols.len() as u64
            && matches!(
                t.cols[col as usize].dflt,
                Dflt::CurrentDate | Dflt::CurrentTime | Dflt::CurrentTimestamp
            )
        {
            return true;
        }
    }
    false
}

/// Cached plans keep literal offsets; refresh clock defaults at execution.
pub fn refresh_defaults(q: &mut Query, t: TableRef<'_>, now_ns: i64) {
    for i in 0..q.defaults.len() as u64 {
        let col = q.defaults[i as usize].col;
        if col as u64 >= t.cols.len() as u64 {
            continue;
        }
        let s = match t.cols[col as usize].dflt {
            Dflt::CurrentDate => Some(current_date_text(now_ns)),
            Dflt::CurrentTime => Some(current_time_text(now_ns)),
            Dflt::CurrentTimestamp => Some(current_timestamp_text(now_ns)),
            _ => None,
        };
        let Some(text) = &s else {
            continue;
        };
        let bytes = text.as_bytes();
        match q.defaults[i as usize].val {
            Val::LitText { off, len } => {
                if len as u64 == bytes.len() as u64
                    && (off as u64 + len as u64) <= q.lits.len() as u64
                {
                    for k in 0..bytes.len() as u64 {
                        q.lits[(off as u64 + k) as usize] = bytes[k as usize];
                    }
                }
            }
            _ => {}
        }
    }
}

pub fn bind_defaults_at(q: &mut Query, t: TableRef<'_>, now_ns: i64) -> Result<(), Error> {
    // a row written before `ALTER TABLE ADD COLUMN` is short by that column: read its
    // declared DEFAULT coerced by the column's affinity rather than NULL.
    let mut dc: u64 = 0;
    while dc < t.cols.len() as u64 {
        let col = dc as u32;
        let aff = t.cols[dc as usize].affinity;
        match &t.cols[dc as usize].dflt {
            Dflt::Text(s) => {
                let v = default_text_val(&mut q.lits, s, aff)?;
                q.defaults.push(ColDefault { col, val: v });
            }
            Dflt::Blob(hex) => {
                let val = decode_blob(&mut q.lits, hex, 0)?;
                q.defaults.push(ColDefault { col, val });
            }
            Dflt::Int(n) => {
                let v = default_int_val(&mut q.lits, *n, aff)?;
                q.defaults.push(ColDefault { col, val: v });
            }
            Dflt::Real(f) => {
                let v = default_real_val(&mut q.lits, *f, aff)?;
                q.defaults.push(ColDefault { col, val: v });
            }
            Dflt::Null => q.defaults.push(ColDefault {
                col,
                val: Val::Null,
            }),
            Dflt::None => {}
            Dflt::Expr(_) | Dflt::Unsupported => {}
            Dflt::CurrentDate => {
                let s = current_date_text(now_ns);
                let b = s.as_bytes();
                let val = push_lit_bytes(&mut q.lits, b)?;
                q.defaults.push(ColDefault { col, val });
            }
            Dflt::CurrentTime => {
                let s = current_time_text(now_ns);
                let b = s.as_bytes();
                let val = push_lit_bytes(&mut q.lits, b)?;
                q.defaults.push(ColDefault { col, val });
            }
            Dflt::CurrentTimestamp => {
                let s = current_timestamp_text(now_ns);
                let b = s.as_bytes();
                let val = push_lit_bytes(&mut q.lits, b)?;
                q.defaults.push(ColDefault { col, val });
            }
        }
        dc += 1;
    }
    Ok(())
}

/// True for an unaliased derived table (`Parser.nested` sets `sql.len > 0` for
/// valid UTF-8 SQL), which has no qualifier name in SQLite.
pub fn source_is_unnamed(src: &Source) -> bool {
    src.alias.is_none() && !src.sql.is_empty()
}

/// Owned qualifier name for `OuterScope`, or `.None` for an unaliased derived table.
pub fn source_qualifier(src: &Source) -> Option<Str> {
    if source_is_unnamed(src) {
        return None;
    }
    Some(src.alias.as_deref().unwrap_or(&src.name).to_text())
}

/// SQLite resolves a declared column before its pseudo-rowid names. An alias
/// replaces (does not supplement) the original table name for qualification.
pub fn qualifier_matches(src: &Source, qualifier: &str) -> bool {
    !source_is_unnamed(src) && name_eq(src.alias.as_deref().unwrap_or(&src.name), qualifier)
}

pub fn outer_qual_matches(outer: &OuterScope, qualifier: &str) -> bool {
    matches!(&outer.name, Some(on) if name_eq(on, qualifier))
}

pub fn in_scope_str(q: &Query, source: u32, qualifier: &Option<Str>, require_main: bool) -> bool {
    if require_main
        && (source as u64 >= q.sources.len() as u64 || !q.sources[source as usize].is_main_table)
    {
        return false;
    }
    let Some(qual) = qualifier else {
        return true;
    };
    if source as u64 >= q.sources.len() as u64 {
        return false;
    }
    qualifier_matches(&q.sources[source as usize], qual)
}

pub fn in_scope(q: &Query, source: u32, qualifier: Option<StrSpan>, require_main: bool) -> bool {
    let qual = match qualifier {
        Some(span) => Some(span_str(&q.lits, span)),
        None => None,
    };
    in_scope_str(q, source, &qual, require_main)
}

pub fn is_truth_name(name: &str) -> bool {
    name_eq(name, "true") || name_eq(name, "false")
}

pub fn resolve_column_mode(
    q: &Query,
    t: TableRef<'_>,
    name: &str,
    qualifier: &Option<Str>,
    require_main: bool,
    allow_rowid: bool,
) -> Result<Option<ExprKind>, Error> {
    let mut found: Option<ExprKind> = None;
    let mut row: Option<u32> = None;
    let mut row_count: u64 = 0;
    let magic =
        allow_rowid && (name_eq(name, "rowid") || name_eq(name, "oid") || name_eq(name, "_rowid_"));
    for i in 0..t.cols.len() as u64 {
        let c = &t.cols[i as usize];
        if matches!(c.visibility, Visibility::Internal)
            || !in_scope_str(q, c.source, qualifier, require_main)
        {
            continue;
        }
        if matches!(c.visibility, Visibility::Rowid) {
            row = Some(i as u32);
            row_count += 1;
            continue;
        }
        if matches!(c.visibility, Visibility::Merged | Visibility::MergedHidden)
            && (qualifier.is_none() || found.is_some())
        {
            continue;
        }
        if !name_eq(&c.name, name) {
            continue;
        }
        if found.is_some() {
            return Err(Error::Ambiguous);
        }
        found = Some(ExprKind::Col(i as u32));
    }
    if found.is_some() {
        return Ok(found);
    }
    if magic {
        if t.root != 0 && !t.without_rowid && in_scope_str(q, 0, qualifier, require_main) {
            return Ok(Some(ExprKind::Rowid));
        }
        if row_count > 1 {
            return Err(Error::Ambiguous);
        }
        if row_count == 1
            && let Some(ci) = row
        {
            return Ok(Some(ExprKind::Col(ci)));
        }
    }
    Ok(None)
}

pub fn resolve_column_str(
    q: &Query,
    t: TableRef<'_>,
    name: &str,
    qualifier: &Option<Str>,
    require_main: bool,
) -> Result<Option<ExprKind>, Error> {
    resolve_column_mode(q, t, name, qualifier, require_main, true)
}

pub fn resolve_column(
    q: &Query,
    t: TableRef<'_>,
    name: &str,
    qualifier: Option<StrSpan>,
    require_main: bool,
) -> Result<Option<ExprKind>, Error> {
    let qual = match qualifier {
        Some(span) => Some(span_str(&q.lits, span)),
        None => None,
    };
    resolve_column_str(q, t, name, &qual, require_main)
}

pub fn resolve_name_str(
    q: &Query,
    t: TableRef<'_>,
    name: &str,
    qualifier: &Option<Str>,
    require_main: bool,
) -> Result<Option<ExprKind>, Error> {
    if let Some(kind) = resolve_column_str(q, t, name, qualifier, require_main)? {
        return Ok(Some(kind));
    }
    if qualifier.is_none() && !require_main {
        if name_eq(name, "true") {
            return Ok(Some(ExprKind::Truth(true)));
        }
        if name_eq(name, "false") {
            return Ok(Some(ExprKind::Truth(false)));
        }
    }
    Ok(None)
}

pub fn resolve_name(
    q: &Query,
    t: TableRef<'_>,
    name: &str,
    qualifier: Option<StrSpan>,
    require_main: bool,
) -> Result<Option<ExprKind>, Error> {
    let qual = match qualifier {
        Some(span) => Some(span_str(&q.lits, span)),
        None => None,
    };
    resolve_name_str(q, t, name, &qual, require_main)
}

/// ASCII case-insensitive order matching `name_eq` (unlike `NOCASE`, does not stop at NUL).
pub fn name_cmp(a: &str, b: &str) -> Ordering {
    for i in 0..(a.len() as u64).min(b.len() as u64) {
        let ord = a.as_bytes()[i as usize]
            .to_ascii_lowercase()
            .cmp(&b.as_bytes()[i as usize].to_ascii_lowercase());
        if !matches!(ord, Ordering::Equal) {
            return ord;
        }
    }
    (a.len() as u64).cmp(&(b.len() as u64))
}

/// SQLite expands `*`/`x.*` as `zDb.zTab.zCol` (`main` for schema objects and TVFs, `*` for
/// CTEs and derived tables; unaliased derived tables bind by slot). Returns empty (0 allocs)
/// unless two sources share `(zDb, zTab)`; else maps each column to its target or `u32.MAX`.
pub fn star_dup_remap(q: &Query, t: TableRef<'_>) -> Vec<u32> {
    let ns = q.sources.len() as u64;
    let mut rep: Vec<u32> = Vec::new();
    for i in 1..ns {
        let si = &q.sources[i as usize];
        if source_is_unnamed(si) {
            continue;
        }
        let inm = si.alias.as_deref().unwrap_or(&si.name);
        let im = si.is_main_table || !matches!(si.tvf_kind, TvfKind::None);
        for j in 0..i {
            let sj = &q.sources[j as usize];
            if im == (sj.is_main_table || !matches!(sj.tvf_kind, TvfKind::None))
                && qualifier_matches(sj, inm)
            {
                if rep.is_empty() {
                    rep = vec![u32::MAX; ns as usize];
                }
                rep[j as usize] = j as u32;
                rep[i as usize] = j as u32;
                break;
            }
        }
    }
    if rep.is_empty() || t.cols.is_empty() {
        return Vec::new();
    }
    let mut order: Vec<u32> = Vec::new();
    for i in 0..t.cols.len() as u64 {
        let c = &t.cols[i as usize];
        if (c.source as u64) < ns
            && rep[c.source as usize] != u32::MAX
            && !matches!(c.visibility, Visibility::Internal | Visibility::Rowid)
        {
            order.push(i as u32);
        }
    }
    order.sort_by(|&a, &b| {
        let ca = &t.cols[a as usize];
        let cb = &t.cols[b as usize];
        let ro = rep[ca.source as usize].cmp(&rep[cb.source as usize]);
        if !matches!(ro, Ordering::Equal) {
            return ro;
        }
        let no = name_cmp(&ca.name, &cb.name);
        if !matches!(no, Ordering::Equal) {
            return no;
        }
        let so = ca.source.cmp(&cb.source);
        if !matches!(so, Ordering::Equal) {
            return so;
        }
        a.cmp(&b)
    });
    let mut remap = Vec::with_capacity(t.cols.len());
    for i in 0..t.cols.len() as u64 {
        remap.push(i as u32);
    }
    let mut k: u64 = 0;
    while k < order.len() as u64 {
        let first = order[k as usize];
        let cf = &t.cols[first as usize];
        let mut end: u64 = k + 1;
        let mut ambig = false;
        while end < order.len() as u64 {
            let ce = &t.cols[order[end as usize] as usize];
            if rep[ce.source as usize] != rep[cf.source as usize] || !name_eq(&ce.name, &cf.name) {
                break;
            }
            if ce.source != cf.source
                && !matches!(ce.visibility, Visibility::Merged | Visibility::MergedHidden)
            {
                ambig = true;
            }
            end += 1;
        }
        for m in k..end {
            let idx = order[m as usize];
            if ambig {
                remap[idx as usize] = u32::MAX;
            } else if t.cols[idx as usize].source != cf.source {
                remap[idx as usize] = first;
            }
        }
        k = end;
    }
    remap
}

pub fn expand_stars(q: &mut Query, t: TableRef<'_>) -> Result<Vec<(u32, u32)>, Error> {
    let mut expanded: Vec<ProjCol> = Vec::new();
    let mut labels: Vec<(u32, u32)> = Vec::new();
    let mut remap: Vec<u32> = Vec::new();
    let mut remap_ready = false;
    q.cols.reverse();
    while let Some(col) = q.cols.pop().ok_or(NotFound {}).ok() {
        if !col.is_star {
            expanded.push(col);
            continue;
        }
        if !remap_ready {
            remap = star_dup_remap(q, t);
            remap_ready = true;
        }
        let qualifier = q.exprs[col.expr.raw as usize].qualifier;
        let before = expanded.len() as u64;
        for i in 0..t.cols.len() as u64 {
            let c = &t.cols[i as usize];
            if !in_scope(q, c.source, qualifier, false)
                || matches!(
                    c.visibility,
                    Visibility::Rowid
                        | Visibility::Hidden
                        | Visibility::MergedHidden
                        | Visibility::Internal
                )
            {
                continue;
            }
            if matches!(c.visibility, Visibility::Merged) && qualifier.is_none() {
                continue;
            }
            let target: u32 = if !remap.is_empty() {
                remap[i as usize]
            } else {
                i as u32
            };
            if target == u32::MAX {
                return Err(Error::Ambiguous);
            }
            if target != i as u32 && c.name != t.cols[target as usize].name {
                labels.push((expanded.len() as u64 as u32, i as u32));
            }
            let e = push_node(q, ExprKind::Col(target));
            // bind_query fills every bare column's label from the table column below.
            expanded.push(ProjCol {
                expr: e,
                alias: None,
                label: Str::new(),
                is_star: false,
            });
        }
        if before == expanded.len() as u64 {
            return Err(Error::NotFound);
        }
        if expanded.len() > 32_767 {
            return Err(Error::Unsupported);
        }
    }
    q.cols = expanded;
    Ok(labels)
}

pub fn ordinal_target(q: &Query, n: i64, at: u32) -> Result<ExprId, Error> {
    if n < 1 || n as u64 > q.cols.len() as u64 {
        return Err(Error::Sql(at as u64));
    }
    Ok(q.cols[(n as u64 - 1) as usize].expr)
}

#[derive(Debug)]
pub struct OuterBind {
    pub val: OwnedVal,
    pub affinity: Affinity,
    pub coll: Collation,
    pub depth: u32,
    pub slot: u32,
    pub from_trigger: bool,
    pub implicit_rowid: bool,
    pub is_json: bool,
    pub parent_col: u32,
    pub track_table: Option<u32>,
    pub track_col: Option<u32>,
    pub track_aliased: bool,
}

pub fn is_trigger_qual_str(q: &Query, qualifier: &Option<Str>, in_main: bool) -> bool {
    if in_main {
        return false;
    }
    let Some(qs) = qualifier else {
        return false;
    };
    if let Some(o) = &q.outer
        && o.require_qualifier
        && outer_qual_matches(o, qs)
    {
        return true;
    }
    for o in q.outer_extra.iter() {
        if o.require_qualifier && outer_qual_matches(o, qs) {
            return true;
        }
    }
    false
}

pub fn is_trigger_qual(q: &Query, qualifier: Option<StrSpan>, in_main: bool) -> bool {
    let qstr = match qualifier {
        Some(qs) => Some(span_str(&q.lits, qs)),
        None => None,
    };
    is_trigger_qual_str(q, &qstr, in_main)
}

pub fn outer_scope_match_idx(
    outer: &OuterScope,
    q: &Query,
    name: &str,
    qualifier: Option<StrSpan>,
    in_main: bool,
) -> Option<u64> {
    if in_main && (outer.require_qualifier || !outer.from_main) {
        return None;
    }
    if outer.require_qualifier && qualifier.is_none() {
        return None;
    }
    if let Some(span) = qualifier
        && !outer_qual_matches(outer, &span_str(&q.lits, span))
    {
        return None;
    }
    let qualified = qualifier.is_some();
    for i in 0..outer.cols.len() as u64 {
        let c = &outer.cols[i as usize];
        if matches!(c.visibility, Visibility::Internal) {
            continue;
        }
        if !qualified && matches!(c.visibility, Visibility::Merged | Visibility::MergedHidden) {
            continue;
        }
        if name_eq(&c.name, name) {
            return Some(i);
        }
    }
    if !outer.without_rowid && is_rowid_alias(name) {
        return Some(u64::MAX);
    }
    None
}

#[derive(Clone, Copy, Debug)]
pub struct OuterMatch {
    pub depth: u32,
    pub from_trigger: bool,
    pub implicit_rowid: bool,
    pub parent_col: u32,
    pub track_table: Option<u32>,
    pub track_col: Option<u32>,
    pub track_aliased: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum OuterSlot {
    Primary,
    Extra(u64),
}

#[derive(Clone, Copy, Debug)]
pub struct OuterHit {
    pub slot: OuterSlot,
    pub col_idx: u64,
    pub depth: u32,
    pub from_trigger: bool,
    pub implicit_rowid: bool,
}

pub fn outer_consider(
    o: &OuterScope,
    slot: OuterSlot,
    q: &Query,
    name: &str,
    qualifier: Option<StrSpan>,
    in_main: bool,
    best: &mut Option<OuterHit>,
    ambiguous: &mut bool,
) {
    let Some(col_idx) = outer_scope_match_idx(o, q, name, qualifier, in_main) else {
        return;
    };
    let cand = OuterHit {
        slot,
        col_idx,
        depth: o.depth,
        from_trigger: o.require_qualifier,
        implicit_rowid: col_idx == u64::MAX,
    };
    match *best {
        None => {
            *best = Some(cand);
            *ambiguous = false;
        }
        Some(cur) => {
            if cand.from_trigger != cur.from_trigger {
                if cand.from_trigger {
                    *best = Some(cand);
                    *ambiguous = false;
                }
            } else if cand.depth > cur.depth {
                *best = Some(cand);
                *ambiguous = false;
            } else if cand.depth == cur.depth {
                if cand.implicit_rowid != cur.implicit_rowid {
                    if !cand.implicit_rowid {
                        *best = Some(cand);
                        *ambiguous = false;
                    }
                } else if cand.implicit_rowid
                    || !matches!(
                        o.cols[col_idx as usize].visibility,
                        Visibility::Merged | Visibility::MergedHidden
                    )
                {
                    *ambiguous = true;
                }
            }
        }
    }
}

pub fn outer_resolve(
    q: &Query,
    name: &str,
    qualifier: Option<StrSpan>,
    in_main: bool,
) -> Result<Option<OuterHit>, Error> {
    let mut best: Option<OuterHit> = None;
    let mut ambiguous = false;
    if let Some(o) = &q.outer {
        outer_consider(
            o,
            OuterSlot::Primary,
            q,
            name,
            qualifier,
            in_main,
            &mut best,
            &mut ambiguous,
        );
    }
    for ei in 0..q.outer_extra.len() as u64 {
        outer_consider(
            &q.outer_extra[ei as usize],
            OuterSlot::Extra(ei),
            q,
            name,
            qualifier,
            in_main,
            &mut best,
            &mut ambiguous,
        );
    }
    if ambiguous {
        return Err(Error::Ambiguous);
    }
    Ok(best)
}

pub fn outer_match_from(outer: &OuterScope, i: u64) -> OuterMatch {
    if i == u64::MAX {
        return OuterMatch {
            depth: outer.depth,
            from_trigger: outer.require_qualifier,
            implicit_rowid: true,
            parent_col: u32::MAX,
            track_table: outer.track_table,
            track_col: None,
            track_aliased: outer.track_aliased,
        };
    }
    let pcol: u32 = if i < outer.parent_cols.len() as u64 {
        outer.parent_cols[i as usize]
    } else {
        u32::MAX
    };
    let tcol = if i < outer.track_cols.len() as u64 && outer.track_cols[i as usize] != u32::MAX {
        Some(outer.track_cols[i as usize])
    } else {
        None
    };
    OuterMatch {
        depth: outer.depth,
        from_trigger: outer.require_qualifier,
        implicit_rowid: false,
        parent_col: pcol,
        track_table: outer.track_table,
        track_col: tcol,
        track_aliased: outer.track_aliased,
    }
}

pub fn outer_match_depth(
    q: &Query,
    name: &str,
    qualifier: Option<StrSpan>,
    in_main: bool,
) -> Result<Option<OuterMatch>, Error> {
    let Some(hit) = outer_resolve(q, name, qualifier, in_main)? else {
        return Ok(None);
    };
    match hit.slot {
        OuterSlot::Primary => {
            if let Some(o) = &q.outer {
                Ok(Some(outer_match_from(o, hit.col_idx)))
            } else {
                Ok(None)
            }
        }
        OuterSlot::Extra(ei) => Ok(Some(outer_match_from(
            &q.outer_extra[ei as usize],
            hit.col_idx,
        ))),
    }
}

pub fn outer_col_slot(outer: &OuterScope, name: &str) -> Option<u32> {
    for i in 0..outer.cols.len() as u64 {
        if name_eq(&outer.cols[i as usize].name, name) {
            let ci = i as u32;
            return Some(if outer.rowid_alias == Some(ci) {
                ROWID_COL
            } else {
                ci
            });
        }
    }
    if !outer.without_rowid && is_rowid_alias(name) {
        return Some(ROWID_COL);
    }
    None
}

pub fn outer_trigger_col_slot(q: &Query, qualifier: &Option<Str>, name: &str) -> Option<u32> {
    let Some(qs) = qualifier else {
        return None;
    };
    if let Some(o) = &q.outer
        && o.require_qualifier
        && outer_qual_matches(o, qs)
    {
        return outer_col_slot(o, name);
    }
    for o in q.outer_extra.iter() {
        if o.require_qualifier && outer_qual_matches(o, qs) {
            return outer_col_slot(o, name);
        }
    }
    None
}

pub fn outer_bind_from(outer: &OuterScope, i: u64) -> OuterBind {
    let m = outer_match_from(outer, i);
    if i == u64::MAX {
        let rval = if outer.rowid_null {
            OwnedVal::Null
        } else {
            OwnedVal::Int(outer.rowid)
        };
        return OuterBind {
            val: rval,
            affinity: Affinity::Integer,
            coll: Collation::Binary,
            depth: m.depth,
            slot: ROWID_COL,
            from_trigger: m.from_trigger,
            implicit_rowid: true,
            track_table: m.track_table,
            track_col: None,
            track_aliased: m.track_aliased,
            is_json: false,
            parent_col: u32::MAX,
        };
    }
    let c = &outer.cols[i as usize];
    let val = if i < outer.vals.len() as u64 {
        outer.vals[i as usize].clone()
    } else {
        OwnedVal::Null
    };
    let is_json = c.is_json_tvf_val && matches!(val, OwnedVal::Text(_));
    let ci = i as u32;
    let slot: u32 = if outer.rowid_alias == Some(ci) {
        ROWID_COL
    } else {
        ci
    };
    OuterBind {
        val,
        affinity: c.affinity,
        coll: c.coll,
        depth: m.depth,
        slot,
        from_trigger: m.from_trigger,
        is_json,
        parent_col: m.parent_col,
        track_table: m.track_table,
        track_col: m.track_col,
        track_aliased: m.track_aliased,
        implicit_rowid: false,
    }
}

pub fn outer_value(
    q: &Query,
    name: &str,
    qualifier: Option<StrSpan>,
    in_main: bool,
) -> Result<Option<OuterBind>, Error> {
    let Some(hit) = outer_resolve(q, name, qualifier, in_main)? else {
        return Ok(None);
    };
    match hit.slot {
        OuterSlot::Primary => {
            if let Some(o) = &q.outer {
                Ok(Some(outer_bind_from(o, hit.col_idx)))
            } else {
                Ok(None)
            }
        }
        OuterSlot::Extra(ei) => Ok(Some(outer_bind_from(
            &q.outer_extra[ei as usize],
            hit.col_idx,
        ))),
    }
}

pub fn apply_outer_bind(q: &mut Query, i: u64, ov: &OuterBind) -> Result<(), Error> {
    let lit = subquery_value(&ov.val, &mut q.lits)?;
    q.exprs[i as usize].kind = ExprKind::Lit(lit);
    q.exprs[i as usize].from_outer = true;
    q.exprs[i as usize].json_lit = if ov.is_json {
        JsonLit::Tvf
    } else {
        JsonLit::None
    };
    q.exprs[i as usize].outer_col = if ov.from_trigger {
        ov.slot
    } else {
        NO_TRIGGER_OUTER_COL
    };
    q.exprs[i as usize].affinity = ov.affinity;
    q.exprs[i as usize].register_coll = Some(ov.coll);
    q.uses_outer = true;
    if !ov.from_trigger && ov.depth < q.min_non_trig_depth {
        q.min_non_trig_depth = ov.depth;
    }
    if ov.depth < q.min_outer_depth {
        q.min_outer_depth = ov.depth;
    }
    if ov.parent_col != u32::MAX {
        q.outer_refs.push((ov.depth, ov.parent_col));
    }
    if !q.sites.is_empty()
        && let Some(ti) = ov.track_table
    {
        q.outer_track.push(OuterTrackSite {
            expr: i as u32,
            table: ti,
            col: ov.track_col,
            aliased: ov.track_aliased,
        });
    };
    Ok(())
}

/// Declared local columns shadow NEW/OLD. An implicit local rowid is
/// ambiguous if the trigger row has no column by that name.
pub fn resolve_trigger_local(
    q: &Query,
    t: TableRef<'_>,
    name: &str,
    qualifier: &Option<Str>,
    mut trigger_has_rowid: impl FnMut() -> bool,
) -> Result<Option<ExprKind>, Error> {
    let column = resolve_column_mode(q, t, name, qualifier, false, false)?;
    if column.is_none()
        && is_rowid_alias(name)
        && !trigger_has_rowid()
        && resolve_column_str(q, t, name, qualifier, false)?.is_some()
    {
        return Err(Error::Ambiguous);
    }
    Ok(column)
}

pub fn bind_names(q: &mut Query, t: TableRef<'_>) -> Result<(), Error> {
    for i in 0..q.order.len() as u64 {
        let o = q.order[i as usize];
        if o.is_ord {
            let target = ordinal_target(q, o.ord, o.ord_at)?;
            let coll = q.exprs[o.expr.raw as usize].collate;
            let wrapper = push_node(q, ExprKind::Alias(target));
            q.exprs[wrapper.raw as usize].collate = coll;
            q.order[i as usize].expr = wrapper;
            continue;
        }
        // ORDER BY a bare name prefers a result alias, unlike GROUP BY
        // and references inside expressions, which first try input columns.
        let node = q.exprs[o.expr.raw as usize];
        if let ExprKind::Name(span) = node.kind
            && node.qualifier.is_none()
        {
            let name = span_str(&q.lits, span);
            if let Some(target) = find_select_alias(&q.cols, &name) {
                q.exprs[o.expr.raw as usize].kind = ExprKind::Alias(target);
            }
        }
    }
    for i in 0..q.group_by.len() as u64 {
        let od = q.group_ord[i as usize];
        if od.is_ord {
            let target = ordinal_target(q, od.n, od.at)?;
            let coll = q.exprs[q.group_by[i as usize].raw as usize].collate;
            let wrapper = push_node(q, ExprKind::Alias(target));
            q.exprs[wrapper.raw as usize].collate = coll;
            q.group_by[i as usize] = wrapper;
        }
    }
    for i in 0..q.exprs.len() as u64 {
        let node = q.exprs[i as usize];
        if let ExprKind::Name(span) = node.kind {
            let name = span_str(&q.lits, span);
            let is_trig_qual = is_trigger_qual(q, node.qualifier, node.in_main);
            if is_trig_qual {
                let qual_str = match node.qualifier {
                    Some(qs) => Some(span_str(&q.lits, qs)),
                    None => None,
                };
                let column = resolve_trigger_local(q, t, &name, &qual_str, || {
                    outer_trigger_col_slot(q, &qual_str, &name).is_some()
                })?;
                if let Some(kind) = column {
                    q.exprs[i as usize].kind = kind;
                } else if let Some(ov) = outer_value(q, &name, node.qualifier, false)? {
                    if !ov.from_trigger && ov.implicit_rowid {
                        return Err(Error::Ambiguous);
                    }
                    apply_outer_bind(q, i, &ov)?;
                } else {
                    return Err(Error::NotFound);
                }
            } else if let Some(kind) = resolve_column(q, t, &name, node.qualifier, node.in_main)? {
                q.exprs[i as usize].kind = kind;
            } else if i >= q.projected
                && !node.no_alias
                && node.qualifier.is_none()
                && !node.in_main
                && let Some(e) = find_select_alias(&q.cols, &name)
            {
                q.exprs[i as usize].kind = ExprKind::Alias(e);
            } else if let Some(ov) = outer_value(q, &name, node.qualifier, node.in_main)? {
                apply_outer_bind(q, i, &ov)?;
            } else if node.qualifier.is_none()
                && !node.in_main
                && (node.hint & EXPR_HINT_QUOTED) == 0
                && name_eq(&name, "true")
            {
                q.exprs[i as usize].kind = ExprKind::Truth(true);
            } else if node.qualifier.is_none()
                && !node.in_main
                && (node.hint & EXPR_HINT_QUOTED) == 0
                && name_eq(&name, "false")
            {
                q.exprs[i as usize].kind = ExprKind::Truth(false);
            } else {
                return Err(Error::NotFound);
            }
        }
    }
    let mut col_off: u64 = 0;
    for si in 0..q.sources.len() as u64 {
        if !matches!(q.sources[si as usize].tvf_kind, TvfKind::None) {
            let mut uses_local = false;
            for &arg in q.sources[si as usize].tvf_args.iter() {
                if bind_check_tvf_arg(q, arg, col_off, 0)? || expr_has_nondet(q, arg, 0) {
                    uses_local = true;
                }
            }
            q.sources[si as usize].tvf_lateral = si > 0 && uses_local;
        }
        while col_off < t.cols.len() as u64 && t.cols[col_off as usize].source as u64 == si {
            col_off += 1;
        }
    }
    Ok(())
}

/// Validates a bound TVF argument (rejecting self/later columns, windows, and
/// aggregates) and returns true when it references an earlier local source.
pub fn bind_check_tvf_arg(q: &Query, e: ExprId, max_col: u64, depth: u32) -> Result<bool, Error> {
    if depth >= MAX_EXPR_DEPTH {
        return Err(Error::ResourceLimit);
    }
    if e.raw as u64 >= q.exprs.len() as u64 {
        return Err(Error::Corrupt);
    }
    match q.exprs[e.raw as usize].kind {
        ExprKind::Col(ci) => {
            if ci as u64 >= max_col {
                return Err(Error::NotFound);
            }
            Ok(true)
        }
        ExprKind::Rowid => {
            if max_col == 0 {
                return Err(Error::NotFound);
            }
            Ok(true)
        }
        ExprKind::Win(_) => Err(Error::Sql(0)),
        ExprKind::Agg(_) => Err(Error::Unsupported),
        ExprKind::Alias(a) | ExprKind::Neg(a) | ExprKind::Not(a) | ExprKind::Positive(a) => {
            bind_check_tvf_arg(q, a, max_col, depth + 1)
        }
        ExprKind::Bin(bn) => {
            let l = bind_check_tvf_arg(q, bn.lhs, max_col, depth + 1)?;
            let r = bind_check_tvf_arg(q, bn.rhs, max_col, depth + 1)?;
            Ok(l || r)
        }
        ExprKind::And(a, b) | ExprKind::Or(a, b) => {
            let l = bind_check_tvf_arg(q, a, max_col, depth + 1)?;
            let r = bind_check_tvf_arg(q, b, max_col, depth + 1)?;
            Ok(l || r)
        }
        ExprKind::IsNull(ba) => bind_check_tvf_arg(q, ba.operand, max_col, depth + 1),
        ExprKind::Between(bt) => {
            let a = bind_check_tvf_arg(q, bt.operand, max_col, depth + 1)?;
            let b = bind_check_tvf_arg(q, bt.lo, max_col, depth + 1)?;
            let c = bind_check_tvf_arg(q, bt.hi, max_col, depth + 1)?;
            Ok(a || b || c)
        }
        ExprKind::Like(lk) => {
            let mut hit = bind_check_tvf_arg(q, lk.operand, max_col, depth + 1)?;
            if bind_check_tvf_arg(q, lk.pattern, max_col, depth + 1)? {
                hit = true;
            }
            if let Some(es) = lk.escape
                && bind_check_tvf_arg(q, es, max_col, depth + 1)?
            {
                hit = true;
            }
            Ok(hit)
        }
        ExprKind::InList(il) => {
            let mut hit = bind_check_tvf_arg(q, il.operand, max_col, depth + 1)?;
            for k in 0..il.count as u64 {
                if bind_check_tvf_arg(
                    q,
                    q.args[(il.first as u64 + k) as usize],
                    max_col,
                    depth + 1,
                )? {
                    hit = true;
                }
            }
            Ok(hit)
        }
        ExprKind::Call(c) => {
            let mut hit = false;
            for k in 0..c.count as u64 {
                if bind_check_tvf_arg(q, q.args[(c.first as u64 + k) as usize], max_col, depth + 1)?
                {
                    hit = true;
                }
            }
            Ok(hit)
        }
        ExprKind::SetTest(x) => {
            let Some((base, n, visit_probe)) = set_test_children(q, x) else {
                if x.id == u32::MAX {
                    return bind_check_tvf_arg(q, x.probe, max_col, depth + 1);
                }
                return Err(Error::Corrupt);
            };
            let mut hit = visit_probe && bind_check_tvf_arg(q, x.probe, max_col, depth + 1)?;
            for k in 0..n {
                if bind_check_tvf_arg(q, q.args[(base + k) as usize], max_col, depth + 1)? {
                    hit = true;
                }
            }
            Ok(hit)
        }
        _ => Ok(false),
    }
}

#[derive(Clone, Copy, Debug)]
pub enum ExprScanMode {
    FnOrAgg,
    EmptyInSub,
    AnySub,
    EpCollInclAgg,
    Reaches(ExprId),
    UnqualAlias(u64),
}

pub fn expr_matches_mode(q: &Query, e: ExprId, depth: u32, mode: ExprScanMode) -> bool {
    if depth >= MAX_EXPR_DEPTH {
        return !matches!(mode, ExprScanMode::Reaches(_));
    }
    if let ExprScanMode::Reaches(target) = mode
        && e == target
    {
        return true;
    }
    if matches!(mode, ExprScanMode::EpCollInclAgg)
        && (e.raw as u64) < q.facts.len() as u64
        && q.facts[e.raw as usize].ep_collate
    {
        return true;
    }
    if e.raw as u64 >= q.exprs.len() as u64 {
        return matches!(mode, ExprScanMode::AnySub);
    }
    if matches!(mode, ExprScanMode::AnySub) && find_sub_by_target(q, e).is_some() {
        return true;
    }
    if matches!(mode, ExprScanMode::EmptyInSub)
        && (q.exprs[e.raw as usize].hint & EXPR_HINT_EMPTY_IN_SUB) != 0
    {
        return true;
    }
    if matches!(mode, ExprScanMode::EpCollInclAgg) && q.exprs[e.raw as usize].collate.is_some() {
        return true;
    }
    if let ExprScanMode::UnqualAlias(ci) = mode
        && let ExprKind::Name(sp) = q.exprs[e.raw as usize].kind
    {
        if q.exprs[e.raw as usize].qualifier.is_none()
            && ci < q.cols.len() as u64
            && let Some(alias) = &q.cols[ci as usize].alias
        {
            return name_eq(&span_str(&q.lits, sp), alias);
        }
        return false;
    }
    if matches!(mode, ExprScanMode::FnOrAgg) && expr_kind_is_fn(q.exprs[e.raw as usize].kind) {
        return true;
    }
    let deep = matches!(
        mode,
        ExprScanMode::EmptyInSub
            | ExprScanMode::AnySub
            | ExprScanMode::Reaches(_)
            | ExprScanMode::UnqualAlias(_)
    );
    let next = depth + 1;
    match q.exprs[e.raw as usize].kind {
        ExprKind::Agg(i) => {
            let spec = q.agg_args[i as usize];
            matches!(spec.arg, Some(a) if expr_matches_mode(q, a, next, mode))
                || matches!(spec.separator, Some(s) if expr_matches_mode(q, s, next, mode))
                || (deep && matches!(spec.filter, Some(fl) if expr_matches_mode(q, fl, next, mode)))
        }
        ExprKind::Win(i) => {
            let w = &q.windows[i as usize];
            if matches!(w.func, WinFunc::Agg) {
                if matches!(w.agg.arg, Some(a) if expr_matches_mode(q, a, next, mode))
                    || matches!(w.agg.separator, Some(s) if expr_matches_mode(q, s, next, mode))
                    || (deep
                        && matches!(w.agg.filter, Some(fl) if expr_matches_mode(q, fl, next, mode)))
                {
                    return true;
                }
            } else if matches!(w.arg0, Some(a) if expr_matches_mode(q, a, next, mode))
                || matches!(w.arg1, Some(a) if expr_matches_mode(q, a, next, mode))
                || matches!(w.arg2, Some(a) if expr_matches_mode(q, a, next, mode))
            {
                return true;
            }
            if deep {
                for k in 0..w.spec.part_count as u64 {
                    if expr_matches_mode(
                        q,
                        q.win_parts[(w.spec.part_first as u64 + k) as usize],
                        next,
                        mode,
                    ) {
                        return true;
                    }
                }
                for k in 0..w.spec.ord_count as u64 {
                    if expr_matches_mode(
                        q,
                        q.win_orders[(w.spec.ord_first as u64 + k) as usize].expr,
                        next,
                        mode,
                    ) {
                        return true;
                    }
                }
                if let Some(fr) = w.spec.frame
                    && (matches!(fr.start.expr, Some(a) if expr_matches_mode(q, a, next, mode))
                        || matches!(fr.end.expr, Some(a) if expr_matches_mode(q, a, next, mode)))
                {
                    return true;
                }
            }
            false
        }
        ExprKind::Call(c) => {
            for k in 0..c.count as u64 {
                if expr_matches_mode(q, q.args[(c.first as u64 + k) as usize], next, mode) {
                    return true;
                }
            }
            false
        }
        ExprKind::Like(x) => {
            expr_matches_mode(q, x.operand, next, mode)
                || expr_matches_mode(q, x.pattern, next, mode)
                || matches!(x.escape, Some(es) if expr_matches_mode(q, es, next, mode))
        }
        ExprKind::Bin(x) => {
            expr_matches_mode(q, x.lhs, next, mode) || expr_matches_mode(q, x.rhs, next, mode)
        }
        ExprKind::Alias(x) | ExprKind::Neg(x) | ExprKind::Not(x) | ExprKind::Positive(x) => {
            expr_matches_mode(q, x, next, mode)
        }
        ExprKind::IsNull(x) => expr_matches_mode(q, x.operand, next, mode),
        ExprKind::And(a, b) | ExprKind::Or(a, b) => {
            expr_matches_mode(q, a, next, mode) || expr_matches_mode(q, b, next, mode)
        }
        ExprKind::Between(x) => {
            expr_matches_mode(q, x.operand, next, mode)
                || expr_matches_mode(q, x.lo, next, mode)
                || expr_matches_mode(q, x.hi, next, mode)
        }
        ExprKind::InList(x) => {
            if expr_matches_mode(q, x.operand, next, mode) {
                return true;
            }
            for k in 0..x.count as u64 {
                if expr_matches_mode(q, q.args[(x.first as u64 + k) as usize], next, mode) {
                    return true;
                }
            }
            false
        }
        ExprKind::SetTest(x) => {
            let Some((base, n, visit_probe)) = set_test_children(q, x) else {
                return if x.id == u32::MAX {
                    expr_matches_mode(q, x.probe, next, mode)
                } else {
                    !matches!(mode, ExprScanMode::Reaches(_))
                };
            };
            if visit_probe && expr_matches_mode(q, x.probe, next, mode) {
                return true;
            }
            for k in 0..n {
                if expr_matches_mode(q, q.args[(base + k) as usize], next, mode) {
                    return true;
                }
            }
            false
        }
        _ => false,
    }
}

pub fn expr_has_fn_or_agg(q: &Query, e: ExprId, depth: u32) -> bool {
    expr_matches_mode(q, e, depth, ExprScanMode::FnOrAgg)
}

pub fn expr_has_ep_func(q: &Query, e: ExprId, depth: u32) -> bool {
    let mut memo = std::collections::BTreeMap::new();
    ep_has_func_in(q, e, depth, EpCache::Off, &mut memo)
}

pub fn empty_in_has_ep_func(q: &Query, e: ExprId) -> bool {
    let mut memo = std::collections::BTreeMap::new();
    empty_in_has_ep_func_in(q, e, EpCache::Off, &mut memo)
}

pub fn expr_has_empty_in_sub(q: &Query, e: ExprId, depth: u32) -> bool {
    expr_matches_mode(q, e, depth, ExprScanMode::EmptyInSub)
}

pub fn expr_has_ep_coll_incl_agg(q: &Query, e: ExprId, depth: u32) -> bool {
    expr_matches_mode(q, e, depth, ExprScanMode::EpCollInclAgg)
}

pub fn merge_scope_ref(a: ScopeRef, b: ScopeRef) -> ScopeRef {
    match (a, b) {
        (ScopeRef::Empty, x) | (x, ScopeRef::Empty) => x,
        (ScopeRef::Local, ScopeRef::Local) => ScopeRef::Local,
        (ScopeRef::Outer, ScopeRef::Outer) => ScopeRef::Outer,
        (ScopeRef::Local, ScopeRef::Outer)
        | (ScopeRef::Outer, ScopeRef::Local)
        | (ScopeRef::Mixed, _)
        | (_, ScopeRef::Mixed) => ScopeRef::Mixed,
    }
}

pub fn sub_row_scope_ref(
    q: &Query,
    sub: &Subquery,
    extra_probe: Option<ExprId>,
    depth: u32,
) -> Result<ScopeRef, Error> {
    let mut s = ScopeRef::Empty;
    let mut saw_extra = false;
    if sub.row_pair == 2 {
        let lhs = sub.row_first as u64;
        if lhs >= q.exprs.len() as u64 {
            return Err(Error::Corrupt);
        }
        s = expr_scope_ref(q, expr_id(lhs), depth)?;
        saw_extra = matches!(extra_probe, Some(pe) if pe.raw == sub.row_first);
    } else if sub.row_count >= 2 && sub.row_pair == 0 {
        let n = sub_arg_count(sub);
        let base = sub.row_first as u64;
        if !expr_args_in_bounds(q.args.len() as u64, base, n) {
            return Err(Error::Corrupt);
        }
        for k in 0..n {
            let arg = q.args[(base + k) as usize];
            if let Some(pe) = extra_probe
                && pe.raw == arg.raw
            {
                saw_extra = true;
            }
            s = merge_scope_ref(s, expr_scope_ref(q, arg, depth)?);
        }
    }
    if !saw_extra && let Some(pe) = extra_probe {
        s = merge_scope_ref(s, expr_scope_ref(q, pe, depth)?);
    }
    Ok(s)
}

/// Classify whether `e` reaches local columns, non-trigger outer columns, both,
/// or neither. Trigger `NEW`/`OLD` slots stay `.Empty` because they do not lift;
/// folded `.CmpCol` nodes collapse `.Mixed` to `.Local` because callers only
/// test `is .Outer`.
pub fn expr_scope_ref(q: &Query, e: ExprId, depth: u32) -> Result<ScopeRef, Error> {
    if depth >= MAX_EXPR_DEPTH {
        return Err(Error::Unsupported);
    }
    if e.raw as u64 >= q.exprs.len() as u64 {
        return Err(Error::Corrupt);
    }
    let node = q.exprs[e.raw as usize];
    let next = depth + 1;
    let sub_hint = EXPR_HINT_SCALAR_SUB | EXPR_HINT_LIFTED_IN;
    let sub_idx = if (node.hint & sub_hint) != 0
        || matches!(node.kind, ExprKind::SetTest(_) | ExprKind::Lit(_))
    {
        find_sub_by_target(q, e)
    } else {
        None
    };
    let acc = if node.from_outer && node.outer_col == NO_TRIGGER_OUTER_COL {
        ScopeRef::Outer
    } else if let Some(si) = sub_idx {
        let sub = &q.subqueries[si as usize];
        if sub.per_row {
            return Err(Error::Unsupported);
        }
        let mut s = sub.scope_ref;
        if matches!(node.kind, ExprKind::Lit(_)) {
            s = merge_scope_ref(s, expr_scope_ref(q, sub.probe, next)?);
            let extra = if let SubqueryKind::Membership(pe, _) = sub.kind {
                Some(pe)
            } else {
                None
            };
            s = merge_scope_ref(s, sub_row_scope_ref(q, sub, extra, next)?);
        }
        s
    } else {
        ScopeRef::Empty
    };
    let child = match node.kind {
        ExprKind::Col(_) | ExprKind::Rowid | ExprKind::CmpCol(_) => ScopeRef::Local,
        ExprKind::Alias(x) | ExprKind::Neg(x) | ExprKind::Not(x) | ExprKind::Positive(x) => {
            expr_scope_ref(q, x, next)?
        }
        ExprKind::IsNull(x) => expr_scope_ref(q, x.operand, next)?,
        ExprKind::And(a, b) | ExprKind::Or(a, b) => {
            merge_scope_ref(expr_scope_ref(q, a, next)?, expr_scope_ref(q, b, next)?)
        }
        ExprKind::Bin(x) => merge_scope_ref(
            expr_scope_ref(q, x.lhs, next)?,
            expr_scope_ref(q, x.rhs, next)?,
        ),
        ExprKind::Between(x) => {
            let s = merge_scope_ref(
                expr_scope_ref(q, x.operand, next)?,
                expr_scope_ref(q, x.lo, next)?,
            );
            merge_scope_ref(s, expr_scope_ref(q, x.hi, next)?)
        }
        ExprKind::Like(x) => {
            let s = merge_scope_ref(
                expr_scope_ref(q, x.operand, next)?,
                expr_scope_ref(q, x.pattern, next)?,
            );
            if let Some(es) = x.escape {
                merge_scope_ref(s, expr_scope_ref(q, es, next)?)
            } else {
                s
            }
        }
        ExprKind::InList(x) => {
            // SQLite folds empty `IN ()` to 0 without attributing operand refs to an aggregate.
            if x.count == 0 {
                return Ok(acc);
            }
            let mut s = expr_scope_ref(q, x.operand, next)?;
            for k in 0..x.count as u64 {
                s = merge_scope_ref(
                    s,
                    expr_scope_ref(q, q.args[(x.first as u64 + k) as usize], next)?,
                );
            }
            s
        }
        ExprKind::Call(c) => {
            let mut s = ScopeRef::Empty;
            for k in 0..c.count as u64 {
                s = merge_scope_ref(
                    s,
                    expr_scope_ref(q, q.args[(c.first as u64 + k) as usize], next)?,
                );
            }
            s
        }
        ExprKind::SetTest(x) => {
            if matches!(x.kind, TestKind::RowListIn(_, 0)) {
                return Ok(acc);
            }
            let Some((base, n, visit_probe)) = set_test_children(q, x) else {
                if x.id == u32::MAX {
                    let probe_ref = if let Some(si) = sub_idx {
                        sub_row_scope_ref(q, &q.subqueries[si as usize], Some(x.probe), next)?
                    } else {
                        expr_scope_ref(q, x.probe, next)?
                    };
                    return Ok(merge_scope_ref(acc, probe_ref));
                }
                return Err(Error::Corrupt);
            };
            let mut s = if visit_probe {
                expr_scope_ref(q, x.probe, next)?
            } else {
                ScopeRef::Empty
            };
            for k in 0..n {
                s = merge_scope_ref(s, expr_scope_ref(q, q.args[(base + k) as usize], next)?);
            }
            s
        }
        ExprKind::Lit(_)
        | ExprKind::Truth(_)
        | ExprKind::Star
        | ExprKind::Extension(_)
        | ExprKind::Name(_)
        | ExprKind::Agg(_)
        | ExprKind::Win(_) => ScopeRef::Empty,
    };
    Ok(merge_scope_ref(acc, child))
}

/// True when an aggregate names at least one non-trigger outer column and no
/// column of `q` itself. In SQL that aggregate belongs to an enclosing query.
pub fn agg_uses_only_outer(q: &Query, spec: AggArg) -> Result<bool, Error> {
    let mut s = ScopeRef::Empty;
    if let Some(e) = spec.arg {
        s = merge_scope_ref(s, expr_scope_ref(q, e, 0)?);
    }
    if let Some(e) = spec.separator {
        s = merge_scope_ref(s, expr_scope_ref(q, e, 0)?);
    }
    if let Some(e) = spec.filter {
        s = merge_scope_ref(s, expr_scope_ref(q, e, 0)?);
    }
    Ok(matches!(s, ScopeRef::Outer))
}

/// Combine facts in source order: the leftmost explicit COLLATE wins.
pub fn depend(facts: &mut ExprFacts, q: &Query, e: ExprId) -> Result<(), Error> {
    if e.raw as u64 >= q.facts.len() as u64 {
        return Err(Error::Corrupt);
    }
    let child = q.facts[e.raw as usize];
    if child.depth >= MAX_EXPR_DEPTH {
        return Err(Error::Unsupported);
    }
    if child.depth + 1 > facts.depth {
        facts.depth = child.depth + 1;
    }
    if child.need > facts.need {
        facts.need = child.need;
    }
    if child.aggregate {
        facts.aggregate = true;
    }
    if child.window {
        facts.window = true;
    }
    if !facts.ep_collate {
        facts.explicit = child.explicit;
        facts.ep_collate = child.ep_collate;
    };
    Ok(())
}

pub fn expression_facts(q: &Query, t: TableRef<'_>, node: ExprNode) -> Result<ExprFacts, Error> {
    let mut f = ExprFacts {
        aff: node.affinity,
        explicit: node.collate,
        ep_collate: node.collate.is_some(),
        declared: node.register_coll,
        depth: 1,
        aggregate: false,
        window: false,
        need: 0,
    };
    match node.kind {
        ExprKind::Col(ci) => {
            if ci as u64 >= t.cols.len() as u64 {
                return Err(Error::Corrupt);
            }
            let col = &t.cols[ci as usize];
            if (col.slot < 0 && !col.generated_virtual) || matches!(col.coll, Collation::Unknown) {
                return Err(Error::Unsupported);
            }
            if col.generated_virtual {
                let n = generated_need(t, ci);
                if n > f.need {
                    f.need = n;
                }
            } else {
                f.need = tree_slot(t, ci);
            }
            f.aff = column_affinity(t, ci);
            f.declared = Some(col.coll);
        }
        ExprKind::Rowid => {
            f.aff = Affinity::Integer;
        }
        ExprKind::Alias(e) => {
            if (node.hint & EXPR_HINT_STRIP_DECL_COLL) != 0 {
                let saved_exp = f.explicit;
                let saved_ep = f.ep_collate;
                depend(&mut f, q, e)?;
                f.explicit = saved_exp;
                f.ep_collate = saved_ep;
                f.aff = q.facts[e.raw as usize].aff;
            } else {
                depend(&mut f, q, e)?;
                f.aff = q.facts[e.raw as usize].aff;
                f.declared = q.facts[e.raw as usize].declared;
            }
        }
        ExprKind::Positive(e) => {
            depend(&mut f, q, e)?;
            f.declared = q.facts[e.raw as usize].declared;
        }
        ExprKind::Neg(e) => depend(&mut f, q, e)?,
        ExprKind::Not(e) => depend(&mut f, q, e)?,
        ExprKind::IsNull(x) => depend(&mut f, q, x.operand)?,
        ExprKind::And(a, b) => {
            depend(&mut f, q, a)?;
            depend(&mut f, q, b)?;
        }
        ExprKind::Or(a, b) => {
            depend(&mut f, q, a)?;
            depend(&mut f, q, b)?;
        }
        ExprKind::Bin(x) => {
            depend(&mut f, q, x.lhs)?;
            depend(&mut f, q, x.rhs)?;
        }
        ExprKind::Between(x) => {
            depend(&mut f, q, x.operand)?;
            depend(&mut f, q, x.lo)?;
            depend(&mut f, q, x.hi)?;
        }
        ExprKind::Like(x) => {
            depend(&mut f, q, x.operand)?;
            depend(&mut f, q, x.pattern)?;
            if let Some(e) = x.escape {
                depend(&mut f, q, e)?;
            }
        }
        ExprKind::InList(x) => {
            if x.count == 0 {
                let saved_exp = f.explicit;
                let saved_ep = f.ep_collate;
                depend(&mut f, q, x.operand)?;
                if f.aggregate
                    || f.window
                    || expr_has_empty_in_sub(q, x.operand, 0)
                    || (expr_has_ep_coll_incl_agg(q, x.operand, 0)
                        && expr_has_fn_or_agg(q, x.operand, 0))
                {
                    return Err(Error::Unsupported);
                }
                f.explicit = saved_exp;
                f.ep_collate = saved_ep;
            } else {
                depend(&mut f, q, x.operand)?;
                for k in 0..x.count as u64 {
                    depend(&mut f, q, q.args[(x.first as u64 + k) as usize])?;
                }
            }
        }
        ExprKind::SetTest(x) => {
            let stc = set_test_children(q, x);
            if stc.is_none() && x.id != u32::MAX {
                return Err(Error::Corrupt);
            }
            if !matches!(stc, Some((_, _, false))) {
                depend(&mut f, q, x.probe)?;
            }
            if let Some((base, n, _)) = stc {
                let set = &q.sets[x.id as usize];
                if n > 0 {
                    f.explicit = node.collate;
                    f.ep_collate = node.collate.is_some();
                    for k in 0..n {
                        let saved_exp = f.explicit;
                        let saved_ep = f.ep_collate;
                        depend(&mut f, q, q.args[(base + k) as usize])?;
                        f.explicit = saved_exp;
                        f.ep_collate = saved_ep;
                    }
                    let empty_row_in = match x.kind {
                        TestKind::RowListIn(_, rows) => rows == 0,
                        _ => false,
                    };
                    if empty_row_in {
                        if f.aggregate || f.window {
                            return Err(Error::Unsupported);
                        }
                        let mut has_ep = false;
                        let mut has_fn = false;
                        for k in 0..set.width as u64 {
                            let ek = q.args[(base + k) as usize];
                            if expr_has_empty_in_sub(q, ek, 0) {
                                return Err(Error::Unsupported);
                            }
                            if expr_has_ep_coll_incl_agg(q, ek, 0) {
                                has_ep = true;
                            }
                            if expr_has_fn_or_agg(q, ek, 0) {
                                has_fn = true;
                            }
                        }
                        if has_ep && has_fn {
                            return Err(Error::Unsupported);
                        }
                    } else if !f.ep_collate {
                        apply_expr_collate(
                            &mut f,
                            row_test_explicit_coll(
                                &q.facts,
                                &q.args,
                                x.kind,
                                base,
                                set.width as u64,
                                n,
                            ),
                        );
                    }
                }
            }
        }
        ExprKind::Call(x) => {
            for k in 0..x.count as u64 {
                depend(&mut f, q, q.args[(x.first as u64 + k) as usize])?;
            }
            if let Scalar::Cast(aff) = x.func {
                f.aff = aff;
                f.declared = q.facts[q.args[x.first as usize].raw as usize].declared;
            }
        }
        ExprKind::Agg(i) => {
            let spec = q.agg_args[i as usize];
            if let Some(e) = spec.arg
                && q.facts[e.raw as usize].aggregate
            {
                return Err(Error::Unsupported);
            }
            if let Some(e) = spec.separator
                && q.facts[e.raw as usize].aggregate
            {
                return Err(Error::Unsupported);
            }
            if let Some(e) = spec.filter
                && q.facts[e.raw as usize].aggregate
            {
                return Err(Error::Unsupported);
            }
            if q.uses_outer && agg_uses_only_outer(q, spec)? {
                return Err(Error::Unsupported);
            }
            f.aggregate = true;
        }
        ExprKind::Win(wi) => {
            // SQLite propagates the leftmost explicit COLLATE (EP_Collate) from window
            // function arguments (never from FILTER, PARTITION BY, ORDER BY, or frames).
            let w = &q.windows[wi as usize];
            let inherit_ep = if matches!(w.func, WinFunc::Agg) {
                [w.agg.arg, w.agg.separator, None]
            } else {
                [w.arg0, w.arg1, w.arg2]
            };
            for &ae in inherit_ep.iter() {
                if !f.ep_collate
                    && let Some(e) = ae
                {
                    let cf = q.facts[e.raw as usize];
                    if cf.ep_collate {
                        f.explicit = cf.explicit;
                        f.ep_collate = true;
                    }
                }
            }
            f.window = true;
        }
        ExprKind::CmpCol(x) => {
            if (x.col as u64) < t.cols.len() as u64 && t.cols[x.col as usize].generated_virtual {
                f.need = generated_need(t, x.col);
            } else {
                f.need = tree_slot(t, x.col);
            }
        }
        ExprKind::Extension(id) => {
            if id as u64 >= q.operands.len() as u64 {
                return Err(Error::Corrupt);
            }
        }
        ExprKind::Lit(_) | ExprKind::Truth(_) | ExprKind::Star => {}
        ExprKind::Name(_) => return Err(Error::NotFound),
    }
    Ok(f)
}

pub fn expr_coll(q: &Query, e: ExprId) -> Collation {
    let f = q.facts[e.raw as usize];
    f.explicit
        .unwrap_or_else(|| f.declared.unwrap_or(Collation::Binary))
}

pub fn comparison_coll(q: &Query, a: ExprId, b: ExprId) -> Collation {
    let x = q.facts[a.raw as usize];
    let y = q.facts[b.raw as usize];
    if x.ep_collate {
        return x.explicit.unwrap_or(Collation::Binary);
    }
    if y.ep_collate {
        return y.explicit.unwrap_or(Collation::Binary);
    }
    x.declared
        .unwrap_or_else(|| y.declared.unwrap_or(Collation::Binary))
}

/// Return the index-safe left-side affinity `eff` such that
/// `compare(a, eff, b, .None, ...)` equals `compare(a, col_aff, b, lit_aff, ...)`
/// without widening a non-numeric column to numeric or a `.None` column to `.Text`.
pub fn folded_comparison_affinity(col_aff: Affinity, lit_aff: Affinity) -> Option<Affinity> {
    match coercion(col_aff, lit_aff) {
        KeyCoercion::Number => {
            if numeric_affinity(col_aff) {
                Some(col_aff)
            } else {
                None
            }
        }
        KeyCoercion::Text => {
            if matches!(col_aff, Affinity::Text) {
                Some(Affinity::Text)
            } else {
                None
            }
        }
        KeyCoercion::Direct => {
            if matches!(col_aff, Affinity::Text) {
                Some(Affinity::Blob)
            } else {
                Some(col_aff)
            }
        }
    }
}

pub fn fold_comparison(q: &Query, t: TableRef<'_>, bn: ExprBin) -> Option<ExprKind> {
    if bn.op < CMP_EQ || bn.op > CMP_GE {
        return None;
    }
    let lk = q.exprs[bn.lhs.raw as usize].kind;
    let rk = q.exprs[bn.rhs.raw as usize].kind;
    let mut op = bn.op;
    let mut col = lk;
    let mut lit_id = bn.rhs;
    if matches!(lk, ExprKind::Lit(_)) {
        col = rk;
        lit_id = bn.lhs;
        op = flip_cmp(op);
    }
    let lit_node = q.exprs[lit_id.raw as usize];
    let ExprKind::Lit(lit) = lit_node.kind else {
        return None;
    };
    // Keep subquery targets unfolded so provenance checks retain the target link and hint.
    if (lit_node.hint & EXPR_HINT_SCALAR_SUB) != 0 || find_sub_by_target(q, lit_id).is_some() {
        return None;
    }
    let ci: u32 = match col {
        ExprKind::Col(c) => c,
        ExprKind::Rowid => ROWID_COL,
        _ => return None,
    };
    let col_aff = column_affinity(t, ci);
    let Some(aff) = folded_comparison_affinity(col_aff, q.facts[lit_id.raw as usize].aff) else {
        return None;
    };
    let coll = comparison_coll(q, bn.lhs, bn.rhs);
    Some(ExprKind::CmpCol(CmpCol {
        col: ci,
        op,
        lit,
        aff,
        coll,
    }))
}

pub fn record_need(q: &mut Query, e: ExprId, sample: bool) {
    let n = q.facts[e.raw as usize].need;
    if n > q.need_cmp {
        q.need_cmp = n;
    }
    if sample && n > 0 {
        q.needs_sample = true;
    }
}

/// Produce one binding per relation instance and one metadata row per expression.
/// No name lookup, recursive slot walk, or aggregate discovery in the scan loop.
pub fn bind_query(q: &mut Query, t: TableRef<'_>) -> Result<(), Error> {
    if !q.facts.is_empty() {
        return Err(Error::Usage);
    }
    let star_labels = expand_stars(q, t)?;
    let mut derived_names: Vec<Option<StrSpan>> = Vec::new();
    if q.derived {
        derived_names.reserve(q.cols.len());
        for i in 0..q.cols.len() as u64 {
            if q.cols[i as usize].alias.is_none()
                && let ExprKind::Name(span) = q.exprs[q.cols[i as usize].expr.raw as usize].kind
            {
                derived_names.push(Some(span));
            } else {
                derived_names.push(None);
            }
        }
    }
    bind_names(q, t)?;
    fts_reject_unlowered(q)?;
    bind_defaults(q, t)?;
    for i in 0..q.exprs.len() as u64 {
        let node = q.exprs[i as usize];
        let mut f = expression_facts(q, t, node)?;
        if (node.hint & EXPR_HINT_SCALAR_SUB) != 0
            && let ExprKind::Lit(v) = node.kind
            && matches!(v, Val::Null)
            && matches!(f.aff, Affinity::None)
            && let Some(si) = find_sub_by_target(q, expr_id(i))
        {
            let sub = &q.subqueries[si as usize];
            if matches!(sub.kind, SubqueryKind::ScalarValue)
                && (sub.probe.raw as u64) < q.facts.len() as u64
            {
                let paff = q.facts[sub.probe.raw as usize].aff;
                if !matches!(paff, Affinity::None) {
                    f.aff = paff;
                    q.exprs[i as usize].affinity = paff;
                }
            }
        }
        if f.need > q.need {
            q.need = f.need;
        }
        if let ExprKind::Bin(bn) = node.kind {
            if let Some(k) = fold_comparison(q, t, bn) {
                q.exprs[i as usize].kind = k;
            }
        } else if let ExprKind::Like(la) = node.kind
            && let Some(next) = fold_like(q, la)
        {
            q.exprs[i as usize].kind = ExprKind::Like(next);
        }
        q.facts.push(f);
    }
    let mut retained: u64 = 0;
    for sub in q.subqueries.iter() {
        if (q.exprs[sub.target.raw as usize].hint & EXPR_HINT_LIFTED_IN) != 0
            && let SubqueryKind::Membership(e, _) = sub.kind
        {
            let ef = q.facts[e.raw as usize];
            let pf = q.facts[sub.probe.raw as usize];
            if ef.ep_collate
                || pf.ep_collate
                || ef.explicit.is_some()
                || pf.explicit.is_some()
                || expr_has_ep_coll_incl_agg(q, e, 0)
                || expr_has_ep_coll_incl_agg(q, sub.probe, 0)
            {
                return Err(Error::Unsupported);
            }
            if matches!(q.exprs[sub.target.raw as usize].kind, ExprKind::Lit(_))
                && between_bound_may_fail(q, e, t.cols, 0)
            {
                return Err(Error::Unsupported);
            }
        }
        if let ExprKind::SetTest(lookup) = q.exprs[sub.target.raw as usize].kind {
            if matches!(lookup.kind, TestKind::RowSubIn(_)) {
                index_row_in(
                    &q.facts,
                    &q.args,
                    &q.lits,
                    &mut q.sets[lookup.id as usize],
                    &mut retained,
                )?;
            } else if matches!(
                lookup.kind,
                TestKind::In(_)
                    | TestKind::SelfIn(_)
                    | TestKind::Exists(_)
                    | TestKind::Scalar(..)
                    | TestKind::RowScalar(..)
            ) {
                {
                    let f = q.facts[lookup.probe.raw as usize];
                    index_set(
                        f,
                        lookup,
                        &q.lits,
                        &mut q.sets[lookup.id as usize],
                        &mut retained,
                    )
                }?;
            }
        }
    }
    bind_windows(q)?;
    mark_between_cond(q);
    let has_proj_agg = 'find_1: {
        for c in q.cols.iter() {
            if q.facts[c.expr.raw as usize].aggregate {
                break 'find_1 true;
            }
        }
        false
    };
    q.has_agg = !q.group_by.is_empty() || has_proj_agg;
    let uses_generated = query_uses_generated(t, q);
    if let Some(he) = q.having {
        if q.facts[he.raw as usize].window {
            return Err(Error::Sql(0));
        }
        if !q.has_agg {
            return Err(Error::Unsupported);
        }
    }
    if let Some(e) = q.filter {
        if q.facts[e.raw as usize].window {
            return Err(Error::Sql(0));
        }
        if q.facts[e.raw as usize].aggregate {
            return Err(Error::Unsupported);
        }
        record_need(q, e, false);
    }
    for src in q.sources.iter() {
        if let Some(e) = src.on {
            if q.facts[e.raw as usize].window {
                return Err(Error::Sql(0));
            }
            if q.facts[e.raw as usize].aggregate {
                return Err(Error::Unsupported);
            }
        }
        for &ae in src.tvf_args.iter() {
            if q.facts[ae.raw as usize].window {
                return Err(Error::Sql(0));
            }
            if q.facts[ae.raw as usize].aggregate {
                return Err(Error::Unsupported);
            }
        }
    }
    // A FROM-less SELECT produces at most one row; after binding names and
    // checking nested aggregates, drop ORDER BY so `SELECT 1 ORDER BY count(*)`
    // stays non-aggregate (and `WHERE 0` yields zero rows). Keep ORDER BY when
    // window functions are present so invalid runtime window offsets still run.
    if q.sources.is_empty() && q.value_rows.is_empty() && !has_win(q) {
        q.order.clear();
    }
    let order_groups = q.order.is_empty() && !has_win(q);
    for i in 0..q.group_by.len() as u64 {
        let e = q.group_by[i as usize];
        if q.facts[e.raw as usize].window {
            return Err(Error::Sql(0));
        }
        if q.facts[e.raw as usize].aggregate {
            return Err(Error::Unsupported);
        }
        if order_groups {
            q.order.push(OrderKey {
                expr: e,
                desc: false,
                is_ord: false,
                ord: 0,
                ord_at: 0,
                nulls: NullPlacement::Native,
            });
        } else if has_win(q) {
            record_need(q, e, true);
        }
    }
    if !q.has_agg {
        for &o in q.order.iter() {
            if q.facts[o.expr.raw as usize].aggregate {
                return Err(Error::Unsupported);
            }
        }
    }
    if q.order.len() == 1 && !q.has_agg && !has_win(q) && !q.distinct && t.root != 0 {
        let oe = q.order[0].expr;
        let is_sub = (q.exprs[oe.raw as usize].hint & (EXPR_HINT_SCALAR_SUB | EXPR_HINT_LIFTED_IN))
            != 0
            || find_sub_by_target(q, oe).is_some();
        let target = if !is_sub
            && let ExprKind::Alias(inner) = q.exprs[oe.raw as usize].kind
            && q.exprs[oe.raw as usize].collate.is_none()
        {
            inner
        } else {
            oe
        };
        let kind = q.exprs[target.raw as usize].kind;
        if matches!(kind, ExprKind::Rowid) || matches!(kind, ExprKind::Col(c) if is_rowid_col(t, c))
        {
            q.row_order = Some(q.order[0].desc);
            q.order.clear();
        }
    }
    q.stream = !q.has_agg && !has_win(q) && q.order.is_empty() && !q.distinct && !uses_generated;
    for i in 0..q.cols.len() as u64 {
        let e = q.cols[i as usize].expr;
        let kind = q.exprs[e.raw as usize].kind;
        if !q.stream || !matches!(kind, ExprKind::Col(_)) {
            {
                let sample = q.has_agg;
                record_need(q, e, sample)
            };
        }
        if q.derived
            && i < derived_names.len() as u64
            && let Some(span) = derived_names[i as usize]
            && (matches!(kind, ExprKind::Col(_))
                || matches!(kind, ExprKind::Rowid)
                || q.exprs[e.raw as usize].from_outer)
        {
            let written = span_str(&q.lits, span);
            if q.cols[i as usize].label != written {
                q.cols[i as usize].label = written.to_text();
            }
            continue;
        }
        if let ExprKind::Col(c) = kind
            && q.exprs[e.raw as usize].collate.is_none()
            && q.cols[i as usize].label != t.cols[c as usize].name
        {
            q.cols[i as usize].label = t.cols[c as usize].name.to_text();
        }
        if matches!(kind, ExprKind::Rowid) {
            let rowid_name = if let Some(c) = t.rowid_alias {
                t.cols[c as usize].name.to_text()
            } else {
                Str::lit("rowid")
            };
            if q.cols[i as usize].label != rowid_name {
                q.cols[i as usize].label = rowid_name.to_text();
            }
        }
    }
    for &(pi, ci) in star_labels.iter() {
        q.cols[pi as usize].label = t.cols[ci as usize].name.to_text();
    }
    if let Some(e) = q.having {
        record_need(q, e, true);
    }
    for i in 0..q.order.len() as u64 {
        let e = q.order[i as usize].expr;
        {
            let sample = q.has_agg;
            record_need(q, e, sample)
        };
    }
    if has_win(q) {
        record_win_needs(q);
    }
    if q.has_agg || has_win(q) || uses_generated {
        q.need_cmp = q.need;
    };
    Ok(())
}

/// Per-slot residency computed in one pass for `load_row`.
#[derive(Debug)]
pub struct SlotDemand {
    pub resident: Vec<bool>,
    pub blob_len_only: Vec<bool>,
}

/// Mark expression nodes referenced solely as the direct argument of `length(col)`.
/// Returns `.None` when no `length(col)` exists or when an unhandled/invalid node
/// forces full residency; records folded `CmpCol` slots in `need_full`.
pub fn direct_length_args(
    q: &Query,
    t: TableRef<'_>,
    need_full: &mut Vec<bool>,
) -> Option<Vec<bool>> {
    let n = q.exprs.len() as u64;
    let mut len_arg = vec![false; n as usize];
    let mut any_len = false;
    for &node in q.exprs.iter() {
        if let ExprKind::Call(c) = node.kind
            && matches!(c.func, Scalar::Length)
            && c.count == 1
        {
            let a = q.args[c.first as u64 as usize];
            if matches!(q.exprs[a.raw as usize].kind, ExprKind::Col(_)) {
                len_arg[a.raw as usize] = true;
                any_len = true;
            }
        }
    }
    if !any_len {
        return None;
    }
    if !q.stream {
        for c in q.cols.iter() {
            len_arg[c.expr.raw as usize] = false;
        }
    }
    if let Some(e) = q.filter {
        len_arg[e.raw as usize] = false;
    }
    if let Some(e) = q.defer_filter {
        len_arg[e.raw as usize] = false;
    }
    if let Some(e) = q.having {
        len_arg[e.raw as usize] = false;
    }
    for &e in q.group_by.iter() {
        len_arg[e.raw as usize] = false;
    }
    for &o in q.order.iter() {
        len_arg[o.expr.raw as usize] = false;
    }
    for &spec in q.agg_args.iter() {
        if let Some(e) = spec.arg {
            len_arg[e.raw as usize] = false;
        }
        if let Some(e) = spec.separator {
            len_arg[e.raw as usize] = false;
        }
        if let Some(e) = spec.filter {
            len_arg[e.raw as usize] = false;
        }
    }
    for &node in q.exprs.iter() {
        match node.kind {
            // In-range .Extension is a leaf parameter slot (matching expression_facts); reject out-of-range IDs.
            ExprKind::Extension(id) => {
                if id as u64 >= q.operands.len() as u64 {
                    return None;
                }
            }
            ExprKind::Alias(a) | ExprKind::Neg(a) | ExprKind::Not(a) | ExprKind::Positive(a) => {
                len_arg[a.raw as usize] = false;
            }
            ExprKind::Bin(b) => {
                len_arg[b.lhs.raw as usize] = false;
                len_arg[b.rhs.raw as usize] = false;
            }
            ExprKind::And(a, b) | ExprKind::Or(a, b) => {
                len_arg[a.raw as usize] = false;
                len_arg[b.raw as usize] = false;
            }
            ExprKind::IsNull(b) => {
                len_arg[b.operand.raw as usize] = false;
            }
            ExprKind::InList(x) => {
                len_arg[x.operand.raw as usize] = false;
                let base = x.first as u64;
                for k in 0..x.count as u64 {
                    len_arg[q.args[(base + k) as usize].raw as usize] = false;
                }
            }
            ExprKind::SetTest(x) => {
                let Some((base, count, visit_probe)) = set_test_children(q, x) else {
                    return None;
                };
                if visit_probe {
                    len_arg[x.probe.raw as usize] = false;
                }
                for k in 0..count {
                    len_arg[q.args[(base + k) as usize].raw as usize] = false;
                }
            }
            ExprKind::Between(x) => {
                len_arg[x.operand.raw as usize] = false;
                len_arg[x.lo.raw as usize] = false;
                len_arg[x.hi.raw as usize] = false;
            }
            ExprKind::Like(x) => {
                len_arg[x.operand.raw as usize] = false;
                len_arg[x.pattern.raw as usize] = false;
                if let Some(e) = x.escape {
                    len_arg[e.raw as usize] = false;
                }
            }
            ExprKind::Call(c) => {
                if !(matches!(c.func, Scalar::Length) && c.count == 1) {
                    let base = c.first as u64;
                    for k in 0..c.count as u64 {
                        len_arg[q.args[(base + k) as usize].raw as usize] = false;
                    }
                }
            }
            ExprKind::CmpCol(cc) => {
                let end = tree_slot(t, cc.col);
                if end > 0 && end <= q.need_cmp {
                    need_full[(end - 1) as usize] = true;
                }
            }
            ExprKind::Lit(_)
            | ExprKind::Col(_)
            | ExprKind::Rowid
            | ExprKind::Star
            | ExprKind::Truth(_)
            | ExprKind::Agg(_)
            | ExprKind::Win(_)
            | ExprKind::Name(_) => {}
        }
    }
    Some(len_arg)
}

/// Compute slot residency and BLOB-length-only eligibility together in one pass.
/// A bare streamed projection needs only its serial type and offset; its bytes can
/// go from an overflow page to the sink. Referencing that projection by alias
/// reintroduces its evaluation demand. On eligible single-table scans, slots whose
/// only evaluated references are direct `length(col)` calls skip overflowing BLOB
/// payloads while still loading TEXT and numeric values.
pub fn slot_demand(q: &Query, t: TableRef<'_>) -> SlotDemand {
    if q.need_cmp == 0 {
        return SlotDemand {
            resident: Vec::new(),
            blob_len_only: Vec::new(),
        };
    }
    if query_uses_generated(t, q) {
        return SlotDemand {
            resident: vec![true; q.need_cmp as usize],
            blob_len_only: Vec::new(),
        };
    }
    let n = q.exprs.len() as u64;
    let mut bare = vec![false; n as usize];
    if q.stream {
        for c in q.cols.iter() {
            bare[c.expr.raw as usize] = true;
        }
        for &node in q.exprs.iter() {
            if let ExprKind::Alias(e) = node.kind {
                bare[e.raw as usize] = false;
            }
        }
    }
    let can_skip_blob =
        q.sources.len() == 1 && !has_win(q) && !q.needs_sample && !q.has_per_row_sub;
    let mut need_full = if can_skip_blob {
        vec![false; q.need_cmp as usize]
    } else {
        Vec::new()
    };
    let len_args = if can_skip_blob {
        direct_length_args(q, t, &mut need_full)
    } else {
        None
    };
    let mut resident = vec![false; q.need_cmp as usize];
    let mut only = if len_args.is_some() {
        vec![false; q.need_cmp as usize]
    } else {
        Vec::new()
    };
    for i in 0..n {
        if let ExprKind::Col(ci) = q.exprs[i as usize].kind {
            let end = tree_slot(t, ci);
            if end == 0 || end > q.need_cmp {
                continue;
            }
            let slot = end - 1;
            if !bare[i as usize] {
                resident[slot as usize] = true;
            }
            if let Some(la) = &len_args {
                if la[i as usize] {
                    only[slot as usize] = true;
                } else if !bare[i as usize] {
                    need_full[slot as usize] = true;
                }
            }
        }
    }
    if len_args.is_some() {
        let mut any_only = false;
        for s in 0..q.need_cmp {
            if need_full[s as usize] {
                only[s as usize] = false;
            } else if only[s as usize] {
                any_only = true;
            }
        }
        if !any_only {
            only = Vec::new();
        }
    }
    SlotDemand {
        resident,
        blob_len_only: only,
    }
}

/// Mark the slots that need actual bytes.
pub fn resident_slots(q: &Query, t: TableRef<'_>) -> Vec<bool> {
    let SlotDemand {
        resident,
        blob_len_only: _,
    } = slot_demand(q, t);
    resident
}

/// Populate `q.resident` and `q.blob_len_only` from one `slot_demand` pass.
pub fn apply_slot_demand(q: &mut Query, t: TableRef<'_>) {
    let SlotDemand {
        resident,
        blob_len_only,
    } = slot_demand(q, t);
    q.resident = resident;
    q.blob_len_only = blob_len_only;
}

/// Whether `load_row` packs an overflowing value of `serial` at `slot` into `rowbuf`.
#[inline]
pub fn slot_loaded(q: &Query, slot: u64, serial: u64) -> bool {
    if slot >= q.resident.len() as u64 || !q.resident[slot as usize] {
        return false;
    }
    !(serial_is_blob(serial)
        && slot < q.blob_len_only.len() as u64
        && q.blob_len_only[slot as usize])
}
