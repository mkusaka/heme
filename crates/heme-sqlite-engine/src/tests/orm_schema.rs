use super::*;

// ORM-facing introspection, AUTOINCREMENT, partial indexes, generated columns
// and UPDATE/DELETE subqueries.
#[test]
fn orm_pragma_table_info_and_table_xinfo_report_columns_and_defaults() -> TestResult {
    let tmp = TempDir::with_prefix("orm-prag")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY AUTOINCREMENT, a TEXT NOT NULL DEFAULT 'x', b REAL DEFAULT 3, g INT GENERATED ALWAYS AS (b*2) STORED, v TEXT AS (a || '!') VIRTUAL, c BLOB DEFAULT x'00ff')"
        )?,
        ""
    );
    assert_eq!(
        &*ss_t_run(dir, "PRAGMA table_info(t)")?,
        "0\tid\tINTEGER\t0\t\t1\n1\ta\tTEXT\t1\t'x'\t0\n2\tb\tREAL\t0\t3\t0\n3\tc\tBLOB\t0\tx'00ff'\t0\n"
    );
    assert_eq!(
        &*ss_t_run(dir, "PRAGMA table_xinfo(t)")?,
        "0\tid\tINTEGER\t0\t\t1\t0\n1\ta\tTEXT\t1\t'x'\t0\t0\n2\tb\tREAL\t0\t3\t0\t0\n3\tg\tINT\t0\t\t0\t3\n4\tv\tTEXT\t0\t\t0\t2\n5\tc\tBLOB\t0\tx'00ff'\t0\t0\n"
    );
    Ok(())
}

#[test]
fn orm_pragma_index_list_index_info_and_index_xinfo() -> TestResult {
    let tmp = TempDir::with_prefix("orm-idx")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(a INT, b TEXT COLLATE NOCASE, c INT, UNIQUE(b)); CREATE INDEX ix ON t(a DESC, b); CREATE UNIQUE INDEX pid ON t(c) WHERE c > 0"
        )?,
        ""
    );
    assert_eq!(
        &*ss_t_run(dir, "PRAGMA index_list(t)")?,
        "0\tpid\t1\tc\t1\n1\tix\t0\tc\t0\n2\tsqlite_autoindex_t_1\t1\tu\t0\n"
    );
    assert_eq!(
        &*ss_t_run(dir, "PRAGMA index_info(ix)")?,
        "0\t0\ta\n1\t1\tb\n"
    );
    assert_eq!(
        &*ss_t_run(dir, "PRAGMA index_xinfo(ix)")?,
        "0\t0\ta\t1\tBINARY\t1\n1\t1\tb\t0\tNOCASE\t1\n2\t-1\t\t0\tBINARY\t0\n"
    );
    assert_eq!(
        &*ss_t_run(dir, "PRAGMA index_xinfo(pid)")?,
        "0\t2\tc\t0\tBINARY\t1\n1\t-1\t\t0\tBINARY\t0\n"
    );
    Ok(())
}

#[test]
fn orm_pragma_foreign_key_list_and_database_list_and_busy_timeout() -> TestResult {
    let tmp = TempDir::with_prefix("orm-fk")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE p(id INTEGER PRIMARY KEY); CREATE TABLE c(a INT, b INT, FOREIGN KEY(a,b) REFERENCES p(id,id) ON DELETE SET NULL ON UPDATE CASCADE); PRAGMA foreign_keys=1"
        )?,
        ""
    );
    assert_eq!(
        &*ss_t_run(dir, "PRAGMA foreign_key_list(c)")?,
        "0\t0\tp\ta\tid\tCASCADE\tSET NULL\tNONE\n0\t1\tp\tb\tid\tCASCADE\tSET NULL\tNONE\n"
    );
    assert_eq!(
        &*ss_t_run(dir, "PRAGMA database_list")?,
        &*Str::from(format!("0\tmain\t{dir}/db\n"))
    );
    assert_eq!(
        &*ss_t_run(dir, "PRAGMA busy_timeout=250; PRAGMA busy_timeout")?,
        "250\n250\n"
    );
    Ok(())
}

#[test]
fn orm_autoincrement_sequence_maintenance() -> TestResult {
    let tmp = TempDir::with_prefix("orm-auto")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY AUTOINCREMENT, v TEXT UNIQUE); SELECT name,seq FROM sqlite_sequence"
        )?,
        ""
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "INSERT INTO t(v) VALUES('a'),('b'); SELECT id FROM t; SELECT name,seq FROM sqlite_sequence"
        )?,
        "1\n2\nt\t2\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "DELETE FROM t WHERE id=2; INSERT INTO t(v) VALUES('c'); SELECT id,v FROM t ORDER BY id; SELECT seq FROM sqlite_sequence WHERE name='t'"
        )?,
        "1\ta\n3\tc\n3\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "INSERT OR IGNORE INTO t(id,v) VALUES(1,'z'); SELECT seq FROM sqlite_sequence WHERE name='t'"
        )?,
        "3\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "INSERT OR IGNORE INTO t(v) VALUES('a'); SELECT seq FROM sqlite_sequence WHERE name='t'"
        )?,
        "4\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "INSERT INTO t(id,v) VALUES(-5,'n'); SELECT seq FROM sqlite_sequence WHERE name='t'"
        )?,
        "4\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "INSERT INTO t(id,v) VALUES(100,'h'); UPDATE t SET id=200 WHERE id=100; SELECT seq FROM sqlite_sequence WHERE name='t'; INSERT INTO t(v) VALUES('i'); SELECT id FROM t WHERE v='i'"
        )?,
        "100\n201\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "DROP TABLE t; SELECT name FROM sqlite_sequence WHERE name='t'; SELECT name FROM sqlite_schema WHERE name='sqlite_sequence'"
        )?,
        "sqlite_sequence\n"
    );
    Ok(())
}

#[test]
fn orm_autoincrement_initial_explicit_negative_and_overflow() -> TestResult {
    let tmp = TempDir::with_prefix("orm-autoneg")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY AUTOINCREMENT, v INT); INSERT INTO t(id,v) VALUES(-5,1); SELECT name,seq FROM sqlite_sequence; INSERT INTO t(v) VALUES(2); SELECT id FROM t ORDER BY id"
        )?,
        "t\t0\n-5\n1\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE o(id INTEGER PRIMARY KEY AUTOINCREMENT, v INT); INSERT INTO o(id,v) VALUES(9223372036854775807,1); SELECT seq FROM sqlite_sequence WHERE name='o'"
        )?,
        "9223372036854775807\n"
    );
    assert!(matches!(
        mt_fails(dir, "INSERT INTO o(v) VALUES(2)")?,
        Error::Full
    ));
    Ok(())
}

#[test]
fn orm_autoincrement_invalid_declarations() -> TestResult {
    assert!(dt_sql("CREATE TABLE t(id INT PRIMARY KEY AUTOINCREMENT)") == true);
    assert!(dt_sql("CREATE TABLE t(id INTEGER PRIMARY KEY DESC AUTOINCREMENT)") == true);
    assert!(dt_sql("CREATE TABLE t(a INTEGER, b INT, PRIMARY KEY(a,b AUTOINCREMENT))") == true);
    assert!(dt_sql("CREATE TABLE t(a INTEGER, b INT, PRIMARY KEY(a, b) AUTOINCREMENT)") == true);
    assert!(dt_sql("CREATE TABLE t(id INTEGER PRIMARY KEY AUTOINCREMENT) WITHOUT ROWID") == true);
    assert!(dt_sql("CREATE TABLE t(a INTEGER, PRIMARY KEY(a AUTOINCREMENT))") == false);
    Ok(())
}

#[test]
fn orm_partial_indexes_maintain_membership_and_uniqueness() -> TestResult {
    let tmp = TempDir::with_prefix("orm-partial")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT, u INT); CREATE UNIQUE INDEX pi ON t(u) WHERE v IS NOT NULL; CREATE INDEX pv ON t(v) WHERE v > 0; INSERT INTO t VALUES(1,1,10),(2,NULL,10),(3,2,20)"
        )?,
        ""
    );
    assert_eq!(&*ss_t_run(dir, "SELECT id FROM t WHERE id=1")?, "1\n");
    assert!(matches!(
        mt_fails(dir, "INSERT INTO t VALUES(4,3,20)")?,
        Error::Constraint
    ));
    assert_eq!(
        &*ss_t_run(
            dir,
            "INSERT INTO t VALUES(4,NULL,20); UPDATE t SET v=NULL WHERE id=1; INSERT INTO t VALUES(5,4,10); SELECT id FROM t WHERE u=10 ORDER BY id"
        )?,
        "1\n2\n5\n"
    );
    assert!(matches!(
        mt_fails(dir, "UPDATE t SET v=5 WHERE id=2")?,
        Error::Constraint
    ));
    assert!(matches!(
        mt_fails(dir, "UPDATE t SET v=5 WHERE id=4")?,
        Error::Constraint
    ));
    assert!(matches!(
        mt_fails(dir, "SELECT * FROM t INDEXED BY pi")?,
        Error::Unsupported
    ));
    assert_eq!(&*ss_t_run(dir, "REINDEX; PRAGMA integrity_check")?, "ok\n");
    Ok(())
}

