use crate::*;

pub fn require_writer(s: &mut Session) -> Result<(), Error> {
    if !writer_access(s.pager.lease.access) {
        s.pager.err_primary = ABI_READONLY;
        return Err(Error::Transaction);
    };
    Ok(())
}

pub fn begin_locked_session(
    s: &mut Session,
    kind: Transaction,
    refresh: bool,
    use_schema: bool,
    mark_used: bool,
) -> Result<(), Error> {
    if refresh {
        ensure_fresh_session(s)?;
    }
    if use_schema {
        fresh_catalog(s)?;
        if mark_used {
            s.rules.schema_used = true;
        }
    }
    begin_session(s, kind)
}

pub fn begin_auto_session(s: &mut Session, use_schema: bool) -> Result<(), Error> {
    let shared = matches!(s.pager.lease.access, Access::SharedWriter);
    let release = if shared {
        acquire_wal_write_lock(&mut s.pager)?;
        true
    } else if is_rollback_dynamic(&s.pager) && s.pager.files.main.is_some() {
        ensure_rollback_write(s)?;
        true
    } else {
        false
    };
    let result: Result<_, Error> =
        (|| begin_locked_session(s, Transaction::Auto, shared, use_schema, true))();
    if result.is_err() && release {
        release_session_locks(s);
    }
    result
}

pub fn begin_explicit_session(s: &mut Session, mode: BeginMode) -> Result<(), Error> {
    let eager = matches!(mode, BeginMode::Immediate) || matches!(mode, BeginMode::Exclusive);
    s.pager.tx_eager = eager;
    let access = s.pager.lease.access;
    if matches!(access, Access::SharedWriter) && eager {
        acquire_wal_write_lock(&mut s.pager)?;
        let result: Result<_, Error> = (|| {
            begin_locked_session(s, Transaction::Explicit, true, true, false)?;
            s.pager.tx_snap = None;
            Ok(())
        })();
        if result.is_err() {
            release_session_locks(s);
        }
        result
    } else if eager
        && writer_access(access)
        && is_rollback_dynamic(&s.pager)
        && s.pager.files.main.is_some()
    {
        ensure_rollback_write(s)?;
        let result: Result<_, Error> = (|| {
            begin_locked_session(s, Transaction::Explicit, false, true, false)?;
            s.pager.tx_snap = None;
            Ok(())
        })();
        if result.is_err() {
            release_session_locks(s);
        }
        result
    } else {
        begin_deferred(s, Transaction::Explicit)
    }
}

/// Whether this statement's refresh holds the shared writer's read mark: the
/// boundary hands it back, so a held mark was taken by the current statement.
pub fn statement_pinned(p: &Pager) -> bool {
    p.read_lock_held && !p.tx_write_lock && matches!(p.lease.guard, Guard::Live(_))
}

pub fn begin_savepoint_session(s: &mut Session) -> Result<(), Error> {
    s.pager.tx_eager = false;
    begin_deferred(s, Transaction::OuterSavepoint)
}

/// Begin a transaction that takes no write lock up front. A shared or reader
/// lease, or a dynamic rollback file, refreshes first and arms the deferred read
/// snapshot; on failure a begun transaction aborts, else the refresh's locks go.
pub fn begin_deferred(s: &mut Session, kind: Transaction) -> Result<(), Error> {
    let access = s.pager.lease.access;
    if matches!(access, Access::SharedWriter)
        || matches!(access, Access::Reader)
        || (is_rollback_dynamic(&s.pager) && s.pager.files.main.is_some())
    {
        // The statement's own refresh already pinned a fresh read mark for a shared writer.
        if !(matches!(access, Access::SharedWriter) && statement_pinned(&s.pager)) {
            ensure_fresh_session(s)?;
        }
        let started = 'try_1: {
            match begin_session(s, kind) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match arm_deferred_snapshot(&mut s.pager) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(true)
        };
        if let Err(e) = started {
            if in_transaction(&s.pager) {
                abort_session(s)?;
            } else {
                release_session_locks(s);
            }
            return Err(e);
        };
        Ok(())
    } else {
        begin_session(s, kind)
    }
}

/// Execute one control statement. Every mark, release and rollback is the
/// pager's level stack; only the outermost COMMIT, END or RELEASE seals.
pub fn control(s: &mut Session, op: Control, header: bool, out: &mut Output) -> Result<(), Error> {
    watch_lease(&s.pager)?;
    if !matches!(op, Control::Rollback | Control::RollbackTo(_)) {
        fts_flush(s)?;
    }
    match op {
        Control::Begin(mode) => {
            if matches!(mode, BeginMode::Immediate) || matches!(mode, BeginMode::Exclusive) {
                require_writer(s)?;
            }
            if in_transaction(&s.pager) {
                return Err(Error::Transaction);
            }
            begin_explicit_session(s, mode)
        }
        Control::Commit => {
            if !in_transaction(&s.pager) {
                return Err(Error::Transaction);
            }
            verify_commit_names(s)?;
            check_session(s, CheckTime::Transaction)?;
            commit_proved_session(s)
        }
        Control::Rollback => {
            if !in_transaction(&s.pager) {
                return Err(Error::Transaction);
            }
            abort_session(s)
        }
        Control::Save(name) => {
            if !in_transaction(&s.pager) {
                begin_savepoint_session(s)?;
            }
            let _ = mark_session(s, LevelName::Named(name))?;
            Ok(())
        }
        Control::Release(name) => {
            let level = mark_named(&s.pager, &name)?;
            // A failed outer RELEASE must leave *all* named markers live.
            if matches!(s.pager.edits.tx, Transaction::OuterSavepoint) && level.raw == 1 {
                verify_commit_names(s)?;
                check_session(s, CheckTime::Transaction)?;
            }
            let before = s.pager.mutation;
            let action = release_to(&mut s.pager, level)?;
            {
                let epoch = s.pager.schema_epoch;
                let current = s.pager.mutation;
                mu_advance(&mut s.facts, epoch, before, current)
            };
            if matches!(action, ReleaseAction::Commit) {
                commit_proved_session(s)?;
            } else if s.rules.foreign_keys {
                debt_release(&mut s.rules.log, level)?;
            };
            Ok(())
        }
        Control::RollbackTo(name) => {
            let level = mark_named(&s.pager, &name)?;
            let before_epoch = s.pager.schema_epoch;
            let schema_changed = s.pager.edits.levels[level.raw as usize].schema != before_epoch;
            if schema_changed {
                advance_layout(s)?;
            }
            rollback_to(&mut s.pager, level)?;
            // SAVEPOINT flushed all earlier postings before taking its mark.
            s.work.fts = FtsPending {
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
            };
            if !schema_changed && s.pager.schema_epoch != before_epoch {
                advance_layout(s)?;
            }
            if s.rules.foreign_keys {
                debt_rewind(&mut s.rules.log, level)?;
            }
            // Marks never copy counts: unwound evidence is unproved.
            s.facts.current = ClassWork::Unavailable;
            Ok(())
        }
        Control::Pragma(request) => pragma_control(s, &request, header, out),
        Control::Schema(sql) => change_schema(s, &sql),
        Control::Vacuum => {
            require_writer(s)?;
            if in_transaction(&s.pager) {
                return Err(Error::Transaction);
            }
            let shared = matches!(s.pager.lease.access, Access::SharedWriter);
            let rb = !shared && is_rollback_dynamic(&s.pager) && s.pager.files.main.is_some();
            if shared {
                acquire_wal_write_lock(&mut s.pager)?;
            } else if rb {
                ensure_rollback_write(s)?;
            }
            let result: Result<_, Error> = (|| {
                ensure_fresh_session(s)?;
                fresh_catalog(s)?;
                let Some(held) = s.catalog.clone() else {
                    return Err(Error::Corrupt);
                };
                let cat = &*held;
                advance_layout(s)?;
                tick_semantics(s)?;
                {
                    let settings = s.settings;
                    compact_main(&mut s.pager, cat, settings, &mut s.work, &mut s.tree)
                }?;
                s.catalog = None;
                fresh_catalog(s)?;
                s.facts = empty_evidence_for(s.trusted);
                Ok(())
            })();
            if (shared || rb || matches!(s.pager.lease.access, Access::SharedWriter))
                && (matches!(s.pager.phase, Phase::Poisoned) || !in_transaction(&s.pager))
            {
                release_session_locks(s);
            }
            result
        }
        Control::Reindex(name) => reindex_control(s, &name),
    }
}

