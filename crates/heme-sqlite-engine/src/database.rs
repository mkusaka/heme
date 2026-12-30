use crate::*;

/// A pinned reader or an exclusive writer. Each connection has one pager,
/// one live catalog and one transaction stack for all of its calls.
#[derive(Debug)]
pub struct Database {
    pub session: Session,
    /// The last direct read the prepared plan form can serve.
    pub reads: Vec<DirectRead>,
    // Statement serials start at one. Zero iff no statement is active; equals the
    // sole active statement's serial when uncontended and stays nonzero (dropping
    // to sentinel 1 if a sibling owning the recorded serial exits first) while
    // other statements remain active.
    pub active_serial: u64,
    // Concurrent active non-writing statements (SELECT and read-only PRAGMA).
    pub active_readers: u32,
    // Serial of the currently active writing/control statement (0 if none).
    pub active_writer: u64,
    pub family: Option<StatementFamily>,
    // At most one live view of the index the pager's pin holds.
    pub shm: Vec<ShmMap>,
    // The index file last offered a map, so a refusal is not retried each call.
    pub shm_tried: Option<FileId>,
}

impl Database {
    /// Open a read-only database supplying a per-connection `SipKey` `key` for
    /// keyed query hash tables.
    pub fn open_with_key(path: &str, key: SipKey) -> Result<Database, Error> {
        let pager = Pager::open(path)?;
        let mut db = Database {
            session: read_session_with_key(pager, key)?,
            reads: Vec::new(),
            active_serial: 0,
            active_readers: 0,
            active_writer: 0,
            family: None,
            shm: Vec::new(),
            shm_tried: None,
        };
        sync_shm_map(&mut db);
        Ok(db)
    }
}

impl Database {
    /// Open a read-only database. Uses an all-zero hash key; for untrusted data, call
    /// `Database.open_with_key` with `std.crypto.SipKey.random()`.
    pub fn open(path: &str) -> Result<Database, Error> {
        Database::open_with_key(path, default_hash_key())
    }
}

/// Create missing parent directories of `path` so database publication and
/// parent-directory spill files can open without a separate `make_dir_all`.
/// Follows a final symlink only to confirm it resolves to a directory, and
/// returns the host-flavored parent directory (or empty when none) for scratch.
pub fn ensure_parent_dir(path: &str, flavor: PathFlavor) -> Result<Str, Error> {
    let Some(value) = heme_rt::path::parent_view_in(flavor, path) else {
        return Ok(Str::new());
    };
    let parent = value.to_text();
    if parent.is_empty() || parent == "." || heme_rt::path::is_root_in(flavor, &parent) {
        return Ok(parent);
    }
    match fs::stat(&parent) {
        Ok(st) => {
            if matches!(st.kind, FileKind::Dir) {
                return Ok(parent);
            }
            if matches!(st.kind, FileKind::Symlink) {
                let target = fs::stat_follow(&parent).map_err(|e| io_to_err(&e))?;
                if matches!(target.kind, FileKind::Dir) {
                    return Ok(parent);
                }
                return Err(Error::Io);
            }
            return Err(Error::Io);
        }
        Err(e) => {
            if !matches!(e.kind, IoKind::NotFound) {
                return Err(io_to_err(&e));
            }
        }
    }
    fs::make_dir_all(&parent).map_err(|e| io_to_err(&e))?;
    Ok(parent)
}

pub fn open_writer_in(
    path: &str,
    scratch: &str,
    trusted: bool,
    key: SipKey,
) -> Result<Database, Error> {
    if until_nul(scratch.as_bytes()).len() != scratch.len() {
        return Err(Error::Usage);
    }
    let mut session = if trusted {
        write_session_trusted_with_key(path, scratch, key)?
    } else {
        write_session_with_key(path, scratch, key)?
    };
    session.boundary = ErrorBoundary::Statement;
    let mut db = Database {
        session,
        reads: Vec::new(),
        active_serial: 0,
        active_readers: 0,
        active_writer: 0,
        family: None,
        shm: Vec::new(),
        shm_tried: None,
    };
    sync_shm_map(&mut db);
    Ok(db)
}

impl Database {
    /// Same as `Database.open_writer`, supplying a per-connection `SipKey` `key`
    /// for keyed query hash tables.
    pub fn open_writer_with_key(path: &str, scratch: &str, key: SipKey) -> Result<Database, Error> {
        open_writer_in(path, scratch, false, key)
    }
}

impl Database {
    /// Acquire and prove once, before accepting SQL. Empty scratch selects
    /// the database parent. A missing database stays virtual until publication.
    /// Uses an all-zero hash key; for untrusted data, call `Database.open_writer_with_key`
    /// with `std.crypto.SipKey.random()`.
    pub fn open_writer(path: &str, scratch: &str) -> Result<Database, Error> {
        Database::open_writer_with_key(path, scratch, default_hash_key())
    }
}

impl Database {
    /// Same as `Database.open_writer_trusted`, supplying a per-connection `SipKey`
    /// `key` for keyed query hash tables. Strictly for caller-vouched local
    /// databases; never use on untrusted or attacker-controlled files.
    pub fn open_writer_trusted_with_key(
        path: &str,
        scratch: &str,
        key: SipKey,
    ) -> Result<Database, Error> {
        open_writer_in(path, scratch, true, key)
    }
}

