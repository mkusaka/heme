use crate::*;

/// Only a stored definition's dependency pass records these. The expression
/// binder still decides which name is a column, an alias or a truth literal.
/// Keep original token coordinates separate from the decoded name arena.
#[derive(Clone, Copy, Debug)]
pub enum TokenRole {
    Source(u32),
    Qualifier(ExprId),
    Field(ExprId),
    Join(u32),
}

#[derive(Clone, Copy, Debug)]
pub struct TokenSite {
    pub role: TokenRole,
    pub span: StrSpan,
}

#[derive(Clone, Copy, Debug)]
pub struct BoundUse {
    pub table: TableId,
    pub part: RefPart,
    pub span: StrSpan,
}

pub fn token_span(token: Token, base: u64) -> Result<StrSpan, Error> {
    if base > 1_048_576 || tok_after(token) > 1_048_576 - base {
        return Err(Error::ResourceLimit);
    }
    Ok(StrSpan {
        off: (base + token.off) as u32,
        len: token.len as u32,
    })
}

pub fn remember_token(
    q: &mut Query,
    p: &Parser<'_>,
    role: TokenRole,
    t: Token,
) -> Result<(), Error> {
    let Some(base) = fragment_base(p, 0) else {
        return Err(Error::Corrupt);
    };
    q.sites.push(TokenSite {
        role,
        span: token_span(t, base)?,
    });
    Ok(())
}

/// A USING column names both sides. Even when both are the same physical
/// table SQLite won't rename it. Record the actual two bound slots instead
/// of guessing from spellings in the other joins of this query.
pub fn remember_join(q: &mut Query, slot: u32) {
    q.sites.push(TokenSite {
        role: TokenRole::Join(slot),
        span: StrSpan { off: 0, len: 0 },
    });
}

/// A correlated operand is resolved in the parent. Its original byte offset
/// travels with it; the old node is now a constant and cannot yield a site.
pub fn lift_sites(q: &mut Query, probe: ExprId, child: &Query, e: ExprId) {
    for &site in child.sites.iter() {
        match site.role {
            TokenRole::Qualifier(id) => {
                if id == e {
                    q.sites.push(TokenSite {
                        role: TokenRole::Qualifier(probe),
                        span: site.span,
                    });
                }
            }
            TokenRole::Field(id) => {
                if id == e {
                    q.sites.push(TokenSite {
                        role: TokenRole::Field(probe),
                        span: site.span,
                    });
                }
            }
            _ => {}
        }
    }
}

pub fn wildcard_source(q: &Query, e: ExprId) -> Result<u32, Error> {
    let mut found: Option<u32> = None;
    for i in 0..q.sources.len() as u64 {
        if !in_scope(q, i as u32, q.exprs[e.raw as usize].qualifier, false) {
            continue;
        }
        if found.is_some() {
            return Err(Error::Ambiguous);
        }
        found = Some(i as u32);
    }
    let Some(i) = found else {
        return Err(Error::NotFound);
    };
    Ok(i)
}

pub fn resolve_sites(
    q: &Query,
    schema: &Schema,
    t: TableRef<'_>,
    refs: &mut Vec<BoundUse>,
) -> Result<(), Error> {
    for &site in q.sites.iter() {
        let mut column: Option<u32> = None;
        let src = match site.role {
            TokenRole::Source(i) => i,
            TokenRole::Join(slot) => {
                column = Some(slot);
                t.cols[slot as usize].source
            }
            TokenRole::Field(e) | TokenRole::Qualifier(e) => match q.exprs[e.raw as usize].kind {
                ExprKind::Col(slot) => {
                    if matches!(site.role, TokenRole::Field(_))
                        && !matches!(
                            t.cols[slot as usize].visibility,
                            Visibility::Rowid | Visibility::Internal
                        )
                    {
                        column = Some(slot);
                    }
                    t.cols[slot as usize].source
                }
                ExprKind::Rowid => 0,
                ExprKind::Star => wildcard_source(q, e)?,
                _ => continue,
            },
        };
        if matches!(site.role, TokenRole::Field(_)) && column.is_none() {
            continue;
        }
        if let Some(u) = bound_site_use(
            q,
            schema,
            t,
            src,
            column,
            matches!(site.role, TokenRole::Qualifier(_)),
            site.span,
        )? {
            refs.push(u);
        }
    }
    Ok(())
}

pub fn bound_site_use(
    q: &Query,
    schema: &Schema,
    t: TableRef<'_>,
    src: u32,
    column: Option<u32>,
    is_qualifier: bool,
    span: StrSpan,
) -> Result<Option<BoundUse>, Error> {
    if src as u64 >= q.sources.len() as u64 {
        return Err(Error::Corrupt);
    }
    let source = &q.sources[src as usize];
    if !source.is_main_table || (is_qualifier && source.alias.is_some()) {
        return Ok(None);
    }
    let Some(ti) = schema.table_index(&source.name) else {
        return Ok(None);
    };
    let part = if let Some(slot) = column {
        let Some(ci) = schema.tables[ti as usize].col_index(&t.cols[slot as usize].name) else {
            return Err(Error::Corrupt);
        };
        RefPart::Column(ColumnId { raw: ci as u32 })
    } else {
        RefPart::Object
    };
    Ok(Some(BoundUse {
        table: TableId { raw: ti as u32 },
        part,
        span,
    }))
}