pub fn index_uses_coll(ix: &DbIndex, coll: Collation) -> bool {
    for &key in ix.layout.keys.iter() {
        if key.coll == coll {
            return true;
        }
    }
    false
}

pub fn reindex_targets(cat: &Catalog, name: &Option<Str>) -> Result<Vec<(u64, TreeId)>, Error> {
    let mut targets: Vec<(u64, TreeId)> = Vec::new();
    let coll = match name {
        Some(n) => collation(n),
        None => Collation::Unknown,
    };
    if !matches!(coll, Collation::Unknown) {
        for j in 0..cat.schema.indexes.len() as u64 {
            let ix = &cat.schema.indexes[j as usize];
            if !index_uses_coll(ix, coll) {
                continue;
            }
            let Some(oi) = cat.schema.table_index(&ix.table) else {
                return Err(Error::Corrupt);
            };
            targets.push((oi, ss_index_tree(cat, j)?));
        }
        return Ok(targets);
    }
    for j in 0..cat.schema.indexes.len() as u64 {
        let ix = &cat.schema.indexes[j as usize];
        let Some(oi) = cat.schema.table_index(&ix.table) else {
            return Err(Error::Corrupt);
        };
        let wanted = if let Some(n) = name {
            name_eq(&ix.name, n) || name_eq(&ix.table, n)
        } else {
            true
        };
        if wanted {
            targets.push((oi, ss_index_tree(cat, j)?));
        }
    }
    if let Some(n) = name {
        let known = !targets.is_empty() || cat.schema.table_index(n).is_some();
        if !known {
            return Err(Error::NotFound);
        }
    }
    Ok(targets)
}

pub fn acquire_auto_write_lock(s: &mut Session) -> Result<bool, Error> {
    if in_transaction(&s.pager) {
        return Ok(false);
    }
    if matches!(s.pager.lease.access, Access::SharedWriter) {
        acquire_wal_write_lock(&mut s.pager)?;
        let result: Result<_, Error> = (|| {
            ensure_fresh_session(s)?;
            Ok(true)
        })();
        if result.is_err() {
            release_session_locks(s);
        }
        return result;
    }
    if is_rollback_dynamic(&s.pager) && s.pager.files.main.is_some() {
        ensure_rollback_write(s)?;
        return Ok(true);
    }
    Ok(false)
}

pub fn reindex_control(s: &mut Session, name: &Option<Str>) -> Result<(), Error> {
    require_writer(s)?;
    let auto_lock = acquire_auto_write_lock(s)?;
    let result: Result<_, Error> = (|| {
        fresh_catalog(s)?;
        let targets = match &s.catalog {
            Some(cat) => reindex_targets(cat, name)?,
            None => return Err(Error::Corrupt),
        };
        if targets.is_empty() {
            return Ok(());
        }
        let boundary = begin_statement(s)?;
        let floor = s.pager.work.spool_top;
        let changed = 'try_2: {
            let Some(cat) = &s.catalog else {
                break 'try_2 Err(Error::Corrupt);
            };
            match ss_format_schema(&mut s.pager) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            for &target in targets.iter() {
                let spec = &cat.trees[target.1.raw as usize];
                match clear_index_cells(&mut s.pager, spec) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                match ss_build_index(
                    &mut s.pager,
                    cat,
                    target.0,
                    target.1,
                    &mut s.work,
                    &mut s.tree,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
            }
            match ss_bump_cookie(&mut s.pager) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            let hash_key = s.hash_key;
            s.catalog = Some(match ss_writer_catalog_with_key(&mut s.pager, hash_key) {
                Ok(v) => Arc::new(v),
                Err(e) => break 'try_2 Err(e),
            });
            s.facts.current = ClassWork::Unavailable;
            Ok(())
        };
        reset_work_to(&mut s.pager.work, &mut s.work, floor);
        if let Err(e) = changed {
            let _ = failed_change(s, boundary)?;
            return Err(e);
        }
        accept_statement(s, boundary)
    })();
    if auto_lock && (matches!(s.pager.phase, Phase::Poisoned) || !in_transaction(&s.pager)) {
        release_session_locks(s);
    }
    result
}

#[derive(Clone, Copy, Debug)]
pub struct IndexClearFrame {
    pub page: PageId,
    pub next_child: u32,
    pub count: u32,
}

pub fn claim_index_clear_page(
    w: &mut Workspace,
    claims: &mut Claims,
    max_pages: u64,
    page: PageId,
) -> Result<(), Error> {
    if claims.count >= max_pages {
        return Err(Error::Corrupt);
    }
    claim(w, claims, page)
}

/// Collect overflow chain starts `(first, overflow_bytes)` for one fetched
/// index node so callers can walk chains without holding its buffer ticket.
pub fn collect_index_node_chains(
    p: &Pager,
    t: Ticket,
    id: PageId,
    n: Node,
    chains: &mut Vec<(PageId, u64)>,
) -> Result<(), Error> {
    chains.clear();
    for slot in 0..n.count {
        let (_, data) = tr_cell_view(p, t, id, n, slot)?;
        if let Some(d) = data {
            let local = d.local as u64;
            match d.first {
                None => {
                    if local != d.total {
                        return Err(Error::Corrupt);
                    }
                }
                Some(first) => {
                    if local >= d.total {
                        return Err(Error::Corrupt);
                    }
                    chains.push((first, d.total - local));
                }
            }
        }
    }
    Ok(())
}

