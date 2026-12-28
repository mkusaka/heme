use super::*;

// Stage 1 spine acceptance for session.blood: the script driver, controls,
// schema changes and the program cache, with every row written below the
// SQL layer (DML is the Stage 2 leaf).
pub fn ss_t_run_with(dir: &str, sql: &str, mode: WalClose) -> Result<Str, Error> {
    let path = Str::from(format!("{dir}/out"));
    let fd = fs::open(&path, OpenHow::Truncate).map_err(|_| Error::Io)?;
    let raw = fd.raw;
    let ran = execute_script_with(&Str::from(format!("{dir}/db")), sql, false, raw, dir, mode);
    close_quiet(Fd { raw });
    let _ = ran?;
    let bytes = fs::read(&path).map_err(|_| Error::Io)?;
    Ok(bytes_to_str(&bytes).unwrap_or_else(|_| Str::lit("<bad>")))
}

pub fn ss_t_run(dir: &str, sql: &str) -> Result<Str, Error> {
    ss_t_run_with(dir, sql, WalClose::Checkpoint)
}

pub fn ss_t_out(dir: &str) -> Result<u64, Error> {
    let bytes = fs::read(&Str::from(format!("{dir}/out"))).map_err(|_| Error::Io)?;
    Ok(bytes.len() as u64)
}

/// The log's length; switching to WAL leaves no log until the first commit.
pub fn ss_t_wal(dir: &str) -> Result<u64, Error> {
    if !fs::exists(&Str::from(format!("{dir}/db-wal"))).map_err(|_| Error::Io)? {
        return Ok(0);
    }
    let bytes = fs::read(&Str::from(format!("{dir}/db-wal"))).map_err(|_| Error::Io)?;
    Ok(bytes.len() as u64)
}

pub fn ss_t_text(s: &str) -> OwnedVal {
    let mut v: Vec<u8> = Vec::new();
    v.extend_from_slice(s.as_bytes());
    OwnedVal::Text(v)
}

/// Commit rows (id, id * 10, 'n<id>') for ids first..last into table name
/// through the tree editor, one autocommit transaction.
pub fn ss_t_fill(dir: &str, name: &str, first: i64, last: i64) -> Result<(), Error> {
    let mut s = write_session(&Str::from(format!("{dir}/db")), dir)?;
    let filled = 'try_1: {
        match begin(&mut s.pager, Transaction::Auto) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        let Some(cat) = &s.catalog else {
            break 'try_1 Err(Error::Corrupt);
        };
        let ti = match ss_table(cat, name) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        let spec = &cat.trees[cat.tables[ti as usize].primary.raw as usize];
        let mut row = Bytes::new();
        let mut id = first;
        while id <= last {
            let vals: Vec<OwnedVal> = vec![
                OwnedVal::Int(id),
                OwnedVal::Int(id * 10),
                ss_t_text(&Str::from(format!("n{id}"))),
            ];
            match put_record(&vals, id, &spec.slots, &mut row) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match change_cell(
                &mut s.pager,
                spec,
                Change::Add(Key::Rowid(id), &row),
                &mut s.tree,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            id += 1;
        }
        match commit_session(&mut s) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        }
        Ok(())
    };
    close_session(s);
    if let Err(e) = filled {
        return Err(e);
    };
    Ok(())
}

pub fn ss_t_fails(dir: &str, sql: &str) -> Result<Error, Error> {
    let ran = ss_t_run(dir, sql);
    if let Err(e) = &ran {
        return Ok(*e);
    }
    Err(Error::Corrupt)
}

/// The names of the secondaries an UPDATE program maintains, in order.
pub fn ss_t_indexes(cat: &Catalog, prog: &Program) -> Str {
    let mut out = Str::new();
    if let ProgramBody::Update(m) = &prog.body {
        for &t in m.indexes.iter() {
            if let TreeKind::Secondary(ix) = cat.trees[t.raw as usize].kind {
                let name = &cat.schema.indexes[ix.raw as usize].name;
                out = Str::from(format!("{out}{name};"));
            }
        }
    }
    out
}

#[test]
fn windows_wal_writers_keep_the_main_lock_pin_an_idle_index_and_refuse_invalid_or_live_ones()
-> TestResult {
    if target_os() as u8 != 2 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("wal-lock")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        assert_eq!(
            &*ss_t_run(dir, "CREATE TABLE t(x); PRAGMA journal_mode=WAL")?,
            "wal\n"
        );
        assert!(!fs::exists(&Str::from(format!("{dir}/db-shm")))?);
        {
            let db = Database::open_writer(&Str::from(format!("{dir}/db")), dir)?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("INSERT INTO t VALUES(37)")?;
            assert!(matches!(
                ss_t_fails(dir, "INSERT INTO t VALUES(38)")?,
                Error::Busy
            ));
        }
        assert!(!fs::exists(&Str::from(format!("{dir}/db-shm")))?);
        fs::write(&Str::from(format!("{dir}/db-shm")), &[])?;
        assert!(matches!(
            ss_t_fails(dir, "INSERT INTO t VALUES(39)")?,
            Error::Busy
        ));
        fs::remove(&Str::from(format!("{dir}/db-shm")))?;
        // A 32 KiB idle index is refused to readers and while live, pinned exclusively
        // across locking_mode=NORMAL without poisoning, and invalidated on write.
        fs::write(&Str::from(format!("{dir}/db-shm")), &published_three())?;
        {
            assert!(
                (match 'try_2: {
                    let ro = match Database::open(&Str::from(format!("{dir}/db"))) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Database::close(ro);
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::Busy),
                })
            );
            let peer = fs::open(&Str::from(format!("{dir}/db-shm")), OpenHow::ReadWrite)?;
            let _peer_guard = Scoped::new(peer, close_quiet);
            assert!(guard_try_slot(
                peer.raw,
                FlockMode::RangeShared {
                    start: GUARD_SQLITE_SHM_DMS,
                    len: 1
                }
            )?);
            assert!(matches!(
                ss_t_fails(dir, "INSERT INTO t VALUES(40)")?,
                Error::Busy
            ));
        }
        {
            let db = Database::open_writer(&Str::from(format!("{dir}/db")), dir)?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert!(
                matches!(db.session.pager.lease.access, Access::Exclusive)
                    && matches!(db.session.pager.lease.guard, Guard::IdleLocked)
            );
            assert!(matches!(sample_published(&mut db.session.pager)?, None));
            assert!(wr_text(db, "PRAGMA locking_mode=EXCLUSIVE", "exclusive")?);
            assert!(wr_text(db, "PRAGMA locking_mode=NORMAL", "normal")?);
            assert!(!matches!(db.session.pager.phase, Phase::Poisoned));
            assert!(
                matches!(db.session.pager.lease.access, Access::Exclusive)
                    && matches!(db.session.pager.lease.guard, Guard::IdleLocked)
            );
            assert!(matches!(
                ss_t_fails(dir, "INSERT INTO t VALUES(41)")?,
                Error::Busy
            ));
            let _ = db.exec("INSERT INTO t VALUES(5)")?;
        }
        assert!(ww_index_idle(&Str::from(format!("{dir}/db-shm")))?);
        // The pre-existing -shm stays on disk after close, so reader-opened scripts
        // stay refused until an exclusive writer retires WAL mode.
        assert!(matches!(
            ss_t_fails(dir, "SELECT sum(x) FROM t")?,
            Error::Busy
        ));
        {
            let db = Database::open_writer(&Str::from(format!("{dir}/db")), dir)?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert_eq!(wr_int(db, "SELECT sum(x) FROM t")?, 42);
            assert!(wr_text(db, "PRAGMA journal_mode=DELETE", "delete")?);
        }
        assert!(!fs::exists(&Str::from(format!("{dir}/db-shm")))?);
        Ok(())
    }
}

