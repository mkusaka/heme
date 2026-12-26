use super::*;

pub fn connection_int(db: &mut Database, sql: &str) -> Result<i64, Error> {
    let result = db.query(sql)?;
    if matches!(result.cell(0, 0), Some(_))
        && let OwnedVal::Int(n) = &result.rows[0].vals[0]
    {
        return Ok(*n);
    }
    Err(Error::Corrupt)
}

pub fn connection_contended(path: &str, writer: bool) -> bool {
    let db = match 'try_1: {
        Ok(if writer {
            match Database::open_writer(path, "") {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            }
        } else {
            match Database::open(path) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            }
        })
    } {
        Ok(v) => v,
        Err(e) => return matches!(e, Error::Busy),
    };
    Database::close(db);
    false
}

#[test]
fn connection_retains_earlier_changes_after_failed_values_update_and_create_unique_index()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert!(!fs::exists("/db")?);
        assert_eq!(db.exec("; ; -- nothing")?.rows, 0);
        let _ = db.exec("CREATE TABLE q(k INTEGER PRIMARY KEY,v INT UNIQUE,x INT); BEGIN; INSERT INTO q VALUES(1,7,1)")?;
        let bad = db.exec("INSERT INTO q VALUES(2,8,1),(3,7,2) RETURNING k; COMMIT");
        assert!(matches!(bad, Err(Error::Constraint)));
        assert_eq!(connection_int(db, "SELECT count(*) FROM q")?, 1);
        let _ = db.exec("SAVEPOINT a; INSERT INTO q VALUES(4,9,1)")?;
        assert!(matches!(
            db.exec("UPDATE q SET v=10 RETURNING v"),
            Err(Error::Constraint)
        ));
        assert_eq!(connection_int(db, "SELECT sum(v) FROM q")?, 16);
        assert!(matches!(
            db.exec("CREATE UNIQUE INDEX ix ON q(x)"),
            Err(Error::Constraint)
        ));
        assert_eq!(
            connection_int(db, "SELECT count(*) FROM sqlite_schema WHERE name='ix'")?,
            0
        );
        let _ = db.exec("ROLLBACK TO a; RELEASE a; INSERT INTO q VALUES(4,9,1); COMMIT")?;
        assert_eq!(connection_int(db, "SELECT sum(v) FROM q")?, 16);
        assert!(matches!(
            db.exec("INSERT INTO q VALUES(5,10,1),(6,9,1)"),
            Err(Error::Constraint)
        ));
        assert!(!in_transaction(&db.session.pager));
        assert_eq!(connection_int(db, "SELECT count(*) FROM q")?, 2);
        assert!(matches!(
            db.exec("SELECT abs(-9223372036854775808)"),
            Err(Error::IntegerOverflow)
        ));
        Ok(())
    }
}

#[test]
fn connection_holds_file_rights_between_calls_close_aborts_a_pending_transaction() -> TestResult {
    let tmp = TempDir::with_prefix("db-lease")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let path = format!("{dir}/db");
    let exclusive = target_os() as u8 == 2;
    {
        let db = Database::open_writer(&path, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA journal_mode=WAL; CREATE TABLE q(k INTEGER PRIMARY KEY, v); INSERT INTO q VALUES(2,42)")?;
        assert!(connection_contended(&path, true) == exclusive);
        assert!(connection_contended(&path, false) == exclusive);
        let _ = db.exec("BEGIN; UPDATE q SET v=17")?;
        assert_eq!(connection_int(db, "SELECT v FROM q")?, 17);
    }
    let r = Database::open(&path)?;
    let mut r_scope = Scoped::new(r, Database::close);
    let r = &mut *r_scope;
    assert!(connection_contended(&path, true) == exclusive);
    assert!(matches!(r.exec("DELETE FROM q"), Err(Error::Transaction)));
    assert_eq!(connection_int(r, "SELECT v FROM q")?, 42);
    Ok(())
}

#[test]
fn connection_point_projections_follow_changed_slots_and_schema_rollback() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ =
            db.exec("CREATE TABLE q(k INTEGER PRIMARY KEY, v, x); INSERT INTO q VALUES(1,11,22)")?;
        let arg: Vec<OwnedVal> = vec![OwnedVal::Int(1)];
        let point = "SELECT v FROM q WHERE k=?1";
        let first = db.query_params(point, &arg)?;
        assert!(matches!(&first.rows[0].vals[0], OwnedVal::Int(x) if *x == 11));
        let _ = db.exec("SAVEPOINT s; DROP TABLE q; CREATE TABLE q(k INTEGER PRIMARY KEY, x, v); INSERT INTO q VALUES(1,33,44)")?;
        let second = db.query_params(point, &arg)?;
        assert!(matches!(&second.rows[0].vals[0], OwnedVal::Int(x) if *x == 44));
        let _ = db.exec("ROLLBACK TO s; RELEASE s; VACUUM MAIN")?;
        let last = db.query_params(point, &arg)?;
        assert!(matches!(&last.rows[0].vals[0], OwnedVal::Int(x) if *x == 11));
        assert!(matches!(db.query(point), Err(Error::Usage)));
        Ok(())
    }
}