/// Strictly read-only depth-bounded walk of an index tree, claiming every
/// reachable node and overflow page in `p.work` to reject cycles, duplicate
/// edges, bounds errors, and excessive depth before any page is mutated.
pub fn validate_index_clear(
    p: &mut Pager,
    spec: &TreeSpec,
    claims: &mut Claims,
    max_pages: u64,
    ov_cap: u64,
) -> Result<(), Error> {
    let trunk = header(p).freelist_trunk;
    if trunk != 0 {
        {
            let page = sp_ref(p, trunk)?;
            claim_index_clear_page(&mut p.work, claims, max_pages, page)
        }?;
    }
    claim_index_clear_page(&mut p.work, claims, max_pages, spec.root)?;
    let mut frames: Vec<IndexClearFrame> = Vec::new();
    let mut chains: Vec<(PageId, u64)> = Vec::new();
    let mut pending: Option<PageId> = Some(spec.root);
    loop {
        if let Some(id) = pending {
            pending = None;
            if frames.len() as u64 >= MAX_BTREE_DEPTH {
                return Err(Error::Corrupt);
            }
            let t = fetch(p, id, VisibilityAt::Current, ReadHint::Seek)?;
            let n = tr_view_head(p, t, id, spec)?;
            if !matches!(n.kind, NodeKind::IndexLeaf | NodeKind::IndexBranch) {
                return Err(Error::Corrupt);
            }
            collect_index_node_chains(p, t, id, n, &mut chains)?;
            for &(first, bytes) in chains.iter() {
                let count = (bytes - 1) / ov_cap + 1;
                if count > max_pages {
                    return Err(Error::Corrupt);
                }
                let mut cur = sp_ref(p, first.raw)?;
                for step in 0..count {
                    claim_index_clear_page(&mut p.work, claims, max_pages, cur)?;
                    if let Some(nxt) = sp_chain_next(p, cur, step + 1 == count)? {
                        cur = nxt;
                    }
                }
            }
            if matches!(n.kind, NodeKind::IndexBranch) {
                frames.push(IndexClearFrame {
                    page: id,
                    next_child: 0,
                    count: n.count,
                });
            }
        } else {
            if frames.is_empty() {
                break;
            }
            let top = frames.len() as u64 - 1;
            let fr = frames[top as usize];
            if fr.next_child > fr.count {
                frames.truncate(top as usize);
                continue;
            }
            let t = fetch(p, fr.page, VisibilityAt::Current, ReadHint::Seek)?;
            let n = tr_view_head(p, t, fr.page, spec)?;
            let child = tr_child_view(p, t, fr.page, n, fr.next_child)?;
            let _ = sp_ref(p, child.raw)?;
            claim_index_clear_page(&mut p.work, claims, max_pages, child)?;
            frames[top as usize].next_child = fr.next_child + 1;
            pending = Some(child);
        }
    }
    Ok(())
}

/// Free validated overflow chains, reading each page's next link before
/// calling `free_page` (which may overwrite bytes 0..8 as a freelist trunk).
pub fn free_index_chains(
    p: &mut Pager,
    tree: TreeId,
    chains: &[(PageId, u64)],
    ov_cap: u64,
) -> Result<(), Error> {
    for &(first, bytes) in chains.iter() {
        let count = (bytes - 1) / ov_cap + 1;
        let mut cur = first;
        for step in 0..count {
            let nxt = sp_chain_next(p, cur, step + 1 == count)?;
            free_page(p, sp_detach(cur, PageUse::Overflow(tree)))?;
            if let Some(next_id) = nxt {
                cur = next_id;
            }
        }
    }
    Ok(())
}

/// Post-order re-walk of an index tree already proven acyclic and disjoint by
/// `validate_index_clear`, freeing every overflow page and non-root node with
/// at most `MAX_BTREE_DEPTH` stack frames, then resetting `spec.root`.
pub fn free_validated_index_tree(p: &mut Pager, spec: &TreeSpec, ov_cap: u64) -> Result<(), Error> {
    let result: Result<_, Error> = (|| {
        let mut frames: Vec<IndexClearFrame> = Vec::new();
        let mut chains: Vec<(PageId, u64)> = Vec::new();
        let mut pending: Option<PageId> = Some(spec.root);
        loop {
            if let Some(id) = pending {
                pending = None;
                if frames.len() as u64 >= MAX_BTREE_DEPTH {
                    return Err(Error::Corrupt);
                }
                let t = fetch(p, id, VisibilityAt::Current, ReadHint::Seek)?;
                let n = tr_view_head(p, t, id, spec)?;
                collect_index_node_chains(p, t, id, n, &mut chains)?;
                free_index_chains(p, spec.id, &chains, ov_cap)?;
                if matches!(n.kind, NodeKind::IndexBranch) {
                    frames.push(IndexClearFrame {
                        page: id,
                        next_child: 0,
                        count: n.count,
                    });
                } else if id != spec.root {
                    free_page(p, sp_detach(id, PageUse::Node(spec.id)))?;
                }
            } else {
                if frames.is_empty() {
                    break;
                }
                let top = frames.len() as u64 - 1;
                let fr = frames[top as usize];
                if fr.next_child > fr.count {
                    frames.truncate(top as usize);
                    if fr.page != spec.root {
                        free_page(p, sp_detach(fr.page, PageUse::Node(spec.id)))?;
                    }
                    continue;
                }
                let t = fetch(p, fr.page, VisibilityAt::Current, ReadHint::Seek)?;
                let n = tr_view_head(p, t, fr.page, spec)?;
                let child = tr_child_view(p, t, fr.page, n, fr.next_child)?;
                frames[top as usize].next_child = fr.next_child + 1;
                pending = Some(child);
            }
        }
        let u = usable(p);
        let mut empty = vec![0; u as usize];
        empty[0] = PAGE_LEAF_INDEX;
        if u != 65536 {
            store_u16_be(&mut empty, 5, u as u16);
        }
        overwrite_usable(p, spec.root, &empty)
    })();
    if result.is_err() {
        p.phase = Phase::Poisoned;
    }
    result
}

/// Clear an index-format B-tree at the page level with bounded memory.
/// Phase 1 validates every reachable node, child link, and overflow chain
/// read-only via `p.work`'s claim tracker (always released before returning
/// or starting phase 2); phase 2 re-walks in post-order to free all overflow
/// and non-root pages and overwrites `spec.root` as an empty `PAGE_LEAF_INDEX`.
pub fn clear_index_cells(p: &mut Pager, spec: &TreeSpec) -> Result<(), Error> {
    require_edit(p)?;
    if node_table_tree(spec.kind) || spec.root.raw < 2 {
        return Err(Error::Corrupt);
    }
    let _ = sp_ref(p, spec.root.raw)?;
    let trunk = header(p).freelist_trunk;
    if trunk != 0 && sp_ref(p, trunk)? == spec.root {
        return Err(Error::Corrupt);
    }
    let root_node = tr_node(p, spec, VisibilityAt::Current, spec.root)?;
    if matches!(root_node.kind, NodeKind::IndexLeaf) && root_node.count == 0 {
        return Ok(());
    }
    let pages = page_count(p);
    let max_pages = if pages > 1 { pages - 1 } else { 0 };
    let ov_cap = overflow_capacity(p.pool.geometry);
    let mut claims = Claims { count: 0 };
    let checked = validate_index_clear(p, spec, &mut claims, max_pages, ov_cap);
    if let Err(fe) = finish_claims(&mut p.work, &mut claims) {
        p.phase = Phase::Poisoned;
        if let Err(e) = checked {
            return Err(e);
        }
        return Err(fe);
    }
    if let Err(e) = checked {
        return Err(e);
    }
    free_validated_index_tree(p, spec, ov_cap)
}