#[test]
fn windows_wal_statements_use_held_files_but_commits_and_checkpoints_reject_replacements()
-> TestResult {
    if !matches!(target_os(), Os::Windows) {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("wal-names")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        {
            let db = Database::open_writer(&path, dir)?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("PRAGMA journal_mode=WAL; CREATE TABLE t(x); INSERT INTO t VALUES(1); BEGIN IMMEDIATE")?;
            fs::rename(&path, &Str::from(format!("{dir}/old")))?;
            fs::write(&path, &[])?;
            assert_eq!(
                db.exec_params("INSERT INTO t VALUES(?)", &[OwnedVal::Int(2)])?,
                1
            );
            assert_eq!(wr_int(db, "SELECT sum(x) FROM t")?, 3);
            assert!(matches!(db.exec("COMMIT"), Err(Error::Busy)));
            let _ = db.exec("ROLLBACK")?;
            assert_eq!(fs::read(&path)?.len() as u64, 0);
            fs::remove(&path)?;
            fs::rename(&Str::from(format!("{dir}/old")), &path)?;
        }
        {
            let db = Database::open_writer(&path, dir)?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert_eq!(wr_int(db, "SELECT sum(x) FROM t")?, 1);
            fs::rename(
                &Str::from(format!("{path}-wal")),
                &Str::from(format!("{dir}/old-wal")),
            )?;
            fs::write(&Str::from(format!("{path}-wal")), &[])?;
            assert_eq!(wr_int(db, "SELECT sum(x) FROM t")?, 1);
            assert!(matches!(
                check_read_lease(&db.session.pager),
                Err(Error::Busy)
            ));
            assert!(matches!(
                db.exec_params("INSERT INTO t VALUES(?)", &[OwnedVal::Int(3)]),
                Err(Error::Busy)
            ));
            assert!(matches!(
                checkpoint(&mut db.session.pager, Checkpoint::Truncate),
                Err(Error::Busy)
            ));
            assert_eq!(fs::read(&Str::from(format!("{path}-wal")))?.len() as u64, 0);
            fs::remove(&Str::from(format!("{path}-wal")))?;
            fs::rename(
                &Str::from(format!("{dir}/old-wal")),
                &Str::from(format!("{path}-wal")),
            )?;
            assert_eq!(wr_int(db, "SELECT sum(x) FROM t")?, 1);
            Ok(())
        }
    }
}

#[test]
fn session_idlelocked_index_returns_none_from_sample_published_and_release_exclusive_follows_shared_wal_support()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "PRAGMA journal_mode=WAL; CREATE TABLE t(x); INSERT INTO t VALUES(1)",
        )?;
        fs::write("/db-shm", &published_three())?;
        let s = writer_session(acquire("/db", Access::Exclusive, "/")?)?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        assert!(
            matches!(s.pager.lease.access, Access::Exclusive)
                && matches!(s.pager.lease.guard, Guard::IdleLocked)
        );
        let none = no_shm_maps();
        let mut none_scope = Scoped::new(none, drop_shm_maps);
        let none = &mut *none_scope;
        assert!(matches!(sample_published(&mut s.pager)?, None));
        assert!(matches!(sample_published_mapped(&mut s.pager, none)?, None));
        assert!(matches!(sample_published_in(&mut s.pager, none)?, None));
        s.pager.lock_exclusive_mode = true;
        release_exclusive(s)?;
        assert!(!matches!(s.pager.phase, Phase::Poisoned) && !s.pager.lock_exclusive_mode);
        if shared_wal_supported() {
            assert!(
                matches!(s.pager.lease.access, Access::SharedWriter)
                    && matches!(s.pager.lease.guard, Guard::Live(_))
            );
            assert!(matches!(sample_published(&mut s.pager)?, Some(_)));
            Ok(())
        } else {
            assert!(
                matches!(s.pager.lease.access, Access::Exclusive)
                    && matches!(s.pager.lease.guard, Guard::IdleLocked)
            );
            assert!(matches!(sample_published(&mut s.pager)?, None));
            Ok(())
        }
    }
}

#[test]
fn session_select_pragma_reads_header_only_user_version_and_no_op_scripts() -> TestResult {
    let tmp = TempDir::with_prefix("w3-sel")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    // An empty script and a read of a missing database create nothing.
    assert_eq!(&*ss_t_run(dir, " ; ;")?, "");
    assert_eq!(
        &*ss_t_run(dir, "PRAGMA user_version; PRAGMA page_count")?,
        "0\n0\n"
    );
    assert!(!fs::exists(&Str::from(format!("{dir}/db")))?);
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT, name TEXT)"
        )?,
        ""
    );
    ss_t_fill(dir, "t", 1, 5)?;
    assert_eq!(&*ss_t_run(dir, "SELECT name FROM t WHERE id=3")?, "n3\n");
    assert_eq!(
        &*ss_t_run(
            dir,
            "SELECT count(*), sum(v) FROM t; SELECT name FROM t WHERE v>30 ORDER BY id"
        )?,
        "5\t150\nn4\nn5\n"
    );
    assert_eq!(&*ss_t_run(dir, "PRAGMA journal_mode=WAL")?, "wal\n");
    let base = ss_t_wal(dir)?;
    // Pure reads, an empty transaction and a header read publish nothing.
    assert_eq!(
        &*ss_t_run(
            dir,
            "SELECT 1; BEGIN; COMMIT; SAVEPOINT a; RELEASE a; PRAGMA user_version"
        )?,
        "1\n0\n"
    );
    assert_eq!(ss_t_wal(dir)?, base);
    // A header-only change is one page-1 frame (keep -wal to inspect size and truncation).
    assert_eq!(
        &*ss_t_run_with(
            dir,
            "PRAGMA user_version=7; PRAGMA user_version",
            WalClose::Keep
        )?,
        "7\n"
    );
    assert_eq!(
        ss_t_wal(dir)?,
        (if base == 0 { WAL_HEADER_LEN } else { base }) + 24 + 4096
    );
    assert_eq!(
        &*ss_t_run_with(
            dir,
            "PRAGMA application_id=9; PRAGMA application_id; PRAGMA schema_version",
            WalClose::Keep
        )?,
        "9\n1\n"
    );
    assert_eq!(
        ss_t_wal(dir)?,
        (if base == 0 { WAL_HEADER_LEN } else { base }) + 2 * (24 + 4096)
    );
    assert_eq!(
        &*ss_t_run_with(dir, "PRAGMA wal_checkpoint(TRUNCATE)", WalClose::Keep)?,
        "0\t0\t0\n"
    );
    assert!(fs::exists(&Str::from(format!("{dir}/db-wal")))? && ss_t_wal(dir)? == 0);
    assert_eq!(
        &*ss_t_run(
            dir,
            "PRAGMA journal_mode=DELETE; PRAGMA journal_mode; SELECT count(*) FROM t"
        )?,
        "delete\ndelete\n5\n"
    );
    assert!(!fs::exists(&Str::from(format!("{dir}/db-wal")))?);
    Ok(())
}

#[test]
fn session_read_only_scripts_stay_read_only_and_writers_take_the_lease_first() -> TestResult {
    assert!(script_access("") == ScriptAccess::Empty);
    assert!(script_access(" ;; ") == ScriptAccess::Empty);
    assert!(
        script_access("SELECT 1; PRAGMA user_version; PRAGMA journal_mode=WAL")
            == ScriptAccess::Read
    );
    assert!(script_access("SELECT 1; PRAGMA user_version=3") == ScriptAccess::Write);
    assert!(script_access("SELECT 1; BEGIN") == ScriptAccess::Read);
    assert!(script_access("BEGIN DEFERRED; SELECT 1; COMMIT") == ScriptAccess::Read);
    assert!(script_access("SAVEPOINT s; SELECT 1; ROLLBACK TO s; RELEASE s") == ScriptAccess::Read);
    assert!(script_access("SELECT 1; BEGIN IMMEDIATE") == ScriptAccess::Write);
    assert!(script_access("SELECT 1; BEGIN EXCLUSIVE") == ScriptAccess::Write);
    assert!(script_access("BEGIN; INSERT INTO t VALUES(1); COMMIT") == ScriptAccess::Write);
    assert!(script_access("WITH a AS (SELECT 1) SELECT * FROM a; VALUES(2)") == ScriptAccess::Read);
    {
        let tmp = TempDir::with_prefix("w3-ro")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        assert_eq!(
            &*ss_t_run(
                dir,
                "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT, name TEXT)"
            )?,
            ""
        );
        let r = open_session(
            &Str::from(format!("{dir}/db")),
            "SELECT 1",
            dir,
            ScriptAccess::Read,
        )?;
        let reader = matches!(r.pager.lease.access, Access::Reader);
        close_session(r);
        assert!(reader);
        let w = open_session(
            &Str::from(format!("{dir}/db")),
            "CREATE TABLE u(x)",
            dir,
            ScriptAccess::Write,
        )?;
        let writer = matches!(w.pager.lease.access, Access::Exclusive);
        close_session(w);
        assert!(writer);
        // An idempotent journal mode request is a read; a real switch writes.
        assert!(!ss_mode_change(
            "PRAGMA journal_mode=DELETE",
            MainMode::Rollback
        ));
        assert!(ss_mode_change(
            "SELECT 1; PRAGMA journal_mode=WAL",
            MainMode::Rollback
        ));
        Ok(())
    }
}

