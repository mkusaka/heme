use crate::*;

/// Trigger programs belong to the connection's current catalog. A row
/// frame contains only an instruction pointer and its own frozen inputs.
#[derive(Debug)]
pub struct TriggerStep {
    pub verb: TriggerVerb,
    pub target: Option<ChangeTarget>,
    pub mode: Option<ConflictPolicy>,
    pub targets: Vec<Target>,
    pub mentioned: Vec<Str>,
    pub arena: Query,
    pub reads: Vec<RegisterRead>,
    pub fragments: Vec<ReadFragment>,
    pub action: Option<RaiseSpec>,
    pub width: u64,
}

#[derive(Debug)]
pub struct TriggerUnit {
    pub line: ObjectRef,
    pub condition: Option<BoundTerms>,
    pub steps: Vec<TriggerStep>,
    pub uses_untrusted: bool,
}

#[derive(Debug)]
pub struct TriggerCache {
    pub units: Vec<TriggerUnit>,
    pub views: Vec<ViewSource>,
    pub retained: u64,
    pub unit_idx: Option<SecureMap<u64, u64>>,
    pub hash_key: SipKey,
}

pub fn trigger_cache_with_key(hash_key: SipKey) -> TriggerCache {
    TriggerCache {
        hash_key,
        units: Vec::new(),
        views: Vec::new(),
        retained: 0,
        unit_idx: None,
    }
}

pub fn fires_for(rule: &TriggerRule, target: ObjectRef, verb: RowVerb, mentioned: &[Str]) -> bool {
    if rule.target != target || rule.verb != verb {
        return false;
    }
    if rule.update_of.is_empty() {
        return true;
    }
    // UPDATE OF compares *spellings in SET*, not the changed bits, and not
    // even the resolved slot (rowid and an INTEGER PRIMARY KEY can alias).
    for field in rule.update_of.iter() {
        for name in mentioned.iter() {
            if name_eq(name, field) {
                return true;
            }
        }
    }
    false
}