#[test]
fn orm_generated_columns_virtual_and_stored() -> TestResult {
    let tmp = TempDir::with_prefix("orm-gen")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY, a INT, b INT, s INT GENERATED ALWAYS AS (a+b) STORED, v INT AS (s*2) VIRTUAL, txt TEXT AS (a) VIRTUAL, r REAL AS (a) VIRTUAL); INSERT INTO t(a,b) VALUES(2,3),(4,5)"
        )?,
        ""
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "SELECT id,a,b,s,v,txt,typeof(txt),r,typeof(r) FROM t ORDER BY id"
        )?,
        "1\t2\t3\t5\t10\t2\ttext\t2.0\treal\n2\t4\t5\t9\t18\t4\ttext\t4.0\treal\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "UPDATE t SET a=10 WHERE id=1; SELECT s,v FROM t WHERE id=1; SELECT id FROM t WHERE v=18"
        )?,
        "13\t26\n2\n"
    );
    assert_eq!(
        &*ss_t_run(dir, "INSERT INTO t(a,b) VALUES(1,1) RETURNING s,v")?,
        "2\t4\n"
    );
    assert!(matches!(
        mt_fails(dir, "INSERT INTO t(a,b,s) VALUES(1,1,2)")?,
        Error::Sql(..)
    ));
    assert!(matches!(
        mt_fails(dir, "UPDATE t SET v=1 WHERE id=1")?,
        Error::Sql(..)
    ));
    assert!(matches!(
        mt_fails(dir, "INSERT INTO t VALUES(9,1,2,3,4,5,6)")?,
        Error::Sql(..)
    ));
    assert!(matches!(
        mt_fails(dir, "CREATE TABLE bad(a INT AS (random()))")?,
        Error::Sql(..)
    ));
    assert!(matches!(
        mt_fails(dir, "CREATE TABLE bad(a INT AS ((SELECT 1)))")?,
        Error::Sql(..)
    ));
    assert_eq!(
        &*ss_t_run(dir, "CREATE TABLE bad(a INT, b AS (a), c AS (b+1))")?,
        ""
    );
    assert!(dt_sql("CREATE TABLE bad2(a INT AS (b), b INT AS (a))") == true);
    assert!(dt_sql("CREATE TABLE bad3(a INT DEFAULT 1 AS (a+1))") == true);
    assert!(dt_sql("CREATE TABLE bad4(a INT AS (a+1) PRIMARY KEY)") == true);
    Ok(())
}

#[test]
fn orm_generated_columns_alter_and_indexes() -> TestResult {
    let tmp = TempDir::with_prefix("orm-genalt")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(a INT); INSERT INTO t VALUES(2),(3); ALTER TABLE t ADD COLUMN v INT GENERATED ALWAYS AS (a*10) VIRTUAL; SELECT a,v FROM t ORDER BY a"
        )?,
        "2\t20\n3\t30\n"
    );
    assert!(matches!(
        mt_fails(
            dir,
            "ALTER TABLE t ADD COLUMN s INT GENERATED ALWAYS AS (a*10) STORED"
        )?,
        Error::Sql(..)
    ));
    assert_eq!(
        &*ss_t_run(dir, "CREATE INDEX iv ON t(v); SELECT a FROM t WHERE v=30")?,
        "3\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE e(a INT); ALTER TABLE e ADD COLUMN s INT AS (a+1) STORED; INSERT INTO e(a) VALUES(4); SELECT s FROM e"
        )?,
        "5\n"
    );
    Ok(())
}

#[test]
fn orm_update_delete_subqueries_correlated_and_uncorrelated() -> TestResult {
    let tmp = TempDir::with_prefix("orm-sub")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT); INSERT INTO t VALUES(1,10),(2,20),(3,30)"
        )?,
        ""
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "DELETE FROM t WHERE id IN (SELECT id FROM t WHERE v>=20); SELECT id FROM t"
        )?,
        "1\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "DELETE FROM t; INSERT INTO t VALUES(1,10),(2,20),(3,30); UPDATE t SET v=v+1 WHERE EXISTS (SELECT 1 FROM t o WHERE o.id=t.id+1); SELECT id,v FROM t ORDER BY id"
        )?,
        "1\t11\n2\t21\n3\t30\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "UPDATE t SET v=(SELECT max(v) FROM t); SELECT id,v FROM t ORDER BY id"
        )?,
        "1\t30\n2\t30\n3\t30\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "DELETE FROM t; INSERT INTO t VALUES(1,10),(2,20),(3,30); UPDATE t SET v=(SELECT o.v FROM t o WHERE o.id=t.id+1) WHERE id<3; SELECT id,v FROM t ORDER BY id"
        )?,
        "1\t20\n2\t30\n3\t30\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "DELETE FROM t; INSERT INTO t VALUES(1,10),(2,20),(3,30); UPDATE t SET v=(SELECT o.v FROM t o WHERE o.id=t.id-1); SELECT id,quote(v) FROM t ORDER BY id"
        )?,
        "1\tNULL\n2\tNULL\n3\tNULL\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "DELETE FROM t; INSERT INTO t VALUES(1,10),(2,20),(3,30); DELETE FROM t WHERE id NOT IN (SELECT id FROM t WHERE id=2); SELECT id FROM t"
        )?,
        "2\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "DELETE FROM t; INSERT INTO t VALUES(1,10),(2,20),(3,30); DELETE FROM t WHERE NOT EXISTS (SELECT 1 FROM t o WHERE o.id=t.id AND o.v=20); SELECT id FROM t"
        )?,
        "2\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "DELETE FROM t; INSERT INTO t VALUES(1,10),(2,20),(3,30); UPDATE t SET v=v+(SELECT count(*) FROM t o WHERE o.id<=t.id); SELECT id,v FROM t ORDER BY id"
        )?,
        "1\t11\n2\t22\n3\t33\n"
    );
    Ok(())
}

#[test]
fn orm_pragma_headers_and_typed_columns() -> TestResult {
    let tmp = TempDir::with_prefix("orm-hdr")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let db = Database::open_writer(&Str::from(format!("{dir}/db")), "")?;
    let mut db_scope = Scoped::new(db, Database::close);
    let db = &mut *db_scope;
    let _ = db.exec("CREATE TABLE p(id INTEGER PRIMARY KEY); CREATE TABLE c(a INT REFERENCES p(id), b TEXT AS (a || 'x') VIRTUAL); CREATE INDEX ic ON c(a) WHERE a > 0")?;
    let mut st = db.prepare("PRAGMA table_xinfo(c)")?;
    let run = 'try_1: {
        assert_eq!(st.column_count(), 7);
        assert!(
            mu_bytes(
                match st.column_name(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
                b"cid"
            ) && mu_bytes(
                match st.column_name(6) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
                b"hidden"
            )
        );
        assert!(
            (match st.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            }) == StepResult::Row
                && (match test_integer(&st, 6) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == 0
        );
        assert!(
            (match st.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            }) == StepResult::Row
                && (match test_integer(&st, 6) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == 2
        );
        assert!(
            (match st.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            }) == StepResult::Done
        );
        match st.reset(db) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        let mut ix = match db.prepare("PRAGMA index_xinfo(ic)") {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        let r2 = 'try_2: {
            assert_eq!(ix.column_count(), 6);
            assert!(
                mu_bytes(
                    match ix.column_name(3) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    },
                    b"desc"
                ) && mu_bytes(
                    match ix.column_name(5) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    },
                    b"key"
                )
            );
            assert!(
                (match ix.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&ix, 5) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == 1
            );
            assert!(
                (match ix.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&ix, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == -1
                    && (match test_integer(&ix, 5) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == 0
            );
            assert!(
                (match ix.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        match checked_finish(ix, db) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        if let Err(e) = r2 {
            break 'try_1 Err(e);
        }
        Database::set_busy_timeout(
            db,
            Duration {
                ns: 321 * 1_000_000,
            },
        );
        assert_eq!(db.session.pager.busy_timeout_ms, 321);
        Database::set_busy_timeout(db, Duration { ns: -9 * 1_000_000 });
        assert_eq!(db.session.pager.busy_timeout_ms, 0);
        Database::set_busy_timeout(
            db,
            Duration {
                ns: 9_000_000_000 * 1_000_000,
            },
        );
        assert_eq!(db.session.pager.busy_timeout_ms, 2_147_483_647);
        Database::set_busy_timeout(db, Duration { ns: 1_999_999 });
        assert_eq!(db.session.pager.busy_timeout_ms, 1);
        Database::set_busy_timeout(db, Duration { ns: -500_000 });
        assert_eq!(db.session.pager.busy_timeout_ms, 0);
        Database::set_busy_timeout(db, Duration { ns: i64::MAX });
        assert_eq!(db.session.pager.busy_timeout_ms, 2_147_483_647);
        Ok(())
    };
    checked_finish(st, db)?;
    if let Err(e) = run {
        return Err(e.into());
    };
    Ok(())
}

#[test]
fn orm_pragma_table_info_defaults_without_rowid_keys_and_foreign_keys() -> TestResult {
    let tmp = TempDir::with_prefix("orm-ti2")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(a REAL DEFAULT (1.5), b TEXT DEFAULT 'x', c DEFAULT -5, d DEFAULT CURRENT_DATE, e INTEGER PRIMARY KEY, f TEXT)"
        )?,
        ""
    );
    assert_eq!(
        &*ss_t_run(dir, "PRAGMA table_info(t)")?,
        "0\ta\tREAL\t0\t1.5\t0\n1\tb\tTEXT\t0\t'x'\t0\n2\tc\t\t0\t-5\t0\n3\td\t\t0\tCURRENT_DATE\t0\n4\te\tINTEGER\t0\t\t1\n5\tf\tTEXT\t0\t\t0\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE w(a TEXT COLLATE NOCASE, b INT, PRIMARY KEY(a DESC, b)) WITHOUT ROWID"
        )?,
        ""
    );
    assert_eq!(
        &*ss_t_run(dir, "PRAGMA table_info(w)")?,
        "0\ta\tTEXT\t1\t\t1\n1\tb\tINT\t1\t\t2\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE p(id INTEGER PRIMARY KEY); CREATE TABLE c(a,b,c,d,e, FOREIGN KEY(a) REFERENCES p(id) ON DELETE NO ACTION ON UPDATE RESTRICT, FOREIGN KEY(b) REFERENCES p(id) ON DELETE RESTRICT ON UPDATE SET NULL, FOREIGN KEY(c) REFERENCES p(id) ON DELETE SET NULL ON UPDATE SET DEFAULT, FOREIGN KEY(d) REFERENCES p(id) ON DELETE SET DEFAULT ON UPDATE CASCADE, FOREIGN KEY(e) REFERENCES p(id) ON DELETE CASCADE ON UPDATE NO ACTION)"
        )?,
        ""
    );
    assert_eq!(
        &*ss_t_run(dir, "PRAGMA foreign_key_list(c)")?,
        "0\t0\tp\te\tid\tNO ACTION\tCASCADE\tNONE\n1\t0\tp\td\tid\tCASCADE\tSET DEFAULT\tNONE\n2\t0\tp\tc\tid\tSET DEFAULT\tSET NULL\tNONE\n3\t0\tp\tb\tid\tSET NULL\tRESTRICT\tNONE\n4\t0\tp\ta\tid\tRESTRICT\tNO ACTION\tNONE\n"
    );
    Ok(())
}