pub fn pragma_control(
    s: &mut Session,
    op: &PragmaOp,
    labels: bool,
    out: &mut Output,
) -> Result<(), Error> {
    if matches!(
        op,
        PragmaOp::ForeignKeyCheck
            | PragmaOp::ForeignKeyCheckTable(_)
            | PragmaOp::ForeignKeyList(_)
            | PragmaOp::PageCount
            | PragmaOp::FreelistCount
            | PragmaOp::Synchronous
            | PragmaOp::SetSynchronous(_)
            | PragmaOp::JournalMode
            | PragmaOp::SetJournalMode(_)
    ) {
        s.rules.schema_used = true;
    }
    // A private volume has no journal or log to switch: like SQLite's
    // in-memory database, it reports and keeps memory mode.
    if matches!(op, PragmaOp::JournalMode | PragmaOp::SetJournalMode(_))
        && matches!(s.pager.lease.scope, LeaseScope::PrivateVolume)
    {
        return pragma_output(
            op,
            vec![OwnedVal::Text("memory".as_bytes().to_vec())],
            labels,
            out,
        );
    }
    match op {
        PragmaOp::ForeignKeys | PragmaOp::DeferForeignKeys => {
            let on = if matches!(op, PragmaOp::ForeignKeys) {
                s.rules.foreign_keys
            } else {
                s.rules.defer_all
            };
            pragma_output(op, vec![OwnedVal::Int(if on { 1 } else { 0 })], labels, out)
        }
        PragmaOp::RecursiveTriggers => pragma_output(
            op,
            vec![OwnedVal::Int(if s.rules.recursive { 1 } else { 0 })],
            labels,
            out,
        ),
        PragmaOp::SetRecursiveTriggers(on) => {
            if *on != s.rules.recursive {
                tick_semantics(s)?;
                cache_clear(&mut s.programs);
                s.rules.recursive = *on;
            };
            Ok(())
        }
        PragmaOp::SetForeignKeys(on) => {
            if !in_transaction(&s.pager) && *on != s.rules.foreign_keys {
                tick_semantics(s)?;
                cache_clear(&mut s.programs);
                s.rules.foreign_keys = *on;
            };
            Ok(())
        }
        PragmaOp::SetDeferForeignKeys(on) => {
            if !*on {
                clear_debt(&mut s.rules.log)?;
            }
            s.rules.defer_all = *on;
            Ok(())
        }
        PragmaOp::TrustedSchema => pragma_output(
            op,
            vec![OwnedVal::Int(if s.pager.trusted_schema { 1 } else { 0 })],
            labels,
            out,
        ),
        PragmaOp::SetTrustedSchema(on) => {
            tick_semantics(s)?;
            s.pager.trusted_schema = *on;
            Ok(())
        }
        PragmaOp::ForeignKeyCheck
        | PragmaOp::ForeignKeyCheckTable(_)
        | PragmaOp::ForeignKeyList(_) => foreign_report(s, op, labels, out),
        PragmaOp::CacheSize | PragmaOp::SetCacheSize(_) => {
            cache_pragma(&mut s.pager, op, labels, out)
        }
        PragmaOp::BusyTimeout => pragma_output(
            op,
            vec![OwnedVal::Int(s.pager.busy_timeout_ms)],
            labels,
            out,
        ),
        PragmaOp::SetBusyTimeout(ms) => {
            s.pager.busy_timeout_ms = clamp_busy_timeout(*ms);
            pragma_output(
                op,
                vec![OwnedVal::Int(s.pager.busy_timeout_ms)],
                labels,
                out,
            )
        }
        PragmaOp::BsqliteFastPaths => pragma_output(
            op,
            vec![OwnedVal::Int(if s.pager.fast_paths { 1 } else { 0 })],
            labels,
            out,
        ),
        PragmaOp::SetBsqliteFastPaths(on) => {
            if *on != s.pager.fast_paths {
                tick_semantics(s)?;
                cache_clear(&mut s.programs);
                s.pager.fast_paths = *on;
            }
            pragma_output(
                op,
                vec![OwnedVal::Int(if s.pager.fast_paths { 1 } else { 0 })],
                labels,
                out,
            )
        }
        PragmaOp::TableInfo(_)
        | PragmaOp::TableXInfo(_)
        | PragmaOp::IndexList(_)
        | PragmaOp::IndexInfo(_)
        | PragmaOp::IndexXInfo(_)
        | PragmaOp::DatabaseList
        | PragmaOp::IntegrityCheck => introspection_report(s, op, labels, out),
        PragmaOp::SetUserVersion(_) | PragmaOp::SetApplicationId(_) => {
            require_writer(s)?;
            let boundary = open_write_boundary(s)?;
            if let Err(e) = 'try_3: {
                let mut h = header(&s.pager);
                if let PragmaOp::SetUserVersion(v) = op {
                    h.user_version = *v;
                }
                if let PragmaOp::SetApplicationId(id) = op {
                    h.application_id = *id;
                }
                match edit_header(&mut s.pager, h) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }
                Ok(())
            } {
                let _ = cancel_statement(s, boundary).ok();
                return Err(e);
            }
            accept_statement(s, boundary)
        }
        PragmaOp::SetPageSize(size) => {
            if *size == page_size(&s.pager) {
                return Ok(());
            }
            // Only the virtual page of an empty database can change size here.
            if !is_virtual(&s.pager) || in_transaction(&s.pager) {
                return Err(Error::Unsupported);
            }
            {
                let reserved = header(&s.pager).reserved;
                virtual_geometry(&mut s.pager, *size, reserved)
            }?;
            let setting = s
                .pager
                .cache_size
                .unwrap_or_else(|| 0 - (data_budget(s.pager.lease.access) / 1024) as i64);
            resize_pool(&mut s.pager, cache_frames(setting, *size))
        }
        PragmaOp::SetJournalMode(target) => {
            if in_transaction(&s.pager) {
                return Err(Error::Transaction);
            }
            if journal_mode(header(&s.pager)) != *target {
                require_writer(s)?;
                let deadline = guard_deadline(&s.pager);
                if is_rollback_dynamic(&s.pager) && s.pager.files.main.is_some() {
                    ensure_rollback_write(s)?;
                }
                if matches!(s.pager.lease.access, Access::SharedWriter)
                    && matches!(*target, MainMode::Rollback)
                {
                    acquire_wal_write_lock_until(&mut s.pager, deadline)?;
                    let prepped = 'try_4: {
                        match ensure_fresh_session(s) {
                            Ok(v) => v,
                            Err(e) => break 'try_4 Err(e),
                        };
                        match fresh_catalog(s) {
                            Ok(v) => v,
                            Err(e) => break 'try_4 Err(e),
                        };
                        Ok(true)
                    };
                    if let Err(e) = prepped {
                        release_session_locks(s);
                        return Err(e);
                    }
                }
                let had_shm = s.pager.files.shm.is_some();
                let pageless = ss_pages(&s.pager) == 0;
                let switched = 'try_5: {
                    match change_mode_until(&mut s.pager, *target, &mut s.settings, deadline) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    Ok(true)
                };
                if matches!(s.pager.lease.guard, Guard::Live(_) | Guard::IdleLocked) {
                    s.pager.main_lock = MainLock::None;
                } else if matches!(s.pager.lease.guard, Guard::Private)
                    && s.pager.files.main.is_some()
                    && switched.is_ok()
                    && !matches!(*target, MainMode::Wal)
                {
                    s.pager.main_lock = MainLock::Exclusive;
                }
                if let Err(e) = switched {
                    if matches!(s.pager.lease.access, Access::SharedWriter) {
                        release_wal_write_lock(&mut s.pager);
                    }
                    let stranded_wal = matches!(*target, MainMode::Wal)
                        && matches!(s.pager.snap.base, Base::Wal(_))
                        && matches!(s.pager.lease.access, Access::Exclusive)
                        && s.pager.files.main.is_some()
                        && (matches!(s.pager.lease.guard, Guard::Private | Guard::Watch)
                            || (!s.settings.exclusive
                                && matches!(s.pager.lease.guard, Guard::IdleLocked)));
                    if matches!(s.pager.phase, Phase::Poisoned) || stranded_wal {
                        s.pager.phase = Phase::Poisoned;
                        s.pager.lock_exclusive_mode = false;
                        release_exclusive_guard(&mut s.pager);
                        if !had_shm && s.pager.files.shm.is_some() {
                            close_slot(&mut s.pager.files.shm);
                            s.pager.files.made_shm = false;
                            s.pager.files.shm_rw = false;
                        }
                    } else if !matches!(*target, MainMode::Wal)
                        && matches!(s.pager.lease.access, Access::Exclusive)
                        && matches!(s.pager.lease.guard, Guard::Private | Guard::Watch)
                        && s.pager.files.main.is_some()
                    {
                        s.pager.main_lock = MainLock::Exclusive;
                    }
                    return Err(e);
                }
                // An implicit flush level follows the mode; an explicit one stays.
                // A populated database takes Apple's WAL level at its next page access.
                if matches!(
                    s.settings.sync,
                    SyncPolicy::Default | SyncPolicy::WalPending | SyncPolicy::AppleWal
                ) {
                    let next = settings(*target).sync;
                    s.settings.sync = if matches!(next, SyncPolicy::AppleWal) && !pageless {
                        SyncPolicy::WalPending
                    } else {
                        next
                    };
                }
                // A refused exclusive lease leaves the shared mode, and says so.
                let engaged = engage_exclusive(s);
                if let Err(e) = engaged {
                    s.settings.exclusive = false;
                    return Err(e);
                }
            }
            {
                let h = header(&s.pager);
                let pages = ss_pages(&s.pager);
                local_pragma(
                    &PragmaOp::JournalMode,
                    h,
                    pages,
                    &mut s.settings,
                    labels,
                    out,
                )
            }
        }
        PragmaOp::WalCheckpoint(kind) => {
            if in_transaction(&s.pager) {
                return Err(Error::Transaction);
            }
            let mut log: i64 = -1;
            let mut installed: i64 = -1;
            if matches!(s.pager.snap.base, Base::Wal(_)) {
                require_writer(s)?;
                let done = checkpoint(&mut s.pager, *kind)?;
                log = done.log;
                installed = done.installed;
            }
            pragma_output(
                op,
                vec![
                    OwnedVal::Int(0),
                    OwnedVal::Int(log),
                    OwnedVal::Int(installed),
                ],
                labels,
                out,
            )
        }
        PragmaOp::SetSynchronous(_) => {
            if in_transaction(&s.pager) {
                return Err(Error::Transaction);
            }
            {
                let h = header(&s.pager);
                let pages = ss_pages(&s.pager);
                local_pragma(op, h, pages, &mut s.settings, labels, out)
            }
        }
        PragmaOp::SetLockingMode(exclusive) => {
            if in_transaction(&s.pager) {
                return Err(Error::Transaction);
            }
            let was = s.settings.exclusive;
            s.settings.exclusive = *exclusive;
            if *exclusive {
                // A refused lease leaves the mode as it was.
                let engaged = engage_exclusive(s);
                if let Err(e) = engaged {
                    s.settings.exclusive = was;
                    return Err(e);
                }
            } else if was {
                let released = release_exclusive(s);
                if let Err(e) = released {
                    if matches!(s.pager.lease.access, Access::Exclusive)
                        && matches!(s.pager.lease.guard, Guard::IdleLocked)
                    {
                        s.settings.exclusive = was;
                    }
                    return Err(e);
                }
            }
            {
                let h = header(&s.pager);
                let pages = ss_pages(&s.pager);
                local_pragma(
                    &PragmaOp::LockingMode,
                    h,
                    pages,
                    &mut s.settings,
                    labels,
                    out,
                )
            }
        }
        _ => {
            let h = header(&s.pager);
            let pages = ss_pages(&s.pager);
            local_pragma(op, h, pages, &mut s.settings, labels, out)
        }
    }
}