/// Describe colliding FROM sources once, before rewriting trigger names.
/// prepare_sources lowers USING, so keep the executable query intact.
pub fn raise_source_cols(
    p: &mut Pager,
    schema: &Schema,
    q: &Query,
    verb: RowVerb,
) -> Result<Vec<ColSpec>, Error> {
    for src in q.sources.iter() {
        let shadows_new = verb != RowVerb::Delete && qualifier_matches(src, "new");
        let shadows_old = verb != RowVerb::Insert && qualifier_matches(src, "old");
        if !shadows_new && !shadows_old {
            continue;
        }
        let mut env = Scope {
            tables: Vec::new(),
            retained: 0,
            statements: 0,
            params: &[],
            pass: ReadPass::Describe(&[]),
            describe_only: true,
            hash_key: schema.hash_key,
            bindings: Vec::new(),
            visible: None,
            view_stack: Vec::new(),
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
        let mut probe = q.clone();
        let mut cols: Vec<ColSpec> = Vec::new();
        let mut ids: Vec<u64> = Vec::new();
        prepare_sources(
            p,
            &mut probe,
            schema,
            &mut env,
            0,
            false,
            PushedRef::Absent,
            &mut cols,
            &mut ids,
        )?;
        return Ok(cols);
    }
    Ok(Vec::new())
}

/// Resolve the pseudo-tables without interpolating text or disturbing a
/// local source called old or new. SQLite assigns these registers the
/// declared collation, but not the storage affinity except for rowids.
pub fn trigger_registers(
    q: &mut Query,
    owner: &Table,
    verb: RowVerb,
    local: &Option<Str>,
    raise_cols: &[ColSpec],
) -> Result<Vec<RegisterRead>, Error> {
    let mut reads: Vec<RegisterRead> = Vec::new();
    for i in 0..q.exprs.len() as u64 {
        let mut node = q.exprs[i as usize];
        let ExprKind::Name(span) = node.kind else {
            continue;
        };
        let Some(prefix) = node.qualifier else {
            continue;
        };
        if node.in_main {
            continue;
        }
        let qualifier = span_str(&q.lits, prefix);
        let side = if name_eq(&qualifier, "old") {
            RegisterSide::Old
        } else if name_eq(&qualifier, "new") {
            RegisterSide::New
        } else {
            continue;
        };
        let mut shadow = matches!(local, Some(table) if name_eq(table, &qualifier));
        for src in q.sources.iter() {
            if qualifier_matches(src, &qualifier) {
                shadow = true;
            }
        }
        let unavailable = (side == RegisterSide::Old && verb == RowVerb::Insert)
            || (side == RegisterSide::New && verb == RowVerb::Delete);
        if shadow && (raise_cols.is_empty() || unavailable) {
            continue;
        }
        if unavailable {
            return Err(Error::NotFound);
        }
        let name = span_str(&q.lits, span);
        if shadow {
            let tab = TableRef {
                cols: raise_cols,
                root: 0,
                rowid_alias: None,
                without_rowid: false,
                generated: None,
            };
            let column = resolve_trigger_local(q, tab, &name, &Some(qualifier), || {
                !owner.without_rowid || owner.col_index(&name).is_some()
            })?;
            if column.is_some() {
                continue;
            }
        }
        let target = target_column(owner, &name)?;
        let id = register_id(&mut reads, side, target);
        if matches!(target, Target::Rowid) {
            node.affinity = Affinity::Integer;
        } else if let Target::Column(c) = target {
            node.register_coll = Some(owner.cols[c.raw as usize].coll);
        }
        node.kind = ExprKind::Extension(q.operands.len() as u64 as u32);
        node.qualifier = None;
        node.from_outer = true;
        q.operands.push(Operand {
            node: expr_id(i),
            slot: ParamId { raw: id as u32 },
        });
        q.exprs[i as usize] = node;
    }
    Ok(reads)
}

pub fn trigger_check_subqueries(subs: &[Subquery], depth: u64) -> Result<(), Error> {
    let mut statements: u64 = 0;
    for sub in subs.iter() {
        check_read_tree(&sub.sql, None, SyntaxSource::Stored, depth, &mut statements)?;
    }
    Ok(())
}

#[derive(Debug)]
pub struct TriggerShadow {
    pub qual: Str,
    pub cols: Vec<Str>,
    pub hidden: Vec<Str>,
    pub merged: Vec<Str>,
}

pub fn trigger_shadow_has(shadowed: &[TriggerShadow], qual: &str, col: &str) -> bool {
    // Only explicit columns shadow trigger NEW./OLD.; implicit local rowids do not.
    for sh in shadowed.iter() {
        if !name_eq(&sh.qual, qual) {
            continue;
        }
        for c in sh.cols.iter() {
            if name_eq(c, col) {
                return true;
            }
        }
    }
    false
}

#[derive(Debug)]
pub struct ArmShadow {
    pub shadows: Vec<TriggerShadow>,
    pub star_new: bool,
    pub star_old: bool,
    pub star_all: bool,
    /// Bare non-`main` non-star `(qual, col)` projections for `new`/`old` (unqualified `col`
    /// recorded only on single-source arms under `shadows[0].qual`). Qualifier and column
    /// uniqueness are checked lazily per named compound `ORDER BY` term in `trigger_arms_shadow`.
    pub projected: Vec<(Str, Str)>,
}

pub fn arm_shadow_of(q: &Query, shadows: Vec<TriggerShadow>) -> ArmShadow {
    let mut projected: Vec<(Str, Str)> = Vec::new();
    let mut star_new = false;
    let mut star_old = false;
    let mut star_all = false;
    if !shadows.is_empty() && q.arms.is_empty() && q.value_rows.is_empty() {
        let single_src = q.sources.len() == 1;
        for pc in q.cols.iter() {
            let node = q.exprs[pc.expr.raw as usize];
            if node.in_main {
                continue;
            }
            if pc.is_star && node.qualifier.is_none() {
                star_all = true;
                continue;
            }
            if node.qualifier.is_none() && !single_src {
                continue;
            }
            let qn = match node.qualifier {
                Some(qs) => span_str(&q.lits, qs),
                None => shadows[0].qual.clone(),
            };
            let is_new = name_eq(&qn, "new");
            if !is_new && !name_eq(&qn, "old") {
                continue;
            }
            if pc.is_star {
                if is_new {
                    star_new = true;
                } else {
                    star_old = true;
                }
                continue;
            }
            let ExprKind::Name(nspan) = node.kind else {
                continue;
            };
            projected.push((qn.to_text(), span_str(&q.lits, nspan).to_text()));
        }
    }
    ArmShadow {
        shadows,
        star_new,
        star_old,
        star_all,
        projected,
    }
}

pub fn trigger_arms_shadow(arm_shadows: &[ArmShadow], qual: &str, col: &str) -> bool {
    let is_new = name_eq(qual, "new");
    let mut seen_qual = false;
    for arm in arm_shadows.iter() {
        let mut q_count: u64 = 0;
        let mut col_count: u64 = 0;
        let mut is_hidden = false;
        let mut is_merged = false;
        for sh in arm.shadows.iter() {
            if !name_eq(&sh.qual, qual) {
                continue;
            }
            q_count += 1;
            for c in sh.cols.iter() {
                if name_eq(c, col) {
                    col_count += 1;
                }
            }
            for hc in sh.hidden.iter() {
                if name_eq(hc, col) {
                    is_hidden = true;
                }
            }
            for mc in sh.merged.iter() {
                if name_eq(mc, col) {
                    is_merged = true;
                }
            }
        }
        if q_count == 0 {
            continue;
        }
        seen_qual = true;
        if col_count == 0 {
            return false;
        }
        if q_count == 1 && col_count == 1 {
            if !is_hidden
                && ((is_new && arm.star_new)
                    || (!is_new && arm.star_old)
                    || (arm.star_all && !is_merged))
            {
                return true;
            }
            for (rq, rc) in arm.projected.iter() {
                if name_eq(rq, qual) && name_eq(rc, col) {
                    return true;
                }
            }
        }
    }
    seen_qual
}

pub fn trigger_mark_col(owner: &Table, cname: &str, used: &mut Vec<bool>) {
    for i in 0..owner.cols.len() as u64 {
        if name_eq(&owner.cols[i as usize].name, cname) {
            used[i as usize] = true;
        }
    }
}

pub fn trigger_describe_shadow(
    p: &mut Pager,
    s: &Schema,
    env: &mut Scope<'_>,
    owner: &Table,
    verb: RowVerb,
    src: &Source,
    depth: u64,
) -> Result<Option<Vec<ColSpec>>, Error> {
    if let Some((dc, _)) = describe_source_cols(p, s, env, src, depth) {
        return Ok(Some(dc));
    }
    let saved_o = env.outer.take();
    let result: Result<_, Error> = (|| {
        for &try_side in [1u8, 2u8].iter() {
            if (try_side == 1 && verb == RowVerb::Delete)
                || (try_side == 2 && verb == RowVerb::Insert)
            {
                continue;
            }
            env.outer = trigger_outer_scope(owner, try_side, &None, &[])?;
            if let Some((dc, _)) = describe_source_cols(p, s, env, src, depth) {
                return Ok(Some(dc));
            }
        }
        Ok(None)
    })();
    env.outer = saved_o;
    result
}

pub fn trigger_sub_scan_query(
    p: &mut Pager,
    s: &Schema,
    env: &mut Scope<'_>,
    owner: &Table,
    verb: RowVerb,
    q: &mut Query,
    depth: u64,
    statements: &mut u64,
    want_new: &mut bool,
    want_old: &mut bool,
    new_cols: &mut Vec<bool>,
    old_cols: &mut Vec<bool>,
    out_shadows: &mut Option<ArmShadow>,
) -> Result<(), Error> {
    if depth > 16 || *statements >= 128 {
        return Err(Error::ResourceLimit);
    }
    *statements += 1;
    let mut cte_sqls = Vec::with_capacity(q.ctes.len());
    for cte in q.ctes.iter() {
        if !cte.sql.is_empty() {
            cte_sqls.push(cte.sql.to_text());
        }
    }
    let saved_binds = env.bindings.len() as u64;
    let saved_tbls = env.tables.len() as u64;
    let saved_vis = env.visible;
    let saved_stmts = env.statements;
    env.statements = *statements;
    declare_ctes(q, env)?;
    let result: Result<_, Error> = (|| {
        // SQLite resolves trigger NEW./OLD. right after the innermost SELECT's own FROM
        // clause, never shadowed by enclosing SELECTs' AS new/AS old aliases or CTE names.
        let mut local = Vec::with_capacity(q.sources.len());
        for si in 0..q.sources.len() as u64 {
            let src = q.sources[si as usize].clone();
            let nm = match &src.alias {
                Some(a) => a.to_text(),
                None => src.name.to_text(),
            };
            if nm.is_empty() || (!name_eq(&nm, "new") && !name_eq(&nm, "old")) {
                continue;
            }
            let merged = if si > 0 {
                src.using_cols.clone()
            } else {
                Vec::new()
            };
            if src.sql.is_empty()
                && matches!(src.tvf_kind, TvfKind::None)
                && (src.in_main || lookup_cte(env, &src.name).is_none())
            {
                if name_eq(&src.name, "sqlite_schema") || name_eq(&src.name, "sqlite_master") {
                    let mut cols: Vec<Str> = Vec::new();
                    for c in schema_columns().iter() {
                        if !matches!(c.visibility, Visibility::Rowid) {
                            cols.push(c.name.to_text());
                        }
                    }
                    local.push(TriggerShadow {
                        qual: nm,
                        cols,
                        merged,
                        hidden: Vec::new(),
                    });
                    continue;
                }
                if let Some(ti) = s.table_index(&src.name) {
                    let tbl = &s.tables[ti as usize];
                    let cols = tbl
                        .cols
                        .iter()
                        .map(|c| c.name.to_text())
                        .collect::<Vec<_>>();
                    local.push(TriggerShadow {
                        qual: nm,
                        cols,
                        merged,
                        hidden: Vec::new(),
                    });
                    continue;
                }
            }
            if let Some(dc) = trigger_describe_shadow(p, s, env, owner, verb, &src, depth)? {
                let mut cols = Vec::with_capacity(dc.len());
                let mut hidden: Vec<Str> = Vec::new();
                for c in dc.iter() {
                    if !matches!(c.visibility, Visibility::Rowid) {
                        cols.push(c.name.to_text());
                        if matches!(c.visibility, Visibility::Hidden | Visibility::MergedHidden) {
                            hidden.push(c.name.to_text());
                        }
                    }
                }
                local.push(TriggerShadow {
                    qual: nm,
                    cols,
                    hidden,
                    merged,
                });
            } else {
                // Fail closed in trigger_arms_shadow when a source aliasing NEW/OLD cannot be described.
                local.push(TriggerShadow {
                    qual: nm,
                    cols: Vec::new(),
                    hidden: Vec::new(),
                    merged: Vec::new(),
                });
            }
        }
        for csql in cte_sqls.iter() {
            let mut cq = read_syntax(
                csql.as_bytes(),
                &[],
                Some(SlotSource {
                    uses: &[],
                    base: None,
                }),
                SyntaxUse::StoredRead,
            )?;
            let mut none_sh: Option<ArmShadow> = None;
            trigger_sub_scan_query(
                p,
                s,
                env,
                owner,
                verb,
                &mut cq,
                depth + 1,
                statements,
                want_new,
                want_old,
                new_cols,
                old_cols,
                &mut none_sh,
            )?;
        }
        for src in q.sources.iter() {
            if !src.sql.is_empty() {
                let mut sq = read_syntax(
                    src.sql.as_bytes(),
                    &[],
                    Some(SlotSource {
                        uses: &[],
                        base: None,
                    }),
                    SyntaxUse::StoredRead,
                )?;
                let mut none_sh: Option<ArmShadow> = None;
                trigger_sub_scan_query(
                    p,
                    s,
                    env,
                    owner,
                    verb,
                    &mut sq,
                    depth + 1,
                    statements,
                    want_new,
                    want_old,
                    new_cols,
                    old_cols,
                    &mut none_sh,
                )?;
            }
        }
        let has_name_order = 'find_1: {
            for &ok in q.order.iter() {
                if !ok.is_ord {
                    break 'find_1 true;
                }
            }
            false
        };
        let mut arm_shadows = if has_name_order {
            Vec::with_capacity(q.arms.len())
        } else {
            Vec::new()
        };
        for arm in q.arms.iter() {
            if !arm.sql.is_empty() {
                let mut aq = read_syntax(
                    arm.sql.as_bytes(),
                    &[],
                    Some(SlotSource {
                        uses: &[],
                        base: None,
                    }),
                    SyntaxUse::StoredRead,
                )?;
                let mut cap_sh = if has_name_order {
                    Some(ArmShadow {
                        shadows: Vec::new(),
                        star_new: false,
                        star_old: false,
                        projected: Vec::new(),
                        star_all: false,
                    })
                } else {
                    None
                };
                trigger_sub_scan_query(
                    p,
                    s,
                    env,
                    owner,
                    verb,
                    &mut aq,
                    depth + 1,
                    statements,
                    want_new,
                    want_old,
                    new_cols,
                    old_cols,
                    &mut cap_sh,
                )?;
                if let Some(ash) = cap_sh {
                    arm_shadows.push(ash);
                }
            }
        }
        let lv = &local;
        let has_arms = !q.arms.is_empty();
        for ei in 0..q.exprs.len() as u64 {
            let node = q.exprs[ei as usize];
            if let ExprKind::Name(nspan) = node.kind
                && let Some(qs) = node.qualifier
                && !node.in_main
            {
                let qname = span_str(&q.lits, qs);
                if !name_eq(&qname, "new") && !name_eq(&qname, "old") {
                    continue;
                }
                let cname = span_str(&q.lits, nspan);
                if trigger_shadow_has(lv, &qname, &cname) {
                    continue;
                }
                if has_arms {
                    let is_bare_ord = 'find_2: {
                        for &ok in q.order.iter() {
                            if !ok.is_ord && ok.expr.raw as u64 == ei {
                                break 'find_2 true;
                            }
                        }
                        false
                    };
                    if is_bare_ord && trigger_arms_shadow(&arm_shadows, &qname, &cname) {
                        continue;
                    }
                }
                if name_eq(&qname, "new") {
                    *want_new = true;
                    trigger_mark_col(owner, &cname, new_cols);
                } else {
                    *want_old = true;
                    trigger_mark_col(owner, &cname, old_cols);
                }
            }
        }
        for sub in q.subqueries.iter() {
            let mut subq = read_syntax(
                sub.sql.as_bytes(),
                &[],
                Some(SlotSource {
                    uses: &[],
                    base: None,
                }),
                SyntaxUse::StoredRead,
            )?;
            let mut none_sh: Option<ArmShadow> = None;
            trigger_sub_scan_query(
                p,
                s,
                env,
                owner,
                verb,
                &mut subq,
                depth + 1,
                statements,
                want_new,
                want_old,
                new_cols,
                old_cols,
                &mut none_sh,
            )?;
        }
        if out_shadows.is_some() {
            *out_shadows = Some(arm_shadow_of(q, local));
        };
        Ok(())
    })();
    {
        env.bindings.truncate(saved_binds as usize);
        env.tables.truncate(saved_tbls as usize);
        env.visible = saved_vis;
        env.statements = saved_stmts;
    }
    result
}