#[test]
fn orm_autoincrement_replace_rollback_and_multiple_tables() -> TestResult {
    let tmp = TempDir::with_prefix("orm-auto2")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY AUTOINCREMENT, v TEXT UNIQUE); SELECT sql FROM sqlite_schema WHERE name='sqlite_sequence'"
        )?,
        "CREATE TABLE sqlite_sequence(name,seq)\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "INSERT INTO t(id,v) VALUES(1,'a'); INSERT OR IGNORE INTO t(id,v) VALUES(5,'a'); SELECT seq FROM sqlite_sequence"
        )?,
        "5\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "INSERT OR IGNORE INTO t(v) VALUES('a'); SELECT seq FROM sqlite_sequence"
        )?,
        "6\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "INSERT OR REPLACE INTO t(id,v) VALUES(3,'a'); SELECT id,v FROM t ORDER BY id; SELECT seq FROM sqlite_sequence"
        )?,
        "3\ta\n6\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "INSERT OR REPLACE INTO t(v) VALUES('b'); SELECT id,v FROM t ORDER BY id; SELECT seq FROM sqlite_sequence"
        )?,
        "3\ta\n7\tb\n7\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "INSERT OR IGNORE INTO t(v) VALUES('c'),('a'); SELECT seq FROM sqlite_sequence; SELECT id,v FROM t ORDER BY id"
        )?,
        "9\n3\ta\n7\tb\n8\tc\n"
    );
    assert!(matches!(
        mt_fails(dir, "INSERT INTO t(v) VALUES('d'),('a')")?,
        Error::Constraint
    ));
    assert_eq!(
        &*ss_t_run(
            dir,
            "SELECT seq FROM sqlite_sequence; SELECT count(*) FROM t"
        )?,
        "9\n3\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "INSERT INTO t(v) VALUES('e'); SELECT id FROM t WHERE v='e'"
        )?,
        "10\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE u(id INTEGER PRIMARY KEY AUTOINCREMENT, x); INSERT INTO u(x) VALUES('z'); SELECT name,seq FROM sqlite_sequence ORDER BY name"
        )?,
        "t\t10\nu\t1\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "DROP TABLE t; SELECT name,seq FROM sqlite_sequence ORDER BY name; SELECT name FROM sqlite_schema WHERE name='sqlite_sequence'"
        )?,
        "u\t1\nsqlite_sequence\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "BEGIN; INSERT INTO u(x) VALUES('y'); ROLLBACK; SELECT count(*) FROM u; SELECT seq FROM sqlite_sequence WHERE name='u'"
        )?,
        "1\n1\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "SAVEPOINT s; INSERT INTO u(x) VALUES('q'); ROLLBACK TO s; RELEASE s; SELECT count(*) FROM u; SELECT seq FROM sqlite_sequence WHERE name='u'"
        )?,
        "1\n1\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE w(a INTEGER, PRIMARY KEY(a AUTOINCREMENT)); INSERT INTO w DEFAULT VALUES; INSERT INTO w DEFAULT VALUES; SELECT a FROM w ORDER BY a; SELECT seq FROM sqlite_sequence WHERE name='w'"
        )?,
        "1\n2\n2\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY AUTOINCREMENT, v TEXT); INSERT INTO t(v) VALUES('n'); SELECT seq FROM sqlite_sequence WHERE name='t'"
        )?,
        "1\n"
    );
    assert!(dt_sql("CREATE TABLE t(a INTEGER, b INT, PRIMARY KEY(a DESC AUTOINCREMENT))") == true);
    assert!(dt_sql("CREATE TABLE t(a INTEGER NOT NULL, PRIMARY KEY(a AUTOINCREMENT))") == false);
    Ok(())
}

#[test]
fn orm_partial_indexes_backfill_transitions_generated_columns_and_reindex() -> TestResult {
    let tmp = TempDir::with_prefix("orm-part2")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT, u INT); INSERT INTO t VALUES(1,1,10),(2,NULL,10),(3,NULL,20),(4,2,20); CREATE UNIQUE INDEX pi ON t(u) WHERE v IS NOT NULL"
        )?,
        ""
    );
    assert_eq!(
        &*ss_t_run(dir, "SELECT id FROM t WHERE u=10 ORDER BY id")?,
        "1\n2\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "DELETE FROM t WHERE id=2; DELETE FROM t WHERE id=1; INSERT INTO t VALUES(5,5,10); SELECT id FROM t WHERE u=10 ORDER BY id"
        )?,
        "5\n"
    );
    assert!(matches!(
        mt_fails(dir, "UPDATE t SET v=7 WHERE id=3")?,
        Error::Constraint
    ));
    assert_eq!(
        &*ss_t_run(
            dir,
            "UPDATE t SET v=NULL WHERE id=4; UPDATE t SET v=7 WHERE id=3; SELECT id,v FROM t WHERE u=20 ORDER BY id"
        )?,
        "3\t7\n4\t\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE b(id INTEGER PRIMARY KEY, v INT, u INT); INSERT INTO b VALUES(1,1,10),(2,2,10);"
        )?,
        ""
    );
    assert!(matches!(
        mt_fails(dir, "CREATE UNIQUE INDEX bi ON b(u) WHERE v IS NOT NULL")?,
        Error::Constraint
    ));
    assert_eq!(
        &*ss_t_run(dir, "SELECT count(*) FROM b; PRAGMA index_list(b)")?,
        "2\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE UNIQUE INDEX bi ON b(u) WHERE v IS NULL; SELECT count(*) FROM b"
        )?,
        "2\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE p(id INTEGER PRIMARY KEY, v INT, u INT); INSERT INTO p VALUES(1,0,10),(2,0,10),(3,NULL,10); CREATE UNIQUE INDEX pu ON p(u) WHERE v; INSERT INTO p VALUES(4,2,20); INSERT INTO p VALUES(6,NULL,20); SELECT id FROM p WHERE u=20 ORDER BY id"
        )?,
        "4\n6\n"
    );
    assert!(matches!(
        mt_fails(dir, "INSERT INTO p VALUES(5,2,20)")?,
        Error::Constraint
    ));
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE g(id INTEGER PRIMARY KEY, a INT, v INT AS (a%3) VIRTUAL); CREATE UNIQUE INDEX gi ON g(v) WHERE v > 0; INSERT INTO g(id,a) VALUES(1,1),(2,2),(3,3)"
        )?,
        ""
    );
    assert!(matches!(
        mt_fails(dir, "INSERT INTO g(id,a) VALUES(4,4)")?,
        Error::Constraint
    ));
    assert_eq!(
        &*ss_t_run(dir, "SELECT sql FROM sqlite_schema WHERE name='pi'")?,
        "CREATE UNIQUE INDEX pi ON t(u) WHERE v IS NOT NULL\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "REINDEX; REINDEX pi; REINDEX BINARY; PRAGMA integrity_check"
        )?,
        "ok\n"
    );
    assert!(matches!(mt_fails(dir, "REINDEX missing")?, Error::NotFound));
    Ok(())
}

