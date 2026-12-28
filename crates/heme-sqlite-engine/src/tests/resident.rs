use super::*;

// Resident point steps on private volumes, and the seek memo's invalidation.
// Every lookup is checked against a row model, whichever path answered it.
/// A model slot with no row.
pub const RS_NONE: i64 = -9_000_000_000;

pub fn rs_rows(first: u64, last: u64, scale: i64) -> Str {
    let mut sql = Str::lit("INSERT INTO t(id,v) VALUES");
    for k in first..(last + 1) {
        if k != first {
            sql.push_str(",");
        }
        sql.push_str(&Str::from(format!("({k},{})", k as i64 * scale)));
    }
    sql
}

// ---- seek memo ---------------------------------------------------------------
pub fn rs_int(value: &OwnedVal) -> Result<i64, Error> {
    let OwnedVal::Int(v) = value else {
        return Err(Error::Corrupt);
    };
    Ok(*v)
}

pub fn rs_point(db: &mut Database, st: &mut Statement, k: i64) -> Result<Option<i64>, Error> {
    st.bind(1, &OwnedVal::Int(k))?;
    let mut out: Option<i64> = None;
    if matches!(st.step(db)?, StepResult::Row) {
        out = Some(rs_int(st.column(0)?)?);
    }
    st.reset(db)?;
    Ok(out)
}

pub fn rs_check(db: &mut Database, st: &mut Statement, model: &[i64]) -> Result<(), Error> {
    for k in 0..model.len() as u64 {
        let got = rs_point(db, st, k as i64)?;
        let want = model[k as usize];
        if want == RS_NONE {
            assert!(matches!(got, None));
        } else {
            assert!(matches!(got, Some(v) if v == want));
        }
    }
    Ok(())
}

pub fn rs_close(st: Statement, db: &mut Database) -> Result<(), Error> {
    match Statement::finish(st, db) {
        StatementEnd::Closed => Ok(()),
        StatementEnd::Failed(e) => Err(e),
        StatementEnd::WrongOwner(still) => {
            release_statement(still);
            Err(Error::Usage)
        }
    }
}