#[test]
fn session_nested_transactions_case_insensitive_marks_staging_and_eof_rollback() -> TestResult {
    let tmp = TempDir::with_prefix("w3-tx")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(&*ss_t_run(dir, "CREATE TABLE t(x)")?, "");
    let names = "SELECT name FROM sqlite_schema ORDER BY name";
    // ROLLBACK TO and RELEASE pick the latest equal name, ignoring case.
    assert_eq!(
        &*ss_t_run(
            dir,
            &Str::from(format!(
                "BEGIN; CREATE TABLE a(x); SAVEPOINT s1; CREATE TABLE b(x); SAVEPOINT S1; CREATE TABLE c(x); ROLLBACK TO s1; RELEASE s1; {names}; COMMIT"
            ))
        )?,
        "a\nb\nt\n"
    );
    assert_eq!(&*ss_t_run(dir, names)?, "a\nb\nt\n");
    assert!(matches!(
        ss_t_fails(dir, "BEGIN; BEGIN")?,
        Error::Transaction
    ));
    assert!(matches!(ss_t_fails(dir, "COMMIT")?, Error::Transaction));
    assert!(matches!(ss_t_fails(dir, "ROLLBACK")?, Error::Transaction));
    assert!(matches!(
        ss_t_fails(dir, "BEGIN; RELEASE nope")?,
        Error::Transaction
    ));
    // EOF rolls back an open transaction.
    assert_eq!(&*ss_t_run(dir, "BEGIN; CREATE TABLE d(x)")?, "");
    assert_eq!(&*ss_t_run(dir, names)?, "a\nb\nt\n");
    // An outer SAVEPOINT is a transaction its RELEASE commits.
    assert_eq!(
        &*ss_t_run(dir, "SAVEPOINT o; CREATE TABLE e(x); RELEASE o")?,
        ""
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "SAVEPOINT o; CREATE TABLE f(x); ROLLBACK TO o; RELEASE o"
        )?,
        ""
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "SAVEPOINT o; SAVEPOINT p; CREATE TABLE g(x); RELEASE p; ROLLBACK"
        )?,
        ""
    );
    assert_eq!(&*ss_t_run(dir, names)?, "a\nb\ne\nt\n");
    // Results evaluated before a later ROLLBACK are still delivered.
    assert_eq!(
        &*ss_t_run(
            dir,
            "BEGIN; CREATE TABLE h(x); SELECT count(*) FROM sqlite_schema WHERE name='h'; ROLLBACK; SELECT 2"
        )?,
        "1\n2\n"
    );
    assert_eq!(
        &*ss_t_run(dir, "SELECT count(*) FROM sqlite_schema WHERE name='h'")?,
        "0\n"
    );
    // An error discards every staged result and the open transaction,
    // but keeps earlier autocommit publications.
    assert!(matches!(
        ss_t_fails(
            dir,
            "SELECT 1; CREATE TABLE i(x); BEGIN; CREATE TABLE j(x); SELECT 2; BOGUS"
        )?,
        Error::Sql(_)
    ));
    assert_eq!(ss_t_out(dir)?, 0);
    assert_eq!(
        &*ss_t_run(
            dir,
            "SELECT group_concat(name) FROM sqlite_schema WHERE name IN ('i','j')"
        )?,
        "i\n"
    );
    // 64 named marks hold; the 65th is refused.
    let mut marks = Str::lit("BEGIN");
    for k in 0u64..64 {
        marks = Str::from(format!("{marks}; SAVEPOINT m{k}"));
    }
    assert_eq!(&*ss_t_run(dir, &Str::from(format!("{marks}; COMMIT")))?, "");
    assert!(matches!(
        ss_t_fails(dir, &Str::from(format!("{marks}; SAVEPOINT extra")))?,
        Error::ResourceLimit
    ));
    Ok(())
}

#[test]
fn session_create_and_drop_if_not_exists_no_ops_autoindex_refusal_index_build_and_vacuum()
-> TestResult {
    let tmp = TempDir::with_prefix("w3-ddl")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT, name TEXT); CREATE TABLE u(a TEXT PRIMARY KEY, b INT UNIQUE)"
        )?,
        ""
    );
    assert_eq!(&*ss_t_run(dir, "PRAGMA schema_version")?, "2\n");
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE IF NOT EXISTS u(z); DROP TABLE IF EXISTS nope; DROP INDEX IF EXISTS nope; PRAGMA schema_version"
        )?,
        "2\n"
    );
    // Stock refuses a reserved name before it looks for an existing object.
    assert!(matches!(
        ss_t_fails(
            dir,
            "CREATE INDEX IF NOT EXISTS sqlite_autoindex_u_1 ON u(a)"
        )?,
        Error::Sql(_)
    ));
    assert!(matches!(
        ss_t_fails(dir, "CREATE TABLE u(z)")?,
        Error::Constraint
    ));
    assert!(matches!(
        ss_t_fails(dir, "DROP TABLE nope")?,
        Error::NotFound
    ));
    assert!(matches!(
        ss_t_fails(dir, "DROP INDEX sqlite_autoindex_u_1")?,
        Error::Unsupported
    ));
    assert!(matches!(
        ss_t_fails(dir, "CREATE VIEW v AS SELECT 1 FROM other.t")?,
        Error::Unsupported
    ));
    assert_eq!(&*ss_t_run(dir, "CREATE VIEW v AS SELECT 1")?, "");
    assert_eq!(&*ss_t_run(dir, "SELECT * FROM v; DROP VIEW v")?, "1\n");
    assert!(matches!(
        ss_t_fails(dir, "VACUUM INTO 'x'")?,
        Error::Unsupported
    ));
    assert_eq!(
        &*ss_t_run(
            dir,
            "SELECT name FROM sqlite_schema WHERE tbl_name='u' ORDER BY name"
        )?,
        "sqlite_autoindex_u_1\nsqlite_autoindex_u_2\nu\n"
    );
    ss_t_fill(dir, "t", 1, 400)?;
    // The new index is built from current rows and read inside its own transaction.
    assert_eq!(
        &*ss_t_run(
            dir,
            "BEGIN; CREATE INDEX t_v ON t(v); SELECT id FROM t INDEXED BY t_v WHERE v=30; COMMIT"
        )?,
        "3\n"
    );
    assert_eq!(
        &*ss_t_run(dir, "SELECT count(*) FROM t INDEXED BY t_v WHERE v>=1000")?,
        "301\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "DROP TABLE u; DROP INDEX t_v; SELECT name FROM sqlite_schema"
        )?,
        "t\n"
    );
    let freed = ss_t_run(dir, "PRAGMA freelist_count")?;
    assert!(freed != "0\n");
    assert_eq!(
        &*ss_t_run(
            dir,
            "VACUUM MAIN; PRAGMA freelist_count; SELECT count(*), sum(v) FROM t"
        )?,
        "0\n400\t802000\n"
    );
    assert!(matches!(
        ss_t_fails(dir, "BEGIN; VACUUM MAIN")?,
        Error::Transaction
    ));
    Ok(())
}