/// Return `(side, used_cols)` where `side` is `0` for neither `NEW.` nor `OLD.`,
/// `1` for `NEW.` only, `2` for `OLD.` only. Fails `Unsupported` if a single subquery uses both.
pub fn trigger_sub_outer_side(
    p: &mut Pager,
    s: &Schema,
    owner: &Table,
    sql: &str,
    verb: RowVerb,
) -> Result<(u8, Vec<bool>), Error> {
    let mut want_new = false;
    let mut want_old = false;
    let mut new_cols = vec![false; owner.cols.len()];
    let mut old_cols = vec![false; owner.cols.len()];
    let mut q = read_syntax(
        sql.as_bytes(),
        &[],
        Some(SlotSource {
            uses: &[],
            base: None,
        }),
        SyntaxUse::StoredRead,
    )?;
    let mut env = Scope {
        tables: Vec::new(),
        retained: 0,
        statements: 0,
        params: &[],
        pass: ReadPass::Describe(&[]),
        no_values_merge: false,
        outer: None,
        hash_key: s.hash_key,
        describe_only: true,
        no_cte_cache: true,
        bindings: Vec::new(),
        visible: None,
        view_stack: Vec::new(),
        cte_cache_floor: 0,
        temp_desc: Vec::new(),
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
    let mut statements: u64 = 0;
    let mut root_sh: Option<ArmShadow> = None;
    trigger_sub_scan_query(
        p,
        s,
        &mut env,
        owner,
        verb,
        &mut q,
        0,
        &mut statements,
        &mut want_new,
        &mut want_old,
        &mut new_cols,
        &mut old_cols,
        &mut root_sh,
    )?;
    if verb == RowVerb::Delete {
        want_new = false;
    }
    if verb == RowVerb::Insert {
        want_old = false;
    }
    if want_new && want_old {
        return Err(Error::Unsupported);
    }
    if want_new {
        return Ok((1, new_cols));
    }
    if want_old {
        return Ok((2, old_cols));
    }
    Ok((0, Vec::new()))
}

pub fn trigger_outer_scope(
    owner: &Table,
    side: u8,
    row: &Option<WriteRow>,
    used_cols: &[bool],
) -> Result<Option<OuterScope>, Error> {
    if side == 0 {
        return Ok(None);
    }
    let label = if side == 1 {
        Str::lit("new")
    } else {
        Str::lit("old")
    };
    let mut cols = Vec::with_capacity(owner.cols.len());
    for i in 0..owner.cols.len() as u64 {
        let mut c = owner.cols[i as usize].clone();
        c.affinity = if owner.rowid_alias == Some(i as u32) {
            Affinity::Integer
        } else {
            Affinity::None
        };
        cols.push(c);
    }
    let (vals, rowid) = match row {
        Some(r) => {
            let mut out_vals = Vec::with_capacity(owner.cols.len());
            let mut ret: u64 = 0;
            // Keep a single image <= MAX_RETAINED / 4 so event row + caller outer +
            // parsed.outer + env.outer stay within MAX_RETAINED before run_query charges
            // the 4x baseline and each subsequent nested OuterScope clone against env.retained.
            let cap: u64 = MAX_RETAINED / 4;
            for i in 0..owner.cols.len() as u64 {
                if i < used_cols.len() as u64 && used_cols[i as usize] && i < r.vals.len() as u64 {
                    let nb = binding_bytes(&r.vals[i as usize]);
                    if nb > cap || ret > cap - nb {
                        return Err(Error::ResourceLimit);
                    }
                    let v = reference_value(owner, r, ColumnId { raw: i as u32 });
                    ret += nb;
                    out_vals.push(v);
                } else {
                    out_vals.push(OwnedVal::Null);
                }
            }
            (out_vals, r.id)
        }
        None => (vec![OwnedVal::Null; owner.cols.len()], 0),
    };
    Ok(Some(OuterScope {
        name: Some(label.to_text()),
        cols,
        vals,
        rowid,
        without_rowid: owner.without_rowid,
        rowid_alias: owner.rowid_alias,
        require_qualifier: true,
        rowid_null: false,
        depth: 0,
        from_main: true,
        parent_cols: Vec::new(),
        track_table: None,
        track_aliased: false,
        track_cols: Vec::new(),
    }))
}

pub fn trigger_validate_one(
    p: &mut Pager,
    cat: &Catalog,
    owner: &Table,
    side: u8,
    sub: &Subquery,
) -> Result<bool, Error> {
    let outer = trigger_outer_scope(owner, side, &None, &[])?;
    let mut child = parse_deferred_child(sub)?;
    child.outer = outer.clone();
    let mut env = Scope {
        tables: Vec::new(),
        retained: 0,
        statements: 0,
        params: &[],
        pass: ReadPass::Describe(&sub.uses),
        no_values_merge: sub.after_with,
        outer,
        hash_key: cat.schema.hash_key,
        bindings: Vec::new(),
        visible: None,
        view_stack: Vec::new(),
        describe_only: false,
        no_cte_cache: false,
        cte_cache_floor: 0,
        temp_desc: Vec::new(),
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
    let _ = run_query(
        p,
        &mut child,
        &cat.schema,
        &mut env,
        Run {
            destination: Destination::Typed,
            header: false,
            pull: false,
            exists_only: false,
            trusted_indexes: false,
            depth: 0,
            key_proj: KeyProj::None,
            pushed: PushedRef::Absent,
        },
        &mut rel,
        &mut sink,
    )?;
    if !matches!(sub.kind, SubqueryKind::Exists) && rel.cols.len() != 1 {
        return Err(Error::Unsupported);
    }
    Ok(env.saw_untrusted || query_has_untrusted(&child))
}

pub fn trigger_sub_matches_target(
    p: &mut Pager,
    cat: &Catalog,
    owner: &Table,
    side: u8,
    target: &Table,
    sub: &Subquery,
) -> Result<bool, Error> {
    let mut child = parse_deferred_child(sub)?;
    let t_outer = validation_outer(target, &None);
    child.outer = Some(t_outer.clone());
    let mut extra: Vec<OuterScope> = Vec::new();
    if let Some(to) = trigger_outer_scope(owner, side, &None, &[])? {
        extra.push(to);
    }
    child.outer_extra = extra.clone();
    let mut env = Scope {
        tables: Vec::new(),
        retained: 0,
        statements: 0,
        params: &[],
        pass: ReadPass::Describe(&sub.uses),
        no_values_merge: sub.after_with,
        outer: Some(t_outer),
        outer_extra: extra,
        hash_key: cat.schema.hash_key,
        bindings: Vec::new(),
        visible: None,
        view_stack: Vec::new(),
        describe_only: false,
        no_cte_cache: false,
        cte_cache_floor: 0,
        temp_desc: Vec::new(),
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
    match run_query(
        p,
        &mut child,
        &cat.schema,
        &mut env,
        Run {
            destination: Destination::Typed,
            header: false,
            pull: false,
            exists_only: false,
            trusted_indexes: false,
            depth: 0,
            key_proj: KeyProj::None,
            pushed: PushedRef::Absent,
        },
        &mut rel,
        &mut sink,
    ) {
        Ok(_) => Ok(true),
        // Preserve NotFound when target is still missing or when attaching env.outer
        // trips prepare_nested_mode's lifted-subquery Unsupported guard before binding.
        Err(Error::NotFound) | Err(Error::Unsupported) => Ok(false),
        Err(e) => Err(e),
    }
}

pub fn trigger_validate_subqueries(
    p: &mut Pager,
    cat: &Catalog,
    owner: &Table,
    verb: RowVerb,
    subs: &[Subquery],
) -> Result<bool, Error> {
    let mut untrusted = false;
    for sub in subs.iter() {
        if sub.row_count >= 2 || sub.row_pair != 0 {
            return Err(Error::Unsupported);
        }
        let (side, _) = trigger_sub_outer_side(p, &cat.schema, owner, &sub.sql, verb)?;
        if trigger_validate_one(p, cat, owner, side, sub)? {
            untrusted = true;
        }
    }
    Ok(untrusted)
}

pub fn trigger_validate_target_subqueries(
    p: &mut Pager,
    cat: &Catalog,
    owner: &Table,
    verb: RowVerb,
    target: &Table,
    subs: &[Subquery],
) -> Result<bool, Error> {
    let mut untrusted = false;
    for sub in subs.iter() {
        if sub.row_count >= 2 || sub.row_pair != 0 {
            return Err(Error::Unsupported);
        }
        let (side, _) = trigger_sub_outer_side(p, &cat.schema, owner, &sub.sql, verb)?;
        match trigger_validate_one(p, cat, owner, side, sub) {
            Ok(saw) => {
                if saw {
                    untrusted = true;
                }
            }
            // Report target-correlated DELETE subqueries as Unsupported rather than NotFound.
            Err(Error::NotFound) => {
                if trigger_sub_matches_target(p, cat, owner, side, target, sub)? {
                    return Err(Error::Unsupported);
                } else {
                    return Err(Error::NotFound);
                }
            }
            Err(e) => return Err(e),
        }
    }
    Ok(untrusted)
}

/// Preserve the unbound template when a firing must supply subquery
/// results before binding comparisons and membership sets.
pub fn bind_trigger_terms(
    p: &mut Pager,
    cat: &Catalog,
    owner: &Table,
    verb: RowVerb,
    q: &mut Query,
) -> Result<(), Error> {
    let tab = TableRef {
        cols: &[],
        root: 0,
        rowid_alias: None,
        without_rowid: false,
        generated: None,
    };
    if q.subqueries.is_empty() {
        bind_query(q, tab)?;
        return Ok(());
    }
    if trigger_validate_subqueries(p, cat, owner, verb, &q.subqueries)? {
        q.has_untrusted = true;
    }
    let mut chk = q.clone();
    bind_query(&mut chk, tab)
}

pub fn bind_trigger_guard(
    p: &mut Pager,
    cat: &Catalog,
    rule: &TriggerRule,
    owner: &Table,
) -> Result<Option<BoundTerms>, Error> {
    if rule.guard.is_empty() {
        return Ok(None);
    }
    let mut p_when = Parser {
        b: rule.guard.as_bytes(),
        toks: tokenize(rule.guard.as_bytes())?,
        params: &[],
        pos: 0,
        slots: Some(SlotSource {
            uses: &[],
            base: None,
        }),
        depth: 0,
        parameter_uses: 0,
        syntax: SyntaxUse::Direct,
        seen_with: false,
    };
    let mut q = empty_query();
    let root = parse_expr(&mut p_when, &mut q, 0)?;
    end_statement(&p_when)?;
    if !q.agg_args.is_empty() || has_win_syntax(&q) {
        return Err(Error::Unsupported);
    }
    let reads = trigger_registers(&mut q, owner, rule.verb, &None, &[])?;
    q.filter = Some(root);
    bind_trigger_terms(p, cat, owner, rule.verb, &mut q)?;
    Ok(Some(BoundTerms {
        arena: q,
        roots: vec![root],
        reads,
        affinities: Vec::new(),
        rowid_alias: owner.rowid_alias,
    }))
}

pub fn trigger_fields(
    table: &Table,
    fields: &[Str],
    verb: TriggerVerb,
    visible_cols: u64,
) -> Result<Vec<Target>, Error> {
    let mut targets: Vec<Target> = Vec::new();
    if fields.is_empty() && verb == TriggerVerb::Insert {
        for i in 0..visible_cols {
            let ci = i as u32;
            if table.cols[i as usize].generated {
                continue;
            }
            if table.rowid_alias == Some(ci) {
                targets.push(Target::Rowid);
            } else {
                targets.push(Target::Column(ColumnId { raw: ci }));
            }
        }
    } else {
        for name in fields.iter() {
            let target = target_column(table, name)?;
            if (verb == TriggerVerb::Insert || verb == TriggerVerb::Update)
                && let Target::Column(ci) = target
                && table.cols[ci.raw as usize].generated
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
    }
    Ok(targets)
}

pub fn compile_trigger_step(
    p: &mut Pager,
    cat: &Catalog,
    rule: &TriggerRule,
    cache: &mut TriggerCache,
    sql: &str,
) -> Result<TriggerStep, Error> {
    let syntax = trigger_syntax(sql, SyntaxUse::Direct)?;
    let verb = syntax.verb;
    if !syntax.table.is_empty() {
        ensure_view(p, cat, &syntax.table, cache)?;
    }
    let owner = target_meta(cat, &cache.views, event_target(cat, rule.target)?)?;
    let local = if verb == TriggerVerb::Update || verb == TriggerVerb::Delete {
        Some(syntax.table.to_text())
    } else {
        None
    };
    let mut q = syntax.arena;
    let raise_cols = if verb == TriggerVerb::Raise {
        raise_source_cols(p, &cat.schema, &q, rule.verb)?
    } else {
        Vec::new()
    };
    let reads = trigger_registers(&mut q, owner, rule.verb, &local, &raise_cols)?;
    let mut targets: Vec<Target> = Vec::new();
    let mut target: Option<ChangeTarget> = None;
    let mut fragments: Vec<ReadFragment> = Vec::new();
    let mut width = 0u64;
    if verb == TriggerVerb::Insert || verb == TriggerVerb::Update || verb == TriggerVerb::Delete {
        let dest = resolve_target(cat, &syntax.table)?;
        if let ChangeTarget::Virtual(vid) = dest
            && verb == TriggerVerb::Update
        {
            fts_require_updatable(cat, vid)?;
        }
        let t = target_meta(cat, &cache.views, dest)?;
        let vis = if let ChangeTarget::Virtual(vid) = dest {
            cat.schema.fts[fts_slot(cat, vid)? as usize].cols.len() as u64
        } else {
            t.cols.len() as u64
        };
        targets = trigger_fields(t, &syntax.fields, verb, vis)?;
        target = Some(dest);
        if verb != TriggerVerb::Insert {
            if !q.subqueries.is_empty() {
                if trigger_validate_target_subqueries(p, cat, owner, rule.verb, t, &q.subqueries)? {
                    q.has_untrusted = true;
                }
                let mut chk = q.clone();
                bind_write_resolved(&mut chk, t, &None)?;
            } else {
                bind_write(&mut q, t, &None)?;
            }
        }
    }
    if verb == TriggerVerb::Select
        || verb == TriggerVerb::Insert
        || (verb == TriggerVerb::Raise && !q.sources.is_empty())
    {
        let cols = describe_read(p, &cat.schema, &q, &[], &mut fragments)?;
        width = cols.len() as u64;
        if verb == TriggerVerb::Insert && cols.len() != targets.len() {
            return Err(Error::Sql(0));
        }
    } else if verb == TriggerVerb::Raise {
        bind_trigger_terms(p, cat, owner, rule.verb, &mut q)?;
    }
    Ok(TriggerStep {
        verb,
        target,
        mode: syntax.mode,
        targets,
        mentioned: syntax.fields,
        arena: q,
        reads,
        fragments,
        width,
        action: syntax.action,
    })
}

pub fn bind_trigger(
    p: &mut Pager,
    cat: &Catalog,
    rule: &TriggerRule,
    cache: &mut TriggerCache,
) -> Result<(), Error> {
    let owner = target_meta(cat, &cache.views, event_target(cat, rule.target)?)?;
    let condition = bind_trigger_guard(p, cat, rule, owner)?;
    let mut steps: Vec<TriggerStep> = Vec::new();
    let mut bytes = 0u64;
    charge(&mut bytes, 4096 + rule.definition.len() as u64 * 4)?;
    if let Some(c) = &condition {
        charge(
            &mut bytes,
            ss_query_bytes(&c.arena) + c.arena.exprs.len() as u64 * 256,
        )?;
    }
    for sql in rule.body.iter() {
        let step = compile_trigger_step(p, cat, rule, cache, sql)?;
        charge(
            &mut bytes,
            4096 + ss_query_bytes(&step.arena) + step.arena.exprs.len() as u64 * 256,
        )?;
        for frag in step.fragments.iter() {
            charge(
                &mut bytes,
                2048 + frag.sql.len() as u64 * 3
                    + ss_query_bytes(&frag.query)
                    + frag.query.exprs.len() as u64 * 192,
            )?;
        }
        if bytes > MAX_RETAINED - cache.retained {
            return Err(Error::ResourceLimit);
        }
        steps.push(step);
    }
    charge(&mut cache.retained, bytes)?;
    let uidx = cache.units.len() as u64;
    let ukey = rule.line.rowid as u64;
    let mut idx_map = match cache.unit_idx.take() {
        Some(m) => m,
        None => SecureMap::with_key(cache.hash_key),
    };
    idx_map.insert(ukey, uidx);
    cache.unit_idx = Some(idx_map);
    let mut uses_untrusted = matches!(&condition, Some(c) if query_has_untrusted(&c.arena));
    for step in steps.iter() {
        if query_has_untrusted(&step.arena) {
            uses_untrusted = true;
        }
        for frag in step.fragments.iter() {
            if query_has_untrusted(&frag.query) {
                uses_untrusted = true;
            }
        }
    }
    cache.units.push(TriggerUnit {
        line: rule.line,
        condition,
        steps,
        uses_untrusted,
    });
    Ok(())
}

pub fn trigger_unit(cache: &TriggerCache, id: ObjectRef) -> Result<&TriggerUnit, Error> {
    if let Some(m) = &cache.unit_idx {
        if let Some(i) = m.get_cloned(&(id.rowid as u64)) {
            return Ok(&cache.units[i as usize]);
        }
        return Err(Error::Corrupt);
    }
    for i in 0..cache.units.len() as u64 {
        if cache.units[i as usize].line == id {
            return Ok(&cache.units[i as usize]);
        }
    }
    Err(Error::Corrupt)
}

pub fn trigger_has_unit(cache: &TriggerCache, id: ObjectRef) -> bool {
    if let Some(m) = &cache.unit_idx {
        return m.contains(&(id.rowid as u64));
    }
    for u in cache.units.iter() {
        if u.line == id {
            return true;
        }
    }
    false
}

/// Traverse the finite program graph rather than recursing at prepare.
/// Both sides of a WHEN are bound, including changes with an empty WHERE.
/// One unit can be reached under different outer conflict policies.
#[derive(Debug)]
pub struct TriggerVisit {
    pub target: ChangeTarget,
    pub verb: RowVerb,
    pub mode: Option<ConflictPolicy>,
    pub mentioned: Vec<Str>,
    pub assigned: Vec<Target>,
    pub silent: bool,
}

#[derive(Debug)]
pub struct TriggerVisits {
    pub queue: Vec<TriggerVisit>,
    pub seen: Vec<(ObjectRef, Option<ConflictPolicy>)>,
    pub actions: Vec<(RuleKey, RowVerb)>,
    pub bytes: u64,
}

pub fn visit_trigger(
    visits: &mut TriggerVisits,
    target: ChangeTarget,
    verb: RowVerb,
    mode: Option<ConflictPolicy>,
    names: &[Str],
    assigned: &[Target],
    silent: bool,
) -> Result<(), Error> {
    charge(
        &mut visits.bytes,
        128 + names.len() as u64 * 48 + assigned.len() as u64 * 16,
    )?;
    let mut fields: Vec<Str> = Vec::new();
    let mut targets: Vec<Target> = Vec::new();
    for name in names.iter() {
        charge(&mut visits.bytes, name.len() as u64)?;
        fields.push(name.to_text());
    }
    for &field in assigned.iter() {
        targets.push(field);
    }
    visits.queue.push(TriggerVisit {
        target,
        verb,
        mode,
        mentioned: fields,
        assigned: targets,
        silent,
    });
    Ok(())
}

#[derive(Debug)]
pub struct VisitSets {
    pub popped: SecureMap<Str, ()>,
    pub seen: SecureMap<Str, ()>,
    pub actions: SecureMap<Str, ()>,
}

pub fn push_i64_tag(out: &mut Str, v: i64, sep: &str) {
    if v < 0 {
        out.push('-');
        out.push_str(&0u64.wrapping_sub(v as u64).to_text());
    } else {
        out.push_str(&(v as u64).to_text());
    }
    out.push_str(sep);
}

pub fn trigger_mode_tag(mode: Option<ConflictPolicy>) -> Str {
    match mode {
        None => Str::lit("N"),
        Some(ConflictPolicy::Abort) => Str::lit("A"),
        Some(ConflictPolicy::Fail) => Str::lit("F"),
        Some(ConflictPolicy::Rollback) => Str::lit("R"),
        Some(ConflictPolicy::Ignore) => Str::lit("I"),
        Some(ConflictPolicy::Replace) => Str::lit("P"),
    }
}

pub fn trigger_verb_tag(verb: RowVerb) -> Str {
    match verb {
        RowVerb::Insert => Str::lit("i"),
        RowVerb::Update => Str::lit("u"),
        RowVerb::Delete => Str::lit("d"),
    }
}

pub fn trigger_seen_key(id: ObjectRef, mode: Option<ConflictPolicy>) -> Str {
    let mut out = Str::with_capacity(24);
    push_i64_tag(&mut out, id.rowid, &trigger_mode_tag(mode));
    out
}

pub fn trigger_action_key(id: RuleKey, verb: RowVerb) -> Str {
    let mut out = Str::with_capacity(32);
    push_i64_tag(&mut out, id.owner.rowid, ":");
    out.push_str(&(id.ordinal as u64).to_text());
    out.push_str(&trigger_verb_tag(verb));
    out
}

pub fn trigger_visit_key(v: &TriggerVisit) -> Str {
    let mut out = Str::with_capacity(
        (32 + v.mentioned.len() as u64 * 8 + v.assigned.len() as u64 * 4) as usize,
    );
    match v.target {
        ChangeTarget::Table(t) => {
            out.push('T');
            out.push_str(&(t.raw as u64).to_text());
        }
        ChangeTarget::View(o) => {
            out.push('V');
            push_i64_tag(&mut out, o.rowid, "");
        }
        ChangeTarget::Virtual(o) => {
            out.push('W');
            push_i64_tag(&mut out, o.rowid, "");
        }
    }
    out.push_str(&trigger_verb_tag(v.verb));
    out.push_str(&trigger_mode_tag(v.mode));
    out.push_str(if v.silent { "1:" } else { "0:" });
    out.push_str(&(v.mentioned.len() as u64).to_text());
    out.push(';');
    for name in v.mentioned.iter() {
        out.push_str(&(name.len() as u64).to_text());
        out.push(':');
        out.push_str(name);
        out.push(';');
    }
    out.push_str(&(v.assigned.len() as u64).to_text());
    out.push(';');
    for &field in v.assigned.iter() {
        match field {
            Target::Rowid => out.push_str("r,"),
            Target::Column(c) => {
                out.push('c');
                out.push_str(&(c.raw as u64).to_text());
                out.push(',');
            }
        }
    }
    out
}

pub fn visit_actions(
    cat: &Catalog,
    objects: &SqlObjects,
    visit: &TriggerVisit,
    visits: &mut TriggerVisits,
    sets: &mut VisitSets,
) -> Result<(), Error> {
    if visit.verb == RowVerb::Insert {
        return Ok(());
    }
    let ChangeTarget::Table(table) = visit.target else {
        return Ok(());
    };
    let t = &cat.schema.tables[table.raw as usize];
    for rule in objects.references.iter() {
        let Some(key) = &rule.resolved else {
            continue;
        };
        if key.table != table {
            continue;
        }
        if visit.verb == RowVerb::Update && !assigned_parent(t, &visit.assigned, rule) {
            continue;
        }
        let action = reference_action_for(visit.verb, rule);
        if matches!(action, RefAction::Restrict | RefAction::NoAction) {
            continue;
        }
        let id = rule_key(cat, rule)?;
        let akey = trigger_action_key(id, visit.verb);
        if sets.actions.contains(&akey) {
            continue;
        }
        sets.actions.insert(akey, ());
        visits.actions.push((id, visit.verb));
        if action == RefAction::Cascade && visit.verb == RowVerb::Delete {
            visit_trigger(
                visits,
                ChangeTarget::Table(rule.owner),
                RowVerb::Delete,
                fk_action_mode(RowVerb::Delete),
                &[],
                &[],
                false,
            )?;
        } else {
            let child = &cat.schema.tables[rule.owner.raw as usize];
            let mut fields: Vec<Str> = Vec::new();
            let mut targets: Vec<Target> = Vec::new();
            for &ci in rule.columns.iter() {
                let name = &child.cols[ci.raw as usize].name;
                fields.push(name.to_text());
                targets.push(target_column(child, name)?);
            }
            visit_trigger(
                visits,
                ChangeTarget::Table(rule.owner),
                RowVerb::Update,
                fk_action_mode(RowVerb::Update),
                &fields,
                &targets,
                false,
            )?;
        }
    }
    Ok(())
}

/// Conflict policy carried by a synthesized foreign-key action.
/// Cascaded deletes have no OR clause so child delete triggers keep their own;
/// SET NULL, SET DEFAULT, and ON UPDATE CASCADE run as UPDATE OR ABORT.
pub fn fk_action_mode(verb: RowVerb) -> Option<ConflictPolicy> {
    if verb == RowVerb::Delete {
        None
    } else {
        Some(ConflictPolicy::Abort)
    }
}

pub fn trigger_mode(
    outer: Option<ConflictPolicy>,
    inner: Option<ConflictPolicy>,
) -> Option<ConflictPolicy> {
    if outer.is_some() { outer } else { inner }
}

pub fn expand_trigger(
    p: &mut Pager,
    cat: &Catalog,
    rule: &TriggerRule,
    mode: Option<ConflictPolicy>,
    state: &mut RuleState,
    visits: &mut TriggerVisits,
    sets: &mut VisitSets,
) -> Result<(), Error> {
    let skey = trigger_seen_key(rule.line, mode);
    if sets.seen.contains(&skey) {
        return Ok(());
    }
    sets.seen.insert(skey, ());
    visits.seen.push((rule.line, mode));
    if !trigger_has_unit(&state.cache, rule.line) {
        bind_trigger(p, cat, rule, &mut state.cache)?;
    }
    let unit = trigger_unit(&state.cache, rule.line)?;
    for step in unit.steps.iter() {
        let Some(t) = step.target else {
            continue;
        };
        let verb = if step.verb == TriggerVerb::Insert {
            RowVerb::Insert
        } else if step.verb == TriggerVerb::Delete {
            RowVerb::Delete
        } else {
            RowVerb::Update
        };
        let policy = trigger_mode(mode, step.mode);
        if state.foreign_keys
            && let ChangeTarget::Table(ti) = t
        {
            validate_event(cat, ti, verb, &step.targets, true)?;
        }
        visit_trigger(
            visits,
            t,
            verb,
            policy,
            &step.mentioned,
            &step.targets,
            false,
        )?;
    }
    Ok(())
}

pub fn visit_programs(
    p: &mut Pager,
    cat: &Catalog,
    state: &mut RuleState,
    visits: &mut TriggerVisits,
) -> Result<(), Error> {
    let Some(objects) = &cat.objects else {
        return Err(Error::Corrupt);
    };
    let mut sets = VisitSets {
        popped: SecureMap::with_key(state.cache.hash_key),
        seen: SecureMap::with_key(state.cache.hash_key),
        actions: SecureMap::with_key(state.cache.hash_key),
    };
    for &p0 in visits.seen.iter() {
        sets.seen.insert(trigger_seen_key(p0.0, p0.1), ());
    }
    for &a0 in visits.actions.iter() {
        sets.actions.insert(trigger_action_key(a0.0, a0.1), ());
    }
    while !visits.queue.is_empty() {
        let visit = visits
            .queue
            .pop()
            .ok_or(NotFound {})
            .map_err(|_| Error::Corrupt)?;
        let vkey = trigger_visit_key(&visit);
        if sets.popped.contains(&vkey) {
            continue;
        }
        sets.popped.insert(vkey, ());
        let target = change_object(cat, visit.target)?;
        let mut matched = false;
        if !visit.silent {
            for rule in objects.triggers.iter() {
                if fires_for(rule, target, visit.verb, &visit.mentioned) {
                    matched = true;
                    expand_trigger(p, cat, rule, visit.mode, state, visits, &mut sets)?;
                    if !p.trusted_schema && trigger_unit(&state.cache, rule.line)?.uses_untrusted {
                        return Err(Error::Sql(0));
                    }
                }
            }
        }
        if matches!(visit.target, ChangeTarget::View(_)) {
            if !matched {
                return Err(Error::Sql(0));
            }
            if !p.trusted_schema {
                for vs in state.cache.views.iter() {
                    if vs.line == target {
                        for frag in vs.fragments.iter() {
                            reject_untrusted_query(&frag.query)?;
                        }
                    }
                }
            }
            continue;
        }
        if matches!(visit.target, ChangeTarget::Virtual(_)) {
            continue;
        }
        if !p.trusted_schema
            && let ChangeTarget::Table(ti) = visit.target
            && !matches!(visit.verb, RowVerb::Delete)
        {
            reject_untrusted_checks(&cat.tables[ti.raw as usize].checks)?;
        }
        if state.foreign_keys {
            visit_actions(cat, objects, &visit, visits, &mut sets)?;
        }
        if visit.mode == Some(ConflictPolicy::Replace)
            && let ChangeTarget::Table(t) = visit.target
            && may_replace(cat, t, visit.verb, &visit.assigned)
        {
            if state.foreign_keys {
                validate_event(cat, t, RowVerb::Delete, &[], false)?;
            }
            visit_trigger(
                visits,
                visit.target,
                RowVerb::Delete,
                Some(ConflictPolicy::Replace),
                &[],
                &[],
                !state.recursive,
            )?;
        }
    }
    Ok(())
}

pub fn prepare_triggers(
    p: &mut Pager,
    cat: &Catalog,
    state: &mut RuleState,
    prog: &Program,
) -> Result<(), Error> {
    let Some(objects) = &cat.objects else {
        return Ok(());
    };
    if objects.triggers.is_empty() && p.trusted_schema {
        let view_write = match &prog.body {
            ProgramBody::Select(_) => false,
            ProgramBody::Insert(i) => matches!(i.target, ChangeTarget::View(_)),
            ProgramBody::Update(m) | ProgramBody::Delete(m) => {
                matches!(m.target, ChangeTarget::View(_))
            }
        };
        if view_write {
            return Err(Error::Sql(0));
        }
        return Ok(());
    }
    let mut visits = TriggerVisits {
        queue: Vec::new(),
        seen: Vec::new(),
        actions: Vec::new(),
        bytes: 0,
    };
    match &prog.body {
        ProgramBody::Select(_) => return Ok(()),
        ProgramBody::Update(m) => visit_trigger(
            &mut visits,
            m.target,
            RowVerb::Update,
            m.policy,
            &m.mentioned,
            &m.targets,
            false,
        )?,
        ProgramBody::Delete(m) => visit_trigger(
            &mut visits,
            m.target,
            RowVerb::Delete,
            m.policy,
            &[],
            &[],
            false,
        )?,
        ProgramBody::Insert(i) => {
            visit_trigger(
                &mut visits,
                i.target,
                RowVerb::Insert,
                i.policy,
                &[],
                &i.targets,
                false,
            )?;
            if let Some(plan) = &i.upsert {
                for arm in plan.arms.iter() {
                    if let UpsertEffect::Assign(fields, _, _) = &arm.effect {
                        visit_trigger(
                            &mut visits,
                            i.target,
                            RowVerb::Update,
                            Some(ConflictPolicy::Abort),
                            &arm.mentioned,
                            fields,
                            false,
                        )?;
                    }
                }
            }
        }
    }
    visit_programs(p, cat, state, &mut visits)
}