impl Database {
    /// Acquire a writer for a caller-vouched local database without running the
    /// full-database B-tree and freelist admission walk. Empty scratch selects
    /// the database parent. A missing database stays virtual until publication.
    ///
    /// Still validates paths and scratch (rejecting embedded NUL bytes), header,
    /// page size, read-only permissions, format versions (rejecting
    /// `largest_root != 0`, `incremental != 0`, and `write_version != read_version`),
    /// file lease, non-snapshot/wrong-lease/live-edit guards, and catalog/schema.
    /// Skips the full-database B-tree and freelist walk and treats secondary
    /// indexes as consistent with their tables (enabling index-only `COUNT(*)` and
    /// DML/FK secondary-index seeks). Strictly for caller-vouched local databases;
    /// never use on untrusted or attacker-controlled files.
    /// `PRAGMA integrity_check` checks live B-trees and secondary index contents,
    /// not full freelist or page ownership (`prove_free`); use standard
    /// `Database.open_writer` (full writer admission) when full freelist and
    /// page-ownership verification is required. Uses an all-zero hash key;
    /// `Database.open_writer_trusted_with_key` takes your own.
    pub fn open_writer_trusted(path: &str, scratch: &str) -> Result<Database, Error> {
        Database::open_writer_trusted_with_key(path, scratch, default_hash_key())
    }
}

pub fn open_rw_in(path: &str, trusted: bool, key: SipKey) -> Result<Database, Error> {
    let flavor = heme_rt::path::host_flavor();
    if path.is_empty()
        || until_nul(path.as_bytes()).len() != path.len()
        || heme_rt::path::is_sep_in(flavor, path.as_bytes()[path.len() - 1])
        || heme_rt::path::file_name_view_in(flavor, path).is_none()
    {
        return Err(Error::Io);
    }
    let scratch = ensure_parent_dir(path, flavor)?;
    open_writer_in(path, &scratch, trusted, key)
}

impl Database {
    /// Same as `Database.open_rw`, supplying a per-connection `SipKey` `key` for
    /// keyed query hash tables.
    pub fn open_rw_with_key(path: &str, key: SipKey) -> Result<Database, Error> {
        open_rw_in(path, false, key)
    }
}

impl Database {
    /// Open (or create lazily on first commit) a writable database using its parent
    /// directory for any temporary spill files, creating missing parent directories
    /// automatically. Uses an all-zero hash key; for untrusted data, call
    /// `Database.open_rw_with_key` with `std.crypto.SipKey.random()`.
    pub fn open_rw(path: &str) -> Result<Database, Error> {
        Database::open_rw_with_key(path, default_hash_key())
    }
}

impl Database {
    /// Same as `Database.open_rw_trusted`, supplying a per-connection `SipKey`
    /// `key` for keyed query hash tables. Strictly for caller-vouched local
    /// databases; never use on untrusted or attacker-controlled files.
    pub fn open_rw_trusted_with_key(path: &str, key: SipKey) -> Result<Database, Error> {
        open_rw_in(path, true, key)
    }
}

impl Database {
    /// Open (or create lazily on first commit) a writable database for a
    /// caller-vouched local file. Matches `Database.open_rw` (validates `path`,
    /// creates missing parent directories, and spills to the parent directory)
    /// while opening via `Database.open_writer_trusted`, skipping the full-database
    /// B-tree and freelist admission walk and treating secondary indexes as
    /// consistent with their tables. Strictly for caller-vouched local databases;
    /// never use on untrusted or attacker-controlled files. Uses an all-zero hash key;
    /// `Database.open_rw_trusted_with_key` takes your own.
    pub fn open_rw_trusted(path: &str) -> Result<Database, Error> {
        Database::open_rw_trusted_with_key(path, default_hash_key())
    }
}

pub fn close_database_with(db: Database, mode: WalClose) {
    let Database {
        session,
        family,
        shm,
        ..
    } = db;
    retire_family(family);
    drop_shm_maps(shm);
    close_session_with(session, mode);
}

impl Database {
    pub fn close(self) {
        close_database_with(self, WalClose::Checkpoint);
    }
}

/// Keep the index map in step with the pager's pin: drop a view of any other
/// file, and offer each newly pinned index file one map.
pub fn sync_shm_map(db: &mut Database) {
    let fits = shm_map_fits(&db.shm, &db.session.pager);
    if fits && shm_map_covers(&db.shm, &db.session.pager) {
        return;
    }
    // A map of the same file that the log outgrew is offered again.
    let mut tried = db.shm_tried;
    if fits {
        tried = None;
    }
    drop_db_maps(db);
    // A detached index forgets its refusal: a reattached file may reuse its id.
    let Some(held) = db.session.pager.files.shm else {
        return;
    };
    if !matches!(db.session.pager.lease.guard, Guard::Live(_))
        || matches!(db.session.pager.phase, Phase::Poisoned)
    {
        return;
    }
    db.shm_tried = tried;
    if db.shm_tried == Some(held.id) {
        return;
    }
    db.shm_tried = Some(held.id);
    match shm_map_open(&mut db.session.pager) {
        Some(m) => db.shm.push(m),
        None => {}
    }
}

/// Close every index map and forget the last offered file.
pub fn drop_db_maps(db: &mut Database) {
    while !db.shm.is_empty() {
        match db.shm.pop().ok_or(NotFound {}) {
            Ok(m) => ShmMap::close(m),
            Err(_) => {}
        }
    }
    db.session.pager.io.shm_rw = None;
    db.shm_tried = None;
}

impl Database {
    /// Rows changed by the most recently completed INSERT, UPDATE or DELETE.
    pub fn changes(&self) -> i64 {
        self.session.pager.sql.changes
    }
}

impl Database {
    /// Rows changed by all completed DML since this connection opened.
    pub fn total_changes(&self) -> i64 {
        self.session.pager.sql.total_changes
    }
}