#[test]
fn session_program_cache_hits_misses_rebinds_invalidates_by_epoch_and_evicts() -> TestResult {
    let tmp = TempDir::with_prefix("w3-cache")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT, name TEXT)"
        )?,
        ""
    );
    ss_t_fill(dir, "t", 1, 20)?;
    let mut s = write_session(&Str::from(format!("{dir}/db")), dir)?;
    let mut out = Output::memory();
    let got = 'try_3: {
        let q = "SELECT name FROM t WHERE id=3";
        let _ = match read_statement(&mut s, q, false, &mut out) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        assert_eq!(s.programs.entries.len() as u64, 1);
        let epoch = s.pager.schema_epoch;
        assert!(matches!(
            match cache_match(&s.programs, q, epoch, &[]) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            },
            Some(_)
        ));
        assert!(matches!(
            match cache_match(&s.programs, "SELECT name FROM t WHERE id=4", epoch, &[]) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            },
            None
        ));
        assert!(matches!(
            match cache_match(&s.programs, "select name FROM t WHERE id=3", epoch, &[]) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            },
            None
        ));
        let _ = match read_statement(&mut s, q, false, &mut out) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        assert_eq!(s.programs.entries.len() as u64, 1);
        assert!(&out.buf == b"n3\nn3\n");
        let Some(cat) = &s.catalog else {
            break 'try_3 Err(Error::Corrupt);
        };
        assert!(cat.epoch == epoch);
        // The point form keeps one integer hole that each execution rebinds.
        let point = match compile("SELECT name FROM t WHERE id=?", cat, &[OwnedVal::Int(3)]) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        assert!(point.holes.len() == 1 && (&point.key)[0] == SS_POINT);
        match bind_slots(&point, "", &[OwnedVal::Int(4)], &mut s.exec) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        out.buf.clear();
        let mut rel = relation();
        let _ = match read_program(
            &mut s.pager,
            cat,
            &point,
            &mut s.exec,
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
            &mut rel,
            &mut out,
        ) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        assert!(&out.buf == b"n4\n");
        assert!(matches!(
            bind_slots(&point, "", &[ss_t_text("4")], &mut s.exec),
            Err(Error::Usage)
        ));
        assert!(matches!(
            bind_slots(&point, "", &[], &mut s.exec),
            Err(Error::Usage)
        ));
        cache_put(&mut s.programs, epoch, point);
        assert!(matches!(
            match cache_match(
                &s.programs,
                "SELECT name FROM t WHERE id=?",
                epoch,
                &[OwnedVal::Int(9)]
            ) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            },
            Some(_)
        ));
        assert!(matches!(
            match cache_match(&s.programs, "SELECT name FROM t WHERE id=?", epoch, &[]) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            },
            None
        ));
        // A publication without a schema change keeps the programs.
        let _ = match execute_one(&mut s, "PRAGMA user_version=5", false, &mut out) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        let Some(now) = &s.catalog else {
            break 'try_3 Err(Error::Corrupt);
        };
        let kept = now.epoch;
        assert!(kept == s.pager.schema_epoch);
        assert!(matches!(
            match cache_match(&s.programs, q, kept, &[]) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            },
            Some(_)
        ));
        // A schema change invalidates every program of the old epoch.
        let _ = match execute_one(&mut s, "CREATE TABLE z(x)", false, &mut out) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        let Some(next) = &s.catalog else {
            break 'try_3 Err(Error::Corrupt);
        };
        assert!(next.epoch != kept);
        assert!(matches!(
            match cache_match(&s.programs, q, next.epoch, &[]) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            },
            None
        ));
        // Eight slots and the shared budget bound the cache.
        for k in 0u64..12 {
            let _ = match read_statement(
                &mut s,
                &Str::from(format!("SELECT name FROM t WHERE id={k}")),
                false,
                &mut out,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
        }
        assert!((s.programs.entries.len() as u64) <= SS_SLOTS && s.programs.retained <= SS_BUDGET);
        let mut live = 0u64;
        for e in s.programs.entries.iter() {
            if matches!(e, Some(_)) {
                live += 1;
            }
        }
        assert_eq!(live, SS_SLOTS);
        // Long text runs but is never cached.
        let mut pad = Str::lit("x");
        while (pad.len() as u64) <= SS_KEY_TEXT {
            pad = Str::from(format!("{pad}{pad}"));
        }
        let long = Str::from(format!("SELECT name FROM t WHERE id=1 AND name <> '{pad}'"));
        let before = s.programs.retained;
        let _ = match read_statement(&mut s, &long, false, &mut out) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        assert_eq!(s.programs.retained, before);
        cache_clear(&mut s.programs);
        assert!(s.programs.entries.is_empty() && s.programs.retained == 0);
        Ok(())
    };
    out.release();
    close_session(s);
    if let Err(e) = got {
        return Err(e.into());
    };
    Ok(())
}

#[test]
fn session_rolled_back_ddl_invalidates_cached_programs() -> TestResult {
    let tmp = TempDir::with_prefix("w3-ddlrb")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT, name TEXT)"
        )?,
        ""
    );
    ss_t_fill(dir, "t", 1, 3)?;
    assert_eq!(
        &*ss_t_run(
            dir,
            "BEGIN; CREATE TABLE k(a); SELECT count(*) FROM k; ROLLBACK; SELECT count(*) FROM t"
        )?,
        "0\n3\n"
    );
    assert!(matches!(
        ss_t_fails(
            dir,
            "BEGIN; CREATE TABLE k(a); SELECT count(*) FROM k; ROLLBACK; SELECT count(*) FROM k"
        )?,
        Error::NotFound
    ));
    assert_eq!(
        &*ss_t_run(
            dir,
            "SAVEPOINT a; DROP TABLE t; SAVEPOINT b; ROLLBACK TO a; SELECT count(*) FROM t; RELEASE a"
        )?,
        "3\n"
    );
    Ok(())
}

#[test]
fn session_update_compiles_the_slot_skipping_index_set() -> TestResult {
    let tmp = TempDir::with_prefix("w3-skip")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE m(id INTEGER PRIMARY KEY, a INT, b INT, c INT); CREATE INDEX ia ON m(a); CREATE INDEX ib ON m(b); CREATE INDEX iab ON m(a, b)"
        )?,
        ""
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE w(k INT PRIMARY KEY, x INT, y INT) WITHOUT ROWID; CREATE INDEX wx ON w(x)"
        )?,
        ""
    );
    let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
    let checked = 'try_4: {
        let Some(cat) = &s.catalog else {
            break 'try_4 Err(Error::Corrupt);
        };
        assert_eq!(
            &*ss_t_indexes(
                cat,
                &(match compile("UPDATE m SET a=1 WHERE id=2", cat, &[]) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                })
            ),
            "ia;iab;"
        );
        assert_eq!(
            &*ss_t_indexes(
                cat,
                &(match compile("UPDATE m SET b=b+1, b=2", cat, &[]) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                })
            ),
            "ib;iab;"
        );
        assert_eq!(
            &*ss_t_indexes(
                cat,
                &(match compile("UPDATE m SET c=1", cat, &[]) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                })
            ),
            ""
        );
        // Every rowid secondary ends with the rowid locator.
        assert_eq!(
            &*ss_t_indexes(
                cat,
                &(match compile("UPDATE m SET id=id+10", cat, &[]) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                })
            ),
            "ia;ib;iab;"
        );
        assert_eq!(
            &*ss_t_indexes(
                cat,
                &(match compile("UPDATE m SET rowid=3 WHERE c=1", cat, &[]) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                })
            ),
            "ia;ib;iab;"
        );
        assert_eq!(
            &*ss_t_indexes(
                cat,
                &(match compile("UPDATE w SET y=1", cat, &[]) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                })
            ),
            ""
        );
        assert_eq!(
            &*ss_t_indexes(
                cat,
                &(match compile("UPDATE w SET k=1 WHERE x=2", cat, &[]) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                })
            ),
            "wx;"
        );
        let del = match compile("DELETE FROM m WHERE id=-4", cat, &[]) {
            Ok(v) => v,
            Err(e) => break 'try_4 Err(e),
        };
        assert!(del.holes.len() == 1 && (&del.key)[0] == SS_OPERAND);
        assert!(matches!(
            compile("SELECT * FROM m", cat, &[OwnedVal::Int(1)]),
            Err(_)
        ));
        assert!(matches!(
            compile("SELECT a FROM m WHERE id=?", cat, &[OwnedVal::Int(1)]),
            Ok(_)
        ));
        assert!(matches!(
            compile("UPDATE m SET a=1", cat, &[OwnedVal::Int(1)]),
            Err(Error::Usage)
        ));
        Ok(())
    };
    close_session(s);
    if let Err(e) = checked {
        return Err(e.into());
    };
    Ok(())
}

pub fn ss_t_stream(dir: &str, sql: &str) -> Result<Str, Error> {
    let fd =
        fs::open(&Str::from(format!("{dir}/stream")), OpenHow::Truncate).map_err(|_| Error::Io)?;
    let raw = fd.raw;
    let db = Database::open(&Str::from(format!("{dir}/db")));
    let ran = match db {
        Ok(mut d) => {
            let r = d.write_tsv(sql, false, raw);
            Database::close(d);
            r
        }
        Err(e) => Err(e),
    };
    close_quiet(Fd { raw });
    if let Err(e) = ran {
        return Err(e);
    }
    let bytes = fs::read(&Str::from(format!("{dir}/stream"))).map_err(|_| Error::Io)?;
    Ok(bytes_to_str(&bytes).unwrap_or_else(|_| Str::lit("<bad>")))
}