/// PRAGMA locking_mode=EXCLUSIVE on a shared WAL writer: take the exclusive
/// lease now (SQLite takes it at the next access) after refreshing under the
/// write lock, so later statements read and write with no per-statement index
/// locks and no other connection reads or writes. Other connections only record
/// the mode. A refused lease fails Busy and stays shared.
pub fn engage_exclusive(s: &mut Session) -> Result<(), Error> {
    if !s.settings.exclusive || in_transaction(&s.pager) {
        return Ok(());
    }
    if is_rollback_dynamic(&s.pager) && writer_access(s.pager.lease.access) {
        if s.pager.files.main.is_some() {
            let up = 'try_6: {
                match ensure_rollback_write(s) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                Ok(true)
            };
            if let Err(e) = up {
                s.pager.lock_exclusive_mode = false;
                release_session_locks(s);
                return Err(e);
            }
            if matches!(s.pager.lease.access, Access::SharedWriter) {
                // Transitioned to WAL while engaging exclusive: upgrade WAL too.
                let wup = 'try_7: {
                    match upgrade_shared_writer(&mut s.pager) {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    };
                    Ok(true)
                };
                if let Err(e) = wup {
                    s.pager.lock_exclusive_mode = false;
                    release_session_locks(s);
                    return Err(e);
                }
                s.pager.lock_exclusive_mode = true;
                return Ok(());
            }
        }
        s.pager.lock_exclusive_mode = true;
        return Ok(());
    }
    if !matches!(s.pager.lease.access, Access::SharedWriter) {
        return Ok(());
    }
    let deadline = guard_deadline(&s.pager);
    let owned = !s.pager.tx_write_lock;
    acquire_wal_write_lock_until(&mut s.pager, deadline)?;
    let up = 'try_8: {
        match ensure_fresh_session(s) {
            Ok(v) => v,
            Err(e) => break 'try_8 Err(e),
        };
        match upgrade_shared_writer(&mut s.pager) {
            Ok(v) => v,
            Err(e) => break 'try_8 Err(e),
        };
        Ok(true)
    };
    if let Err(e) = up {
        if owned {
            release_session_locks(s);
        }
        return Err(e);
    }
    s.pager.lock_exclusive_mode = true;
    Ok(())
}

