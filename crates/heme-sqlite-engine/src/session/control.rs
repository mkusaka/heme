use crate::*;

/// The last [-]NUMBER of the current text, the operand hole's value.
pub fn ss_operand_value(sql: &str) -> Result<i64, Error> {
    let toks = tokenize(sql.as_bytes())?;
    ss_last_integer(sql.as_bytes(), &toks)
}

pub fn ss_last_integer(b: &[u8], toks: &[Token]) -> Result<i64, Error> {
    let n = toks.len() as u64;
    if n < 2 || toks[(n - 1) as usize].kind != TK_NUM {
        return Err(Error::Usage);
    }
    let negative = tok_punct(b, toks[(n - 2) as usize], b'-');
    // -9223372036854775808 is an integer although its magnitude is not.
    if negative && let Some(min) = neg_int_min(b, toks[(n - 1) as usize]) {
        return Ok(min);
    }
    let Some(v) = literal_number(b, toks[(n - 1) as usize]) else {
        return Err(Error::Usage);
    };
    let Val::Int(x) = v else {
        return Err(Error::Usage);
    };
    if !negative {
        return Ok(x);
    }
    if x == i64::MIN {
        return Err(Error::Usage);
    }
    Ok(0 - x)
}

/// Fill one execution's slot vector. The program itself never holds a
/// value of this call: parameters for a SELECT, the operand for DML.
pub fn bind_slots(
    prog: &Program,
    sql: &str,
    params: &[OwnedVal],
    e: &mut ExecScratch,
) -> Result<(), Error> {
    if params.len() as u64 != prog.parameter_count as u64 {
        return Err(Error::Usage);
    }
    e.values.clear();
    if matches!(prog.body, ProgramBody::Select(_)) {
        for v in params.iter() {
            e.values.push(v.clone());
        }
        for &h in prog.holes.iter() {
            if !matches!(h.kind, HoleKind::Parameter) || h.param.raw as u64 >= params.len() as u64 {
                return Err(Error::Corrupt);
            }
            if !matches!(params[h.param.raw as usize], OwnedVal::Int(_)) {
                return Err(Error::Usage);
            }
        }
        return Ok(());
    }
    for &h in prog.holes.iter() {
        match h.kind {
            HoleKind::Int => e.values.push(OwnedVal::Int(ss_operand_value(sql)?)),
            _ => return Err(Error::Corrupt),
        }
    }
    Ok(())
}

/// A private copy of q with every hole replaced by this execution's value.
pub fn bound_query(q: &Query, holes: &[Hole], values: &[OwnedVal]) -> Result<Query, Error> {
    let mut out = q.clone();
    for &h in holes.iter() {
        let i = h.param.raw as u64;
        if i >= values.len() as u64 || h.expr.raw as u64 >= out.exprs.len() as u64 {
            return Err(Error::Corrupt);
        }
        let OwnedVal::Int(x) = &values[i as usize] else {
            return Err(Error::Usage);
        };
        match out.exprs[h.expr.raw as usize].kind {
            ExprKind::CmpCol(c) => {
                let mut next = c;
                next.lit = Val::Int(*x);
                out.exprs[h.expr.raw as usize].kind = ExprKind::CmpCol(next);
            }
            ExprKind::Lit(_) => {
                out.exprs[h.expr.raw as usize].kind = ExprKind::Lit(Val::Int(*x));
            }
            _ => return Err(Error::Corrupt),
        }
    }
    Ok(out)
}