#[test]
fn the_leaf_memo_answers_repeats_in_one_request_and_follows_splits_deletes_savepoints_and_cache_shrinks()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let mut seed = Str::lit(
            "PRAGMA page_size=512; CREATE TABLE t(id INTEGER PRIMARY KEY, v INT); INSERT INTO t(id,v) VALUES",
        );
        for k in 1u64..401 {
            if k != 1 {
                seed.push_str(",");
            }
            seed.push_str(&Str::from(format!("({},{})", 2 * k, k as i64)));
        }
        let _ = db.exec(&seed)?;
        let mut model = vec![RS_NONE; 1002];
        for k in 1u64..401 {
            model[(2 * k) as usize] = k as i64;
        }
        let mut st = db.prepare("SELECT v FROM t WHERE id=?1")?;
        let run: Result<(), Error> = 'try_2: {
            match rs_check(db, &mut st, &model) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            // A repeat lands on the remembered leaf: one request, no descent.
            let _ = match rs_point(db, &mut st, 400) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            let before = db.session.pager.requests;
            assert!(
                matches!(match rs_point(db, &mut st, 400) { Ok(v) => v, Err(e) => break 'try_2 Err(e) }, Some(v) if v == 200)
            );
            assert_eq!(db.session.pager.requests - before, 1);
            let leaf = db.session.pager.memo.leaf;
            assert!(leaf.gen_ == db.session.pager.memo.gen_ && leaf.low <= 400 && 400 <= leaf.high);
            // Odd keys split every leaf; the memoized leaf's own boundaries go too.
            let mut odd = Str::lit("INSERT INTO t(id,v) VALUES");
            for k in 0u64..400 {
                if k != 0 {
                    odd.push_str(",");
                }
                odd.push_str(&Str::from(format!("({},{})", 2 * k + 1, -1 - k as i64)));
                model[(2 * k + 1) as usize] = -1 - k as i64;
            }
            let _ = match db.exec(&odd) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            match rs_check(db, &mut st, &model) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            let _ = match rs_point(db, &mut st, 500) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            let edge = db.session.pager.memo.leaf;
            let low = edge.low.max(1);
            let high = edge.high.min(1000);
            let _ = match db.exec(&Str::from(format!(
                "DELETE FROM t WHERE id={low} OR id={high}"
            ))) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            model[low as u64 as usize] = RS_NONE;
            model[high as u64 as usize] = RS_NONE;
            match rs_check(db, &mut st, &model) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            // Savepoint and transaction rollbacks restore the committed origin.
            let _ = match db.exec("BEGIN; SAVEPOINT s; UPDATE t SET v=v+1000 WHERE id<300") {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            for k in 0u64..300 {
                let want = model[k as usize];
                let got = match rs_point(db, &mut st, k as i64) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                if want == RS_NONE {
                    assert!(matches!(got, None));
                } else {
                    assert!(matches!(got, Some(v) if v == want + 1000));
                }
            }
            let _ = match db.exec("ROLLBACK TO s") {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            match rs_check(db, &mut st, &model) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            let _ = match db.exec("RELEASE s; DELETE FROM t WHERE id%3=0") {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            for k in 0..model.len() as u64 {
                if k % 3 == 0 {
                    assert!(matches!(
                        match rs_point(db, &mut st, k as i64) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        },
                        None
                    ));
                }
            }
            let _ = match db.exec("ROLLBACK") {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            match rs_check(db, &mut st, &model) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            let _ = match db.exec("BEGIN; UPDATE t SET v=-v WHERE id%5=0; COMMIT") {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            for k in 0..model.len() as u64 {
                if k % 5 == 0 && model[k as usize] != RS_NONE {
                    model[k as usize] = -model[k as usize];
                }
            }
            match rs_check(db, &mut st, &model) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            // Shrinking the pool evicts remembered slots in place.
            let _ = match db.exec("PRAGMA cache_size=4") {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            for &k in [low as u64 + 1, 2, 999, 500, 501, 2].iter() {
                let got = match rs_point(db, &mut st, k as i64) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                if model[k as usize] == RS_NONE {
                    assert!(matches!(got, None));
                } else {
                    assert!(matches!(got, Some(v) if v == model[k as usize]));
                }
            }
            match rs_check(db, &mut st, &model) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            let _ = match db.exec("PRAGMA cache_size=2000") {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(())
        };
        rs_close(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        };
        Ok(())
    }
}

#[test]
fn the_page_memo_is_sized_to_the_pool_16_slots_for_a_tiny_pool_at_most_1_024() -> TestResult {
    assert!(
        memo_slots(4) == 16
            && memo_slots(100) == 128
            && memo_slots(512) == 512
            && memo_slots(32768) == 1024
    );
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA page_size=512; PRAGMA cache_size=4; CREATE TABLE t(id INTEGER PRIMARY KEY, v INT)")?;
        let _ = db.exec(&rs_rows(1, 300, 2))?;
        let mut st = db.prepare("SELECT v FROM t WHERE id=?1")?;
        let run: Result<(), Error> = 'try_3: {
            assert!(
                matches!(match rs_point(db, &mut st, 150) { Ok(v) => v, Err(e) => break 'try_3 Err(e) }, Some(v) if v == 300)
            );
            assert_eq!(db.session.pager.memo.pages.len() as u64, 16);
            Ok(())
        };
        rs_close(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        };
        Ok(())
    }
}

#[test]
fn the_seek_memo_follows_wal_commits_checkpoints_and_another_writer_s_snapshot() -> TestResult {
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/db", "/")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let mut seed = Str::lit(
            "PRAGMA page_size=512; PRAGMA journal_mode=WAL; CREATE TABLE t(id INTEGER PRIMARY KEY, v INT); INSERT INTO t(id,v) VALUES",
        );
        for k in 1u64..501 {
            if k != 1 {
                seed.push_str(",");
            }
            seed.push_str(&Str::from(format!("({k},{})", k as i64)));
        }
        let _ = a.exec(&seed)?;
        let mut model = vec![RS_NONE; 502];
        for k in 1u64..501 {
            model[k as usize] = k as i64;
        }
        let mut st = a.prepare("SELECT v FROM t WHERE id=?1")?;
        let run: Result<(), Error> = 'try_4: {
            assert!(wal_pages(&a.session.pager) != 0);
            match rs_check(a, &mut st, &model) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            for round in 0u64..3 {
                let _ = match a.exec(&Str::from(format!("UPDATE t SET v=v*2 WHERE id%7={round}"))) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                for k in 1u64..501 {
                    if k % 7 == round {
                        model[k as usize] *= 2;
                    }
                }
                match rs_check(a, &mut st, &model) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
            }
            let _ = match a.exec("PRAGMA wal_checkpoint(TRUNCATE)") {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match rs_check(a, &mut st, &model) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            let b = match Database::open_writer("/db", "/") {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            let mut b_scope = Scoped::new(b, Database::close);
            let b = &mut *b_scope;
            let _ = match b.exec("UPDATE t SET v=0 WHERE id>250; DELETE FROM t WHERE id=3") {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            for k in 251u64..501 {
                model[k as usize] = 0;
            }
            model[3] = RS_NONE;
            match rs_check(a, &mut st, &model) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            let _ = match b.exec("BEGIN IMMEDIATE; INSERT INTO t VALUES(3, 33); COMMIT") {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            model[3] = 33;
            match rs_check(a, &mut st, &model) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            }
            Ok(())
        };
        rs_close(st, a)?;
        if let Err(e) = run {
            return Err(e.into());
        };
        Ok(())
    }
}

// ---- named files ---------------------------------------------------------------
pub fn rs_query_int(db: &mut Database, sql: &str) -> Result<i64, Error> {
    let rows = db.query(sql)?;
    let Some(cell) = rows.cell(0, 0) else {
        return Err(Error::Corrupt);
    };
    rs_int(cell)
}

pub fn rs_replace_name() -> Result<(), Error> {
    if let Err(e) = 'try_5: {
        match fs::rename("/db", "/old") {
            Ok(v) => v,
            Err(e) => break 'try_5 Err(e),
        };
        match fs::write("/db", &[]) {
            Ok(v) => v,
            Err(e) => break 'try_5 Err(e),
        }
        Ok(())
    } {
        let _ = e;
        return Err(Error::Io);
    };
    Ok(())
}

pub fn rs_restore_name() -> Result<(), Error> {
    if let Err(e) = 'try_6: {
        match fs::remove("/db") {
            Ok(v) => v,
            Err(e) => break 'try_6 Err(e),
        };
        match fs::rename("/old", "/db") {
            Ok(v) => v,
            Err(e) => break 'try_6 Err(e),
        }
        Ok(())
    } {
        let _ = e;
        return Err(Error::Io);
    };
    Ok(())
}

#[test]
fn a_named_exclusive_writer_refuses_a_replaced_file_inside_a_transaction_before_any_statement_runs()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(v); INSERT INTO t VALUES(1)")?;
        assert!(
            matches!(db.session.pager.lease.access, Access::Exclusive)
                && matches!(db.session.pager.lease.scope, LeaseScope::Named)
        );
        let _ = db.exec("BEGIN; INSERT INTO t VALUES(2)")?;
        rs_replace_name()?;
        assert!(matches!(
            db.exec("INSERT INTO t VALUES(3)"),
            Err(Error::Busy)
        ));
        assert!(matches!(db.exec("ROLLBACK"), Err(Error::Busy)));
        rs_restore_name()?;
        // Neither refusal ran: the transaction holds exactly its first insert.
        assert!(
            in_transaction(&db.session.pager) && rs_query_int(db, "SELECT count(*) FROM t")? == 2
        );
        let _ = db.exec("COMMIT")?;
        // A clean prepared COMMIT refuses at its step boundary, then commits.
        let _ = db.exec("BEGIN")?;
        let mut commit = db.prepare("COMMIT")?;
        let run: Result<(), Error> = 'try_7: {
            match rs_replace_name() {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            assert!(matches!(commit.step(db), Err(Error::Busy)));
            match rs_restore_name() {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            assert!(matches!(
                match commit.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                },
                StepResult::Done
            ));
            assert!(!in_transaction(&db.session.pager));
            Ok(())
        };
        rs_close(commit, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        // A dirty COMMIT refuses before sealing and leaves the connection usable.
        let _ = db.exec("BEGIN; INSERT INTO t VALUES(4)")?;
        rs_replace_name()?;
        assert!(matches!(db.exec("COMMIT"), Err(Error::Busy)));
        assert!(
            !matches!(db.session.pager.phase, Phase::Poisoned) && in_transaction(&db.session.pager)
        );
        rs_restore_name()?;
        let _ = db.exec("COMMIT")?;
        assert_eq!(rs_query_int(db, "SELECT count(*) FROM t")?, 3);
        assert_eq!(rs_query_int(db, "SELECT sum(v) FROM t")?, 7);
        Ok(())
    }
}

// ---- point projections ---------------------------------------------------------
#[derive(Clone, Copy, Debug)]
pub struct RsProbe {
    pub point: bool,
    pub pull: bool,
    pub cells: u64,
    pub active: u64,
    pub children: u64,
}