/// PRAGMA locking_mode=NORMAL after EXCLUSIVE: release a retained rollback
/// lock, or hand the shared WAL lease back (rebuilding the index) on targets
/// that support a shared WAL index.
pub fn release_exclusive(s: &mut Session) -> Result<(), Error> {
    if is_rollback_dynamic(&s.pager) {
        s.pager.lock_exclusive_mode = false;
        release_rollback_main_lock(&mut s.pager, false);
        return Ok(());
    }
    if !shared_wal_supported()
        || !matches!(s.pager.lease.access, Access::Exclusive)
        || !matches!(s.pager.lease.guard, Guard::IdleLocked)
    {
        s.pager.lock_exclusive_mode = false;
        return Ok(());
    }
    if !matches!(s.pager.snap.base, Base::Wal(_)) || journal_mode(header(&s.pager)) != MainMode::Wal
    {
        s.pager.lock_exclusive_mode = false;
        return Ok(());
    }
    // A moved name refuses here, before the handback can poison.
    check_lease_names(&s.pager)?;
    let down = 'try_9: {
        match downgrade_wal_writer(&mut s.pager) {
            Ok(v) => v,
            Err(e) => break 'try_9 Err(e),
        };
        Ok(true)
    };
    if let Err(e) = down {
        s.pager.phase = Phase::Poisoned;
        s.pager.lock_exclusive_mode = false;
        release_exclusive_guard(&mut s.pager);
        return Err(e);
    }
    s.pager.lock_exclusive_mode = false;
    // The rebuilt index may hold frames this snapshot never saw: reload now.
    ensure_fresh_session(s)
}

/// The live header projection: an empty (virtual) database has no pages.
pub fn ss_pages(p: &Pager) -> u64 {
    if is_virtual(p) { 0 } else { page_count(p) }
}

// ---- schema changes -----------------------------------------------------------
/// A fresh empty root of the given node type, granted from the freelist or
/// the extent. Its incoming edge is the catalog row written next.
pub fn ss_new_root(p: &mut Pager, tree: TreeId, ty: u8) -> Result<PageId, Error> {
    let u = usable(p);
    let mut leaf = vec![0; 8];
    leaf[0] = ty;
    if u != 65536 {
        store_u16_le(&mut leaf, 5, (u as u16).swap_bytes());
    }
    let grant = allocate_page(p, PageUse::Root(tree))?;
    let id = detached_page(&grant);
    let wrote = 'try_10: {
        let permit = match permit_new(p, &grant) {
            Ok(v) => v,
            Err(e) => break 'try_10 Err(e),
        };
        let w = match writable(p, permit) {
            Ok(v) => v,
            Err(e) => break 'try_10 Err(e),
        };
        match patch_page(p, w, Patch::Replace(0, &leaf)) {
            Ok(v) => v,
            Err(e) => break 'try_10 Err(e),
        }
        Ok(())
    };
    match wrote {
        Ok(_) => attach_page(p, grant, PageId { raw: 1 }, 0)?,
        Err(e) => {
            abort_detached(p, grant);
            return Err(e);
        }
    }
    Ok(id)
}

pub fn ss_text(s: &str) -> OwnedVal {
    let mut v: Vec<u8> = Vec::new();
    v.extend_from_slice(s.as_bytes());
    OwnedVal::Text(v)
}

/// Append one sqlite_schema row after the current largest rowid and return its
/// rowid and buffered-record byte charge.
pub fn ss_schema_row(
    p: &mut Pager,
    cat: &Catalog,
    kind: &str,
    name: &str,
    table: &str,
    root: PageId,
    sql: &str,
    work: &mut StatementWork,
    tmp: &mut TreeWork,
) -> Result<SchemaRowPos, Error> {
    let spec = &cat.trees[0];
    let mut c = open_cursor(p, spec, VisibilityAt::Current, Direction::Desc);
    let last: i64 = match first(p, spec, &mut c)? {
        Some(pos) => place_rowid(p, spec, &c, pos)?,
        None => 0,
    };
    if last == i64::MAX {
        return Err(Error::ResourceLimit);
    }
    let rowid = last + 1;
    let text = if sql.is_empty() {
        OwnedVal::Null
    } else {
        ss_text(sql)
    };
    let vals: Vec<OwnedVal> = vec![
        ss_text(kind),
        ss_text(name),
        ss_text(table),
        OwnedVal::Int(root.raw as i64),
        text,
    ];
    put_record(&vals, rowid, &[], &mut work.val_buf.bytes)?;
    let bytes = work.val_buf.bytes.len() as u64 + 128;
    change_cell(
        p,
        spec,
        Change::Add(Key::Rowid(rowid), &work.val_buf.bytes),
        tmp,
    )?;
    Ok(SchemaRowPos { rowid, bytes })
}

/// Remove every sqlite_schema row naming one of names (by name, field 1).
pub fn ss_drop_rows(
    p: &mut Pager,
    cat: &Catalog,
    names: &[Str],
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    // Never unlink a trigger by the spelling of its own name: it may
    // legitimately collide with any table, index or view. The admitted
    // physical rowids include holes and do not change when trees split.
    if names.is_empty() {
        return Err(Error::Corrupt);
    }
    let spec = &cat.trees[0];
    let mut ids: Vec<i64> = Vec::new();
    let Some(objects) = &cat.objects else {
        return Err(Error::Corrupt);
    };
    let mut targets: Vec<ObjectRef> = Vec::new();
    for n in names.iter() {
        if let Some(t) = cat.schema.table_index(n) {
            targets.push(table_object(cat, TableId { raw: t as u32 })?);
        }
    }
    let mut c = open_cursor(p, spec, VisibilityAt::Current, Direction::Asc);
    let mut d = decode_new();
    let mut at = first(p, spec, &mut c)?;
    let mut i = 0u64;
    let mut named = 0u64;
    while let Some(pos) = at {
        let id = place_rowid(p, spec, &c, pos)?;
        if i >= objects.order.len() as u64 || objects.order[i as usize].id.rowid != id {
            return Err(Error::Corrupt);
        }
        let data = payload_at(p, spec, &c, pos)?;
        load_payload(p, VisibilityAt::Current, data, &mut d.bytes)?;
        rec_fill(&d.bytes, 2, &mut d.left)?;
        let v = rec_val(&d.bytes, &d.left, 1)?;
        if !is_text(v) {
            return Err(Error::Corrupt);
        }
        let buf = Buf {
            row: &d.bytes,
            lits: b"",
            agg: b"",
        };
        let raw = val_bytes(v, buf);
        let name = bytes_to_str(raw).unwrap_or_default();
        match objects.order[i as usize].slot {
            ObjectSlot::Table(_) | ObjectSlot::Index(_) | ObjectSlot::Virtual(_) => {
                for n in names.iter() {
                    if name_eq(&name, n) {
                        ids.push(id);
                        named += 1;
                        break;
                    }
                }
            }
            ObjectSlot::Trigger(j) => {
                let rule = &objects.triggers[j as usize];
                if !name_eq(&name, &rule.name) {
                    return Err(Error::Corrupt);
                }
                for &tg in targets.iter() {
                    if tg == rule.target {
                        ids.push(id);
                        break;
                    }
                }
            }
            ObjectSlot::View(_) => {}
        }
        i += 1;
        at = advance(p, spec, &mut c, &mut d)?;
    }
    if named != names.len() as u64 || i != objects.order.len() as u64 {
        return Err(Error::Corrupt);
    }
    for &id in ids.iter() {
        change_cell(p, spec, Change::Remove(Key::Rowid(id)), tmp)?;
    }
    Ok(())
}