#[test]
fn session_database_reads_committed_state_while_a_session_sees_its_own_edits() -> TestResult {
    let tmp = TempDir::with_prefix("w3-db")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT, name TEXT)"
        )?,
        ""
    );
    ss_t_fill(dir, "t", 1, 4)?;
    assert_eq!(&*ss_t_stream(dir, "SELECT name FROM t WHERE id=2")?, "n2\n");
    assert_eq!(
        &*ss_t_run(
            dir,
            "BEGIN; CREATE TABLE fresh(x); SELECT count(*) FROM sqlite_schema; ROLLBACK"
        )?,
        "2\n"
    );
    assert_eq!(
        &*ss_t_stream(dir, "SELECT count(*) FROM sqlite_schema")?,
        "1\n"
    );
    Ok(())
}

#[test]
fn session_execute_script_and_execute_script_in_agree_and_refuse_bad_descriptors() -> TestResult {
    let tmp = TempDir::with_prefix("w3-script")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT, name TEXT)"
        )?,
        ""
    );
    ss_t_fill(dir, "t", 1, 3000)?;
    let big = ss_t_run(dir, "SELECT name, v FROM t ORDER BY v DESC")?;
    assert!(big.len() > 30000 && big.starts_with("n3000\t30000\n"));
    let fd =
        fs::open(&Str::from(format!("{dir}/plain")), OpenHow::Truncate).map_err(|_| Error::Io)?;
    let raw = fd.raw;
    let ran = execute_script(
        &Str::from(format!("{dir}/db")),
        "SELECT name, v FROM t ORDER BY v DESC",
        false,
        raw,
    );
    close_quiet(Fd { raw });
    let done = match ran {
        Ok(v) => v,
        Err(e) => return Err(e.into()),
    };
    assert_eq!(done.rows, 3000);
    let plain = fs::read(&Str::from(format!("{dir}/plain")))?;
    assert!(&plain == big.as_bytes());
    assert!(matches!(
        execute_script(&Str::from(format!("{dir}/db")), "SELECT 1", false, -1),
        Err(Error::Usage)
    ));
    assert_eq!(&*ss_t_run(dir, "SELECT 1 AS one")?, "1\n");
    Ok(())
}

#[test]
fn session_commit_of_unproved_evidence_drops_the_committed_counts_insert_savepoint_rollback_to_commit_indexed_delete()
-> TestResult {
    let tmp = TempDir::with_prefix("w3-facts")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY, k INT); CREATE INDEX ix ON t(k); INSERT INTO t VALUES(1,1),(2,2),(3,3)"
        )?,
        ""
    );
    // A fresh writer admits Ready counts: bucket 5 is empty. The INSERT
    // forks working counts, ROLLBACK TO makes them unproved, and the
    // COMMIT must not resurrect the admitted counts that miss k=5.
    let sql = "BEGIN; INSERT INTO t VALUES(4,5); SAVEPOINT a; INSERT INTO t VALUES(5,6); ROLLBACK TO a; COMMIT; DELETE FROM t WHERE k=5 RETURNING id; SELECT id,k FROM t ORDER BY id";
    assert_eq!(&*ss_t_run(dir, sql)?, "4\n1\t1\n2\t2\n3\t3\n");
    // The same sequence with RELEASE instead of ROLLBACK TO keeps exact counts.
    assert_eq!(
        &*ss_t_run(
            dir,
            "BEGIN; INSERT INTO t VALUES(4,5); SAVEPOINT a; INSERT INTO t VALUES(5,6); RELEASE a; COMMIT; DELETE FROM t WHERE k=5 RETURNING id; DELETE FROM t WHERE k=6 RETURNING id; SELECT count(*) FROM t"
        )?,
        "4\n5\n3\n"
    );
    // An outer SAVEPOINT committed by RELEASE after an inner ROLLBACK TO.
    assert_eq!(
        &*ss_t_run(
            dir,
            "SAVEPOINT o; INSERT INTO t VALUES(7,9); SAVEPOINT i; ROLLBACK TO i; RELEASE o; DELETE FROM t WHERE k=9 RETURNING id"
        )?,
        "7\n"
    );
    Ok(())
}

#[test]
fn session_multi_byte_utf_8_table_and_index_names_never_split_a_character() -> TestResult {
    let tmp = TempDir::with_prefix("w3-utf8")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE \"éééé\"(a INT); INSERT INTO \"éééé\" VALUES (42); SELECT a FROM \"éééé\""
        )?,
        "42\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE INDEX \"日本語\" ON \"éééé\"(a); SELECT a FROM \"éééé\" INDEXED BY \"日本語\" WHERE a=42"
        )?,
        "42\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE IF NOT EXISTS \"éééé\"(a INT); DROP INDEX \"日本語\"; SELECT count(*) FROM sqlite_schema"
        )?,
        "1\n"
    );
    assert!(matches!(
        ss_t_fails(dir, "CREATE TABLE SQLITE_x(a)")?,
        Error::Sql(_)
    ));
    assert!(matches!(
        ss_t_fails(dir, "CREATE TABLE IF NOT EXISTS sqlite_x(a)")?,
        Error::Sql(_)
    ));
    Ok(())
}

#[test]
fn session_integer_operand_programs_i64_min_cold_and_warm_non_integer_literals_miss_the_cache()
-> TestResult {
    let tmp = TempDir::with_prefix("w3-operand")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT); INSERT INTO t VALUES (-9223372036854775808, 10), (1, 20), (2, 30)"
        )?,
        ""
    );
    // Cold: the first operand statement of the script.
    assert_eq!(
        &*ss_t_run(
            dir,
            "DELETE FROM t WHERE id = -9223372036854775808; SELECT id, v FROM t"
        )?,
        "1\t20\n2\t30\n"
    );
    // Warm: the same skeleton was compiled with another integer first.
    assert_eq!(
        &*ss_t_run(
            dir,
            "INSERT INTO t VALUES (-9223372036854775808, 11); DELETE FROM t WHERE id = 1; DELETE FROM t WHERE id = -9223372036854775808; SELECT id FROM t"
        )?,
        "2\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "INSERT INTO t VALUES (-9223372036854775808, 11); UPDATE t SET v = 5 WHERE id = 2; UPDATE t SET v = 6 WHERE id = -9223372036854775808; SELECT id, v FROM t"
        )?,
        "-9223372036854775808\t6\n2\t5\n"
    );
    // A warmed integer program never takes 5.0, 5.5 or 1e20 as its operand.
    assert_eq!(
        &*ss_t_run(
            dir,
            "INSERT INTO t VALUES (5, 10); UPDATE t SET v = 20 WHERE id = 5; UPDATE t SET v = 30 WHERE id = 5.0; SELECT v FROM t WHERE id = 5"
        )?,
        "30\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "DELETE FROM t WHERE id = 7; DELETE FROM t WHERE id = 5.5; DELETE FROM t WHERE id = 1e20; SELECT count(*) FROM t WHERE id = 5"
        )?,
        "1\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "DELETE FROM t WHERE id = 7; DELETE FROM t WHERE id = 5.0; SELECT count(*) FROM t WHERE id = 5"
        )?,
        "0\n"
    );
    Ok(())
}