pub fn view_uses(p: &mut Pager, schema: &Schema, i: u64) -> Result<Vec<BoundUse>, Error> {
    let view = &schema.views[i as usize];
    let slots = SlotSource {
        uses: &[],
        base: Some(view.body_at as u64),
    };
    let mut q = read_syntax(view.sql.as_bytes(), &[], Some(slots), SyntaxUse::Track)?;
    let mut env = Scope {
        tables: Vec::new(),
        retained: 0,
        statements: 0,
        params: &[],
        pass: ReadPass::Describe(&[]),
        view_stack: vec![i],
        tracking: true,
        trust_check: TrustCheck::Inspect,
        hash_key: schema.hash_key,
        bindings: Vec::new(),
        visible: None,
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
        resolved: Vec::new(),
        fts_plans: Vec::new(),
        schema_trust: SchemaTrust::Trusted,
        saw_untrusted: false,
        trust_rejected: false,
    };
    let mut rel = relation();
    let mut out = Output::memory();
    let _ = run_query(
        p,
        &mut q,
        schema,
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
        &mut out,
    )?;
    if !view.columns.is_empty() && view.columns.len() != rel.cols.len() {
        return Err(Error::Unsupported);
    }
    Ok(take_resolved(&mut env))
}

pub fn take_resolved(env: &mut Scope<'_>) -> Vec<BoundUse> {
    std::mem::take(&mut env.resolved)
}

pub fn table_ids(objects: &SqlObjects) -> Result<Vec<ObjectRef>, Error> {
    let mut ids: Vec<ObjectRef> = Vec::new();
    for &entry in objects.order.iter() {
        if let ObjectSlot::Table(table) = entry.slot {
            if table.raw as u64 != ids.len() as u64 {
                return Err(Error::Corrupt);
            }
            ids.push(entry.id);
        }
    }
    Ok(ids)
}

pub fn bind_uses(
    objects: &mut SqlObjects,
    ids: &[ObjectRef],
    source: ObjectRef,
    refs: &[BoundUse],
) -> Result<(), Error> {
    if objects.names.len() as u64 + objects.joins.len() as u64 + refs.len() as u64
        > MAX_RETAINED / 64
    {
        return Err(Error::ResourceLimit);
    }
    for &item in refs.iter() {
        if item.table.raw as u64 >= ids.len() as u64 {
            return Err(Error::Corrupt);
        }
        let target = ids[item.table.raw as usize];
        if item.span.len == 0
            && let RefPart::Column(col) = item.part
        {
            objects.joins.push((target, col));
        } else {
            objects.names.push(NameUse {
                source,
                span: item.span,
                target,
                part: item.part,
            });
        }
    }
    Ok(())
}

/// View binding needs a pager for the same root/lease checks as describe.
/// Cache only a completed pass, stamp it by keeping it inside its catalog.
/// A missing/circular dependency is legal until the ALTER actually runs.
pub fn prepare_names(s: &mut Session, sql: &str) -> Result<(), Error> {
    let mut d = Ddl {
        b: sql.as_bytes(),
        at: 0,
    };
    if !d.accept("ALTER") {
        return Ok(());
    }
    d.expect("TABLE")?;
    let _ = object_name(&mut d)?;
    if !d.is_word("RENAME") {
        return Ok(());
    }
    let Some(cat) = &s.catalog else {
        return Err(Error::Corrupt);
    };
    let Some(old) = &cat.objects else {
        return Err(Error::Corrupt);
    };
    if !matches!(old.state, BindingState::Deferred) {
        return Ok(());
    }
    let ids = table_ids(old)?;
    let mut resolved = SqlObjects {
        order: old.order.clone(),
        state: BindingState::Resolved,
        bytes: old.bytes,
        triggers: Vec::new(),
        references: Vec::new(),
        names: Vec::new(),
        joins: Vec::new(),
    };
    for &entry in old.order.iter() {
        if let ObjectSlot::View(i) = entry.slot {
            let uses = match view_uses(&mut s.pager, &cat.schema, i as u64) {
                Ok(v) => v,
                Err(e) => {
                    if !(matches!(e, Error::Sql(_))
                        || matches!(e, Error::Unsupported)
                        || matches!(e, Error::NotFound)
                        || matches!(e, Error::Ambiguous))
                    {
                        return Err(e);
                    }
                    resolved.state = BindingState::InvalidView;
                    break;
                }
            };
            bind_uses(&mut resolved, &ids, entry.id, &uses)?;
        }
    }
    let held = s.catalog.take();
    match held {
        Some(mut held) => {
            let c = Arc::make_mut(&mut held);
            let held_objects = c.objects.take();
            match held_objects {
                Some(o) => {
                    resolved.references = o.references;
                    resolved.triggers = o.triggers;
                }
                None => return Err(Error::Corrupt),
            }
            c.objects = Some(resolved);
            s.catalog = Some(held);
            Ok(())
        }
        None => Err(Error::Corrupt),
    }
}
