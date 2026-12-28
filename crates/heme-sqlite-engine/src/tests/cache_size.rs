use super::*;

// Rowids 1..16384, each with a 10-byte name: about 70 table pages.
pub fn cache_rows() -> Result<(), Error> {
    let mut script = Str::lit(
        "CREATE TABLE t(k INTEGER PRIMARY KEY, v INT, name TEXT); INSERT INTO t VALUES(1, 0, 'name000001');",
    );
    for i in 0u64..14 {
        script = Str::from(format!(
            "{script} INSERT INTO t(v, name) SELECT v, name FROM t;"
        ));
    }
    let _ = write_test_script(&script)?;
    Ok(())
}

// The prepared PRAGMA read a C caller makes: one typed row, then DONE.
pub fn cache_setting(db: &mut Database, sql: &str) -> Result<i64, Error> {
    let mut st = db.prepare(sql)?;
    let read = 'try_1: {
        if (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        }) != StepResult::Row
        {
            break 'try_1 Err(Error::Corrupt);
        }
        let n = match test_integer(&st, 0) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        if (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        }) != StepResult::Done
        {
            break 'try_1 Err(Error::Corrupt);
        }
        Ok(n)
    };
    checked_finish(st, db)?;
    match read {
        Ok(n) => Ok(n),
        Err(e) => Err(e),
    }
}

#[test]
fn cache_size_answers_the_default_budget_takes_pages_or_kib_and_shrinks_a_warm_reader_at_once()
-> TestResult {
    {
        let _fs = MemRoot::new();

        cache_rows()?;
        let db = Database::open("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert_eq!(cache_setting(db, "PRAGMA cache_size")?, -8192);
        for k in 1..61i64 {
            assert_eq!(
                connection_int(
                    db,
                    &Str::from(format!("SELECT length(name) FROM t WHERE k={}", k * 263))
                )?,
                10
            );
        }
        assert!(db.session.pager.pool.frames.len() > 16);
        let _ = db.exec("PRAGMA cache_size = -40")?;
        assert!(db.session.pager.pool.ceiling == 10 && db.session.pager.pool.frames.len() == 10);
        assert_eq!(cache_setting(db, "PRAGMA main.cache_size")?, -40);
        for k in 1..61i64 {
            assert_eq!(
                connection_int(
                    db,
                    &Str::from(format!("SELECT k FROM t WHERE k={}", k * 263))
                )?,
                k * 263
            );
            assert!(db.session.pager.pool.frames.len() <= 10);
        }
        let _ = db.exec("PRAGMA cache_size = 64")?;
        assert!(
            db.session.pager.pool.ceiling == 64 && cache_setting(db, "PRAGMA cache_size")? == 64
        );
        let _ = db.exec("PRAGMA cache_size(0)")?;
        assert!(
            db.session.pager.pool.ceiling == 10 && cache_setting(db, "PRAGMA cache_size")? == 0
        );
        let _ = db.exec("PRAGMA cache_size = 99999999")?;
        assert!(
            db.session.pager.pool.ceiling == 32768
                && cache_setting(db, "PRAGMA cache_size")? == 99999999
        );
        assert!(matches!(
            db.exec("PRAGMA cache_size = big"),
            Err(Error::Sql(..))
        ));
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 16384);
        Ok(())
    }
}

#[test]
fn cache_size_shrinking_inside_a_write_transaction_spills_private_pages_and_commits_them_intact()
-> TestResult {
    {
        let _fs = MemRoot::new();

        cache_rows()?;
        // The writer closes before a reader opens the published file.
        {
            let db = Database::open_writer("/db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert_eq!(cache_setting(db, "PRAGMA cache_size")?, -16384);
            let _ = db.exec("BEGIN; UPDATE t SET v = k")?;
            let _ = db.exec("PRAGMA cache_size = 10")?;
            assert!(
                db.session.pager.pool.ceiling == 10 && db.session.pager.pool.frames.len() <= 10
            );
            let _ = db.exec("UPDATE t SET v = v + 1 WHERE k % 7 = 0; COMMIT")?;
            assert_eq!(connection_int(db, "SELECT sum(v) FROM t")?, 134_228_260);
            assert_eq!(cache_setting(db, "PRAGMA cache_size")?, 10);
        }
        let reader = Database::open("/db")?;
        let mut reader_scope = Scoped::new(reader, Database::close);
        let reader = &mut *reader_scope;
        assert_eq!(connection_int(reader, "SELECT sum(v) FROM t")?, 134_228_260);
        assert_eq!(connection_int(reader, "SELECT v FROM t WHERE k=14")?, 15);
        Ok(())
    }
}

#[test]
fn pragma_page_size_recomputes_negative_kib_cache_size_budgets_and_overflow_literals_yield_zero()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/new_page_size", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA cache_size = -1024")?;
        assert_eq!(db.session.pager.pool.ceiling, 256);
        let _ = db.exec("PRAGMA page_size = 65536")?;
        assert_eq!(db.session.pager.pool.ceiling, 16);
        assert_eq!(cache_setting(db, "PRAGMA cache_size")?, -1024);
        let _ = db.exec("PRAGMA page_size = 512")?;
        assert_eq!(db.session.pager.pool.ceiling, 2048);
        assert_eq!(cache_setting(db, "PRAGMA cache_size")?, -1024);
        let _ = db.exec("PRAGMA cache_size = 99999999999999999999999")?;
        assert!(
            db.session.pager.pool.ceiling == 10 && cache_setting(db, "PRAGMA cache_size")? == 0
        );
        let _ = db.exec("PRAGMA cache_size = -99999999999999999999999")?;
        assert!(
            db.session.pager.pool.ceiling == 10 && cache_setting(db, "PRAGMA cache_size")? == 0
        );
        let _ = db.exec("PRAGMA cache_size = 0x10000000000000000")?;
        assert!(
            db.session.pager.pool.ceiling == 10 && cache_setting(db, "PRAGMA cache_size")? == 0
        );
        Ok(())
    }
}

#[test]
fn seek_layout_fails_corrupt_instead_of_trapping_on_a_ticket_past_a_shrunken_pool() -> TestResult {
    {
        let _fs = MemRoot::new();

        cache_rows()?;
        let db = Database::open("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let mut stale: Option<Ticket> = None;
        for p in 2..64u64 {
            let pid = page_id(db.session.pager.pool.geometry, p, 100)?;
            let t = fetch(
                &mut db.session.pager,
                pid,
                VisibilityAt::Current,
                ReadHint::Seek,
            )?;
            if t.slot.raw as u64 >= 10 {
                stale = Some(t);
                break;
            }
        }
        let Some(t) = stale else {
            assert!(false);
            return Ok(());
        };
        let _ = db.exec("PRAGMA cache_size = 10")?;
        assert_eq!(db.session.pager.pool.frames.len() as u64, 10);
        assert!(matches!(
            seek_layout(&mut db.session.pager.pool, t),
            Err(Error::Corrupt)
        ));
        Ok(())
    }
}