#[test]
fn session_create_validates_the_whole_statement_before_if_not_exists_and_before_any_schema_row()
-> TestResult {
    let tmp = TempDir::with_prefix("w3-ddlcheck")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(dir, "CREATE TABLE t(a INT); CREATE INDEX ix ON t(a)")?,
        ""
    );
    assert!(matches!(
        ss_t_fails(dir, "CREATE TABLE IF NOT EXISTS t ()")?,
        Error::Sql(_)
    ));
    assert!(matches!(
        ss_t_fails(dir, "CREATE INDEX IF NOT EXISTS ix ON missing(a)")?,
        Error::NotFound
    ));
    assert!(ss_t_fails(dir, "CREATE INDEX IF NOT EXISTS ix ON t(missing)")? != Error::Corrupt);
    assert!(matches!(
        ss_t_fails(dir, "CREATE TABLE c1(a INT CHECK (1 +))")?,
        Error::Sql(_)
    ));
    for &sql in [
        "CREATE TABLE c2(a INT CHECK (missing > 0))",
        "CREATE TABLE c3(a INT CHECK (count(*) > 0))",
        "CREATE TABLE c4(a INT CHECK ((SELECT 1)))",
        "CREATE TABLE c5(a INT CHECK (a > ?))",
    ]
    .iter()
    {
        let e = ss_t_fails(dir, sql)?;
        assert!(!matches!(e, Error::Corrupt));
    }
    // Nothing reached sqlite_schema and the cookie never moved.
    assert_eq!(
        &*ss_t_run(
            dir,
            "SELECT group_concat(name) FROM sqlite_schema; PRAGMA schema_version"
        )?,
        "t,ix\n2\n"
    );
    // A -- comment may end a multiline CHECK just before its parenthesis.
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE c6(a INT CHECK (a > 0 -- positive\n)); INSERT INTO c6 VALUES (1); SELECT a FROM c6"
        )?,
        "1\n"
    );
    assert!(matches!(
        ss_t_fails(dir, "INSERT INTO c6 VALUES (0)")?,
        Error::Constraint
    ));
    Ok(())
}

#[test]
fn session_insert_column_lists_may_name_with_values_or_select() -> TestResult {
    let tmp = TempDir::with_prefix("w3-with")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(id INT, with INT); INSERT INTO t(id, with) VALUES (1, 2); SELECT id, with FROM t"
        )?,
        "1\t2\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "INSERT INTO main.t (with, id) SELECT 4, 3; INSERT INTO t(id, with) VALUES (5, 6); SELECT sum(id), sum(with) FROM t"
        )?,
        "9\t12\n"
    );
    Ok(())
}

#[test]
fn session_commit_refuses_with_busy_when_the_database_name_was_replaced_mid_transaction()
-> TestResult {
    let tmp = TempDir::with_prefix("w3-lease")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(&*ss_t_run(dir, "CREATE TABLE t(x)")?, "");
    let mut s = write_session(&Str::from(format!("{dir}/db")), dir)?;
    let mut out = Output::memory();
    let staged = 'try_5: {
        let _ = match execute_one(&mut s, "BEGIN", false, &mut out) {
            Ok(v) => v,
            Err(e) => break 'try_5 Err(e),
        };
        let _ = match execute_one(&mut s, "PRAGMA user_version=3", false, &mut out) {
            Ok(v) => v,
            Err(e) => break 'try_5 Err(e),
        };
        let _ = match execute_one(&mut s, "SELECT count(*) FROM t", false, &mut out) {
            Ok(v) => v,
            Err(e) => break 'try_5 Err(e),
        };
        Ok(())
    };
    fs::rename(
        &Str::from(format!("{dir}/db")),
        &Str::from(format!("{dir}/moved")),
    )?;
    fs::write(&Str::from(format!("{dir}/db")), &[])?;
    let committed = execute_one(&mut s, "COMMIT", false, &mut out);
    out.release();
    close_session(s);
    assert!(matches!(staged, Ok(_)));
    assert!(matches!(committed, Err(Error::Busy)));
    let moved = fs::read(&Str::from(format!("{dir}/moved")))?;
    assert_eq!(be32(&moved, 60)?, 0);
    assert_eq!(fs::read(&Str::from(format!("{dir}/db")))?.len() as u64, 0);
    Ok(())
}

#[test]
fn session_ss_restamp_updates_slots_in_place_drops_stale_epochs_and_preserves_hand_and_retained_bytes()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let mut s = write_session("/db", "/")?;
        let mut out = Output::memory();
        let got = 'try_6: {
            let _ = match execute_one(
                &mut s,
                "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT)",
                false,
                &mut out,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            let _ = match execute_one(&mut s, "INSERT INTO t VALUES(1, 10)", false, &mut out) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            let _ = match execute_one(&mut s, "INSERT INTO t VALUES(2, 20)", false, &mut out) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            let _ = match execute_one(&mut s, "SELECT v FROM t WHERE id=1", false, &mut out) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            assert!(s.programs.probe.capacity() > 0);
            let Some(cat) = &s.catalog else {
                break 'try_6 Err(Error::Corrupt);
            };
            let from_epoch = cat.epoch;
            let stale_epoch = Epoch {
                raw: from_epoch.raw + 99,
            };
            let mut stale = match compile("SELECT v FROM t WHERE id=2", cat, &[]) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            stale.epoch = stale_epoch;
            let stale_bytes = ss_program_bytes(&stale);
            s.programs.entries.push(Some(stale));
            s.programs.retained += stale_bytes;
            s.programs.hand = 2;
            let live_before = s.programs.entries.len() as u64;
            let retained_before = s.programs.retained;
            let next_epoch = Epoch {
                raw: from_epoch.raw + 1,
            };
            ss_restamp(&mut s, from_epoch, next_epoch);
            assert_eq!(s.programs.entries.len() as u64, live_before);
            assert_eq!(s.programs.hand, 2);
            assert_eq!(s.programs.retained, retained_before - stale_bytes);
            assert!(matches!(
                s.programs.entries[(live_before - 1) as usize],
                None
            ));
            assert!(matches!(
                match cache_find(
                    &mut s.programs,
                    "INSERT INTO t VALUES(3, 30)",
                    next_epoch,
                    &[]
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                },
                Some(_)
            ));
            assert!(matches!(
                match cache_find(
                    &mut s.programs,
                    "SELECT v FROM t WHERE id=1",
                    next_epoch,
                    &[]
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                },
                Some(_)
            ));
            assert!(matches!(
                match cache_find(
                    &mut s.programs,
                    "SELECT v FROM t WHERE id=2",
                    next_epoch,
                    &[]
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                },
                None
            ));
            Ok(())
        };
        out.release();
        close_session(s);
        if let Err(e) = got {
            return Err(e.into());
        };
        Ok(())
    }
}

pub fn ss_t_same_key(a: SipKey, b: SipKey) -> bool {
    a.hash13(b"bsqlite-key-check-1") == b.hash13(b"bsqlite-key-check-1")
        && a.hash24(b"bsqlite-key-check-2") == b.hash24(b"bsqlite-key-check-2")
        && a.hash13_le(0x0123_4567_89ab_cdef, 8) == b.hash13_le(0x0123_4567_89ab_cdef, 8)
}

pub fn ss_t_same_val(a: &OwnedVal, b: &OwnedVal) -> bool {
    match a {
        OwnedVal::Null => matches!(b, OwnedVal::Null),
        OwnedVal::Int(x) => matches!(b, OwnedVal::Int(y) if *x == *y),
        OwnedVal::Real(x) => matches!(b, OwnedVal::Real(y) if (*x).to_bits() == (*y).to_bits()),
        OwnedVal::Text(x) => matches!(b, OwnedVal::Text(y) if x == y),
        OwnedVal::Blob(x) => matches!(b, OwnedVal::Blob(y) if x == y),
    }
}

pub fn ss_t_same_rows(a: &RowSet, b: &RowSet) -> bool {
    if a.rows.len() != b.rows.len() {
        return false;
    }
    for r in 0u64..a.rows.len() as u64 {
        let ra = &a.rows[r as usize].vals;
        let rb = &b.rows[r as usize].vals;
        if ra.len() != rb.len() {
            return false;
        }
        for c in 0u64..ra.len() as u64 {
            if !ss_t_same_val(&ra[c as usize], &rb[c as usize]) {
                return false;
            }
        }
    }
    true
}

pub fn ss_t_stream_db(db: &mut Database, out_path: &str, sql: &str) -> Result<Str, Error> {
    let fd = fs::open(out_path, OpenHow::Truncate).map_err(|_| Error::Io)?;
    let raw = fd.raw;
    let ran = db.write_tsv(sql, false, raw);
    close_quiet(Fd { raw });
    if let Err(e) = ran {
        return Err(e);
    }
    let bytes = fs::read(out_path).map_err(|_| Error::Io)?;
    Ok(bytes_to_str(&bytes).unwrap_or_else(|_| Str::lit("<bad>")))
}