#[test]
fn connection_refuses_a_substituted_file_before_a_new_edit() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(v); INSERT INTO t VALUES(1)")?;
        fs::rename("/db", "/old")?;
        fs::write("/db", &[])?;
        assert!(matches!(db.exec("UPDATE t SET v=3"), Err(Error::Busy)));
        assert_eq!(fs::stat("/db")?.len, 0);
        Ok(())
    }
}

#[test]
fn connection_cannot_keep_writing_after_publisher_failure() -> TestResult {
    {
        let _layer_0 = provide(&DISK, TraceDisk::provide());

        {
            let _layer_0 = provide(&FS, SimFsLayer::provide());

            let db = Database::open_writer("/db", "/")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ =
                db.exec("PRAGMA journal_mode=WAL; CREATE TABLE q(k); INSERT INTO q VALUES(0)")?;
            {
                let got = service(&DISK).faults(SimFsFaults {
                    eio_at: 1,
                    space: 0,
                    eintr_mask: 0,
                    read_eio_at: 0,
                    meta_eio_at: 0,
                    short_write_at: 0,
                    drop_dirty_on_sync_eio: false,
                    ordered_volatile: false,
                    subsector_tear: false,
                });
                got
            };
            assert!(matches!(db.exec("UPDATE q SET k=1"), Err(Error::Io)));
            assert!(matches!(db.session.pager.phase, Phase::Poisoned));
            assert!(matches!(db.exec("ROLLBACK"), Err(Error::Io)));
            assert!(matches!(db.query("SELECT * FROM q"), Err(Error::Io)));
            Ok(())
        }
    }
}

#[test]
fn connection_carries_closed_physical_ownership_through_wal_successors_not_across_opens()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE t(k INTEGER PRIMARY KEY,v INT); INSERT INTO t VALUES(1,0); PRAGMA journal_mode=WAL",
        )?;
        for &start in [0i64, 32].iter() {
            let db = Database::open_writer("/db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("PRAGMA wal_autocheckpoint=0; PRAGMA synchronous=FULL")?;
            let seen = db.session.pager.observed;
            assert_eq!(seen.admissions, 1);
            assert_eq!(seen.closed, 1);
            assert_eq!(seen.claims, 2);
            assert!(seen.visits >= 2);
            assert_eq!(seen.successors, 0);
            for i in 1..33u64 {
                let _ = db.exec("BEGIN IMMEDIATE; UPDATE t SET v=v+1 WHERE k=1; COMMIT")?;
                assert!(vs_proven(&db.session.pager));
                let now = db.session.pager.observed;
                assert_eq!(now.admissions, seen.admissions);
                assert_eq!(now.visits, seen.visits);
                assert_eq!(now.claims, seen.claims);
                assert_eq!(now.catalogs, seen.catalogs);
                assert_eq!(now.successors, i);
            }
            assert_eq!(connection_int(db, "SELECT v FROM t")?, start + 32);
        }
        Ok(())
    }
}