#[test]
fn orm_partial_indexes_reindex_many_rows() -> TestResult {
    let tmp = TempDir::with_prefix("orm-reix")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let mut sql = Str::lit(
        "PRAGMA page_size=512; CREATE TABLE t(id INTEGER PRIMARY KEY, k INTEGER, v TEXT);",
    );
    let mut i: u64 = 0;
    while i < 180 {
        sql = Str::from(format!("{sql}INSERT INTO t VALUES({i},{i},'row-{i}');"));
        i += 1;
    }
    sql = Str::from(format!(
        "{sql} CREATE INDEX ik ON t(k); CREATE UNIQUE INDEX iv ON t(v) WHERE k % 2 = 0;"
    ));
    assert_eq!(&*ss_t_run(dir, &sql)?, "");
    assert_eq!(
        &*ss_t_run(
            dir,
            "REINDEX; SELECT count(*) FROM t INDEXED BY ik WHERE k >= 0; SELECT k FROM t INDEXED BY ik WHERE k=77; PRAGMA integrity_check"
        )?,
        "180\n77\nok\n"
    );
    Ok(())
}

#[test]
fn orm_generated_column_validation_matrix() -> TestResult {
    let tmp = TempDir::with_prefix("orm-gval")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    for &sql in [
        "CREATE TABLE bad(a INT, b AS (random()))",
        "CREATE TABLE bad(a INT, b AS (randomblob(4)))",
        "CREATE TABLE bad(a INT, b AS (sqlite_version()))",
        "CREATE TABLE bad(a INT, b AS (changes()))",
        "CREATE TABLE bad(a INT, b AS (total_changes()))",
        "CREATE TABLE bad(a INT, b AS (last_insert_rowid()))",
        "CREATE TABLE bad(a INT, b AS (CURRENT_DATE))",
        "CREATE TABLE bad(a INT, b AS (date()))",
        "CREATE TABLE bad(a INT, b AS (date('now')))",
        "CREATE TABLE bad(a INT, b AS (date('2020-01-01','localtime')))",
        "CREATE TABLE bad(a INT, b AS (date('2020-01-01','utc')))",
        "CREATE TABLE bad(a INT, b AS ((SELECT 1)))",
        "CREATE TABLE bad(a INT, b AS (max(a)))",
        "CREATE TABLE bad(a INT, b AS (count(*)))",
        "CREATE TABLE bad(a INT, b AS (rowid))",
        "CREATE TABLE bad(a INT, b AS (g1.a))",
        "CREATE TABLE bad(a INT, b AS (a) DEFAULT 1)",
        "CREATE TABLE bad(a INT, b AS (a) PRIMARY KEY)",
        "CREATE TABLE bad(a INT AS (b), b INT AS (a))",
        "CREATE TABLE bad(a INT AS (a+1))",
        "CREATE TABLE bad(a INT, b AS (unknown))",
    ]
    .iter()
    {
        let rejected = match 'try_3: {
            let _ = match ss_t_run(dir, sql) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Error::Sql(..) | Error::Unsupported | Error::NotFound) => true,
            Err(e) => return Err(e.into()),
        };
        assert!(rejected);
    }
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE ok(a INT, b AS (date('2020-01-01')), c AS (a), d INT GENERATED AS (a+1), e INT AS (a+2) STORED); INSERT INTO ok(a) VALUES(4); SELECT a,b,c,d,e,typeof(b) FROM ok"
        )?,
        "4\t2020-01-01\t4\t5\t6\ttext\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE fwd(a INT, b AS (c+1), c AS (a+1)); INSERT INTO fwd(a) VALUES(1); SELECT a,b,c FROM fwd"
        )?,
        "1\t3\t2\n"
    );
    Ok(())
}

#[test]
fn orm_generated_columns_runtime_parity() -> TestResult {
    let tmp = TempDir::with_prefix("orm-grun")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY, a INT, b INT, s INT GENERATED ALWAYS AS (a+b) STORED, v INT AS (s*2) VIRTUAL, txt TEXT AS (a || 'x') VIRTUAL, ch TEXT AS (txt || 'y') VIRTUAL); INSERT INTO t VALUES(1,2,3)"
        )?,
        ""
    );
    assert_eq!(
        &*ss_t_run(dir, "SELECT id,a,b,s,v,txt,ch FROM t")?,
        "1\t2\t3\t5\t10\t2x\t2xy\n"
    );
    assert_eq!(
        &*ss_t_run(dir, "SELECT id FROM t WHERE v=10 ORDER BY v DESC")?,
        "1\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "UPDATE t SET a=10 WHERE id=1; SELECT a,s,v,txt,ch FROM t"
        )?,
        "10\t13\t26\t10x\t10xy\n"
    );
    assert_eq!(
        &*ss_t_run(dir, "UPDATE t SET a=v+1 WHERE id=1; SELECT a,s,v FROM t")?,
        "27\t30\t60\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "INSERT INTO t(id,a,b) VALUES(2,1,1) RETURNING id,s,v,txt"
        )?,
        "2\t2\t4\t1x\n"
    );
    assert_eq!(
        &*ss_t_run(dir, "INSERT INTO t DEFAULT VALUES; SELECT count(*) FROM t")?,
        "3\n"
    );
    assert!(matches!(
        mt_fails(dir, "INSERT INTO t(id,a,b,s) VALUES(9,1,1,2)")?,
        Error::Sql(..)
    ));
    assert!(matches!(
        mt_fails(dir, "UPDATE t SET v=1 WHERE id=1")?,
        Error::Sql(..)
    ));
    assert!(matches!(
        mt_fails(dir, "INSERT INTO t VALUES(9,1,2,3)")?,
        Error::Sql(..)
    ));
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE u(id INTEGER PRIMARY KEY, a INT, v INT AS (a*2) VIRTUAL); CREATE UNIQUE INDEX uv ON u(v); INSERT INTO u(a) VALUES(1),(2)"
        )?,
        ""
    );
    assert!(matches!(
        mt_fails(dir, "INSERT INTO u(a) VALUES(1)")?,
        Error::Constraint
    ));
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE INDEX up ON u(a) WHERE v > 2; INSERT INTO u(a) VALUES(3); UPDATE u SET a=5 WHERE id=1; SELECT id,a FROM u ORDER BY id"
        )?,
        "1\t5\n2\t2\n3\t3\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE nn(a INT, g INT AS (a) NOT NULL, st INT AS (a+1) STORED CHECK(st>0))"
        )?,
        ""
    );
    assert!(matches!(
        mt_fails(dir, "INSERT INTO nn(a) VALUES(NULL)")?,
        Error::Constraint
    ));
    assert!(matches!(
        mt_fails(dir, "INSERT INTO nn(a) VALUES(-5)")?,
        Error::Constraint
    ));
    assert_eq!(
        &*ss_t_run(dir, "INSERT INTO nn(a) VALUES(2); SELECT g,st FROM nn")?,
        "2\t3\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE e(id INTEGER PRIMARY KEY, a INT, b INT, s INT AS (a+b) STORED, v INT AS (s*2) VIRTUAL); INSERT INTO e(a,b) VALUES(2,3); INSERT INTO e(a,b) VALUES(4,5)"
        )?,
        ""
    );
    assert_eq!(
        &*ss_t_run(dir, "SELECT id,s,v FROM e ORDER BY id")?,
        "1\t5\t10\n2\t9\t18\n"
    );
    assert_eq!(
        &*ss_t_run(dir, "SELECT id,s FROM e ORDER BY s DESC")?,
        "2\t9\n1\t5\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE at(a INT); INSERT INTO at VALUES(2),(3); CREATE INDEX ai ON at(a); ALTER TABLE at ADD COLUMN v INT GENERATED ALWAYS AS (a*10) VIRTUAL; SELECT a,v FROM at INDEXED BY ai WHERE a=3"
        )?,
        "3\t30\n"
    );
    assert!(matches!(
        mt_fails(
            dir,
            "ALTER TABLE at ADD COLUMN s INT GENERATED ALWAYS AS (a*10) STORED"
        )?,
        Error::Sql(..)
    ));
    assert_eq!(
        &*ss_t_run(
            dir,
            "ALTER TABLE at ADD COLUMN n INT AS (a+1) VIRTUAL NOT NULL; INSERT INTO at(a) VALUES(4); SELECT a,n FROM at ORDER BY a"
        )?,
        "2\t3\n3\t4\n4\t5\n"
    );
    assert!(matches!(
        mt_fails(
            dir,
            "ALTER TABLE at ADD COLUMN z INT AS (NULL) VIRTUAL NOT NULL"
        )?,
        Error::Sql(..)
    ));
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE empty(a INT); ALTER TABLE empty ADD COLUMN s INT AS (a+1) STORED; INSERT INTO empty(a) VALUES(4); SELECT s FROM empty"
        )?,
        "5\n"
    );
    assert!(matches!(
        mt_fails(
            dir,
            "INSERT INTO t(id,a,b) VALUES(1,2,3) ON CONFLICT(id) DO UPDATE SET v=9"
        )?,
        Error::Sql(..)
    ));
    assert_eq!(
        &*ss_t_run(
            dir,
            "INSERT INTO t(id,a,b) VALUES(1,2,3) ON CONFLICT(id) DO UPDATE SET b=7; SELECT a,b,s,v FROM t WHERE id=1"
        )?,
        "27\t7\t34\t68\n"
    );
    Ok(())
}