/// Run a SELECT program: bind a private copy of its syntax, never the
/// cached arena, through the one read interpreter.
pub fn read_program(
    p: &mut Pager,
    cat: &Catalog,
    prog: &Program,
    e: &mut ExecScratch,
    run: Run<'_>,
    rel: &mut Relation,
    out: &mut Output,
) -> Result<Outcome, Error> {
    let ProgramBody::Select(src) = &prog.body else {
        return Err(Error::Usage);
    };
    if prog.epoch != cat.epoch {
        return Err(Error::Corrupt);
    }
    let mut q = bound_query(src, &prog.holes, &e.values)?;
    let mut env = Scope {
        tables: Vec::new(),
        retained: 0,
        statements: 0,
        params: &e.values,
        hash_key: e.hash_key,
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
    run_query(p, &mut q, &cat.schema, &mut env, run, rel, out)
}

// ---- sessions -----------------------------------------------------------------
/// Precondition: `cat.schema` was loaded or constructed with the same `hash_key`.
pub fn session_of_with_key(
    mut p: Pager,
    cat: Catalog,
    facts: Evidence,
    hash_key: SipKey,
) -> Session {
    let cfg = settings(journal_mode(header(&p)));
    let mut exec = exec_scratch();
    exec.hash_key = hash_key;
    p.hash_key = hash_key;
    let rules = rule_state_with_key(hash_key);
    Session {
        rules,
        hash_key,
        pager: p,
        catalog: Some(Arc::new(cat)),
        settings: cfg,
        programs: programs_new(),
        facts,
        tree: tree_work(),
        exec,
        work: statement_work(),
        insert: insert_scratch(),
        semantics: Epoch { raw: 1 },
        expire: Epoch { raw: 1 },
        reading: Vec::new(),
        frame: Vec::new(),
        frame_owner: 0,
        active_readers: 0,
        active_writer: 0,
        draining: Vec::new(),
        boundary: ErrorBoundary::Statement,
        layout: Epoch { raw: 1 },
        trusted: false,
    }
}

pub fn session_of(p: Pager, cat: Catalog, facts: Evidence) -> Session {
    session_of_with_key(p, cat, facts, default_hash_key())
}

/// A read session seeded with `hash_key`: the wider read schema, no claim walk and no scratch.
pub fn read_session_with_key(mut p: Pager, hash_key: SipKey) -> Result<Session, Error> {
    let cat = match read_catalog_with_key(&mut p, VisibilityAt::Current, hash_key) {
        Ok(v) => v,
        Err(e) => {
            Pager::close(p);
            return Err(e);
        }
    };
    // Between statements a WAL reader holds only its shared DMS/main lock;
    // a rollback reader releases its shared main lock when idle.
    enable_rollback_dynamic(&mut p);
    release_tx_locks(&mut p);
    Ok(session_of_with_key(p, cat, empty_evidence(), hash_key))
}

/// A read session: the wider read schema, no claim walk and no scratch.
pub fn read_session(p: Pager) -> Result<Session, Error> {
    read_session_with_key(p, default_hash_key())
}

#[inline]
pub fn empty_evidence_for(trusted: bool) -> Evidence {
    let mut facts = empty_evidence();
    facts.trusted = trusted;
    facts
}

pub fn write_session_in(
    path: &str,
    scratch: &str,
    trusted: bool,
    hash_key: SipKey,
) -> Result<Session, Error> {
    let is_wal = main_is_wal(path);
    if shared_wal_supported() && is_wal {
        return writer_session_in(
            acquire(path, Access::SharedWriter, scratch)?,
            trusted,
            hash_key,
        );
    }
    writer_session_in(
        acquire_in(
            path,
            Access::Exclusive,
            scratch,
            !is_wal && rollback_dynamic_supported(),
        )?,
        trusted,
        hash_key,
    )
}

/// Same as `write_session`, seeding the session with `hash_key`.
pub fn write_session_with_key(
    path: &str,
    scratch: &str,
    hash_key: SipKey,
) -> Result<Session, Error> {
    write_session_in(path, scratch, false, hash_key)
}

/// A writer proves the snapshot before its first statement. An existing WAL
/// database shares the main lock only on targets with a shared WAL index;
/// on those targets a rollback database opens under a shared main lock and
/// acquires/upgrades locks per statement or transaction (unless EXCLUSIVE).
/// Other writers hold the exclusive main lock until close.
pub fn write_session(path: &str, scratch: &str) -> Result<Session, Error> {
    write_session_with_key(path, scratch, default_hash_key())
}

/// Same as `write_session_trusted`, seeding the session with `hash_key`.
pub fn write_session_trusted_with_key(
    path: &str,
    scratch: &str,
    hash_key: SipKey,
) -> Result<Session, Error> {
    if until_nul(scratch.as_bytes()).len() != scratch.len() {
        return Err(Error::Usage);
    }
    write_session_in(path, scratch, true, hash_key)
}

/// Acquire a writer session without a full-database B-tree/freelist admission walk.
/// Still validates paths, scratch, lease, header/format versions, and the writer catalog.
/// Package-internal helper (with `admit_writer_trusted`), left bare for sibling files and tests.
pub fn write_session_trusted(path: &str, scratch: &str) -> Result<Session, Error> {
    write_session_trusted_with_key(path, scratch, default_hash_key())
}

#[derive(Clone, Copy, Debug)]
pub enum WriterAdmit {
    Full,
    Trusted,
}

/// Admit a non-empty, non-virtual writer snapshot and return its catalog,
/// reusing the catalog already built by full admission instead of reloading.
pub fn admit_writer_catalog(
    p: &mut Pager,
    facts: &mut Evidence,
    mode: WriterAdmit,
    hash_key: SipKey,
) -> Result<Catalog, Error> {
    if page_count(p) != 0 && !is_virtual(p) {
        match mode {
            WriterAdmit::Full => return admit_writer_with_key(p, facts, hash_key),
            WriterAdmit::Trusted => admit_writer_trusted(p, facts)?,
        }
    }
    ss_writer_catalog_with_key(p, hash_key)
}

/// Prove (or trusted-admit) an acquired writer's snapshot and load its writer catalog.
pub fn writer_session_in(mut p: Pager, trusted: bool, hash_key: SipKey) -> Result<Session, Error> {
    let mut facts = empty_evidence();
    let mode = if trusted {
        WriterAdmit::Trusted
    } else {
        WriterAdmit::Full
    };
    let cat = match admit_writer_catalog(&mut p, &mut facts, mode, hash_key) {
        Ok(v) => v,
        Err(e) => {
            Pager::close(p);
            return Err(e);
        }
    };
    enable_rollback_dynamic(&mut p);
    release_tx_locks(&mut p);
    let mut s = session_of_with_key(p, cat, facts, hash_key);
    if trusted {
        s.trusted = true;
        s.facts.trusted = true;
    }
    Ok(s)
}

/// Prove an acquired writer's snapshot, load its writer catalog, and seed it with `hash_key`.
pub fn writer_session_with_key(p: Pager, hash_key: SipKey) -> Result<Session, Error> {
    writer_session_in(p, false, hash_key)
}

/// Prove an acquired writer's snapshot and load its writer catalog.
pub fn writer_session(p: Pager) -> Result<Session, Error> {
    writer_session_with_key(p, default_hash_key())
}

/// The writer projection of the current schema pages, rules included, seeded with `hash_key`.
pub fn ss_writer_catalog_with_key(p: &mut Pager, hash_key: SipKey) -> Result<Catalog, Error> {
    let mut rows: Vec<Vec<OwnedVal>> = Vec::new();
    let mut ids: Vec<i64> = Vec::new();
    let schema_bytes = if page_count(p) != 0 {
        collect_physical(p, 1, true, &mut ids, &mut rows)?
    } else {
        0
    };
    p.observed.catalogs += 1;
    let mut cat = physical_catalog_with_key(p, &rows, &ids, hash_key)?;
    set_catalog_schema_bytes(&mut cat, schema_bytes)?;
    Ok(cat)
}

#[inline]
pub fn catalog_current(s: &Session) -> bool {
    match &s.catalog {
        Some(c) => c.epoch == s.pager.schema_epoch,
        None => false,
    }
}

/// The catalog matches the live schema epoch, reloading it if a change,
/// publication or rollback has moved the epoch since it was read.
pub fn fresh_catalog(s: &mut Session) -> Result<(), Error> {
    if catalog_current(s) {
        return Ok(());
    }
    let cat = if writer_access(s.pager.lease.access) {
        {
            let hash_key = s.hash_key;
            ss_writer_catalog_with_key(&mut s.pager, hash_key)
        }?
    } else {
        {
            let hash_key = s.hash_key;
            read_catalog_with_key(&mut s.pager, VisibilityAt::Current, hash_key)
        }?
    };
    s.catalog = Some(Arc::new(cat));
    Ok(())
}

pub fn refresh_session_state(s: &mut Session, access: Access, changed: bool) -> Result<(), Error> {
    let is_writer = writer_access(access);
    let need_admit = matches!(s.pager.proof, Proof::Needed)
        && (matches!(access, Access::SharedWriter)
            || (is_writer && !is_virtual(&s.pager) && page_count(&s.pager) != 0));
    if !changed && !need_admit {
        return Ok(());
    }
    if is_writer
        && (matches!(access, Access::SharedWriter) || matches!(s.pager.proof, Proof::Needed))
    {
        s.facts = empty_evidence_for(s.trusted);
    }
    let _ = tick(&mut s.layout)?;
    let _ = tick(&mut s.semantics)?;
    s.rules.cache = trigger_cache_with_key(s.hash_key);
    cache_clear(&mut s.programs);
    if is_writer {
        let cat =
            if matches!(access, Access::SharedWriter) || matches!(s.pager.proof, Proof::Needed) {
                let mut facts = empty_evidence();
                let mode = if s.trusted {
                    WriterAdmit::Trusted
                } else {
                    WriterAdmit::Full
                };
                let admitted = {
                    let hash_key = s.hash_key;
                    admit_writer_catalog(&mut s.pager, &mut facts, mode, hash_key)
                }?;
                facts.trusted = s.trusted;
                s.facts = facts;
                admitted
            } else {
                {
                    let hash_key = s.hash_key;
                    ss_writer_catalog_with_key(&mut s.pager, hash_key)
                }?
            };
        s.catalog = Some(Arc::new(cat));
        Ok(())
    } else {
        s.facts = empty_evidence();
        let hash_key = s.hash_key;
        s.catalog = Some(Arc::new(read_catalog_with_key(
            &mut s.pager,
            VisibilityAt::Current,
            hash_key,
        )?));
        Ok(())
    }
}

/// Reload an idle reader or shared writer after another connection publishes.
/// Acquires a statement read mark; the statement boundary releases it.
pub fn ensure_fresh_session(s: &mut Session) -> Result<(), Error> {
    let none = no_shm_maps();
    let mut none_scope = Scoped::new(none, drop_shm_maps);
    let none = &mut *none_scope;
    ensure_fresh_session_in(s, none)
}

/// `ensure_fresh_session`, sampling the index through `maps` when it is a live
/// view of it. A read under the live pin looks up no names (see check_lease);
/// a held write lock already proved them when it was taken.
#[inline]
pub fn session_has_active(s: &Session) -> bool {
    s.active_readers != 0 || s.active_writer != 0
}

#[inline]
pub fn has_matching_read_pin(p: &Pager) -> bool {
    if p.read_lock_held
        && let Guard::Live(pin) = p.lease.guard
        && let Some(tok) = p.wal_token
        && pin.published == tok
    {
        true
    } else {
        false
    }
}

/// Ensure a live WAL read-mark is held on the session's current snapshot before
/// releasing `tx_write_lock` (or returning under `session_has_active`). Fails
/// closed by poisoning the pager and dropping all locks if pinning fails or
/// lands on a different published token.
pub fn pin_before_release_write(s: &mut Session) -> bool {
    let access = s.pager.lease.access;
    if !(matches!(access, Access::Reader) || matches!(access, Access::SharedWriter)) {
        return true;
    }
    if !matches!(s.pager.lease.guard, Guard::Live(_)) {
        return true;
    }
    if has_matching_read_pin(&s.pager) {
        return true;
    }
    let ok = match s.pager.wal_token {
        Some(tok) => match {
            let deadline = guard_deadline(&s.pager);
            repin_live_until(&mut s.pager, deadline)
        } {
            Ok(_) => matches!(s.pager.lease.guard, Guard::Live(pin) if pin.published == tok),
            Err(_) => false,
        },
        None => false,
    };
    if !ok {
        s.pager.phase = Phase::Poisoned;
        release_tx_locks(&mut s.pager);
    }
    ok
}

/// Release transaction locks while keeping the WAL read-mark pinned whenever
/// at least one concurrent statement remains active on an unpoisoned session.
pub fn release_session_locks(s: &mut Session) {
    if matches!(s.pager.phase, Phase::Poisoned) || !session_has_active(s) {
        release_tx_locks(&mut s.pager);
        return;
    }
    s.pager.tx_snap = None;
    if s.active_readers != 0 && !pin_before_release_write(s) {
        return;
    }
    release_wal_write_lock(&mut s.pager);
    if s.active_readers != 0
        && s.active_writer == 0
        && !in_transaction(&s.pager)
        && is_rollback_dynamic(&s.pager)
        && matches!(s.pager.main_lock, MainLock::Exclusive)
        && !s.pager.lock_exclusive_mode
    {
        downgrade_rollback_to_shared(&mut s.pager);
    }
}

/// Run `abort(mut s.pager)` without dropping a pinned WAL read-mark that active
/// sibling readers still rely on. When `read_lock_held` is currently false
/// (for example under `BEGIN IMMEDIATE` or an autocommit `RETURNING` writer),
/// pin before `abort` releases `tx_write_lock` so no unpinned window opens.
pub fn abort_pager_keep_read(s: &mut Session) -> Result<(), Error> {
    if s.active_readers != 0
        && !matches!(s.pager.phase, Phase::Poisoned)
        && !pin_before_release_write(s)
    {
        return Err(Error::Io);
    }
    let keep_main = s.active_readers != 0
        && is_rollback_dynamic(&s.pager)
        && !matches!(s.pager.main_lock, MainLock::None)
        && !matches!(s.pager.phase, Phase::Poisoned);
    let saved_main = s.pager.main_lock;
    let saved_read = s.pager.read_lock_held;
    let keep_read = !keep_main
        && s.active_readers != 0
        && s.pager.read_lock_held
        && !matches!(s.pager.phase, Phase::Poisoned);
    if keep_main {
        s.pager.main_lock = MainLock::None;
        s.pager.read_lock_held = false;
    } else if keep_read {
        s.pager.read_lock_held = false;
    }
    let result: Result<_, Error> = (|| abort(&mut s.pager))();
    if keep_main {
        s.pager.main_lock = saved_main;
        s.pager.read_lock_held = saved_read;
        if matches!(s.pager.phase, Phase::Poisoned) {
            release_tx_locks(&mut s.pager);
        } else if matches!(saved_main, MainLock::Exclusive)
            && s.active_writer == 0
            && !s.pager.lock_exclusive_mode
            && !in_transaction(&s.pager)
        {
            downgrade_rollback_to_shared(&mut s.pager);
        }
    } else if keep_read {
        s.pager.read_lock_held = true;
        if matches!(s.pager.phase, Phase::Poisoned) {
            release_read_lock(&mut s.pager);
        }
    }
    result
}

pub fn is_read_only_pragma(op: &PragmaOp) -> bool {
    matches!(
        op,
        PragmaOp::JournalMode
            | PragmaOp::Synchronous
            | PragmaOp::WalAutocheckpoint
            | PragmaOp::PageSize
            | PragmaOp::PageCount
            | PragmaOp::FreelistCount
            | PragmaOp::SchemaVersion
            | PragmaOp::UserVersion
            | PragmaOp::ApplicationId
            | PragmaOp::Encoding
            | PragmaOp::ForeignKeys
            | PragmaOp::DeferForeignKeys
            | PragmaOp::RecursiveTriggers
            | PragmaOp::ForeignKeyCheck
            | PragmaOp::ForeignKeyCheckTable(_)
            | PragmaOp::ForeignKeyList(_)
            | PragmaOp::CacheSize
            | PragmaOp::TableInfo(_)
            | PragmaOp::TableXInfo(_)
            | PragmaOp::IndexList(_)
            | PragmaOp::IndexInfo(_)
            | PragmaOp::IndexXInfo(_)
            | PragmaOp::DatabaseList
            | PragmaOp::BusyTimeout
            | PragmaOp::IntegrityCheck
            | PragmaOp::LockingMode
            | PragmaOp::Fullfsync
            | PragmaOp::TempStore
            | PragmaOp::MmapSize
            | PragmaOp::Threads
            | PragmaOp::TrustedSchema
            | PragmaOp::BsqliteFastPaths
    )
}

#[derive(Clone, Copy, Debug)]
pub enum ActiveAccess {
    Idle,
    Readers(bool),
    Writer,
}

#[inline]
pub fn active_access(s: &Session) -> ActiveAccess {
    if s.active_writer != 0 {
        return ActiveAccess::Writer;
    }
    if s.active_readers != 0 {
        return ActiveAccess::Readers(in_transaction(&s.pager));
    }
    ActiveAccess::Idle
}

pub fn control_allowed_while_active(op: &Control, access: ActiveAccess) -> bool {
    match access {
        ActiveAccess::Idle => true,
        ActiveAccess::Writer => false,
        ActiveAccess::Readers(in_tx) => match op {
            Control::Commit => in_tx,
            Control::Pragma(req) => is_read_only_pragma(req),
            _ => false,
        },
    }
}

pub fn ensure_rollback_write(s: &mut Session) -> Result<(), Error> {
    let none = no_shm_maps();
    let mut none_scope = Scoped::new(none, drop_shm_maps);
    let none = &mut *none_scope;
    ensure_rollback_write_in(s, none)
}

pub fn ensure_rollback_write_in(s: &mut Session, maps: &[ShmMap]) -> Result<(), Error> {
    if !is_rollback_dynamic(&s.pager) || s.pager.files.main.is_none() {
        return Ok(());
    }
    let changed = refresh_rollback_pager(&mut s.pager, true)?;
    let result: Result<_, Error> = (|| {
        {
            let access = s.pager.lease.access;
            refresh_session_state(s, access, changed)
        }?;
        if matches!(s.pager.lease.access, Access::SharedWriter) {
            acquire_wal_write_lock(&mut s.pager)?;
            let wal_changed = refresh_writer_locked_in(&mut s.pager, maps)?;
            refresh_session_state(s, Access::SharedWriter, wal_changed)?;
        };
        Ok(())
    })();
    if result.is_err() && !in_transaction(&s.pager) {
        release_session_locks(s);
    }
    result
}

pub fn ensure_fresh_session_in(s: &mut Session, maps: &[ShmMap]) -> Result<(), Error> {
    if in_transaction(&s.pager) {
        return Ok(());
    }
    if is_rollback_dynamic(&s.pager) && s.pager.files.main.is_some() {
        if !matches!(s.pager.main_lock, MainLock::None) {
            return Ok(());
        }
        if s.active_readers != 0 {
            s.pager.phase = Phase::Poisoned;
            return Err(Error::Io);
        }
        let changed = refresh_rollback_pager(&mut s.pager, false)?;
        let result: Result<_, Error> = (|| {
            {
                let access = s.pager.lease.access;
                refresh_session_state(s, access, changed)
            }?;
            Ok(())
        })();
        if result.is_err() {
            release_session_locks(s);
        }
        return result;
    }
    let access = s.pager.lease.access;
    if !(matches!(access, Access::Reader) || matches!(access, Access::SharedWriter)) {
        return Ok(());
    }
    if !matches!(s.pager.lease.guard, Guard::Live(_)) {
        return Ok(());
    }
    if session_has_active(s) {
        if matches!(access, Access::SharedWriter) && s.pager.tx_write_lock {
            let Some(cur) = sample_published_mapped(&mut s.pager, maps)? else {
                return Err(Error::Busy);
            };
            let Some(tok) = s.pager.wal_token else {
                s.pager.err_ext = EXT_BUSY_SNAPSHOT;
                return Err(Error::Busy);
            };
            if tok != cur {
                s.pager.err_ext = EXT_BUSY_SNAPSHOT;
                return Err(Error::Busy);
            }
            if matches!(s.pager.proof, Proof::Needed) {
                return Err(Error::Busy);
            }
            return Ok(());
        }
        if has_matching_read_pin(&s.pager) {
            return Ok(());
        }
        if s.active_readers != 0 {
            if !pin_before_release_write(s) {
                return Err(Error::Io);
            }
            return Ok(());
        }
        // Only a parked non-transactional writer (such as PRAGMA wal_checkpoint)
        // is active and it already released read_lock_held after materializing
        // its row; fall through to refresh and pin a fresh WAL read-mark.
    }
    if matches!(access, Access::SharedWriter) && s.pager.tx_write_lock {
        let changed = refresh_writer_locked_in(&mut s.pager, maps)?;
        refresh_session_state(s, access, changed)?;
        return Ok(());
    }
    let changed = refresh_pager_in(&mut s.pager, maps)?;
    refresh_session_state(s, access, changed)
}

pub fn begin_session(s: &mut Session, kind: Transaction) -> Result<(), Error> {
    begin(&mut s.pager, kind)?;
    if s.rules.foreign_keys {
        debt_mark(&mut s.rules.log, LevelId { raw: 0 });
    };
    Ok(())
}

pub fn mark_session(s: &mut Session, name: LevelName) -> Result<LevelId, Error> {
    let level = push_mark(&mut s.pager, name)?;
    if s.rules.foreign_keys {
        debt_mark(&mut s.rules.log, level);
    }
    Ok(level)
}

pub fn advance_layout(s: &mut Session) -> Result<(), Error> {
    let _ = tick(&mut s.layout)?;
    s.rules.cache = trigger_cache_with_key(s.hash_key);
    Ok(())
}

/// Advance both `semantics` and `expire` atomically; layout-only refreshes in
/// `refresh_session_state` tick `semantics` without ticking `expire`.
pub fn tick_semantics(s: &mut Session) -> Result<(), Error> {
    if s.semantics.raw == u64::MAX || s.expire.raw == u64::MAX {
        return Err(Error::ResourceLimit);
    }
    let _ = tick(&mut s.semantics)?;
    let _ = tick(&mut s.expire)?;
    Ok(())
}

pub fn finish_rules_with_key(state: &mut RuleState, hash_key: SipKey) {
    state.defer_all = false;
    if state.foreign_keys {
        state.log = constraint_log_with_key(hash_key);
    }
}

pub fn check_session(s: &mut Session, when: CheckTime) -> Result<(), Error> {
    if !s.rules.foreign_keys
        || s.rules.log.live.len() == 0
        || (when == CheckTime::Statement && s.rules.defer_all)
    {
        return Ok(());
    }
    fresh_catalog(s)?;
    let Some(cat) = &s.catalog else {
        return Err(Error::Corrupt);
    };
    check_debt(&mut s.pager, cat, &s.rules.log, when)
}

#[derive(Clone, Copy, Debug)]
pub struct RestampMark {
    pub epoch: Epoch,
    pub cookie: u32,
    pub current: bool,
}

#[derive(Debug)]
pub struct SnapMark {
    pub lease: Epoch,
    pub snap: Epoch,
    pub main: Epoch,
    pub head: Head,
    pub wal: Option<Published>,
    pub successors: u64,
}

#[inline]
pub fn mark_snap(p: &Pager) -> SnapMark {
    SnapMark {
        lease: p.lease.id,
        snap: p.snap.id,
        main: p.snap.main_epoch,
        head: p.snap.head,
        wal: p.wal_token,
        successors: p.observed.successors,
    }
}

#[inline]
pub fn same_snap(p: &Pager, before: &SnapMark) -> bool {
    matches!(p.phase, Phase::Snapshot)
        && p.lease.id == before.lease
        && p.snap.id == before.snap
        && p.snap.main_epoch == before.main
        && p.snap.head == before.head
        && p.wal_token == before.wal
        && p.observed.successors == before.successors
}

#[inline]
pub fn schema_cookie_of(p: &Pager) -> u32 {
    if let Some(lv) = p.edits.live {
        return lv.header.schema_cookie;
    }
    p.snap.head.header.schema_cookie
}

#[inline]
pub fn mark_restamp(s: &Session) -> RestampMark {
    let epoch = s.pager.schema_epoch;
    let current = match &s.catalog {
        Some(c) => c.epoch.raw == epoch.raw,
        None => false,
    };
    RestampMark {
        epoch,
        cookie: schema_cookie_of(&s.pager),
        current,
    }
}

pub fn finish_restamp(s: &mut Session, mark: RestampMark) {
    if mark.current
        && s.pager.schema_epoch.raw != mark.epoch.raw
        && schema_cookie_of(&s.pager) == mark.cookie
    {
        {
            let to = s.pager.schema_epoch;
            ss_restamp(s, mark.epoch, to)
        };
    }
}

/// Discard an open transaction and its working evidence.
pub fn abort_session(s: &mut Session) -> Result<(), Error> {
    s.facts.current = ClassWork::Same;
    if in_transaction(&s.pager) {
        s.insert.mark = None;
        let mark = mark_restamp(s);
        let before = mark_snap(&s.pager);
        advance_layout(s)?;
        abort_pager_keep_read(s)?;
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
        {
            let hash_key = s.hash_key;
            finish_rules_with_key(&mut s.rules, hash_key)
        };
        finish_restamp(s, mark);
        let same_cookie = mark.current && schema_cookie_of(&s.pager) == mark.cookie;
        if same_snap(&s.pager, &before) && same_cookie {
            if !s.facts.coverage.is_empty() {
                {
                    let to_epoch = s.pager.schema_epoch;
                    let to_revision = s.pager.mutation;
                    rollback_coverage(&mut s.facts, mark.epoch, to_epoch, to_revision)
                };
            };
            Ok(())
        } else {
            s.facts.coverage.clear();
            Ok(())
        }
    } else {
        release_session_locks(s);
        Ok(())
    }
}

/// A write transaction's names may have moved since its lock proved them,
/// and a writer that holds no write lock (an exclusive lease) proves them
/// here too, even mid-script: refusing before the seal leaves the
/// transaction open for ROLLBACK instead of poisoning in publish.
pub fn verify_commit_names(s: &Session) -> Result<(), Error> {
    if s.pager.tx_write_lock {
        verify_writer_names(&s.pager)?;
    } else if writer_access(s.pager.lease.access) {
        check_lease(&s.pager)?;
    };
    Ok(())
}

/// Seal once and publish only if the seal holds a change. Only proved
/// working counts are adopted.
pub fn commit_session(s: &mut Session) -> Result<(), Error> {
    commit_session_after(s, NameProof::Unproved)
}

/// Same as `commit_session` for callers that have just run `verify_commit_names`.
pub fn commit_proved_session(s: &mut Session) -> Result<(), Error> {
    commit_session_after(s, NameProof::Proved)
}

pub fn commit_session_after(s: &mut Session, proof: NameProof) -> Result<(), Error> {
    let result: Result<_, Error> = (|| {
        if !writer_access(s.pager.lease.access) {
            abort_pager_keep_read(s)?;
            {
                let hash_key = s.hash_key;
                finish_rules_with_key(&mut s.rules, hash_key)
            };
            return Ok(());
        }
        let mark = mark_restamp(s);
        let before_mutation = s.pager.mutation;
        let before = mark_snap(&s.pager);
        let before_main_base = matches!(s.pager.snap.base, Base::Main);
        // This includes an automatic checkpoint failing after the successor
        // was installed but before the SQL evidence was adopted.
        let result: Result<_, Error> = (|| {
            let committed_ok: bool;
            match seal(&mut s.pager)? {
                Some(batch) => {
                    let same_from = batch.from == before.head;
                    let expected_to = batch.to;
                    let mut cfg = s.settings;
                    // Defer auto-checkpoint while a sibling reader is active so its WAL read-mark stays pinned.
                    if s.active_readers != 0 {
                        cfg.threshold = 0;
                    }
                    if let Err(e) = publish_after(&mut s.pager, batch, cfg, proof) {
                        if !in_transaction(&s.pager) {
                            s.facts.coverage.clear();
                            s.facts.committed = Vec::new();
                            s.facts.current = ClassWork::Same;
                            s.catalog = None;
                        }
                        return Err(e);
                    }
                    let closed = match s.pager.proof {
                        Proof::Closed(lease, snap) => {
                            lease == before.lease && snap == s.pager.snap.id
                        }
                        _ => false,
                    };
                    let keep_private_main =
                        matches!(s.pager.lease.scope, LeaseScope::PrivateVolume)
                            && before_main_base
                            && extent_pages(expected_to) >= extent_pages(before.head);
                    let base_ok = match s.pager.snap.base {
                        Base::Main => {
                            (s.pager.snap.main_epoch != before.main || keep_private_main)
                                && s.pager.wal_token == before.wal
                        }
                        Base::Wal(_) => {
                            !matches!(s.pager.lease.access, Access::SharedWriter)
                                || (s.pager.wal_token.is_some() && s.pager.wal_token != before.wal)
                        }
                        _ => false,
                    };
                    committed_ok = same_from
                        && closed
                        && base_ok
                        && matches!(s.pager.phase, Phase::Snapshot)
                        && s.pager.lease.id == before.lease
                        && s.pager.snap.id != before.snap
                        && s.pager.snap.head == expected_to
                        && s.pager.observed.successors == before.successors + 1;
                }
                None => {
                    committed_ok = same_snap(&s.pager, &before);
                }
            }
            {
                let hash_key = s.hash_key;
                finish_rules_with_key(&mut s.rules, hash_key)
            };
            // Committed counts follow the published state: adopt proved working
            // counts, drop everything when the working evidence was unproved
            // (ROLLBACK TO, DDL, an unaccounted change). Same keeps them.
            commit_class_work(&mut s.facts);
            // Publication ticks the epoch even when no schema changed. The live
            // catalog is the committed one then: keep it and its programs.
            let same_cookie = mark.current && schema_cookie_of(&s.pager) == mark.cookie;
            if same_cookie && s.pager.schema_epoch.raw != mark.epoch.raw {
                {
                    let to = s.pager.schema_epoch;
                    ss_restamp(s, mark.epoch, to)
                };
            }
            if committed_ok && same_cookie {
                if !s.facts.coverage.is_empty() {
                    {
                        let to_epoch = s.pager.schema_epoch;
                        let to_revision = s.pager.mutation;
                        commit_coverage(
                            &mut s.facts,
                            mark.epoch,
                            before_mutation,
                            to_epoch,
                            to_revision,
                        )
                    };
                }
                // seal/publish_after only emit sealed pages and never rewrite the B-tree
                // layout without ticking mutation; keep the mark valid for the next commit's snapshot.
                if s.pager.snap.id.raw != before.snap.raw
                    && s.pager.edits.levels.is_empty()
                    && let Some(m) = s.insert.mark
                    && m.epoch.raw == mark.epoch.raw
                    && m.snapshot.raw == before.snap.raw
                    && m.levels == 1
                    && m.edge.initial == m.edge.count
                    && m.edge.revision.raw == before_mutation.raw
                {
                    let next_edge = RightEdge {
                        page: m.edge.page,
                        initial: m.edge.count,
                        count: m.edge.count,
                        last: m.edge.last,
                        revision: s.pager.mutation,
                        ticket: None,
                    };
                    s.insert.mark = Some(EdgeMark {
                        table: m.table,
                        epoch: s.pager.schema_epoch,
                        snapshot: s.pager.snap.id,
                        levels: 1,
                        edge: next_edge,
                    });
                }
                // Keep LeafCache and root-separator caches alive across keep_main commits:
                // edited pages are invalidated or retagged with fresh incarnation/content
                // (and page 1 header-only patches bump both), so modified entries auto-miss
                // while untouched frames stay live under the unchanged main_epoch.
                if matches!(s.pager.lease.scope, LeaseScope::PrivateVolume)
                    && s.pager.fast_paths
                    && before_main_base
                    && matches!(s.pager.snap.base, Base::Main)
                    && s.pager.snap.main_epoch.raw == before.main.raw
                    && s.pager.edits.levels.is_empty()
                    && s.tree.lc_gen != 0
                    && s.tree.lc_snap.raw == before.snap.raw
                    && s.tree.lc_lease.raw == before.lease.raw
                    && s.tree.lc_schema.raw == mark.epoch.raw
                    && s.tree.lc_mutation.raw == before_mutation.raw
                    && s.tree.lc_levels == 1
                    && s.tree.lc_entries.len() as u64 == LC_SLOTS
                {
                    s.tree.lc_snap = s.pager.snap.id;
                    s.tree.lc_mutation = s.pager.mutation;
                    s.tree.lc_schema = s.pager.schema_epoch;
                };
                Ok(())
            } else {
                s.facts.coverage.clear();
                Ok(())
            }
        })();
        if result.is_err() {
            {
                s.pager.phase = Phase::Poisoned;
                release_tx_locks(&mut s.pager);
            }
        }
        result
    })();
    release_session_locks(s);
    result
}

pub fn ss_restamp(s: &mut Session, from: Epoch, to: Epoch) {
    let held = s.catalog.take();
    match held {
        Some(mut c) => {
            Arc::make_mut(&mut c).epoch = to;
            s.catalog = Some(c);
        }
        None => {}
    }
    for entry in s.programs.entries.iter_mut() {
        if entry.is_none() {
            continue;
        }
        let slot = entry.take();
        if let Some(mut prog) = slot {
            if prog.epoch.raw == from.raw {
                prog.epoch = to;
                *entry = Some(prog);
            } else {
                s.programs.retained -= s.programs.retained.min(ss_program_bytes(&prog));
            }
        }
    }
}

/// Whether closing a writable session checkpoints and retires idle WAL sidecars.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WalClose {
    Checkpoint,
    Keep,
}