/// Detach one tree: remove rowid-table cells through the editor, or clear an
/// index-format tree at the page level (freeing every non-root node and
/// overflow chain), then return the root page.
pub fn ss_drop_tree(p: &mut Pager, spec: &TreeSpec, tmp: &mut TreeWork) -> Result<(), Error> {
    if matches!(spec.kind, TreeKind::Rowids(_)) {
        loop {
            let mut c = open_cursor(p, spec, VisibilityAt::Current, Direction::Asc);
            let Some(pos) = first(p, spec, &mut c)? else {
                break;
            };
            let id = place_rowid(p, spec, &c, pos)?;
            change_cell(p, spec, Change::Remove(Key::Rowid(id)), tmp)?;
        }
    } else {
        clear_index_cells(p, spec)?;
    }
    if spec.root.raw < 2 {
        return Err(Error::Corrupt);
    }
    free_page(p, sp_detach(spec.root, PageUse::Root(spec.id)))
}

/// Every column value of one stored primary record, indexed by column.
pub fn ss_row_values(
    spec: &TreeSpec,
    t: &Table,
    defaults: &[OwnedVal],
    payload: &[u8],
    rowid: i64,
    rec: &mut Rec,
    out: &mut Vec<OwnedVal>,
) -> Result<(), Error> {
    out.clear();
    for i in 0..t.cols.len() as u64 {
        out.push(defaults[i as usize].clone());
    }
    rec_fill(payload, spec.slots.len() as u64, rec)?;
    let buf = Buf {
        row: payload,
        lits: b"",
        agg: b"",
    };
    for i in 0..spec.slots.len() as u64 {
        match spec.slots[i as usize] {
            Field::Column(c) => {
                if c.raw as u64 >= out.len() as u64 {
                    return Err(Error::Corrupt);
                }
                if i < rec.types.len() as u64 {
                    out[c.raw as usize] = owned_of(rec_val(payload, rec, i)?, buf);
                } else if dflt_short_unsupported(&t.cols[c.raw as usize].dflt) {
                    return Err(Error::Unsupported);
                }
            }
            Field::NullAlias => {
                if let Some(a) = t.rowid_alias {
                    out[a as usize] = OwnedVal::Int(rowid);
                }
            }
            Field::Rowid => return Err(Error::Corrupt),
        }
    }
    Ok(())
}

/// The declared literal default of every column, as stored values.
pub fn ss_defaults_at(t: &Table, now_ns: i64) -> Result<Vec<OwnedVal>, Error> {
    let mut q = empty_query();
    bind_defaults_at(&mut q, writable_ref(t), now_ns)?;
    let mut out: Vec<OwnedVal> = Vec::new();
    let buf = Buf {
        row: b"",
        lits: &q.lits,
        agg: b"",
    };
    for i in 0..t.cols.len() as u64 {
        out.push(owned_of(col_default(&q, i as u32), buf));
    }
    Ok(out)
}

/// CREATE INDEX / REINDEX: build an index root bottom-up from the primary
/// table. With `fast_paths` enabled, eligible secondary indexes on rowid
/// tables sort in memory within `BK_INT_KEY_MEM` (single-column BINARY
/// integer keys via `scan_int_keys`, other local-column indexes via
/// `collect_index_keys`); otherwise rows stream through the spilling sorter.
pub fn ss_build_index(
    p: &mut Pager,
    cat: &Catalog,
    ti: u64,
    tree: TreeId,
    work: &mut StatementWork,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    if p.fast_paths {
        match scan_int_keys(p, cat, ti, tree, BK_INT_KEY_MEM)? {
            IntKeyScan::Ready(keys) => {
                build_sorted_int_keys(p, &cat.trees[tree.raw as usize], &keys)?;
                return Ok(());
            }
            IntKeyScan::TryGeneral => {
                if let Some(keys) = collect_index_keys(p, cat, ti, tree, BK_INT_KEY_MEM)? {
                    build_sorted_index_keys(p, &cat.trees[tree.raw as usize], &keys)?;
                    return Ok(());
                }
            }
            IntKeyScan::Spill => {}
        }
    }
    let t = &cat.schema.tables[ti as usize];
    let primary = &cat.trees[cat.tables[ti as usize].primary.raw as usize];
    let spec = &cat.trees[tree.raw as usize];
    let defaults = ss_defaults_at(t, p.sql.now_ns)?;
    let mut row = WriteRow {
        id: 0,
        vals: Vec::new(),
    };
    let mut rows = sort_new(StreamKind::BuildKeys);
    let mut c = open_cursor(p, primary, VisibilityAt::Current, Direction::Asc);
    let mut d = decode_new();
    let mut seq: u64 = 0;
    let mut gbuf = Bytes::new();
    let mut pbuf = Bytes::new();
    let mut at = first(p, primary, &mut c)?;
    while let Some(pos) = at {
        let rowid = if matches!(primary.kind, TreeKind::Rowids(_)) {
            place_rowid(p, primary, &c, pos)?
        } else {
            0
        };
        let data = payload_at(p, primary, &c, pos)?;
        load_payload(p, VisibilityAt::Current, data, &mut d.bytes)?;
        row.id = rowid;
        ss_row_values(
            primary,
            t,
            &defaults,
            &d.bytes,
            rowid,
            &mut d.left,
            &mut row.vals,
        )?;
        compute_virtual_row(t, &mut row, &mut gbuf, live_sql(p))?;
        if partial_match(spec, t, &row, &mut pbuf)? {
            put_record(&row.vals, rowid, &spec.slots, &mut work.key_buf.bytes)?;
            sort_add(
                &mut p.work,
                &mut rows,
                cat,
                tree,
                ChangeKind::Add,
                seq,
                &work.key_buf.bytes,
            )?;
            seq += 1;
        }
        at = advance(p, primary, &mut c, &mut d)?;
    }
    sort_seal(&mut p.work, &mut rows, cat)?;
    build_sorted(p, spec, &mut rows, tmp)
}

/// An empty stock database can carry schema format 0 and no text encoding
/// (an empty VACUUM writes them). Like stock's first CREATE TABLE
/// (build.c sqlite3StartTable), set format 4 and UTF-8 in the same transaction.
pub fn ss_format_schema(p: &mut Pager) -> Result<(), Error> {
    let mut h = header(p);
    if h.schema_format != 0 {
        return Ok(());
    }
    h.schema_format = 4;
    h.text_encoding = SQLITE_TEXT_UTF8;
    edit_header(p, h)
}

pub fn ss_bump_cookie(p: &mut Pager) -> Result<(), Error> {
    let mut h = header(p);
    h.schema_cookie = h.schema_cookie.wrapping_add(1);
    edit_header(p, h)
}