#[test]
fn orm_update_delete_subqueries_extended() -> TestResult {
    let tmp = TempDir::with_prefix("orm-sub2")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT); INSERT INTO t VALUES(1,10),(2,20),(3,30)"
        )?,
        ""
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "DELETE FROM t WHERE v > (SELECT avg(v) FROM t); SELECT id FROM t ORDER BY id"
        )?,
        "1\n2\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "DELETE FROM t; INSERT INTO t VALUES(1,10),(2,20),(3,30); UPDATE t SET v=99 WHERE id IN (SELECT id FROM t WHERE v>20); SELECT id,v FROM t ORDER BY id"
        )?,
        "1\t10\n2\t20\n3\t99\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "DELETE FROM t; INSERT INTO t VALUES(1,10),(2,20),(3,30); DELETE FROM t WHERE EXISTS (SELECT 1 FROM t o WHERE o.id=t.id-1); SELECT id FROM t ORDER BY id"
        )?,
        "1\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "DELETE FROM t; INSERT INTO t VALUES(1,10),(2,20),(3,30); DELETE FROM t WHERE EXISTS (SELECT 1 FROM t o WHERE o.id=t.id+1); SELECT id FROM t ORDER BY id"
        )?,
        "3\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "DELETE FROM t; INSERT INTO t VALUES(1,10),(2,20),(3,30); UPDATE t SET v=99 WHERE EXISTS (SELECT 1 FROM t o WHERE o.id=t.id+1 AND o.v=20); SELECT id,v FROM t ORDER BY id"
        )?,
        "1\t99\n2\t20\n3\t30\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "DELETE FROM t; INSERT INTO t VALUES(1,10),(2,20),(3,NULL); UPDATE t SET v=0 WHERE v NOT IN (SELECT v FROM t WHERE v IS NOT NULL); SELECT id,v FROM t ORDER BY id"
        )?,
        "1\t10\n2\t20\n3\t\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "DELETE FROM t; INSERT INTO t VALUES(1,10),(2,20),(3,30); UPDATE t SET v=(SELECT max(v) FROM t WHERE 0); SELECT id,quote(v) FROM t ORDER BY id"
        )?,
        "1\tNULL\n2\tNULL\n3\tNULL\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "DELETE FROM t; INSERT INTO t VALUES(1,10),(2,20),(3,30); UPDATE t SET v=(SELECT max(v) FROM t) WHERE id IN (SELECT id FROM t WHERE v<30); SELECT id,v FROM t ORDER BY id"
        )?,
        "1\t30\n2\t30\n3\t30\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "DELETE FROM t; INSERT INTO t VALUES(1,10),(2,20),(3,30); UPDATE t SET v = id IN (SELECT id FROM t WHERE v>10); SELECT id,v FROM t ORDER BY id"
        )?,
        "1\t0\n2\t1\n3\t1\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "DELETE FROM t; INSERT INTO t VALUES(1,10),(2,20),(3,30); UPDATE t SET v = EXISTS (SELECT 1 FROM t o WHERE o.id=t.id+1); SELECT id,v FROM t ORDER BY id"
        )?,
        "1\t1\n2\t1\n3\t0\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "DELETE FROM t; INSERT INTO t VALUES(1,10),(2,20),(3,30); UPDATE t SET v = NOT EXISTS (SELECT 1 FROM t o WHERE o.id=t.id+1); SELECT id,v FROM t ORDER BY id"
        )?,
        "1\t0\n2\t0\n3\t1\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "DELETE FROM t; INSERT INTO t VALUES(1,10),(2,20),(3,30); DELETE FROM t WHERE id IN (SELECT id FROM t WHERE id=2) RETURNING id,v"
        )?,
        "2\t20\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "DELETE FROM t; INSERT INTO t VALUES(1,10),(2,20),(3,30); UPDATE t SET v=(SELECT v FROM t o WHERE o.id=2) WHERE EXISTS (SELECT 1 FROM t o WHERE o.id=t.id); SELECT id,v FROM t ORDER BY id"
        )?,
        "1\t20\n2\t20\n3\t20\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE w(k TEXT PRIMARY KEY, v INT) WITHOUT ROWID; INSERT INTO w VALUES('a',1),('b',2),('c',3); DELETE FROM w WHERE k IN (SELECT o.k FROM w o WHERE o.v>=2); SELECT k FROM w ORDER BY k"
        )?,
        "a\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "UPDATE w SET v=(SELECT max(o.v) FROM w o); SELECT k,v FROM w ORDER BY k"
        )?,
        "a\t1\n"
    );
    Ok(())
}

#[test]
fn orm_prepared_update_delete_subqueries_with_parameters() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, v INT); INSERT INTO t VALUES(1,10),(2,20),(3,30)")?;
        let mut st =
            db.prepare("UPDATE t SET v = v + ?1 WHERE id IN (SELECT id FROM t WHERE v >= ?2)")?;
        let run = 'try_4: {
            assert_eq!(st.parameter_count(), 2);
            match st.bind(1, &OwnedVal::Int(5)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(20)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(1, &OwnedVal::Int(0)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(999)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(
                match connection_int(db, "SELECT v FROM t WHERE id=1") {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                },
                10
            );
            assert_eq!(
                match connection_int(db, "SELECT v FROM t WHERE id=2") {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                },
                25
            );
            assert_eq!(
                match connection_int(db, "SELECT v FROM t WHERE id=3") {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                },
                35
            );
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        let mut dl = db
            .prepare("DELETE FROM t WHERE id = ?1 AND EXISTS (SELECT 1 FROM t o WHERE o.v > ?2)")?;
        let run2 = 'try_5: {
            match dl.bind(1, &OwnedVal::Int(3)) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            match dl.bind(2, &OwnedVal::Int(25)) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            assert!(
                (match dl.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            match dl.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            match dl.bind(1, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            match dl.bind(2, &OwnedVal::Int(25)) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            assert!(
                (match dl.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(
                match connection_int(db, "SELECT count(*) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                },
                2
            );
            assert_eq!(
                match connection_int(db, "SELECT v FROM t WHERE id=2") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                },
                25
            );
            Ok(())
        };
        checked_finish(dl, db)?;
        if let Err(e) = run2 {
            return Err(e.into());
        }
        let mut sc = db.prepare(
            "UPDATE t SET v = (SELECT ?1 + max(o.v) FROM t o WHERE o.id <> t.id) WHERE id = ?2",
        )?;
        let run3 = 'try_6: {
            match sc.bind(1, &OwnedVal::Int(100)) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            match sc.bind(2, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            assert!(
                (match sc.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(
                match connection_int(db, "SELECT v FROM t WHERE id=1") {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                },
                125
            );
            Ok(())
        };
        checked_finish(sc, db)?;
        if let Err(e) = run3 {
            return Err(e.into());
        };
        Ok(())
    }
}

#[test]
fn orm_sqlite_sequence_visibility_and_reserved_ddl() -> TestResult {
    let tmp = TempDir::with_prefix("orm-seqtbl")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY AUTOINCREMENT, v TEXT); INSERT INTO t(v) VALUES('a'),('b'); SELECT * FROM sqlite_sequence"
        )?,
        "t\t2\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "UPDATE sqlite_sequence SET seq=10 WHERE name='t'; INSERT INTO t(v) VALUES('c'); SELECT id FROM t WHERE v='c'; SELECT seq FROM sqlite_sequence"
        )?,
        "11\n11\n"
    );
    assert!(matches!(
        mt_fails(dir, "CREATE TABLE sqlite_sequence(x)")?,
        Error::Unsupported
    ));
    assert!(matches!(
        mt_fails(dir, "DROP TABLE sqlite_sequence")?,
        Error::Unsupported
    ));
    assert!(matches!(
        mt_fails(dir, "ALTER TABLE sqlite_sequence ADD COLUMN x")?,
        Error::Unsupported
    ));
    Ok(())
}

#[test]
fn orm_blocker_regressions_partial_lookup_and_generated_reads() -> TestResult {
    let tmp = TempDir::with_prefix("orm-bl1")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY, u INT, v INT); CREATE INDEX pu ON t(u) WHERE v>0; INSERT INTO t VALUES(1,10,0),(2,10,5); UPDATE t SET v=9 WHERE u=10; SELECT id,v FROM t ORDER BY id"
        )?,
        "1\t9\n2\t9\n"
    );
    let mut sql = Str::lit(
        "CREATE TABLE ov(id INTEGER PRIMARY KEY, a TEXT, v INT AS (length(a)) VIRTUAL); INSERT INTO ov VALUES(1,'",
    );
    let mut i: u64 = 0;
    while i < 5000 {
        sql = Str::from(format!("{sql}x"));
        i += 1;
    }
    sql = Str::from(format!("{sql}'); SELECT v FROM ov"));
    assert_eq!(&*ss_t_run(dir, &sql)?, "5000\n");
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE g(id INTEGER PRIMARY KEY, a INT, v INT AS (a*2) VIRTUAL); INSERT INTO g VALUES(1,3),(2,4); SELECT x.id, x.v, y.v FROM g x JOIN g y ON x.id=y.id ORDER BY x.id; SELECT v, count(*) FROM g GROUP BY v ORDER BY v"
        )?,
        "1\t6\t6\n2\t8\t8\n6\t1\n8\t1\n"
    );
    Ok(())
}