pub fn ss_t_populate_keyed(db: &mut Database) -> Result<(), Error> {
    let _ = db.exec("CREATE TABLE items(id INTEGER PRIMARY KEY, grp TEXT, tag TEXT, val INT)")?;
    let _ = db.exec("CREATE TABLE labels(id INTEGER PRIMARY KEY, name TEXT)")?;
    let _ = db.exec("CREATE TABLE tags(tag TEXT, weight INT)")?;
    let _ = db.exec("CREATE TABLE wanted(id INT)")?;
    let _ = db.exec("INSERT INTO items VALUES (1, 'alpha', 't1', 10), (2, 'beta', 't2', 20), (100, 'alpha', 't1', 30), (70000, 'gamma', 't2', 40), (140000, 'beta', 't1', 50), (250000, 'alpha', 't3', 60)")?;
    let _ = db.exec("INSERT INTO labels VALUES (1, 'one'), (70000, 'seventy-k'), (250000, 'quarter-m'), (500000, 'missing')")?;
    let _ = db.exec("INSERT INTO tags VALUES ('t1', 3), ('t2', 7), ('t9', 99)")?;
    let _ = db.exec("INSERT INTO wanted VALUES (1), (70000), (250000), (400000), (999999)")?;
    Ok(())
}

#[test]
fn database_open_with_key_and_session_of_with_key_seed_session_exec_and_pager_hash_key()
-> TestResult {
    let k1 = SipKey::from_bytes([
        0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff,
        0x01,
    ]);
    let k2 = SipKey::from_bytes([
        0xf0, 0xe1, 0xd2, 0xc3, 0xb4, 0xa5, 0x96, 0x87, 0x78, 0x69, 0x5a, 0x4b, 0x3c, 0x2d, 0x1e,
        0x0f,
    ]);
    let zero = default_hash_key();
    assert!(!ss_t_same_key(k1, zero));
    assert!(!ss_t_same_key(k2, zero));
    assert!(!ss_t_same_key(k1, k2));
    {
        let tmp = TempDir::with_prefix("bsqlite-key")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        {
            let db = Database::open_memory_rw()?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert!(ss_t_same_key(db.session.hash_key, zero));
            assert!(ss_t_same_key(db.session.exec.hash_key, zero));
            assert!(ss_t_same_key(db.session.pager.hash_key, zero));
            assert!(!ss_t_same_key(db.session.pager.hash_key, k1));
            assert!(!ss_t_same_key(db.session.hash_key, k1));
        }
        {
            let db = Database::open_memory_rw_with_key(k1)?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert!(ss_t_same_key(db.session.hash_key, k1));
            assert!(ss_t_same_key(db.session.exec.hash_key, k1));
            assert!(ss_t_same_key(db.session.pager.hash_key, k1));
        }
        {
            let db = Database::open_memory_with_key(&[], Access::Exclusive, k2)?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert!(ss_t_same_key(db.session.hash_key, k2));
            assert!(ss_t_same_key(db.session.exec.hash_key, k2));
            assert!(ss_t_same_key(db.session.pager.hash_key, k2));
        }
        assert!(
            (match 'try_7: {
                let d = match Database::open_memory_with_key(&[], Access::Reader, k1) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                Database::close(d);
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Usage),
            })
        );
        assert!(
            (match 'try_8: {
                let d = match Database::open_memory_with_key(&[], Access::SharedWriter, k1) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                Database::close(d);
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Usage),
            })
        );
        {
            let db = Database::open_rw_with_key(&Str::from(format!("{dir}/rw.db")), k1)?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert!(ss_t_same_key(db.session.hash_key, k1));
            assert!(ss_t_same_key(db.session.exec.hash_key, k1));
            assert!(ss_t_same_key(db.session.pager.hash_key, k1));
            let _ = db.exec(
                "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT); INSERT INTO t VALUES (1, 42)",
            )?;
        }
        let img = fs::read(&Str::from(format!("{dir}/rw.db")))?;
        assert!(!img.is_empty());
        {
            let db = Database::open_memory_with_key(&img, Access::Reader, k2)?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert!(ss_t_same_key(db.session.hash_key, k2));
            assert!(ss_t_same_key(db.session.exec.hash_key, k2));
            assert!(ss_t_same_key(db.session.pager.hash_key, k2));
        }
        {
            let db = Database::open_with_key(&Str::from(format!("{dir}/rw.db")), k2)?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert!(ss_t_same_key(db.session.hash_key, k2));
            assert!(ss_t_same_key(db.session.exec.hash_key, k2));
            assert!(ss_t_same_key(db.session.pager.hash_key, k2));
        }
        {
            let db = Database::open_writer_with_key(&Str::from(format!("{dir}/w.db")), dir, k1)?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert!(ss_t_same_key(db.session.hash_key, k1));
            assert!(ss_t_same_key(db.session.exec.hash_key, k1));
            assert!(ss_t_same_key(db.session.pager.hash_key, k1));
            assert!(!db.session.trusted);
        }
        {
            let db = Database::open_writer_trusted_with_key(
                &Str::from(format!("{dir}/rw.db")),
                dir,
                k2,
            )?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert!(ss_t_same_key(db.session.hash_key, k2));
            assert!(ss_t_same_key(db.session.exec.hash_key, k2));
            assert!(ss_t_same_key(db.session.pager.hash_key, k2));
            assert!(db.session.trusted);
        }
        {
            let db = Database::open_rw_trusted_with_key(&Str::from(format!("{dir}/rw.db")), k1)?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert!(ss_t_same_key(db.session.hash_key, k1));
            assert!(ss_t_same_key(db.session.exec.hash_key, k1));
            assert!(ss_t_same_key(db.session.pager.hash_key, k1));
            assert!(db.session.trusted);
        }
        {
            let db = Database::open(&Str::from(format!("{dir}/rw.db")))?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert!(ss_t_same_key(db.session.hash_key, zero));
            assert!(ss_t_same_key(db.session.exec.hash_key, zero));
            assert!(ss_t_same_key(db.session.pager.hash_key, zero));
        }
        assert!(
            (match 'try_9: {
                let s = match write_session_trusted_with_key(
                    &Str::from(format!("{dir}/rw.db")),
                    "bad\x00scratch",
                    k1,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                };
                close_session(s);
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Usage),
            })
        );
        {
            let mut p = acquire_memory(&img, Access::Reader)?;
            let cat = match read_catalog_with_key(&mut p, VisibilityAt::Current, k1) {
                Ok(v) => v,
                Err(e) => {
                    Pager::close(p);
                    return Err(e.into());
                }
            };
            let s = session_of_with_key(p, cat, empty_evidence(), k1);
            assert!(ss_t_same_key(s.hash_key, k1));
            assert!(ss_t_same_key(s.exec.hash_key, k1));
            assert!(ss_t_same_key(s.pager.hash_key, k1));
            let cat_ok = match &s.catalog {
                Some(c) => ss_t_same_key(c.schema.hash_key, k1),
                None => false,
            };
            assert!(cat_ok);
            close_session(s);
        }
        {
            let mut p = acquire_memory(&img, Access::Reader)?;
            let cat = match read_catalog(&mut p, VisibilityAt::Current) {
                Ok(v) => v,
                Err(e) => {
                    Pager::close(p);
                    return Err(e.into());
                }
            };
            let s = session_of(p, cat, empty_evidence());
            assert!(ss_t_same_key(s.hash_key, zero));
            assert!(ss_t_same_key(s.exec.hash_key, zero));
            assert!(ss_t_same_key(s.pager.hash_key, zero));
            close_session(s);
            Ok(())
        }
    }
}

#[test]
fn keyed_database_exercises_partial_wal_checkpoint_and_overflow_freelist_paths() -> TestResult {
    let k1 = SipKey::from_bytes([
        0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff,
        0x01,
    ]);
    {
        let tmp = TempDir::with_prefix("bsqlite-key-ops")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let db = Database::open_rw_with_key(&Str::from(format!("{dir}/ops.db")), k1)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert!(ss_t_same_key(db.session.pager.hash_key, k1));
        let _ = db.exec("PRAGMA page_size=512; PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0; CREATE TABLE t(id INTEGER PRIMARY KEY, pad TEXT); INSERT INTO t VALUES (1, 'a')")?;
        let r = Database::open_with_key(&Str::from(format!("{dir}/ops.db")), k1)?;
        let mut r_scope = Scoped::new(r, Database::close);
        let r = &mut *r_scope;
        let _ = r.exec("BEGIN")?;
        let _ = r.query("SELECT id FROM t")?;
        let _ = db.exec("UPDATE t SET pad = 'b' WHERE id = 1; INSERT INTO t VALUES (2, 'c')")?;
        let cp = checkpoint(&mut db.session.pager, Checkpoint::Passive)?;
        assert!(cp.log > 0 && cp.installed > 0 && cp.installed < cp.log);
        assert!(ss_t_same_key(db.session.pager.hash_key, k1));
        let _ = r.exec("ROLLBACK")?;
        let big = vec![b'Z'; 10_000];
        let _ = db.exec_params("INSERT INTO t VALUES (3, ?1)", &[OwnedVal::Text(big)])?;
        let _ = db.exec("DELETE FROM t WHERE id = 3")?;
        let free = header(&db.session.pager).freelist_pages;
        assert!(free > 16);
        let fp = freelist_pages(&mut db.session.pager)?;
        assert_eq!(fp.len() as u64, free as u64);
        assert!(ss_t_same_key(db.session.pager.hash_key, k1));
        let cp2 = checkpoint(&mut db.session.pager, Checkpoint::Truncate)?;
        assert!(cp2.log == 0 && cp2.installed == 0);
        assert!(ss_t_same_key(db.session.pager.hash_key, k1));
        Ok(())
    }
}