impl Database {
    /// Rowid most recently inserted by a top-level INSERT on this connection.
    pub fn last_insert_rowid(&self) -> i64 {
        self.session.pager.sql.last_insert_rowid
    }
}

impl Database {
    /// Whether an explicit `BEGIN` transaction or outer `SAVEPOINT` is currently open.
    #[inline]
    pub fn is_in_transaction(&self) -> bool {
        in_transaction(&self.session.pager)
    }
}

impl Database {
    /// Whether the pager is poisoned after an unrecoverable fault (close-only; do not reuse).
    #[inline]
    pub fn is_poisoned(&self) -> bool {
        matches!(self.session.pager.phase, Phase::Poisoned)
    }
}

impl Database {
    /// Returns the [[ConstraintKind]] of the most recent failed operation on `db`, or `None` if
    /// the last operation succeeded or failed with a non-constraint error.
    pub fn last_constraint_kind(&self) -> Option<ConstraintKind> {
        constraint_kind_of_ext(self.session.pager.err_ext)
    }
}

impl Database {
    /// Override the connection's wall clock (UTC nanoseconds). Unset uses the
    /// deterministic fallback exposed by `clock_wall_ns`.
    pub fn set_clock_wall_ns(&mut self, wall_ns: i64) {
        self.session.pager.clock_wall_ns = Some(wall_ns);
    }
}

impl Database {
    /// Override the fixed offset in seconds used by `'localtime'` and `'utc'`.
    /// Unset behaves as UTC (zero offset).
    pub fn set_zone_offset_s(&mut self, offset_s: i64) {
        self.session.pager.zone_offset_s = Some(offset_s);
    }
}

impl Database {
    /// Configure the busy timeout (truncated toward zero to milliseconds, clamped to 0..2^31-1).
    pub fn set_busy_timeout(&mut self, timeout: Duration) {
        self.session.pager.busy_timeout_ms = clamp_busy_timeout(timeout.ns / 1_000_000);
    }
}

/// A named DELETE writer checks names at entry, except for private edits
/// under the transaction's exclusive main lock (step_idle).
/// A descriptor-pinned read looks up none (check_read_lease): a shared
/// writer's names are proved when it takes the write lock and again at
/// COMMIT, and an EXCLUSIVE WAL lease's before each write or command. A
/// private volume has no other owner (check_lease).
#[inline]
pub fn db_has_active(db: &Database) -> bool {
    db.active_readers != 0 || db.active_writer != 0 || db.active_serial != 0
}

#[inline]
pub fn db_synthetic_busy(db: &Database) -> bool {
    db.active_serial != 0 && db.active_readers == 0 && db.active_writer == 0
}

#[inline]
pub fn db_check_lease(db: &Database) -> Result<(), Error> {
    if windows_wal_statement_pinned(&db.session.pager) {
        return Ok(());
    }
    if writer_access(db.session.pager.lease.access) {
        check_read_lease(&db.session.pager)
    } else {
        watch_lease(&db.session.pager)
    }
}

pub fn db_check_active_entry(db: &mut Database) -> Result<(), Error> {
    if db_synthetic_busy(db) {
        db.session.pager.err_primary = ABI_BUSY;
        return Err(Error::Busy);
    }
    if db.active_readers != 0 || db.active_writer != 0 {
        if matches!(db.session.pager.phase, Phase::Poisoned) {
            return Err(Error::Io);
        }
        if !catalog_current(&db.session) {
            db.session.pager.err_primary = ABI_BUSY;
            return Err(Error::Busy);
        }
    }
    db_check_lease(db)
}

pub fn db_idle(db: &Database) -> Result<(), Error> {
    if db_has_active(db) {
        return Err(Error::Busy);
    }
    db_check_lease(db)
}

/// A prepared statement's boundary. A write that has yet to take the write
/// lock proves the names before it enters execution, so that refusal leaves
/// no error behind for reset.
pub fn step_idle(db: &mut Database, plan: &PreparedSql) -> Result<(), Error> {
    let writes = plan.writes;
    // An EXCLUSIVE WAL write or command (COMMIT, ROLLBACK, VACUUM, PRAGMA)
    // proves them at every step, as Database.exec does: it takes no lock.
    if (writes || matches!(plan.body, PreparedBody::Command(_))) && exclusive_wal(&db.session.pager)
    {
        check_lease(&db.session.pager)?;
    }
    if db_synthetic_busy(db) {
        db.session.pager.err_primary = ABI_BUSY;
        return Err(Error::Busy);
    }
    let access = active_access(&db.session);
    if !matches!(access, ActiveAccess::Idle) {
        if matches!(db.session.pager.phase, Phase::Poisoned) {
            return Err(Error::Io);
        }
        if !plan_allowed_while_active(plan, access) {
            db.session.pager.err_primary = ABI_BUSY;
            return Err(Error::Busy);
        }
        if !catalog_current(&db.session) {
            db.session.pager.err_primary = ABI_BUSY;
            return Err(Error::Busy);
        }
    }
    if writes
        && matches!(plan.body, PreparedBody::Data(_))
        && plan.columns.is_empty()
        && pinned_rollback_edit(&db.session.pager)
    {
        return Ok(());
    }
    db_check_lease(db)?;
    if writes
        && !db.session.pager.tx_write_lock
        && !matches!(db.session.pager.lease.scope, LeaseScope::PrivateVolume)
    {
        // An automatic write takes its uncontended write lock here, and that
        // proof serves step_checked; a contended one proves the names now and
        // again once its wait ends.
        if matches!(db.session.pager.lease.access, Access::SharedWriter)
            && !in_transaction(&db.session.pager)
            && try_wal_write_lock(&mut db.session.pager)?
        {
            return Ok(());
        }
        verify_writer_names(&db.session.pager)?;
    };
    Ok(())
}