#[test]
fn orm_blocker_regressions_schema_expression_purity() -> TestResult {
    let tmp = TempDir::with_prefix("orm-bl4")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    for &sql in [
        "CREATE TABLE bad(a INT, g AS (strftime('%s')))",
        "CREATE TABLE bad(a INT, g AS (date()))",
        "CREATE TABLE bad(a TEXT, g AS (date('now')))",
        "CREATE TABLE bad(a TEXT, g AS (date('2020-01-01','localtime')))",
        "CREATE TABLE bad(a TEXT, g AS (date('2020-01-01','utc')))",
        "CREATE TABLE bad(a TEXT, g AS (date('2020-01-01','subsec')))",
    ]
    .iter()
    {
        assert!(matches!(mt_fails(dir, sql)?, Error::Sql(..)));
    }
    assert!(matches!(
        mt_fails(
            dir,
            "CREATE TABLE p0(a TEXT); CREATE INDEX i0 ON p0(a) WHERE strftime('%s') > 0"
        )?,
        Error::Sql(..)
    ));
    assert!(matches!(
        mt_fails(
            dir,
            "CREATE TABLE p1(a TEXT); CREATE INDEX i1 ON p1(a) WHERE date() > 'x'"
        )?,
        Error::Sql(..)
    ));
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE ok(a TEXT, g AS (strftime('now %Y', a)), s AS (strftime('%s','2020-01-01'))); INSERT INTO ok(a) VALUES('2020-01-01'); SELECT g FROM ok"
        )?,
        "now 2020\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE rt(a TEXT, g AS (date(a))); INSERT INTO rt VALUES('2020-01-01'); SELECT g FROM rt"
        )?,
        "2020-01-01\n"
    );
    assert!(matches!(
        mt_fails(dir, "INSERT INTO rt VALUES('now')")?,
        Error::Sql(..)
    ));
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE rm(a TEXT, g AS (date('2020-01-01', a))); INSERT INTO rm VALUES('+1 day')"
        )?,
        ""
    );
    assert!(matches!(
        mt_fails(dir, "INSERT INTO rm VALUES('localtime')")?,
        Error::Sql(..)
    ));
    assert!(matches!(
        mt_fails(dir, "INSERT INTO rm VALUES('utc')")?,
        Error::Sql(..)
    ));
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE rp(a TEXT); CREATE INDEX ri ON rp(a) WHERE date(a) > 'x'; INSERT INTO rp VALUES('2020-01-01')"
        )?,
        ""
    );
    assert!(matches!(
        mt_fails(dir, "INSERT INTO rp VALUES('now')")?,
        Error::Sql(..)
    ));
    Ok(())
}

#[test]
fn orm_blocker_regressions_dependencies_triggers_and_conflict_targets() -> TestResult {
    let tmp = TempDir::with_prefix("orm-bl7")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert!(matches!(
        mt_fails(dir, "CREATE TABLE zero(g INT AS (1))")?,
        Error::Sql(..)
    ));
    assert!(matches!(
        mt_fails(
            dir,
            "CREATE TABLE d0(a INT, g INT AS (a+1)); ALTER TABLE d0 DROP COLUMN a"
        )?,
        Error::Sql(..)
    ));
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE dst(a INT, g INT AS (a+1) STORED); CREATE TABLE src(v INT); CREATE TRIGGER dst_ins AFTER INSERT ON src BEGIN INSERT INTO dst VALUES(NEW.v); END; INSERT INTO src VALUES(5); SELECT a,g FROM dst"
        )?,
        "5\t6\n"
    );
    assert!(matches!(
        mt_fails(
            dir,
            "CREATE TABLE dst2(a INT, g INT AS (a+1)); CREATE TABLE src2(v INT); CREATE TRIGGER bad_ins AFTER INSERT ON src2 BEGIN INSERT INTO dst2(a,g) VALUES(NEW.v,1); END; INSERT INTO src2 VALUES(5)"
        )?,
        Error::Sql(..)
    ));
    assert!(matches!(
        mt_fails(
            dir,
            "CREATE TABLE dst3(a INT, g INT AS (a+1)); CREATE TABLE src3(v INT); CREATE TRIGGER bad_upd AFTER INSERT ON src3 BEGIN UPDATE dst3 SET g=1; END; INSERT INTO src3 VALUES(5)"
        )?,
        Error::Sql(..)
    ));
    assert!(matches!(
        mt_fails(
            dir,
            "PRAGMA foreign_keys=ON; CREATE TABLE p(a INT); CREATE UNIQUE INDEX pu ON p(a) WHERE a>0; CREATE TABLE c(x INT REFERENCES p(a)); INSERT INTO p VALUES(1); INSERT INTO c VALUES(1)"
        )?,
        Error::Sql(..)
    ));
    assert_eq!(
        &*ss_t_run(
            dir,
            "PRAGMA foreign_keys=ON; CREATE TABLE pg(id INTEGER PRIMARY KEY); CREATE TABLE cg(k INT REFERENCES pg(id) ON UPDATE CASCADE, g INT AS (k*10) STORED); CREATE TABLE lg(x INT); CREATE TRIGGER cg_bu BEFORE UPDATE ON cg BEGIN INSERT INTO lg VALUES(NEW.g); END; INSERT INTO pg VALUES(1); INSERT INTO cg(k) VALUES(1); UPDATE pg SET id=2 WHERE id=1; SELECT k,g FROM cg; SELECT x FROM lg"
        )?,
        "2\t20\n20\n"
    );
    assert!(matches!(
        mt_fails(
            dir,
            "PRAGMA foreign_keys=ON; CREATE TABLE p2(id INTEGER PRIMARY KEY); CREATE TABLE c2(y INT, g INT AS (y) REFERENCES p2(id) ON UPDATE CASCADE); INSERT INTO p2 VALUES(1); INSERT INTO c2(y) VALUES(1); UPDATE p2 SET id=2 WHERE id=1"
        )?,
        Error::Sql(..)
    ));
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE rp1(id INTEGER PRIMARY KEY, u INT, v INT); CREATE UNIQUE INDEX rpu ON rp1(u) WHERE v>0; INSERT INTO rp1 VALUES(1,10,0),(2,10,1); UPDATE OR REPLACE rp1 SET v=1 WHERE id=1; SELECT id,u,v FROM rp1 ORDER BY id"
        )?,
        "1\t10\t1\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE rg(id INTEGER PRIMARY KEY, v INT, gx INT AS (v*10) STORED); CREATE UNIQUE INDEX rgu ON rg(gx); INSERT INTO rg VALUES(1,1),(2,2); UPDATE OR REPLACE rg SET v=2 WHERE id=1; SELECT id,v,gx FROM rg ORDER BY id"
        )?,
        "1\t2\t20\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE ut(id INTEGER PRIMARY KEY, u INT, v INT, w INT); CREATE UNIQUE INDEX upu ON ut(u) WHERE v>0; INSERT INTO ut VALUES(1,10,1,5)"
        )?,
        ""
    );
    assert!(matches!(
        mt_fails(
            dir,
            "INSERT INTO ut(id,u,v,w) VALUES(2,10,1,9) ON CONFLICT(u) DO UPDATE SET w=99"
        )?,
        Error::NotFound
    ));
    assert!(matches!(
        mt_fails(
            dir,
            "INSERT INTO ut(id,u,v,w) VALUES(2,10,1,9) ON CONFLICT(u) WHERE v < 0 DO UPDATE SET w=99"
        )?,
        Error::NotFound
    ));
    assert_eq!(
        &*ss_t_run(
            dir,
            "INSERT INTO ut(id,u,v,w) VALUES(2,10,1,9) ON CONFLICT(u) WHERE (v > 0) DO UPDATE SET w=99; SELECT id,u,v,w FROM ut ORDER BY id"
        )?,
        "1\t10\t1\t99\n"
    );
    Ok(())
}

#[test]
fn orm_blocker_regressions_sequence_rename_and_rewrite() -> TestResult {
    let tmp = TempDir::with_prefix("orm-bl3")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE at(id INTEGER PRIMARY KEY AUTOINCREMENT, v TEXT); INSERT INTO at(v) VALUES('a'); ALTER TABLE at RENAME TO au; SELECT name,seq FROM sqlite_sequence WHERE name='au'"
        )?,
        "au\t1\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "UPDATE sqlite_sequence SET seq='500' WHERE name='au'; INSERT INTO au(v) VALUES('c'); SELECT id FROM au WHERE v='c'; SELECT typeof(seq),seq FROM sqlite_sequence WHERE name='au'"
        )?,
        "501\ninteger\t501\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE ar(id INTEGER PRIMARY KEY AUTOINCREMENT, v TEXT); INSERT INTO ar(v) VALUES('a'); UPDATE sqlite_sequence SET seq=700.0 WHERE name='ar'; INSERT INTO ar(v) VALUES('b'); SELECT id FROM ar WHERE v='b'; SELECT typeof(seq),seq FROM sqlite_sequence WHERE name='ar'"
        )?,
        "701\ninteger\t701\n"
    );
    let e = mt_fails(
        dir,
        "CREATE TABLE af(id INTEGER PRIMARY KEY AUTOINCREMENT, v TEXT UNIQUE); INSERT INTO af(v) VALUES('a'); INSERT OR FAIL INTO af(v) VALUES('b'),('a')",
    )?;
    assert!(matches!(e, Error::Constraint));
    assert_eq!(
        &*ss_t_run(
            dir,
            "SELECT id,v FROM af ORDER BY id; SELECT seq FROM sqlite_sequence WHERE name='af'"
        )?,
        "1\ta\n2\tb\n2\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE bt(a INT, b INT); CREATE INDEX bpi ON bt(b) WHERE a > 0; INSERT INTO bt VALUES(2,1); ALTER TABLE bt RENAME COLUMN a TO c; SELECT sql FROM sqlite_schema WHERE name='bpi'; SELECT b FROM bt WHERE c > 0"
        )?,
        "CREATE INDEX bpi ON bt(b) WHERE c > 0\n1\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE bg(a INT, b INT AS (a+1)); ALTER TABLE bg RENAME COLUMN a TO c; SELECT sql FROM sqlite_schema WHERE name='bg'; INSERT INTO bg(c) VALUES(5); SELECT c,b FROM bg"
        )?,
        "CREATE TABLE bg(c INT, b INT AS (c+1))\n5\t6\n"
    );
    assert!(matches!(
        mt_fails(
            dir,
            "CREATE TABLE bd(a INT, g INT AS (a+1)); ALTER TABLE bd DROP COLUMN a"
        )?,
        Error::Sql(..)
    ));
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE bi(a INT); CREATE INDEX bii ON bi(a) WHERE a>0 /* end */; SELECT sql FROM sqlite_schema WHERE name='bii'; PRAGMA integrity_check"
        )?,
        "CREATE INDEX bii ON bi(a) WHERE a>0 /* end */\nok\n"
    );
    Ok(())
}