pub fn ss_index_of(cat: &Catalog, name: &str) -> Option<u64> {
    for i in 0..cat.schema.indexes.len() as u64 {
        if name_eq(&cat.schema.indexes[i as usize].name, name) {
            return Some(i);
        }
    }
    None
}

pub fn ss_index_tree(cat: &Catalog, ii: u64) -> Result<TreeId, Error> {
    for spec in cat.trees.iter() {
        if let TreeKind::Secondary(ix) = spec.kind
            && ix.raw as u64 == ii
        {
            return Ok(spec.id);
        }
    }
    Err(Error::Corrupt)
}

/// A CREATE's name: a reserved sqlite_ name fails first; an existing object
/// of the same kind is an IF NOT EXISTS no-op (Ok, the caller returns
/// false); any other existing name fails.
pub fn ss_create_target(
    name: &str,
    same_kind: Option<u64>,
    other_kind: Option<u64>,
    optional: bool,
) -> Result<(), Error> {
    // Reserved before existence, as stock: compare raw bytes, since a UTF-8
    // name need not have a character boundary at byte 7.
    if ss_prefix_ci(&name.as_bytes().to_vec(), "sqlite_") {
        return Err(Error::Unsupported);
    }
    if same_kind.is_some() {
        if optional {
            return Ok(());
        }
        return Err(Error::Constraint);
    }
    if other_kind.is_some() {
        return Err(Error::Constraint);
    };
    Ok(())
}

/// Every CHECK must compile and bind against its table as a plain scalar
/// expression.
pub fn ss_check_exprs(t: &Table, checks: &[Str], retained: &mut u64) -> Result<Vec<Query>, Error> {
    let mut bound: Vec<Query> = Vec::new();
    for text in checks.iter() {
        let mut q = parse_schema_expr(text)?;
        if !is_plain_schema_query(&q) {
            return Err(Error::Sql(0));
        }
        bind_stored_expr(&mut q, t)?;
        charge(
            retained,
            1024 + ss_query_bytes(&q) + 128 * q.exprs.len() as u64,
        )?;
        bound.push(q);
    }
    Ok(bound)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DefaultExprMode {
    Strict,
    DeferUnsupported,
}

#[derive(Clone, Debug)]
pub enum CompiledDefault {
    Ready(Box<Query>),
    Unsupported,
}

#[derive(Clone, Debug)]
pub struct DefaultExpr {
    pub col: u32,
    pub state: CompiledDefault,
}

pub fn ss_charge_default_expr(q: &Query, retained: &mut u64) -> Result<(), Error> {
    charge(
        retained,
        1024 + ss_query_bytes(q) + 128 * q.exprs.len() as u64,
    )
}

/// Compile every `DEFAULT (expr)` column of `t`. Under `.Strict` (new
/// `CREATE TABLE` and `ALTER TABLE ADD COLUMN`), invalid or unsupported
/// expressions fail at DDL time; under `.DeferUnsupported` (opening an
/// existing SQLite file), unevaluable defaults (unknown UDFs/builtins of any
/// arity, bare aggregates, unsupported operators) are recorded per-column so
/// unrelated tables and explicit-value inserts remain writable and only writes
/// needing that default fail `Unsupported`.
pub fn ss_default_exprs(
    t: &Table,
    mode: DefaultExprMode,
    retained: &mut u64,
) -> Result<Vec<DefaultExpr>, Error> {
    let mut bound: Vec<DefaultExpr> = Vec::new();
    for i in 0..t.cols.len() as u64 {
        let Dflt::Expr(text) = &t.cols[i as usize].dflt else {
            continue;
        };
        match bind_default_expr(text) {
            Ok(mut q) => {
                // Subquery-only metadata is unused by scalar default evaluation.
                q.dup_coll_exprs = Vec::new();
                ss_charge_default_expr(&q, retained)?;
                bound.push(DefaultExpr {
                    col: i as u32,
                    state: CompiledDefault::Ready(Box::new(q)),
                });
            }
            Err(e) => {
                if mode == DefaultExprMode::Strict
                    || matches!(e, Error::ResourceLimit | Error::Corrupt)
                {
                    return Err(e);
                }
                validate_stored_default_expr(text)?;
                charge(retained, 64)?;
                bound.push(DefaultExpr {
                    col: i as u32,
                    state: CompiledDefault::Unsupported,
                });
            }
        }
    }
    Ok(bound)
}

pub fn default_expr_index(defaults: &[DefaultExpr], ci: u32) -> Option<u64> {
    let mut lo: u64 = 0;
    let mut hi = defaults.len() as u64;
    while lo < hi {
        let mid: u64 = lo + (hi - lo) / 2;
        let col = defaults[mid as usize].col;
        if col == ci {
            return Some(mid);
        }
        if col < ci {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    None
}

pub fn charge_buffered(data: &mut u64, value: &OwnedVal) -> Result<(), Error> {
    charge_limit(data, binding_bytes(value), MAX_BUFFERED_RECORD)
}

/// Evaluate the default value for column `col` of `t` for one newly-inserted
/// or default-assigned row, reusing pre-materialized `defaults` for literals
/// and evaluating `DEFAULT (expr)` once per row with the statement's `SqlState`,
/// charging `data` incrementally against `MAX_BUFFERED_RECORD`.
pub fn eval_col_default(
    t: &Table,
    rules: &Rules,
    defaults: &[OwnedVal],
    col: u64,
    sql: SqlState,
    tmp: &mut Bytes,
    data: &mut u64,
) -> Result<OwnedVal, Error> {
    let c = &t.cols[col as usize];
    let out = if matches!(c.dflt, Dflt::Expr(_)) {
        let Some(di) = default_expr_index(&rules.defaults, col as u32) else {
            return Err(Error::Unsupported);
        };
        let CompiledDefault::Ready(qb) = &rules.defaults[di as usize].state else {
            return Err(Error::Unsupported);
        };
        let q = &**qb;
        let empty = TableRef {
            cols: &[],
            root: 0,
            rowid_alias: None,
            without_rowid: false,
            generated: None,
        };
        let row = RowView {
            table: empty,
            payload: b"",
            types: &[],
            offsets: &[],
            rowid: 0,
            values: &[],
            aggs: &[],
            sql,
            wins: None,
            missing: false,
        };
        tmp.clear();
        let v = eval_expr(q, &row, q.cols[0].expr, tmp)?;
        let owned = owned_of(v, row.buf(q, tmp));
        if let OwnedVal::Real(f) = &owned
            && (*f).is_nan()
        {
            OwnedVal::Null
        } else {
            coerce(owned, c.affinity)
        }
    } else if matches!(c.dflt, Dflt::Unsupported) {
        return Err(Error::Unsupported);
    } else {
        defaults[col as usize].clone()
    };
    charge_buffered(data, &out)?;
    Ok(out)
}

/// DDL is fully decoded at prepare. A drop refers to resolved tree IDs
/// and names, never a later lookup by unqualified text before a write.
#[derive(Debug)]
pub enum SchemaEdit {
    NoChange,
    CreateTable {
        def: WriteDef,
        untrusted_check: bool,
    },
    CreateIndex(DbIndex),
    CreateFts(FtsTable),
    Delta(SchemaDelta),
    Drop(Vec<Str>, Vec<TreeId>),
}