impl Database {
    /// Discard results, not errors. Stop at the first failure. Unlike a CLI
    /// script, the last transaction may span calls, even across a local ABORT.
    pub fn exec(&mut self, sql: &str) -> Result<Outcome, Error> {
        let result: Result<_, Error> = (|| {
            clear_pager_err(&mut self.session.pager);
            db_check_active_entry(self)?;
            // A script may write: an EXCLUSIVE WAL lease proves its names first.
            if exclusive_wal(&self.session.pager) {
                check_lease(&self.session.pager)?;
            }
            if until_nul(sql.as_bytes()).len() != sql.len() {
                return Err(Error::Usage);
            }
            let mut out = Output {
                buf: Bytes::new(),
                destination: Destination::Discard,
                cells: Vec::new(),
                returning: spool_new(),
                scratch: Str::new(),
                spill: None,
                spilled: 0,
                sent: 0,
                sealed: 0,
                last_size: 0,
                repeats: Vec::new(),
            };
            // A script may switch journal modes before a later statement fails.
            let result: Result<_, Error> = (|| {
                let done = run_statements(&mut self.session, sql, false, &mut out)?;
                if !windows_wal_statement_pinned(&self.session.pager) {
                    check_lease(&self.session.pager)?;
                }
                let mut res = done;
                res.changes = self.session.pager.sql.changes;
                res.total_changes = self.session.pager.sql.total_changes;
                res.last_insert_rowid = self.session.pager.sql.last_insert_rowid;
                Ok(res)
            })();
            sync_shm_map(self);
            result
        })();
        if result.is_err() {
            signal_poison(self);
        }
        result
    }
}

impl Database {
    /// Execute a single statement with positional `?` and `?NNN` bindings (exact
    /// arity required), discarding any returned rows, and return `Database.changes()`.
    /// Values are bound as typed `OwnedVal`s through the prepared-statement path
    /// and never interpolated into SQL. Rejects embedded NUL bytes, empty or
    /// multi-statement SQL, and arity mismatches with `Error.Usage`, and rejects
    /// more than 32,766 parameters with `Error.ResourceLimit`.
    pub fn exec_params(&mut self, sql: &str, params: &[OwnedVal]) -> Result<i64, Error> {
        clear_pager_err(&mut self.session.pager);
        if params.len() > 32_766 {
            return Err(Error::ResourceLimit);
        }
        let mut st = self.prepare(sql)?;
        let ran = 'try_1: {
            if params.len() as u64 != st.parameter_count() as u64 {
                break 'try_1 Err(Error::Usage);
            }
            for i in 0..params.len() as u64 {
                match st.bind((i + 1) as u32, &params[i as usize]) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
            }
            while matches!(
                match step_owned(&mut st, self) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
                StepResult::Row
            ) {}
            Ok(self.changes())
        };
        let finished = finish_on_owner(&mut st, self);
        release_statement(st);
        match ran {
            Err(e) => Err(e),
            Ok(n) => {
                if let Err(e) = finished {
                    return Err(e);
                }
                Ok(n)
            }
        }
    }
}

pub fn statement_columns(st: &Statement) -> Result<Vec<ColSpec>, Error> {
    live_statement(st)?;
    if matches!(st.plan.body, PreparedBody::Single(_)) {
        let mut col = result_column(
            st.plan.single_name.clone(),
            Affinity::None,
            Collation::Binary,
            0,
        );
        col.decl = st.plan.single_decl.clone();
        return Ok(vec![col]);
    }
    let mut cols = Vec::with_capacity(st.plan.columns.len());
    for c in st.plan.columns.iter() {
        cols.push(c.clone());
    }
    Ok(cols)
}

#[inline]
pub fn charge_limit(bytes: &mut u64, n: u64, limit: u64) -> Result<(), Error> {
    if n > limit || *bytes > limit - n {
        return Err(Error::ResourceLimit);
    }
    *bytes += n;
    Ok(())
}

pub fn returning_stmt_with_cap(
    db: &mut Database,
    st: Statement,
    params: &[OwnedVal],
    max_retained: u64,
) -> Result<RowSet, Error> {
    let mut st_scope = Scoped::new(st, release_statement);
    let st = &mut *st_scope;
    let ran = 'try_2: {
        if params.len() as u64 != st.parameter_count() as u64 {
            break 'try_2 Err(Error::Usage);
        }
        for i in 0..params.len() as u64 {
            match st.bind((i + 1) as u32, &params[i as usize]) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
        }
        let mut columns: Vec<ColSpec> = Vec::new();
        let mut described = false;
        let mut ncols: u32 = 0;
        let mut rows: Vec<OutRow> = Vec::new();
        let mut retained: u64 = 0;
        while matches!(
            match step_owned(st, db) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            },
            StepResult::Row
        ) {
            if !described {
                columns = match statement_columns(st) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                ncols = st.column_count();
                described = true;
            }
            let mut cells = Vec::with_capacity(ncols as u64 as usize);
            let mut row = bare_row();
            row.ord = rows.len() as u64 + 1;
            for c in 0..ncols {
                let cell = (match st.column(c) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                })
                .clone();
                match charge_limit(&mut row.bytes, 32 + binding_bytes(&cell), max_retained) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                cells.push(cell);
            }
            match charge_limit(&mut retained, row.bytes, max_retained) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            row.vals = cells;
            rows.push(row);
        }
        if !described {
            columns = match statement_columns(st) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
        }
        Ok((columns, rows))
    };
    let cancelled = 'try_3: {
        if ran.is_err() {
            match cancel_draining_on_owner(st, db) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            }
        }
        Ok(())
    };
    let finished = finish_on_owner(st, db);
    if let Err(undo) = cancelled {
        return Err(undo);
    }
    match ran {
        Err(e) => Err(e),
        Ok((columns, rows)) => {
            if let Err(e) = finished {
                return Err(e);
            }
            let n = rows.len() as u64;
            let outcome = Outcome {
                rows: n,
                peak_rows: n,
                plan: Plan::NoTable,
                changes: db.changes(),
                total_changes: db.total_changes(),
                last_insert_rowid: db.last_insert_rowid(),
                used_outer: false,
                used_non_trig_outer: false,
                ran: false,
            };
            Ok(RowSet {
                columns,
                rows,
                outcome,
            })
        }
    }
}