#[test]
fn orm_blocker_regressions_rowid_partial_indexes_and_floats() -> TestResult {
    let tmp = TempDir::with_prefix("orm-bl10")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE pt(a REAL); CREATE INDEX pi ON pt(a) WHERE rowid > 0 AND pt.a > .5; CREATE INDEX pj ON pt(a) WHERE oid > 0 AND _rowid_ > 0; INSERT INTO pt VALUES(1.5),(0.2); SELECT a FROM pt WHERE rowid > 0 ORDER BY a; PRAGMA integrity_check"
        )?,
        "0.2\n1.5\nok\n"
    );
    assert!(matches!(
        mt_fails(dir, "CREATE TABLE zr(a INT, b AS (oid))")?,
        Error::Sql(..)
    ));
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE fl(a REAL, b REAL AS (.5 + a)); INSERT INTO fl(a) VALUES(1); SELECT b FROM fl"
        )?,
        "1.5\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE f2(a REAL); CREATE INDEX f2i ON f2(a) WHERE a > .5; INSERT INTO f2 VALUES(1.0),(0.1); SELECT count(*) FROM f2 WHERE a > .5"
        )?,
        "1\n"
    );
    Ok(())
}

#[test]
fn orm_blocker_regressions_introspection_fallbacks_and_views() -> TestResult {
    let tmp = TempDir::with_prefix("orm-bl11")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE base(a REAL NOT NULL, b TEXT); CREATE VIEW v AS SELECT a, b AS c FROM base; PRAGMA table_info(v); PRAGMA table_xinfo(v)"
        )?,
        "0\ta\tREAL\t0\t\t0\n1\tc\tTEXT\t0\t\t0\n0\ta\tREAL\t0\t\t0\t0\n1\tc\tTEXT\t0\t\t0\t0\n"
    );
    assert_eq!(
        &*ss_t_run(dir, "PRAGMA table_xinfo(sqlite_schema)")?,
        "0\ttype\tTEXT\t0\t\t0\t0\n1\tname\tTEXT\t0\t\t0\t0\n2\ttbl_name\tTEXT\t0\t\t0\t0\n3\trootpage\tINT\t0\t\t0\t0\n4\tsql\tTEXT\t0\t\t0\t0\n"
    );
    assert_eq!(
        &*ss_t_run(dir, "PRAGMA table_info(sqlite_master)")?,
        "0\ttype\tTEXT\t0\t\t0\n1\tname\tTEXT\t0\t\t0\n2\ttbl_name\tTEXT\t0\t\t0\n3\trootpage\tINT\t0\t\t0\n4\tsql\tTEXT\t0\t\t0\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE w(a TEXT, b INT, UNIQUE(b), PRIMARY KEY(a)) WITHOUT ROWID; CREATE INDEX iw ON w(b); PRAGMA index_list(w)"
        )?,
        "0\tiw\t0\tc\t0\n1\tsqlite_autoindex_w_2\t1\tpk\t0\n2\tsqlite_autoindex_w_1\t1\tu\t0\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE df(a INT DEFAULT ((1)), c INT DEFAULT (1)); PRAGMA table_info(df)"
        )?,
        "0\ta\tINT\t0\t(1)\t0\n1\tc\tINT\t0\t1\t0\n"
    );
    let c1 = ColSpec {
        name: "a".into(),
        decl: "INT".into(),
        affinity: Affinity::Integer,
        coll: Collation::Binary,
        pk: false,
        integer_pk: false,
        not_null: true,
        slot: 0,
        dflt: Dflt::None,
        generated_virtual: false,
        has_coll: true,
        source: 0,
        visibility: Visibility::Visible,
        dflt_text: None,
        generated: false,
        generated_expr: Str::new(),
        autoincrement: false,
        is_json_tvf_val: false,
    };
    let c2 = ColSpec {
        name: "b".into(),
        decl: "INT".into(),
        affinity: Affinity::Integer,
        coll: Collation::Binary,
        pk: false,
        integer_pk: false,
        not_null: false,
        slot: 1,
        dflt: Dflt::Unsupported,
        generated_virtual: false,
        has_coll: true,
        source: 0,
        visibility: Visibility::Visible,
        dflt_text: None,
        generated: false,
        generated_expr: Str::new(),
        autoincrement: false,
        is_json_tvf_val: false,
    };
    let t = Table {
        name: Str::lit("t"),
        root: 2,
        sql: Str::lit("CREATE TABLE t(a INT NOT NULL, b INT COLLATE UNKNOWN_COLL)"),
        cols: vec![c1, c2],
        rowid_alias: None,
        without_rowid: false,
        cluster: None,
        generated: Vec::new(),
        generated_order: Vec::new(),
        autoincrement: None,
    };
    assert!(matches!(
        table_def_for_with_key(&t, default_hash_key()),
        None
    ));
    assert!(table_notnull(&t, &None, 0));
    assert!(!table_notnull(&t, &None, 1));
    Ok(())
}

#[test]
fn orm_blocker_regressions_update_delete_subquery_semantics() -> TestResult {
    let tmp = TempDir::with_prefix("orm-bl12")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT); INSERT INTO t VALUES(1,10),(2,20),(3,30); UPDATE t SET v=v+10 WHERE EXISTS (SELECT 1 FROM t o WHERE o.id=t.id-1 AND o.v<25); SELECT id,v FROM t ORDER BY id"
        )?,
        "1\t10\n2\t30\n3\t40\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "DELETE FROM t; INSERT INTO t VALUES(1,10),(2,20),(3,30); UPDATE t SET v=v+(SELECT max(v) FROM t); SELECT id,v FROM t ORDER BY id"
        )?,
        "1\t40\n2\t50\n3\t60\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE q(id INTEGER PRIMARY KEY, v INT); INSERT INTO q VALUES(1,10),(2,20); UPDATE q SET v=(SELECT abs(-9223372036854775808) FROM q o WHERE o.id=q.id AND o.id=1) WHERE id=2; SELECT id,quote(v) FROM q ORDER BY id"
        )?,
        "1\t10\n2\tNULL\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "UPDATE q SET v=(SELECT abs(-9223372036854775808) FROM q) WHERE id=99; SELECT count(*) FROM q"
        )?,
        "2\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE ct(id TEXT COLLATE NOCASE, v INT); CREATE TABLE cu(id TEXT); INSERT INTO ct VALUES('a',0); INSERT INTO cu VALUES('A'); UPDATE ct SET v=1 WHERE EXISTS (SELECT 1 FROM cu WHERE ct.id = cu.id); SELECT v FROM ct"
        )?,
        "1\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE at(id TEXT, v INT); INSERT INTO at VALUES('2',0); UPDATE at SET v=99 WHERE EXISTS (SELECT 1 FROM at o WHERE at.id = 2); SELECT v FROM at"
        )?,
        "99\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE rt(v TEXT); INSERT INTO rt VALUES('A'),('b'); DELETE FROM rt WHERE (v || '') IN (SELECT 'a' COLLATE NOCASE); SELECT v FROM rt"
        )?,
        "b\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE nt(id INTEGER PRIMARY KEY, v INT); INSERT INTO nt VALUES(1,10),(2,NULL),(3,20); UPDATE nt SET v=0 WHERE v NOT IN (SELECT v FROM nt WHERE id=2); SELECT id,quote(v) FROM nt ORDER BY id"
        )?,
        "1\t10\n2\tNULL\n3\t20\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE st(id INTEGER PRIMARY KEY, v INT); INSERT INTO st VALUES(1,0); CREATE TABLE su(x INT); INSERT INTO su VALUES(1),(-9223372036854775808); UPDATE st SET v=(SELECT abs(o.x) FROM su o); SELECT v FROM st"
        )?,
        "1\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "UPDATE st SET v=2 WHERE EXISTS (SELECT abs(o.x) FROM su o); SELECT v FROM st"
        )?,
        "2\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE ri(a TEXT, b TEXT COLLATE NOCASE); CREATE INDEX ria ON ri(a); CREATE INDEX rib ON ri(b); INSERT INTO ri VALUES('x','Y'),('z','y'); REINDEX BINARY; REINDEX NOCASE; REINDEX ri; SELECT count(*) FROM ri WHERE b='y'; PRAGMA integrity_check"
        )?,
        "2\nok\n"
    );
    assert!(matches!(
        mt_fails(
            dir,
            "CREATE TABLE empty(id INT); DELETE FROM empty WHERE id IN (SELECT bad FROM empty)"
        )?,
        Error::NotFound
    ));
    Ok(())
}