pub fn close_session_with(s: Session, mode: WalClose) {
    let Session { mut pager, .. } = s;
    if in_transaction(&pager) && !matches!(pager.phase, Phase::Poisoned) {
        let _ = abort(&mut pager);
    }
    if matches!(mode, WalClose::Checkpoint) {
        wal_close(&mut pager);
    }
    Pager::close(pager);
}

pub fn close_session(s: Session) {
    close_session_with(s, WalClose::Checkpoint);
}

// ---- controls -----------------------------------------------------------------
pub fn transaction_suffix(p: &mut Parser<'_>) -> Result<(), Error> {
    if p.consume("TRANSACTION") && !p.word("TO") && is_ident_token(p.peek()) {
        let _ = p.ident()?;
    };
    Ok(())
}

#[inline]
pub fn ctl_ident_start(c: u8) -> bool {
    (c >= b'a' && c <= b'z') || (c >= b'A' && c <= b'Z') || c == b'_'
}

#[inline]
pub fn ctl_ident_cont(c: u8) -> bool {
    ctl_ident_start(c) || (c >= b'0' && c <= b'9')
}

/// Scan the next bare ASCII identifier separated by SQL whitespace. Returns
/// `.Some((b.len, b.len))` at trailing EOF, or `.None` for anything that needs
/// the full lexer (quotes, comments, punctuation, non-ASCII, or syntax errors).
#[inline]
pub fn ctl_scan_word(b: &[u8], at: u64) -> Option<(u64, u64)> {
    let mut i = at;
    while i < b.len() as u64 && is_space(b[i as usize]) {
        i += 1;
    }
    if i >= b.len() as u64 {
        return Some((b.len() as u64, b.len() as u64));
    }
    if !ctl_ident_start(b[i as usize]) {
        return None;
    }
    let mut end = i + 1;
    while end < b.len() as u64 && ctl_ident_cont(b[end as usize]) {
        end += 1;
    }
    if end < b.len() as u64 && !is_space(b[end as usize]) {
        return None;
    }
    Some((i, end))
}