#[test]
fn database_open_memory_rw_with_key_returns_identical_sql_results_across_distinct_sipkeys()
-> TestResult {
    let k1 = SipKey::from_bytes([
        0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x10, 0x32, 0x54, 0x76, 0x98, 0xba, 0xdc,
        0xfe,
    ]);
    let k2 = SipKey::from_bytes([
        0x5a, 0xa5, 0x3c, 0xc3, 0x69, 0x96, 0x0f, 0xf0, 0xa1, 0xb2, 0xc3, 0xd4, 0xe5, 0xf6, 0x07,
        0x18,
    ]);
    {
        let tmp = TempDir::with_prefix("bsqlite-key-sql")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let db1 = Database::open_memory_rw_with_key(k1)?;
        let mut db1_scope = Scoped::new(db1, Database::close);
        let db1 = &mut *db1_scope;
        let db2 = Database::open_memory_rw_with_key(k2)?;
        let mut db2_scope = Scoped::new(db2, Database::close);
        let db2 = &mut *db2_scope;
        ss_t_populate_keyed(db1)?;
        ss_t_populate_keyed(db2)?;
        let sql_gb = "SELECT grp, count(*), sum(val) FROM items GROUP BY grp ORDER BY grp";
        let gb1 = db1.query(sql_gb)?;
        let gb2 = db2.query(sql_gb)?;
        assert_eq!(gb1.len(), 3);
        assert!(ss_t_same_rows(&gb1, &gb2));
        assert!(matches!(gb1.cell(0, 1), Some(v) if matches!(v, OwnedVal::Int(3))));
        assert!(matches!(gb1.cell(0, 2), Some(v) if matches!(v, OwnedVal::Int(100))));
        let sql_ij = "SELECT items.id, labels.name, items.val FROM items INNER JOIN labels ON items.id = labels.id ORDER BY items.id";
        let ij1 = db1.query(sql_ij)?;
        let ij2 = db2.query(sql_ij)?;
        assert_eq!(ij1.len(), 3);
        assert!(ss_t_same_rows(&ij1, &ij2));
        assert!(matches!(ij1.cell(2, 0), Some(v) if matches!(v, OwnedVal::Int(250000))));
        let sql_tj = "SELECT items.id, tags.weight FROM items INNER JOIN tags ON items.tag = tags.tag ORDER BY items.id, tags.weight";
        let tj1 = db1.query(sql_tj)?;
        let tj2 = db2.query(sql_tj)?;
        assert_eq!(tj1.len(), 5);
        assert!(ss_t_same_rows(&tj1, &tj2));
        // Span 999999 - 1 > 65_535 forces the IntSet hash-table path.
        let sql_in = "SELECT id, val FROM items WHERE id IN (SELECT id FROM wanted) ORDER BY id";
        let in1 = db1.query(sql_in)?;
        let in2 = db2.query(sql_in)?;
        assert_eq!(in1.len(), 3);
        assert!(ss_t_same_rows(&in1, &in2));
        assert!(matches!(in1.cell(1, 0), Some(v) if matches!(v, OwnedVal::Int(70000))));
        let st1 = ss_t_stream_db(db1, &Str::from(format!("{dir}/s1.tsv")), sql_in)?;
        let st2 = ss_t_stream_db(db2, &Str::from(format!("{dir}/s2.tsv")), sql_in)?;
        assert_eq!(&*st1, "1\t10\n70000\t40\n250000\t60\n");
        assert_eq!(&*st1, &*st2);
        let Some(cat1) = &db1.session.catalog else {
            return Err(Error::Corrupt.into());
        };
        let Some(cat2) = &db2.session.catalog else {
            return Err(Error::Corrupt.into());
        };
        let prog1 = compile(sql_gb, cat1, &[])?;
        let prog2 = compile(sql_gb, cat2, &[])?;
        let mut rel1 = relation();
        let mut rel2 = relation();
        let mut out1 = Output::memory();
        let mut out2 = Output::memory();
        let _ = read_program(
            &mut db1.session.pager,
            cat1,
            &prog1,
            &mut db1.session.exec,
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
            &mut rel1,
            &mut out1,
        )?;
        let _ = read_program(
            &mut db2.session.pager,
            cat2,
            &prog2,
            &mut db2.session.exec,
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
            &mut rel2,
            &mut out2,
        )?;
        assert!(&out1.buf == b"alpha\t3\t100\nbeta\t2\t70\ngamma\t1\t40\n");
        assert!(&out1.buf == &out2.buf);
        out1.release();
        out2.release();
        Ok(())
    }
}

#[test]
fn outcome_ran_reports_whether_a_statement_executed_on_database_exec_and_script_helpers()
-> TestResult {
    {
        let _fs = MemRoot::new();
        let _layer_1 = heme_rt::sys::stdio::Capture::provide();
        let _layer_2 = heme_rt::sys::clock::Fixed::provide();

        stdout::clear_stdout();
        for &s in [
            "",
            "  \t\r\n",
            "-- comment\n",
            "/* block */",
            " ; -- c\n /* x */ ; ",
        ]
        .iter()
        {
            let res = execute_script_stdio("/empty.db", s, false, "")?;
            assert!(!res.ran);
            assert!(!fs::exists("/empty.db")?);
            assert_eq!(&*stdout::stdout_text()?, "");
            let out_fd = fs::open("/out", OpenHow::Truncate).map_err(|_| Error::Io)?;
            let raw = out_fd.raw;
            let res_in = match execute_script_in("/empty2.db", s, false, raw, "") {
                Ok(v) => v,
                Err(e) => {
                    close_quiet(Fd { raw });
                    return Err(e.into());
                }
            };
            close_quiet(Fd { raw });
            assert!(!res_in.ran);
            assert!(!fs::exists("/empty2.db")?);
        }
        let db = Database::open_memory_rw()?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        for &s in [
            "",
            "  \t\r\n",
            "-- comment\n",
            "/* block */",
            " ; -- c\n /* x */ ; ",
        ]
        .iter()
        {
            let res = db.exec(s)?;
            assert!(!res.ran);
        }
        for &s in [
            "CREATE TABLE t(x INT)",
            "INSERT INTO t VALUES(1)",
            "SELECT 1",
            "/* lead */ ; SELECT 1 WHERE 0",
        ]
        .iter()
        {
            let res = db.exec(s)?;
            assert!(res.ran);
        }
        let created = Database::open_writer("/ran.db", "")?;
        Database::close(created);
        stdout::clear_stdout();
        let one = execute_script_stdio("/ran.db", "SELECT 1", false, "")?;
        assert!(one.ran);
        assert_eq!(&*stdout::stdout_text()?, "1\n");
        stdout::clear_stdout();
        let lead = execute_script_stdio("/ran.db", "/* lead */ ; SELECT 1 WHERE 0", false, "")?;
        assert!(lead.ran);
        assert_eq!(&*stdout::stdout_text()?, "");
        let out_fd2 = fs::open("/out", OpenHow::Truncate).map_err(|_| Error::Io)?;
        let raw2 = out_fd2.raw;
        let ran_in = match execute_script_in("/ran.db", "SELECT 1", false, raw2, "") {
            Ok(v) => v,
            Err(e) => {
                close_quiet(Fd { raw: raw2 });
                return Err(e.into());
            }
        };
        close_quiet(Fd { raw: raw2 });
        assert!(ran_in.ran);
        Ok(())
    }
}