#[test]
fn orm_blocker_regressions_update_delete_subquery_prepare_and_params() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, v INT); INSERT INTO t VALUES(1,10),(2,20),(3,30)")?;
        let mut st = db.prepare("UPDATE t SET v = v + ?1 WHERE id IN (SELECT id FROM t WHERE v >= ?2 AND id IN (SELECT id FROM t WHERE id <> ?3))")?;
        let run = 'try_7: {
            match st.bind(1, &OwnedVal::Int(5)) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(20)) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            match st.bind(3, &OwnedVal::Int(9)) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(
                match connection_int(db, "SELECT v FROM t WHERE id=2") {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                },
                25
            );
            assert_eq!(
                match connection_int(db, "SELECT v FROM t WHERE id=3") {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                },
                35
            );
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        let _ = db.exec("CREATE TABLE empty(id INT)")?;
        assert!(
            prepare_error(db, "DELETE FROM empty WHERE id IN (SELECT bad FROM empty)")
                == Some(Error::NotFound)
        );
        assert!(
            prepare_error(
                db,
                "UPDATE empty SET id=1 WHERE nope IN (SELECT id FROM empty)"
            ) == Some(Error::NotFound)
        );
        assert!(
            prepare_error(db, "DELETE FROM empty WHERE id IN (SELECT 1 FROM missing)")
                == Some(Error::NotFound)
        );
        assert!(
            prepare_error(
                db,
                "DELETE FROM empty WHERE EXISTS (SELECT 1 FROM empty o WHERE o.id = empty.bad)"
            ) == Some(Error::NotFound)
        );
        Ok(())
    }
}

#[test]
fn orm_subquery_membership_lhs_and_prepare_validation() -> TestResult {
    {
        let tmp = TempDir::with_prefix("orm-w2a")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        assert_eq!(
            &*ss_t_run(
                dir,
                "CREATE TABLE t(v INT); INSERT INTO t VALUES(1),(2); DELETE FROM t WHERE (SELECT 1) IN (SELECT 1); SELECT count(*) FROM t"
            )?,
            "0\n"
        );
        assert_eq!(
            &*ss_t_run(
                dir,
                "CREATE TABLE t2(v INT); INSERT INTO t2 VALUES(1),(2); DELETE FROM t2 WHERE (SELECT 2) IN (SELECT 1); SELECT count(*) FROM t2"
            )?,
            "2\n"
        );
    }
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE empty(id INT)")?;
        assert!(
            prepare_error(db, "UPDATE empty SET id = (SELECT 1, 2)") == Some(Error::Unsupported)
        );
        assert!(
            prepare_error(db, "DELETE FROM empty WHERE id IN (SELECT 1, 2)")
                == Some(Error::Unsupported)
        );
        Ok(())
    }
}

#[test]
fn orm_exists_skips_projection_and_clamps_limits() -> TestResult {
    let tmp = TempDir::with_prefix("orm-w2b")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT); INSERT INTO t VALUES(1,0); CREATE TABLE u(x INT); INSERT INTO u VALUES(0),(-9223372036854775808); UPDATE t SET v=1 WHERE EXISTS (SELECT abs(-9223372036854775808)); SELECT v FROM t"
        )?,
        "1\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "UPDATE t SET v=(SELECT abs(x) FROM u LIMIT 2); SELECT v FROM t"
        )?,
        "0\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "UPDATE t SET v=9 WHERE EXISTS (SELECT abs(-9223372036854775808) LIMIT 0); SELECT v FROM t"
        )?,
        "0\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "UPDATE t SET v=(SELECT abs(x) FROM u LIMIT 0); SELECT quote(v) FROM t"
        )?,
        "NULL\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE g(x INT); INSERT INTO g VALUES(10),(20); CREATE TABLE td(id INT); INSERT INTO td VALUES(1); DELETE FROM td WHERE EXISTS (SELECT x FROM g GROUP BY 1 HAVING count(*) > 1); SELECT count(*) FROM td"
        )?,
        "1\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "DELETE FROM td WHERE EXISTS (SELECT x AS alias FROM g WHERE alias = 10); SELECT count(*) FROM td"
        )?,
        "0\n"
    );
    Ok(())
}

#[test]
fn orm_generated_parent_key_compiles_child_triggers_before_cascade() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA foreign_keys=ON; CREATE TABLE p(a INT, u INT AS (a*10) STORED UNIQUE); CREATE TABLE c(k INT REFERENCES p(u) ON UPDATE CASCADE); CREATE TABLE log(oldk INT, newk INT); CREATE TRIGGER c_au AFTER UPDATE ON c BEGIN INSERT INTO log VALUES(OLD.k, NEW.k); END; INSERT INTO p(a) VALUES(1); INSERT INTO c VALUES(10)")?;
        let mut st = db.prepare("UPDATE p SET a=2 WHERE a=1")?;
        let run = 'try_8: {
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        assert_eq!(connection_int(db, "SELECT k FROM c")?, 20);
        assert_eq!(connection_int(db, "SELECT oldk FROM log")?, 10);
        assert_eq!(connection_int(db, "SELECT newk FROM log")?, 20);
        Ok(())
    }
}

#[test]
fn orm_partial_conflict_target_compares_collate_and_derived_params_bind() -> TestResult {
    {
        let tmp = TempDir::with_prefix("orm-w2c")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        assert_eq!(
            &*ss_t_run(
                dir,
                "CREATE TABLE t(id INTEGER PRIMARY KEY, u INT, a TEXT, b TEXT, w INT); CREATE UNIQUE INDEX pu ON t(u) WHERE a COLLATE NOCASE = b; INSERT INTO t VALUES(1,10,'X','x',5)"
            )?,
            ""
        );
        assert!(matches!(
            mt_fails(
                dir,
                "INSERT INTO t(id,u,a,b,w) VALUES(2,10,'X','x',9) ON CONFLICT(u) WHERE a COLLATE BINARY = b DO UPDATE SET w=99"
            )?,
            Error::NotFound
        ));
        assert_eq!(
            &*ss_t_run(
                dir,
                "INSERT INTO t(id,u,a,b,w) VALUES(2,10,'X','x',9) ON CONFLICT(u) WHERE a COLLATE NOCASE = b DO UPDATE SET w=99; SELECT w FROM t WHERE id=1"
            )?,
            "99\n"
        );
    }
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ =
            db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, v INT); INSERT INTO t VALUES(1,0)")?;
        let mut st = db.prepare("UPDATE t SET v = (SELECT x FROM (SELECT ?1 AS x))")?;
        let run = 'try_9: {
            match st.bind(1, &OwnedVal::Int(42)) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        assert_eq!(connection_int(db, "SELECT v FROM t WHERE id=1")?, 42);
    }
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE g(x INT); INSERT INTO g VALUES(10),(20); CREATE TABLE t(id INT); INSERT INTO t VALUES(1)")?;
        let _ =
            db.exec("DELETE FROM t WHERE NOT EXISTS (SELECT DISTINCT x FROM g LIMIT 1 OFFSET 1)")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 1);
        let _ =
            db.exec("DELETE FROM t WHERE NOT EXISTS (SELECT DISTINCT x FROM g LIMIT 1 OFFSET 2)")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 0);
        Ok(())
    }
}

#[test]
fn auto_index_ordinal_returns_none_on_overflowing_numeric_suffix_instead_of_trapping() -> TestResult
{
    assert!(matches!(
        auto_index_ordinal("t", "sqlite_autoindex_t_1"),
        Some(1)
    ));
    assert!(matches!(
        auto_index_ordinal("t", "sqlite_autoindex_t_18446744073709551615"),
        Some(18_446_744_073_709_551_615)
    ));
    assert!(matches!(
        auto_index_ordinal("t", "sqlite_autoindex_t_18446744073709551616"),
        None
    ));
    assert!(matches!(
        auto_index_ordinal("t", "sqlite_autoindex_t_99999999999999999999999"),
        None
    ));
    assert!(matches!(
        auto_index_ordinal("t", "sqlite_autoindex_t_12x"),
        None
    ));
    Ok(())
}

#[test]
fn seq_advance_cached_preserves_negative_sqlite_sequence_rows_without_clamping_to_zero()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let out = write_test_script(
            "CREATE TABLE t_neg_seq(id INTEGER PRIMARY KEY AUTOINCREMENT, v); INSERT INTO t_neg_seq VALUES(-5, 'a'); UPDATE sqlite_sequence SET seq = -10 WHERE name = 't_neg_seq'; INSERT INTO t_neg_seq VALUES(-3, 'b'); SELECT seq FROM sqlite_sequence WHERE name = 't_neg_seq'; INSERT INTO t_neg_seq VALUES(-20, 'c'); SELECT seq FROM sqlite_sequence WHERE name = 't_neg_seq'",
        )?;
        assert_eq!(&*out, "-3\n-3\n");
        Ok(())
    }
}