#[inline]
pub fn ctl_at_end(b: &[u8], at: u64) -> bool {
    let mut i = at;
    while i < b.len() as u64 && is_space(b[i as usize]) {
        i += 1;
    }
    i == b.len() as u64
}

#[inline]
pub fn ctl_word_eq(b: &[u8], start: u64, end: u64, upper_word: &str) -> bool {
    let n = end - start;
    if n != upper_word.len() as u64 {
        return false;
    }
    for i in 0..n {
        if b[(start + i) as usize].to_ascii_uppercase() != upper_word.as_bytes()[i as usize] {
            return false;
        }
    }
    true
}

#[inline]
pub fn ctl_word_str(b: &[u8], start: u64, end: u64) -> Str {
    bytes_to_str(&b[start as usize..end as usize]).unwrap_or_default()
}

pub fn parse_control_fast(b: &[u8]) -> Option<Control> {
    if b.len() > 256 {
        return None;
    }
    let Some((s0, e0)) = ctl_scan_word(b, 0) else {
        return None;
    };
    if s0 == e0 {
        return None;
    }
    match b[s0 as usize].to_ascii_uppercase() {
        b'S' => {
            if !ctl_word_eq(b, s0, e0, "SAVEPOINT") {
                return None;
            }
            let Some((s1, e1)) = ctl_scan_word(b, e0) else {
                return None;
            };
            if s1 == e1 || !ctl_at_end(b, e1) {
                return None;
            }
            Some(Control::Save(ctl_word_str(b, s1, e1)))
        }
        b'R' => {
            if ctl_word_eq(b, s0, e0, "RELEASE") {
                let Some((s1, e1)) = ctl_scan_word(b, e0) else {
                    return None;
                };
                if s1 == e1 {
                    return None;
                }
                if ctl_word_eq(b, s1, e1, "SAVEPOINT") {
                    let Some((s2, e2)) = ctl_scan_word(b, e1) else {
                        return None;
                    };
                    if s2 == e2 || !ctl_at_end(b, e2) {
                        return None;
                    }
                    return Some(Control::Release(ctl_word_str(b, s2, e2)));
                }
                if !ctl_at_end(b, e1) {
                    return None;
                }
                return Some(Control::Release(ctl_word_str(b, s1, e1)));
            }
            if !ctl_word_eq(b, s0, e0, "ROLLBACK") {
                return None;
            }
            let Some((s1, e1)) = ctl_scan_word(b, e0) else {
                return None;
            };
            if s1 == e1 {
                return Some(Control::Rollback);
            }
            let (ts, te) = if ctl_word_eq(b, s1, e1, "TRANSACTION") {
                let Some((s2, e2)) = ctl_scan_word(b, e1) else {
                    return None;
                };
                if s2 == e2 {
                    return Some(Control::Rollback);
                }
                (s2, e2)
            } else {
                (s1, e1)
            };
            if !ctl_word_eq(b, ts, te, "TO") {
                return None;
            }
            let Some((ns, ne)) = ctl_scan_word(b, te) else {
                return None;
            };
            if ns == ne {
                return None;
            }
            if ctl_word_eq(b, ns, ne, "SAVEPOINT") {
                let Some((s3, e3)) = ctl_scan_word(b, ne) else {
                    return None;
                };
                if s3 == e3 || !ctl_at_end(b, e3) {
                    return None;
                }
                return Some(Control::RollbackTo(ctl_word_str(b, s3, e3)));
            }
            if !ctl_at_end(b, ne) {
                return None;
            }
            Some(Control::RollbackTo(ctl_word_str(b, ns, ne)))
        }
        b'B' => {
            if !ctl_word_eq(b, s0, e0, "BEGIN") {
                return None;
            }
            let Some((s1, e1)) = ctl_scan_word(b, e0) else {
                return None;
            };
            if s1 == e1 {
                return Some(Control::Begin(BeginMode::Deferred));
            }
            let mode = if ctl_word_eq(b, s1, e1, "DEFERRED") {
                Some(BeginMode::Deferred)
            } else if ctl_word_eq(b, s1, e1, "IMMEDIATE") {
                Some(BeginMode::Immediate)
            } else if ctl_word_eq(b, s1, e1, "EXCLUSIVE") {
                Some(BeginMode::Exclusive)
            } else {
                None
            };
            match mode {
                Some(m) => {
                    let Some((s2, e2)) = ctl_scan_word(b, e1) else {
                        return None;
                    };
                    if s2 == e2 || (ctl_word_eq(b, s2, e2, "TRANSACTION") && ctl_at_end(b, e2)) {
                        return Some(Control::Begin(m));
                    }
                    None
                }
                None => {
                    if ctl_word_eq(b, s1, e1, "TRANSACTION") && ctl_at_end(b, e1) {
                        return Some(Control::Begin(BeginMode::Deferred));
                    }
                    None
                }
            }
        }
        b'C' | b'E' => {
            if !ctl_word_eq(b, s0, e0, "COMMIT") && !ctl_word_eq(b, s0, e0, "END") {
                return None;
            }
            let Some((s1, e1)) = ctl_scan_word(b, e0) else {
                return None;
            };
            if s1 == e1 || (ctl_word_eq(b, s1, e1, "TRANSACTION") && ctl_at_end(b, e1)) {
                return Some(Control::Commit);
            }
            None
        }
        _ => None,
    }
}