pub fn returning_params_with_cap(
    db: &mut Database,
    sql: &str,
    params: &[OwnedVal],
    max_retained: u64,
) -> Result<RowSet, Error> {
    clear_pager_err(&mut db.session.pager);
    if params.len() > 32_766 {
        return Err(Error::ResourceLimit);
    }
    let st = db.prepare(sql)?;
    returning_stmt_with_cap(db, st, params, max_retained)
}

impl Database {
    /// Execute a single statement (including `INSERT`/`UPDATE`/`DELETE ... RETURNING`)
    /// with positional `?` and `?NNN` bindings (exact arity required), collecting
    /// all emitted rows and stepping all the way to `.Done` before returning.
    /// Receiving a `.Row` is not a commit acknowledgment, so this drains through
    /// `.Done`, calls `finish_on_owner`, and releases the statement on every exit.
    /// Fails with the primary error if binding, stepping, retention accounting, or
    /// completion fails, discarding any partial rows.
    pub fn returning_params(&mut self, sql: &str, params: &[OwnedVal]) -> Result<RowSet, Error> {
        returning_params_with_cap(self, sql, params, MAX_RETAINED)
    }
}

impl Database {
    /// Execute a single parameterless statement (including `INSERT`/`UPDATE`/`DELETE ... RETURNING`)
    /// and collect all emitted rows through `.Done`. Equivalent to `db.returning_params(sql, [])`.
    pub fn returning(&mut self, sql: &str) -> Result<RowSet, Error> {
        self.returning_params(sql, &[])
    }
}

pub fn rollback_preserving_ext(db: &mut Database) {
    let saved_ext = db.session.pager.err_ext;
    match db.exec("ROLLBACK") {
        Ok(_) | Err(_) => {}
    }
    db.session.pager.err_ext = saved_ext;
}

impl Database {
    /// Run `body` inside an explicit `BEGIN` transaction on `db`.
    ///
    /// Commits on normal return from `body` (including closure-local `return`) and
    /// yields its value. Rolls back via `defer` on any failure or early exit that
    /// bypasses `COMMIT`, ignoring any error from `ROLLBACK` so the primary error
    /// is preserved. If `COMMIT` fails while the transaction stays open, rolls back
    /// and propagates the `COMMIT` error.
    ///
    /// Transactions do not nest: calling `transaction` while one is already open
    /// fails with `Error.Transaction` from `BEGIN` before arming rollback,
    /// leaving the outer transaction untouched. Use SQL `SAVEPOINT` for nested
    /// scopes. If `body` manually ends the transaction via `COMMIT` or `ROLLBACK`,
    /// a normal return fails `Error.Transaction` on the trailing `COMMIT`, while
    /// a failing `body` skips the redundant `ROLLBACK`.
    #[inline]
    pub fn transaction<T, E: From<Error>>(
        &mut self,
        mut body: impl FnMut(&mut Database) -> Result<T, E>,
    ) -> Result<T, E> {
        let _ = self.exec("BEGIN")?;
        let mut committed = false;
        let result: Result<T, E> = (|| {
            let value = body(self)?;
            let _ = self.exec("COMMIT")?;
            committed = true;
            Ok(value)
        })();
        if !committed && self.is_in_transaction() {
            rollback_preserving_ext(self);
        }
        result
    }
}

impl Database {
    /// Run `body` inside an explicit `BEGIN IMMEDIATE` transaction on `db`,
    /// acquiring the write lock upfront before `body` executes. Follows the same
    /// commit, rollback-on-exit, error-preservation, and non-nesting rules as
    /// `Database.transaction`.
    #[inline]
    pub fn transaction_immediate<T, E: From<Error>>(
        &mut self,
        mut body: impl FnMut(&mut Database) -> Result<T, E>,
    ) -> Result<T, E> {
        let _ = self.exec("BEGIN IMMEDIATE")?;
        let mut committed = false;
        let result: Result<T, E> = (|| {
            let value = body(self)?;
            let _ = self.exec("COMMIT")?;
            committed = true;
            Ok(value)
        })();
        if !committed && self.is_in_transaction() {
            rollback_preserving_ext(self);
        }
        result
    }
}

/// Owned typed results are independent of the database lifetime. Missing cells
/// return None; a present SQL NULL is Some(OwnedVal.Null). Text preserves bytes.
#[derive(Debug)]
pub struct RowSet {
    pub columns: Vec<ColSpec>,
    pub rows: Vec<OutRow>,
    pub outcome: Outcome,
}

impl RowSet {
    #[inline]
    pub fn len(&self) -> u64 {
        self.rows.len() as u64
    }
}