pub fn parse_control(sql: &[u8]) -> Result<Control, Error> {
    if let Some(op) = parse_control_fast(sql) {
        return Ok(op);
    }
    let mut p = Parser {
        b: sql,
        toks: tokenize(sql)?,
        params: &[],
        pos: 0,
        depth: 0,
        parameter_uses: 0,
        syntax: SyntaxUse::Direct,
        slots: None,
        seen_with: false,
    };
    let first = p.peek();
    if p.consume("BEGIN") {
        let mode = if p.word("DEFERRED") {
            p.pos += 1;
            BeginMode::Deferred
        } else if p.word("IMMEDIATE") {
            p.pos += 1;
            BeginMode::Immediate
        } else if p.word("EXCLUSIVE") {
            p.pos += 1;
            BeginMode::Exclusive
        } else {
            BeginMode::Deferred
        };
        transaction_suffix(&mut p)?;
        end_statement(&p)?;
        return Ok(Control::Begin(mode));
    }
    if p.consume("COMMIT") || p.consume("END") {
        transaction_suffix(&mut p)?;
        end_statement(&p)?;
        return Ok(Control::Commit);
    }
    if p.consume("SAVEPOINT") {
        let name = p.ident()?;
        end_statement(&p)?;
        return Ok(Control::Save(name));
    }
    if p.consume("RELEASE") {
        let _ = p.consume("SAVEPOINT");
        let name = p.ident()?;
        end_statement(&p)?;
        return Ok(Control::Release(name));
    }
    if p.consume("ROLLBACK") {
        transaction_suffix(&mut p)?;
        if !p.consume("TO") {
            end_statement(&p)?;
            return Ok(Control::Rollback);
        }
        let _ = p.consume("SAVEPOINT");
        let name = p.ident()?;
        end_statement(&p)?;
        return Ok(Control::RollbackTo(name));
    }
    if p.consume("REINDEX") {
        let mut name: Option<Str> = None;
        if p.peek().kind != TK_END {
            name = Some(main_name(&mut p)?);
        }
        end_statement(&p)?;
        return Ok(Control::Reindex(name));
    }
    if p.word("PRAGMA") {
        return Ok(Control::Pragma(parse_pragma(sql)?));
    }
    if p.consume("VACUUM") {
        let has_main = p.consume("MAIN");
        if p.word("INTO") || (!has_main && is_ident_token(p.peek())) {
            return Err(Error::Unsupported);
        }
        end_statement(&p)?;
        return Ok(Control::Vacuum);
    }
    if p.word("ALTER")
        || p.word("ATTACH")
        || p.word("DETACH")
        || p.word("EXPLAIN")
        || p.word("ANALYZE")
    {
        return Err(Error::Unsupported);
    }
    Err(Error::Sql(first.off))
}