impl RowSet {
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

impl RowSet {
    /// Return a read view of row `row`, or `.None` when out of bounds.
    #[inline]
    pub fn get(&self, row: u64) -> Option<&OutRow> {
        self.rows.get(row as usize)
    }
}

impl RowSet {
    pub fn cell(&self, row: u64, column: u64) -> Option<&OwnedVal> {
        if row >= self.rows.len() as u64 {
            return None;
        }
        self.rows[row as usize].vals.get(column as usize)
    }
}

/// Number anonymous placeholders in source order before the statement is split
/// into nested query arenas. No value is ever interpolated into SQL. Quoted
/// strings, identifiers and comments all use the ordinary lexer.
pub fn number_params(sql: &str, count: u64, hash_key: SipKey) -> Result<Str, Error> {
    if sql.len() > 1_048_576 || count > 32_766 {
        return Err(Error::ResourceLimit);
    }
    let plan = number_slots_with_key(sql.as_bytes(), hash_key)?;
    if plan.count as u64 != count {
        return Err(Error::Usage);
    }
    let mut result = Str::new();
    let mut start: u64 = 0;
    for &site in plan.uses.iter() {
        result.push_str(&raw_text(
            sql.as_bytes(),
            Token {
                kind: TK_IDENT,
                off: start,
                len: site.at - start,
            },
        ));
        result.push_str(&heme_rt::text(&[&"?", &(site.slot.raw + 1)]));
        start = site.end;
    }
    result.push_str(&raw_text(
        sql.as_bytes(),
        Token {
            kind: TK_IDENT,
            off: start,
            len: sql.len() as u64 - start,
        },
    ));
    Ok(result)
}

impl Parser<'_> {
    pub fn parameter(&mut self, t: Token) -> Result<u64, Error> {
        let n = self.take();
        if n.kind != TK_NUM || n.off != tok_after(t) {
            return Err(Error::Usage);
        }
        let i: u64 = parse_u64(&span_text(self.b, n)).unwrap_or(0);
        if i == 0 || i > self.params.len() as u64 {
            return Err(Error::Usage);
        }
        Ok(i - 1)
    }
}

pub fn statement_with_key(
    sql: &str,
    params: &[OwnedVal],
    hash_key: SipKey,
) -> Result<Query, Error> {
    if params.is_empty() {
        parse_select(sql)
    } else {
        parse_bound(&number_params(sql, params.len() as u64, hash_key)?, params)
    }
}

/// Precondition: `s` was loaded or constructed with the same `hash_key`.
pub fn dispatch_with_key(
    p: &mut Pager,
    s: &Schema,
    sql: &str,
    params: &[OwnedVal],
    mode: Run<'_>,
    hash_key: SipKey,
    rel: &mut Relation,
    out: &mut Output,
) -> Result<Outcome, Error> {
    let mut q = statement_with_key(sql, params, hash_key)?;
    let mut env = Scope {
        tables: Vec::new(),
        retained: 0,
        statements: 0,
        params,
        hash_key,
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
    run_query(p, &mut q, s, &mut env, mode, rel, out)
}

/// Prove that binding a new integer only changes the filter's literal.
/// Test the parsed operands before binding folds the comparison. A repeated
/// ?1, a parameter inside a subquery, or a computed `-?` must not qualify.
pub fn point_filter(q: &Query) -> bool {
    let Some(slot) = q.parameter else {
        return false;
    };
    let Some(filter) = q.filter else {
        return false;
    };
    let ExprKind::Bin(cmp) = q.exprs[filter.raw as usize].kind else {
        return false;
    };
    cmp.op == CMP_EQ
        && (cmp.lhs.raw == slot.raw || cmp.rhs.raw == slot.raw)
        && q.sources.len() == 1
        && q.sources[0].sql.is_empty()
        && q.ctes.is_empty()
        && q.arms.is_empty()
        && q.subqueries.is_empty()
}

/// A direct read compiled once into the prepared form. The caller's
/// parameters are its bindings and every result row belongs to the caller.
#[derive(Debug)]
pub struct DirectRead {
    pub sql: Str,
    pub stamp: SchemaStamp,
    pub arity: u32,
    pub uses_clock: bool,
    pub columns: Vec<ColSpec>,
    pub plan: Box<SelectPlan>,
}

/// Only a rowid equality is worth a cached plan here: every other direct
/// read reports the access path its general execution chooses.
pub fn compile_direct(s: &mut Session, sql: &str, arity: u64) -> Result<Option<DirectRead>, Error> {
    let params = number_slots_with_key(sql.as_bytes(), s.hash_key)?;
    if params.count as u64 != arity {
        return Ok(None);
    }
    let Some(cat) = &s.catalog else {
        return Err(Error::Corrupt);
    };
    let slots = SlotSource {
        uses: &params.uses,
        base: Some(0),
    };
    let mut q = empty_query();
    read_syntax_into(
        sql.as_bytes(),
        tokenize(sql.as_bytes())?,
        &[],
        Some(slots),
        SyntaxUse::Direct,
        &mut q,
    )?;
    let mut fragments: Vec<ReadFragment> = Vec::new();
    let CompiledRead { columns, plan } = compile_read(
        &mut s.pager,
        &cat.schema,
        &mut q,
        slots.uses,
        &mut fragments,
    )?;
    let Some(BoundPlan { head, storage }) = plan else {
        return Ok(None);
    };
    if !matches!(head.access, PlanAccess::RowidEq) {
        return Ok(None);
    }
    let uses_clock = query_uses_clock(&q) || fragments_use_clock(&fragments);
    strip_plan_query(&mut q);
    let bound = Box::new(SelectPlan {
        query: q,
        narrow: head.narrow,
        source: head.source,
        storage,
        access: head.access,
        range: FastRange {
            table: 0,
            root: 0,
            count: 0,
            need: 0,
            fields: [RangeField {
                slot: RANGE_ROWID,
                affinity: Affinity::Integer,
            }; 32],
        },
    });
    Ok(Some(DirectRead {
        sql: sql.to_text(),
        stamp: schema_stamp(s),
        arity: params.count,
        uses_clock,
        columns,
        plan: bound,
    }))
}

/// The same plan and connection frame as a prepared step, pulled to completion.
pub fn direct_read(
    p: &mut Pager,
    schema: &Schema,
    d: &DirectRead,
    values: &[OwnedVal],
    frames: &mut Vec<ReadCursor>,
    rel: &mut Relation,
) -> Result<Outcome, Error> {
    stamp_sql_clock_if(p, d.uses_clock);
    let bound = &*d.plan;
    for c in d.columns.iter() {
        rel.cols.push(c.clone());
    }
    session_frame(frames, &bound.source, MAX_RETAINED);
    let started = start_frame(p, schema, bound, values, &mut frames[0]);
    if let Err(e) = started {
        stop_frame(&mut frames[0]);
        return Err(e);
    }
    let plan = if let ScanResume::Point(key) = frames[0].resume {
        Plan::RowidSeek(key)
    } else {
        Plan::RowidRange(frames[0].walk.range)
    };
    let pulled = 'try_4: {
        let t = match cursor_table(schema, &bound.source, &bound.storage) {
            Ok(v) => v,
            Err(e) => break 'try_4 Err(e),
        };
        let mut cells: Vec<OwnedVal> = Vec::new();
        while matches!(
            match pull_next(
                p,
                schema,
                &bound.query,
                values,
                t,
                &mut frames[0],
                &mut cells
            ) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            },
            StepResult::Row
        ) {
            let mut row = bare_row();
            row.ord = 1;
            for v in cells.iter() {
                match charge(&mut row.bytes, 32 + binding_bytes(v)) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
            }
            match charge(&mut rel.retained, row.bytes) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            row.vals = cells;
            rel.rows.push(row);
            cells = Vec::new();
        }
        Ok(())
    };
    stop_frame(&mut frames[0]);
    if let Err(e) = pulled {
        return Err(e);
    }
    watch_lease(p)?;
    let n = rel.rows.len() as u64;
    Ok(Outcome {
        plan,
        rows: n,
        peak_rows: n,
        changes: p.sql.changes,
        total_changes: p.sql.total_changes,
        last_insert_rowid: p.sql.last_insert_rowid,
        used_outer: false,
        used_non_trig_outer: false,
        ran: false,
    })
}

pub fn typed_query(
    db: &mut Database,
    sql: &str,
    params: &[OwnedVal],
    rel: &mut Relation,
    out: &mut Output,
) -> Result<Outcome, Error> {
    ensure_fresh_session_in(&mut db.session, &db.shm)?;
    fts_flush(&mut db.session)?;
    if db.session.pager.files.shm.is_some() && db.shm.is_empty() && db.shm_tried.is_none() {
        sync_shm_map(db);
    }
    fresh_catalog(&mut db.session)?;
    let Some(cat) = &db.session.catalog else {
        return Err(Error::Corrupt);
    };
    if db.session.frame_owner == 0
        && db.session.pager.fast_paths
        && !db.reads.is_empty()
        && db.reads[0].stamp == schema_stamp(&db.session)
        && db.reads[0].sql == *sql
        && db.reads[0].arity as u64 == params.len() as u64
    {
        return direct_read(
            &mut db.session.pager,
            &cat.schema,
            &db.reads[0],
            params,
            &mut db.session.frame,
            rel,
        );
    }
    let mut q = statement_with_key(sql, params, db.session.hash_key)?;
    let remember = !params.is_empty()
        && sql.len() <= 4096
        && q.sources.len() == 1
        && q.sources[0].sql.is_empty()
        && q.ctes.is_empty()
        && q.arms.is_empty()
        && q.subqueries.is_empty();
    let mut env = Scope {
        tables: Vec::new(),
        retained: 0,
        statements: 0,
        params,
        hash_key: db.session.hash_key,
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
    let result = {
        let mode = Run {
            destination: Destination::Typed,
            trusted_indexes: db.session.trusted,
            header: false,
            pull: false,
            exists_only: false,
            depth: 0,
            key_proj: KeyProj::None,
            pushed: PushedRef::Absent,
        };
        run_query(
            &mut db.session.pager,
            &mut q,
            &cat.schema,
            &mut env,
            mode,
            rel,
            out,
        )
    }?;
    if db.session.pager.fast_paths
        && remember
        && rel.rowids_presence == RowidsPresence::Required
        && (matches!(result.plan, Plan::RowidSeek(_)) || matches!(result.plan, Plan::RowidRange(_)))
    {
        // The answer is already complete. A plan that cannot be built
        // leaves the next call on this general path.
        let made = compile_direct(&mut db.session, sql, params.len() as u64);
        match made {
            Ok(Some(read)) => {
                db.reads.clear();
                db.reads.push(read);
            }
            _ => {}
        }
    }
    Ok(result)
}

#[inline]
pub fn sql_starts_with_pragma(sql: &str) -> bool {
    let first = lex_at(sql.as_bytes(), 0);
    tok_is(sql.as_bytes(), first, "PRAGMA")
}

pub fn pragma_query_params(
    db: &mut Database,
    sql: &str,
    params: &[OwnedVal],
) -> Result<RowSet, Error> {
    if !params.is_empty() {
        clear_pager_err(&mut db.session.pager);
        return Err(Error::Usage);
    }
    returning_params_with_cap(db, sql, params, MAX_RETAINED)
}

pub fn write_rowset_tsv(rs: &RowSet, header: bool, fd: i32) -> Result<Outcome, Error> {
    let mut out = Output::memory();
    if header && !rs.rows.is_empty() && !rs.columns.is_empty() {
        for k in 0..rs.columns.len() as u64 {
            if k > 0 {
                put_byte(&mut out, b'\t')?;
            }
            put_bytes(&mut out, rs.columns[k as usize].name.as_bytes())?;
        }
        put_byte(&mut out, b'\n')?;
    }
    for row in rs.rows.iter() {
        render_row_vals(row, &mut out)?;
    }
    out.publish(fd)?;
    Ok(rs.outcome)
}

impl Database {
    /// Execute a single `SELECT`, `VALUES`, `WITH ... SELECT`, or `PRAGMA` statement
    /// with `?`, `?NNN`, and named parameter bindings (`PRAGMA` takes zero bindings).
    /// Arity mismatches are errors, including an extra argument. One argument reused
    /// in an inner `SELECT` has the same index.
    pub fn query_params(&mut self, sql: &str, params: &[OwnedVal]) -> Result<RowSet, Error> {
        if sql_starts_with_pragma(sql) {
            return pragma_query_params(self, sql, params);
        }
        let result: Result<_, Error> = (|| {
            clear_pager_err(&mut self.session.pager);
            db_check_active_entry(self)?;
            let active = self.active_readers != 0 || self.active_writer != 0;
            let saved_clock = save_sql_clock(&self.session.pager);
            let result: Result<_, Error> = (|| {
                let mut result = relation();
                let mut sink = Output::memory();
                let outcome = typed_query(self, sql, params, &mut result, &mut sink)?;
                finish_read_rules(&mut self.session, outcome);
                if !matches!(outcome.plan, Plan::NoTable) {
                    ss_page_access(&mut self.session);
                }
                let Relation { cols, rows, .. } = result;
                Ok(RowSet {
                    columns: cols,
                    rows,
                    outcome,
                })
            })();
            {
                if active {
                    restore_sql_clock(&mut self.session.pager, saved_clock);
                }
                if matches!(self.session.pager.phase, Phase::Poisoned)
                    || !in_transaction(&self.session.pager)
                {
                    release_session_locks(&mut self.session);
                }
            }
            result
        })();
        if result.is_err() {
            signal_poison(self);
        }
        result
    }
}

impl Database {
    /// Execute a single parameterless `SELECT`, `VALUES`, `WITH ... SELECT`, or `PRAGMA` statement.
    pub fn query(&mut self, sql: &str) -> Result<RowSet, Error> {
        self.query_params(sql, &[])
    }
}

impl Database {
    /// Publishes raw TSV only after the bound query (`SELECT`/`VALUES`/`WITH`/`PRAGMA`) and final
    /// snapshot check succeed. The descriptor belongs to the caller and remains open, even on failure.
    pub fn write_tsv_params(
        &mut self,
        sql: &str,
        params: &[OwnedVal],
        header: bool,
        fd: i32,
    ) -> Result<Outcome, Error> {
        if sql_starts_with_pragma(sql) {
            clear_pager_err(&mut self.session.pager);
            if fd < 0 {
                return Err(Error::Usage);
            }
            let rs = pragma_query_params(self, sql, params)?;
            return write_rowset_tsv(&rs, header, fd);
        }
        let result: Result<_, Error> = (|| {
            clear_pager_err(&mut self.session.pager);
            db_check_active_entry(self)?;
            if fd < 0 {
                return Err(Error::Usage);
            }
            let active = self.active_readers != 0 || self.active_writer != 0;
            let saved_clock = save_sql_clock(&self.session.pager);
            let result: Result<_, Error> = (|| {
                ensure_fresh_session_in(&mut self.session, &self.shm)?;
                fts_flush(&mut self.session)?;
                if self.session.pager.files.shm.is_some()
                    && self.shm.is_empty()
                    && self.shm_tried.is_none()
                {
                    sync_shm_map(self);
                }
                fresh_catalog(&mut self.session)?;
                let Some(cat) = &self.session.catalog else {
                    return Err(Error::Corrupt);
                };
                let mut rows = relation();
                let mut out = Output::memory();
                let mode = Run {
                    destination: Destination::Tsv,
                    header,
                    trusted_indexes: self.session.trusted,
                    pull: false,
                    exists_only: false,
                    depth: 0,
                    key_proj: KeyProj::None,
                    pushed: PushedRef::Absent,
                };
                let result = {
                    let hash_key = self.session.hash_key;
                    dispatch_with_key(
                        &mut self.session.pager,
                        &cat.schema,
                        sql,
                        params,
                        mode,
                        hash_key,
                        &mut rows,
                        &mut out,
                    )
                }?;
                finish_read_rules(&mut self.session, result);
                if !matches!(result.plan, Plan::NoTable) {
                    ss_page_access(&mut self.session);
                }
                out.publish(fd)?;
                Ok(result)
            })();
            {
                if active {
                    restore_sql_clock(&mut self.session.pager, saved_clock);
                }
                if matches!(self.session.pager.phase, Phase::Poisoned)
                    || !in_transaction(&self.session.pager)
                {
                    release_session_locks(&mut self.session);
                }
            }
            result
        })();
        if result.is_err() {
            signal_poison(self);
        }
        result
    }
}

impl Database {
    pub fn write_tsv(&mut self, sql: &str, header: bool, fd: i32) -> Result<Outcome, Error> {
        self.write_tsv_params(sql, &[], header, fd)
    }
}
