use super::*;

// Concurrent active statements on a single Database (B10c):
// - per-statement cursor/frame isolation (fast_paths on and off)
// - active_readers / active_writer refcounting and WAL read-mark pinning
// - autocommit and explicit-transaction interleaving (different & same table)
// - RETURNING drain concurrency and clean Busy refusal on DDL/VACUUM/ROLLBACK/close
pub fn cs_finish(st: Statement, db: &mut Database) -> Result<(), Error> {
    match Statement::finish(st, db) {
        StatementEnd::Closed => Ok(()),
        StatementEnd::Failed(e) => Err(e),
        StatementEnd::WrongOwner(still) => {
            release_statement(still);
            Err(Error::Usage)
        }
    }
}

pub fn cs_cell_int(v: &OwnedVal) -> Result<i64, Error> {
    if let OwnedVal::Int(n) = v {
        return Ok(*n);
    }
    Err(Error::Corrupt)
}

pub fn cs_int(st: &Statement, col: u32) -> Result<i64, Error> {
    cs_cell_int(st.column(col)?)
}

pub fn cs_cell_text_eq(v: &OwnedVal, want: &[u8]) -> bool {
    let OwnedVal::Text(got) = v else {
        return false;
    };
    if got.len() != want.len() {
        return false;
    }
    for i in 0..want.len() as u64 {
        if got[i as usize] != want[i as usize] {
            return false;
        }
    }
    true
}

pub fn cs_text_eq(st: &Statement, col: u32, want: &[u8]) -> Result<bool, Error> {
    Ok(cs_cell_text_eq(st.column(col)?, want))
}

pub fn cs_expect(cond: bool) -> Result<(), Error> {
    if !cond {
        return Err(Error::Corrupt);
    };
    Ok(())
}

pub fn cs_query_int(db: &mut Database, sql: &str) -> Result<i64, Error> {
    let r = db.query(sql)?;
    if r.rows.len() == 1
        && r.rows[0].vals.len() >= 1
        && let OwnedVal::Int(v) = &r.rows[0].vals[0]
    {
        return Ok(*v);
    }
    Err(Error::Corrupt)
}

pub fn cs_assert_idle(db: &Database) {
    assert_eq!(db.active_readers, 0);
    assert_eq!(db.active_writer, 0);
    assert_eq!(db.active_serial, 0);
    assert_eq!(db.session.active_readers, 0);
    assert_eq!(db.session.active_writer, 0);
    assert_eq!(db.session.frame_owner, 0);
    assert_eq!(db.session.reading.len() as u64, 0);
    assert_eq!(db.session.draining.len() as u64, 0);
    assert!(!db.session.pager.read_lock_held);
    assert!(!db.session.pager.tx_write_lock);
}

pub fn cs_seed_wal(path: &str) -> Result<(), Error> {
    let db = Database::open_writer(path, "/")?;
    let mut db_scope = Scoped::new(db, Database::close);
    let db = &mut *db_scope;
    let _ = db.exec("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0; CREATE TABLE t(k INTEGER PRIMARY KEY, v TEXT); CREATE TABLE log(id INTEGER PRIMARY KEY, k INT, tag TEXT); INSERT INTO t VALUES(1,'one'),(2,'two'),(3,'three'),(4,'four');")?;
    Ok(())
}

pub fn cs_run_nested(fast: bool) -> Result<(), Error> {
    let db = Database::open_writer("/cs_nested", "/")?;
    let mut db_scope = Scoped::new(db, Database::close);
    let db = &mut *db_scope;
    let flag = if fast { "1" } else { "0" };
    let _ = db.exec(&Str::from(format!("PRAGMA bsqlite_fast_paths={flag}; CREATE TABLE t(k INTEGER PRIMARY KEY, grp INT, v TEXT); INSERT INTO t VALUES(1,1,'a'),(2,1,'b'),(3,2,'c'),(4,2,'d'),(5,3,'e');")))?;
    let mut outer = db.prepare("SELECT k, grp, v FROM t ORDER BY k")?;
    let mut inner = match db.prepare("SELECT k, v FROM t WHERE grp = ?1 ORDER BY k DESC") {
        Ok(s) => s,
        Err(e) => {
            let _ = cs_finish(outer, db);
            return Err(e);
        }
    };
    let mut pt = match db.prepare("SELECT v FROM t WHERE k = ?1") {
        Ok(s) => s,
        Err(e) => {
            let _ = cs_finish(outer, db);
            let _ = cs_finish(inner, db);
            return Err(e);
        }
    };
    let run: Result<(), Error> = 'try_1: {
        let mut seen_outer = 0i64;
        let mut pairs = 0i64;
        while (match outer.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        }) == StepResult::Row
        {
            seen_outer += 1;
            let ok = match cs_int(&outer, 0) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let grp = match cs_int(&outer, 1) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match cs_expect(ok == seen_outer) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match cs_expect(db.active_readers == 1) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            // Point lookup inside active scan (FastSelect when fast_paths=1).
            match pt.bind(1, &OwnedVal::Int(ok)) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match cs_expect(
                (match pt.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == StepResult::Row,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match cs_expect(db.active_readers == 2) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            // Inner ordered scan while both outer and pt are parked on ROW.
            match inner.bind(1, &OwnedVal::Int(grp)) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            while (match inner.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            }) == StepResult::Row
            {
                match cs_expect(db.active_readers == 3) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                let ik = match cs_int(&inner, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                match cs_expect(ik >= 1 && ik <= 5) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                pairs += 1;
            }
            match cs_expect(db.active_readers == 2) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match inner.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            // Stepping inner and resetting it must not clobber outer or pt column values.
            match cs_expect(
                (match cs_int(&outer, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == ok
                    && (match cs_int(&outer, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }) == grp,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            if ok == 1 {
                match cs_expect(
                    (match cs_text_eq(&pt, 0, b"a") {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }) && (match cs_text_eq(&outer, 2, b"a") {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
            }
            if ok == 5 {
                match cs_expect(
                    (match cs_text_eq(&pt, 0, b"e") {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }) && (match cs_text_eq(&outer, 2, b"e") {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
            }
            match cs_expect(
                (match pt.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == StepResult::Done,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match pt.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match cs_expect(db.active_readers == 1) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
        }
        match cs_expect(seen_outer == 5) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        // grp 1 has 2 rows (2*2=4), grp 2 has 2 rows (2*2=4), grp 3 has 1 row (1*1=1) => 9
        match cs_expect(pairs == 9) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        }
        Ok(())
    };
    let r1 = cs_finish(pt, db);
    let r2 = cs_finish(inner, db);
    let r3 = cs_finish(outer, db);
    if let Err(e) = run {
        return Err(e);
    }
    if let Err(e) = r1 {
        return Err(e);
    }
    if let Err(e) = r2 {
        return Err(e);
    }
    if let Err(e) = r3 {
        return Err(e);
    }
    cs_assert_idle(db);
    Ok(())
}

#[test]
fn concurrent_nested_select_inside_select_matches_with_fast_paths_on_and_off() -> TestResult {
    {
        let _fs = MemRoot::new();

        cs_run_nested(true)?;
    }
    {
        let _fs = MemRoot::new();

        cs_run_nested(false)?;
        Ok(())
    }
}

#[test]
fn concurrent_six_interleaved_selects_with_out_of_order_reset_finish_group_by_and_pragma()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/cs_six", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(k INTEGER PRIMARY KEY, g INT, v TEXT); INSERT INTO t VALUES(1,0,'v1'),(2,1,'v2'),(3,0,'v3'),(4,1,'v4'),(5,0,'v5');")?;
        let mut a = db.prepare("SELECT k, v FROM t ORDER BY k")?;
        let mut b = match db.prepare("SELECT k, v FROM t ORDER BY k DESC") {
            Ok(s) => s,
            Err(err) => {
                let _ = cs_finish(a, db);
                return Err(err.into());
            }
        };
        let mut c = match db.prepare("SELECT k FROM t WHERE k >= 2 ORDER BY k") {
            Ok(s) => s,
            Err(err) => {
                let _ = cs_finish(a, db);
                let _ = cs_finish(b, db);
                return Err(err.into());
            }
        };
        let mut d = match db.prepare("SELECT g, count(*) FROM t GROUP BY g ORDER BY g") {
            Ok(s) => s,
            Err(err) => {
                let _ = cs_finish(a, db);
                let _ = cs_finish(b, db);
                let _ = cs_finish(c, db);
                return Err(err.into());
            }
        };
        let mut e = match db.prepare("SELECT k, v FROM t WHERE k = 4") {
            Ok(s) => s,
            Err(err) => {
                let _ = cs_finish(a, db);
                let _ = cs_finish(b, db);
                let _ = cs_finish(c, db);
                let _ = cs_finish(d, db);
                return Err(err.into());
            }
        };
        let mut f = match db.prepare("PRAGMA table_info(t)") {
            Ok(s) => s,
            Err(err) => {
                let _ = cs_finish(a, db);
                let _ = cs_finish(b, db);
                let _ = cs_finish(c, db);
                let _ = cs_finish(d, db);
                let _ = cs_finish(e, db);
                return Err(err.into());
            }
        };
        let run: Result<(), Error> = 'try_2: {
            // Round 1: activate all 6 concurrently.
            assert!(
                (match a.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&a, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == 1
            );
            assert!(
                (match b.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&b, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == 5
            );
            assert!(
                (match c.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&c, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == 2
            );
            assert!(
                (match d.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&d, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == 0
                    && (match cs_int(&d, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == 3
            );
            assert!(
                (match e.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&e, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == 4
            );
            assert!(
                (match f.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
                    && (match cs_text_eq(&f, 1, b"k") {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    })
            );
            assert_eq!(db.active_readers, 6);
            assert_eq!(db.session.frame_owner, a.serial);
            assert_eq!(db.session.reading.len() as u64, 0);
            // All 6 retained their own column values.
            assert!(
                (match cs_text_eq(&a, 1, b"v1") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) && (match cs_text_eq(&b, 1, b"v5") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                })
            );
            assert!(
                (match cs_int(&c, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == 2
                    && (match cs_text_eq(&e, 1, b"v4") {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    })
            );
            // Reset the middle statement c early, then step remaining.
            match c.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            assert_eq!(db.active_readers, 5);
            // Finish a (which owned Session.frame) while b, d, e, f remain active.
            assert!(
                (match a.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&a, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == 2
            );
            match a.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            assert_eq!(db.active_readers, 4);
            assert_eq!(db.session.frame_owner, 0);
            // Re-start c: it claims Session.frame without disturbing b's overflow frame.
            assert!(
                (match c.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&c, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == 2
            );
            assert_eq!(db.active_readers, 5);
            assert!(
                (match b.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&b, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == 4
                    && (match cs_text_eq(&b, 1, b"v4") {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    })
            );
            assert!(
                (match d.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&d, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == 1
                    && (match cs_int(&d, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == 2
            );
            assert!(
                (match d.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Done
            );
            assert!(
                (match e.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Done
            );
            assert!(
                (match f.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
                    && (match cs_text_eq(&f, 1, b"g") {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    })
            );
            assert!(
                (match f.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
                    && (match cs_text_eq(&f, 1, b"v") {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    })
            );
            assert!(
                (match f.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(db.active_readers, 2);
            // Drain b and c out of order.
            assert!(
                (match b.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&b, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == 3
            );
            assert!(
                (match c.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&c, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == 3
            );
            assert!(
                (match b.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&b, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == 2
            );
            assert!(
                (match b.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&b, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == 1
            );
            assert!(
                (match b.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(db.active_readers, 1);
            assert!(
                (match c.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&c, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == 4
            );
            assert!(
                (match c.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&c, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == 5
            );
            assert!(
                (match c.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(db.active_readers, 0);
            Ok(())
        };
        let ra = cs_finish(a, db);
        let rb = cs_finish(b, db);
        let rc = cs_finish(c, db);
        let rd = cs_finish(d, db);
        let re = cs_finish(e, db);
        let rf = cs_finish(f, db);
        if let Err(err) = run {
            return Err(err.into());
        }
        if let Err(err) = ra {
            return Err(err.into());
        }
        if let Err(err) = rb {
            return Err(err.into());
        }
        if let Err(err) = rc {
            return Err(err.into());
        }
        if let Err(err) = rd {
            return Err(err.into());
        }
        if let Err(err) = re {
            return Err(err.into());
        }
        if let Err(err) = rf {
            return Err(err.into());
        }
        cs_assert_idle(db);
        Ok(())
    }
}

#[test]
fn concurrent_wal_read_mark_stays_pinned_across_sibling_finish_local_commit_failed_insert_and_blocks_conn2_checkpoint()
-> TestResult {
    {
        let _fs = MemRoot::new();

        cs_seed_wal("/cs_wal")?;
        let c1 = Database::open_writer("/cs_wal", "/")?;
        let mut c1_scope = Scoped::new(c1, Database::close);
        let c1 = &mut *c1_scope;
        let c2 = Database::open_writer("/cs_wal", "/")?;
        let mut c2_scope = Scoped::new(c2, Database::close);
        let c2 = &mut *c2_scope;
        // Ensure a fresh WAL commit exists so TRUNCATE has real frames to block on.
        let _ = c1.exec("INSERT INTO t VALUES(5,'five')")?;
        let mut s1 = c1.prepare("SELECT k, v FROM t ORDER BY k")?;
        let mut s2 = match c1.prepare("SELECT k FROM t WHERE k >= 3 ORDER BY k") {
            Ok(s) => s,
            Err(e) => {
                let _ = cs_finish(s1, c1);
                return Err(e.into());
            }
        };
        let mut ins = match c1.prepare("INSERT INTO log(k, tag) VALUES(?1, ?2)") {
            Ok(s) => s,
            Err(e) => {
                let _ = cs_finish(s1, c1);
                let _ = cs_finish(s2, c1);
                return Err(e.into());
            }
        };
        let run: Result<(), Error> = 'try_3: {
            assert!(
                (match s1.step(c1) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&s1, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    }) == 1
            );
            assert!(c1.active_readers == 1 && c1.session.pager.read_lock_held);
            // Second reader enters and finishes: read-mark must remain pinned for s1.
            assert!(
                (match s2.step(c1) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&s2, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    }) == 3
            );
            assert!(c1.active_readers == 2 && c1.session.pager.read_lock_held);
            match s2.reset(c1) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            assert!(c1.active_readers == 1 && c1.session.pager.read_lock_held);
            // Local autocommit INSERT commits on another table; read-mark stays pinned.
            match ins.bind(1, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            match ins.bind(2, &OwnedVal::Text("ok".as_bytes().to_vec())) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            assert!(
                (match ins.step(c1) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }) == StepResult::Done
            );
            match ins.reset(c1) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            assert!(c1.active_readers == 1 && c1.active_writer == 0);
            assert!(c1.session.pager.read_lock_held && !c1.session.pager.tx_write_lock);
            // A failed autocommit INSERT (UNIQUE violation) rolls back without dropping
            // the read-mark or poisoning catalog_current (B4).
            assert!(matches!(
                c1.exec("INSERT INTO t VALUES(1,'dup')"),
                Err(Error::Constraint)
            ));
            assert!(
                c1.active_readers == 1
                    && c1.session.pager.read_lock_held
                    && !c1.session.pager.tx_write_lock
            );
            assert_eq!(
                match cs_query_int(c1, "SELECT count(*) FROM log") {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                },
                1
            );
            // Another connection attempting TRUNCATE checkpoint is blocked while s1 is active.
            assert!(matches!(
                c2.exec("PRAGMA wal_checkpoint(TRUNCATE)"),
                Err(Error::Busy)
            ));
            // Another connection commits a new row; c1's own autocommit write while s1 is
            // pinned to the older snapshot must fail Busy with EXT_BUSY_SNAPSHOT.
            let _ = match c2.exec("INSERT INTO log(k, tag) VALUES(99, 'from_c2')") {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            clear_pager_err(&mut c1.session.pager);
            assert!(matches!(
                c1.exec("INSERT INTO log(k, tag) VALUES(2, 'stale')"),
                Err(Error::Busy)
            ));
            assert!(
                c1.session.pager.err_ext == EXT_BUSY_SNAPSHOT && c1.session.pager.err_primary == 0
            );
            assert!(!matches!(c1.session.pager.phase, Phase::Poisoned));
            assert!(
                c1.active_readers == 1
                    && c1.session.pager.read_lock_held
                    && !c1.session.pager.tx_write_lock
            );
            // Direct Session calls to change_schema and reindex_control bypass ss_execute's
            // outer busy guard and defer; when ensure_fresh_session fails EXT_BUSY_SNAPSHOT they
            // must release tx_write_lock (leaving c2 writable) and keep s1's WAL read-mark pinned.
            assert_eq!(c1.session.active_readers, 1);
            clear_pager_err(&mut c1.session.pager);
            assert!(matches!(
                change_schema(&mut c1.session, "CREATE TABLE stale_ddl(x INTEGER)"),
                Err(Error::Busy)
            ));
            assert!(
                c1.session.pager.err_ext == EXT_BUSY_SNAPSHOT && c1.session.pager.err_primary == 0
            );
            assert!(!c1.session.pager.tx_write_lock && c1.session.pager.read_lock_held);
            clear_pager_err(&mut c1.session.pager);
            assert!(matches!(
                reindex_control(&mut c1.session, &None),
                Err(Error::Busy)
            ));
            assert!(
                c1.session.pager.err_ext == EXT_BUSY_SNAPSHOT && c1.session.pager.err_primary == 0
            );
            assert!(!c1.session.pager.tx_write_lock && c1.session.pager.read_lock_held);
            // Direct control() for Vacuum, SetJournalMode, and SetLockingMode must likewise keep
            // s1's WAL read-mark pinned (via release_session_locks) when refresh fails Busy.
            let mut ctl_out = Output::staged("");
            let result: Result<_, Error> = (|| {
                clear_pager_err(&mut c1.session.pager);
                assert!(matches!(
                    control(&mut c1.session, Control::Vacuum, false, &mut ctl_out),
                    Err(Error::Busy)
                ));
                assert!(
                    c1.session.pager.err_ext == EXT_BUSY_SNAPSHOT
                        && !c1.session.pager.tx_write_lock
                        && c1.session.pager.read_lock_held
                );
                clear_pager_err(&mut c1.session.pager);
                assert!(matches!(
                    control(
                        &mut c1.session,
                        Control::Pragma(PragmaOp::SetJournalMode(MainMode::Rollback)),
                        false,
                        &mut ctl_out
                    ),
                    Err(Error::Busy)
                ));
                assert!(
                    c1.session.pager.err_ext == EXT_BUSY_SNAPSHOT
                        && !c1.session.pager.tx_write_lock
                        && c1.session.pager.read_lock_held
                );
                clear_pager_err(&mut c1.session.pager);
                assert!(matches!(
                    control(
                        &mut c1.session,
                        Control::Pragma(PragmaOp::SetLockingMode(true)),
                        false,
                        &mut ctl_out
                    ),
                    Err(Error::Busy)
                ));
                assert!(
                    c1.session.pager.err_ext == EXT_BUSY_SNAPSHOT
                        && !c1.session.pager.tx_write_lock
                        && c1.session.pager.read_lock_held
                );
                let _ = c2.exec("DELETE FROM log WHERE k = 999")?;
                // s1 still completes reading its rows cleanly.
                assert!(s1.step(c1)? == StepResult::Row && cs_int(&s1, 0)? == 2);
                assert!(s1.step(c1)? == StepResult::Row && cs_int(&s1, 0)? == 3);
                assert!(s1.step(c1)? == StepResult::Row && cs_int(&s1, 0)? == 4);
                assert!(s1.step(c1)? == StepResult::Row && cs_int(&s1, 0)? == 5);
                assert!(s1.step(c1)? == StepResult::Done);
                assert!(c1.active_readers == 0 && !c1.session.pager.read_lock_held);
                // Now that s1 finished, c2 can TRUNCATE checkpoint cleanly.
                let _ = c2.exec("PRAGMA wal_checkpoint(TRUNCATE)")?;
                assert_eq!(cs_query_int(c1, "SELECT count(*) FROM log")?, 2);
                Ok(())
            })();
            ctl_out.release();
            result
        };
        let r1 = cs_finish(ins, c1);
        let r2 = cs_finish(s2, c1);
        let r3 = cs_finish(s1, c1);
        if let Err(e) = run {
            return Err(e.into());
        }
        if let Err(e) = r1 {
            return Err(e.into());
        }
        if let Err(e) = r2 {
            return Err(e.into());
        }
        if let Err(e) = r3 {
            return Err(e.into());
        }
        cs_assert_idle(c1);
        cs_assert_idle(c2);
        Ok(())
    }
}

pub fn cs_pad(tag: &str) -> Str {
    let mut s = tag.to_text();
    for _ in 0u64..40 {
        s.push_str("abcde");
    }
    s
}

#[test]
fn concurrent_autocommit_select_interleaved_with_insert_update_delete_on_different_and_same_table_with_page_splits()
-> TestResult {
    {
        let _fs = MemRoot::new();

        for &fast in [true, false].iter() {
            let path = if fast { "/cs_same_1" } else { "/cs_same_0" };
            let db = Database::open_writer(path, "/")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let flag = if fast { "1" } else { "0" };
            let _ = db.exec(&Str::from(format!("PRAGMA bsqlite_fast_paths={flag}; PRAGMA page_size=512; PRAGMA journal_mode=WAL; CREATE TABLE t1(k INTEGER PRIMARY KEY, v TEXT); CREATE TABLE t2(k INTEGER PRIMARY KEY, v TEXT);")))?;
            let _ = db.exec("INSERT INTO t1 VALUES(1,'a'),(2,'b'),(3,'c'),(4,'d'),(5,'e'),(6,'f'),(7,'g'),(8,'h'),(9,'i'),(10,'j');")?;
            // 1) Read t1 while writing t2 via prepared statement and db.exec.
            let mut scan = db.prepare("SELECT k, v FROM t1 ORDER BY k")?;
            let mut ins2 = match db.prepare("INSERT INTO t2 VALUES(?1, ?2)") {
                Ok(s) => s,
                Err(e) => {
                    let _ = cs_finish(scan, db);
                    return Err(e.into());
                }
            };
            let r_diff: Result<(), Error> = 'try_4: {
                let mut count = 0i64;
                while (match scan.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == StepResult::Row
                {
                    let k = match cs_int(&scan, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    count += 1;
                    assert_eq!(k, count);
                    match ins2.bind(1, &OwnedVal::Int(k)) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    match ins2.bind(2, &OwnedVal::Text("copied".as_bytes().to_vec())) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    assert!(
                        (match ins2.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_4 Err(e),
                        }) == StepResult::Done
                    );
                    match ins2.reset(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                }
                assert_eq!(count, 10);
                Ok(())
            };
            let fd = cs_finish(ins2, db);
            let fs = cs_finish(scan, db);
            if let Err(e) = r_diff {
                return Err(e.into());
            }
            if let Err(e) = fd {
                return Err(e.into());
            }
            if let Err(e) = fs {
                return Err(e.into());
            }
            assert_eq!(cs_query_int(db, "SELECT count(*) FROM t2")?, 10);
            cs_assert_idle(db);
            // 2) Same table: scan t1 ascending while deleting next row, updating another,
            //    and inserting 60 padded rows (>512B pages -> many B-tree splits!).
            let mut same = db.prepare("SELECT k, v FROM t1 ORDER BY k")?;
            let mut ins1 = match db.prepare("INSERT INTO t1 VALUES(?1, ?2)") {
                Ok(s) => s,
                Err(e) => {
                    let _ = cs_finish(same, db);
                    return Err(e.into());
                }
            };
            let r_same: Result<(), Error> = 'try_5: {
                assert!(
                    (match same.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    }) == StepResult::Row
                        && (match cs_int(&same, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        }) == 1
                );
                // Delete row 2, update row 3, insert rows 100..159 (triggers many 512B splits).
                let _ = match db
                    .exec("DELETE FROM t1 WHERE k = 2; UPDATE t1 SET v = 'updated_3' WHERE k = 3;")
                {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                for n in 100u64..160 {
                    match ins1.bind(1, &OwnedVal::Int(n as i64)) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    match ins1.bind(2, &OwnedVal::Text(cs_pad("row").as_bytes().to_vec())) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    assert!(
                        (match ins1.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        }) == StepResult::Done
                    );
                    match ins1.reset(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                }
                // Next row must be strictly increasing, skip deleted 2, see updated 3, and never panic/duplicate.
                let mut prev = 1i64;
                let mut saw3 = false;
                let mut total = 1i64;
                while (match same.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Row
                {
                    let k = match cs_int(&same, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    assert!(k > prev && k != 2);
                    if k == 3 {
                        assert!(
                            (match cs_text_eq(&same, 1, b"updated_3") {
                                Ok(v) => v,
                                Err(e) => break 'try_5 Err(e),
                            })
                        );
                        saw3 = true;
                    }
                    prev = k;
                    total += 1;
                }
                assert!(saw3 && total == 69);
                Ok(())
            };
            let f1 = cs_finish(ins1, db);
            let f2 = cs_finish(same, db);
            if let Err(e) = r_same {
                return Err(e.into());
            }
            if let Err(e) = f1 {
                return Err(e.into());
            }
            if let Err(e) = f2 {
                return Err(e.into());
            }
            cs_assert_idle(db);
            // 3) Reverse scan with same-table deletes and inserts.
            let mut rev = db.prepare("SELECT k FROM t1 WHERE k <= 10 ORDER BY k DESC")?;
            let r_rev: Result<(), Error> = 'try_6: {
                assert!(
                    (match rev.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    }) == StepResult::Row
                        && (match cs_int(&rev, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        }) == 10
                );
                let _ = match db
                    .exec("DELETE FROM t1 WHERE k = 9; INSERT INTO t1 VALUES(2, 'back');")
                {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                let mut prev = 10i64;
                let mut saw2 = false;
                while (match rev.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                }) == StepResult::Row
                {
                    let k = match cs_int(&rev, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    };
                    assert!(k < prev && k != 9);
                    if k == 2 {
                        saw2 = true;
                    }
                    prev = k;
                }
                assert!(saw2 && prev == 1);
                Ok(())
            };
            let fr = cs_finish(rev, db);
            if let Err(e) = r_rev {
                return Err(e.into());
            }
            if let Err(e) = fr {
                return Err(e.into());
            }
            cs_assert_idle(db);
        }
        Ok(())
    }
}

#[test]
fn concurrent_secondary_index_scan_repositions_cleanly_across_same_table_deletes_and_splits()
-> TestResult {
    {
        let _fs = MemRoot::new();

        for &fast in [true, false].iter() {
            let path = if fast { "/cs_idx_1" } else { "/cs_idx_0" };
            let flag = if fast { "1" } else { "0" };
            let db = Database::open_writer(path, "/")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec(&Str::from(format!("PRAGMA page_size=512; PRAGMA bsqlite_fast_paths={flag}; CREATE TABLE t(k INTEGER PRIMARY KEY, score INT, pad TEXT); CREATE INDEX ix_score ON t(score);")))?;
            for i in 1u64..15 {
                let _ = db.exec(&Str::from(format!(
                    "INSERT INTO t VALUES({i}, {}, 'init')",
                    i * 10
                )))?;
            }
            let mut scan =
                db.prepare("SELECT k, score FROM t INDEXED BY ix_score WHERE score >= 10")?;
            let run: Result<(), Error> = 'try_7: {
                assert!(
                    (match scan.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    }) == StepResult::Row
                        && (match cs_int(&scan, 1) {
                            Ok(v) => v,
                            Err(e) => break 'try_7 Err(e),
                        }) == 10
                );
                let _ = match db
                    .exec("DELETE FROM t WHERE k = 2; UPDATE t SET score = 250 WHERE k = 3;")
                {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                for i in 100u64..160 {
                    let _ = match db.exec(&Str::from(format!(
                        "INSERT INTO t VALUES({i}, {}, '{}')",
                        i * 10,
                        cs_pad("idx")
                    ))) {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    };
                }
                let mut prev_score = 10i64;
                let mut count = 1i64;
                while (match scan.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                }) == StepResult::Row
                {
                    let k = match cs_int(&scan, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    };
                    let sc = match cs_int(&scan, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    };
                    assert!(k != 2);
                    assert!(sc >= prev_score);
                    prev_score = sc;
                    count += 1;
                }
                assert_eq!(count, 73);
                Ok(())
            };
            let rf = cs_finish(scan, db);
            if let Err(e) = run {
                return Err(e.into());
            }
            if let Err(e) = rf {
                return Err(e.into());
            }
            cs_assert_idle(db);
        }
        Ok(())
    }
}

#[test]
fn concurrent_explicit_begin_deferred_and_immediate_with_commit_and_rollback() -> TestResult {
    {
        let _fs = MemRoot::new();

        cs_seed_wal("/cs_tx")?;
        let c1 = Database::open_writer("/cs_tx", "/")?;
        let mut c1_scope = Scoped::new(c1, Database::close);
        let c1 = &mut *c1_scope;
        let c2 = Database::open_writer("/cs_tx", "/")?;
        let mut c2_scope = Scoped::new(c2, Database::close);
        let c2 = &mut *c2_scope;
        // DEFERRED: ROLLBACK while active returns Busy; once reset, ROLLBACK succeeds.
        let _ = c1.exec("BEGIN; INSERT INTO t VALUES(10,'tmp');")?;
        let mut s1 = c1.prepare("SELECT k FROM t ORDER BY k")?;
        let r1: Result<(), Error> = 'try_8: {
            assert!(
                (match s1.step(c1) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&s1, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    }) == 1
            );
            assert!(matches!(c1.exec("ROLLBACK"), Err(Error::Busy)));
            assert!(in_transaction(&c1.session.pager));
            let _ = match c1.exec("UPDATE t SET v = 'u' WHERE k = 10") {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            assert!(
                (match s1.step(c1) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&s1, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    }) == 2
            );
            match s1.reset(c1) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            let _ = match c1.exec("ROLLBACK") {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            assert!(!in_transaction(&c1.session.pager));
            assert_eq!(
                match cs_query_int(c1, "SELECT count(*) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                },
                4
            );
            Ok(())
        };
        let f1 = cs_finish(s1, c1);
        if let Err(e) = r1 {
            return Err(e.into());
        }
        if let Err(e) = f1 {
            return Err(e.into());
        }
        cs_assert_idle(c1);
        // IMMEDIATE: COMMIT while SELECT is active succeeds and keeps WAL read-mark pinned until SELECT ends.
        let _ = c1.exec("BEGIN IMMEDIATE; INSERT INTO t VALUES(11,'perm');")?;
        let mut s2 = c1.prepare("SELECT k FROM t WHERE k >= 10 ORDER BY k")?;
        let r2: Result<(), Error> = 'try_9: {
            assert!(
                (match s2.step(c1) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&s2, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_9 Err(e),
                    }) == 11
            );
            let _ = match c1.exec("INSERT INTO t VALUES(12,'perm2')") {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            let _ = match c1.exec("COMMIT") {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            assert!(!in_transaction(&c1.session.pager));
            assert!(!c1.session.pager.tx_write_lock);
            assert!(c1.active_readers == 1 && c1.session.pager.read_lock_held);
            assert!(matches!(
                c2.exec("PRAGMA wal_checkpoint(TRUNCATE)"),
                Err(Error::Busy)
            ));
            assert!(
                (match s2.step(c1) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&s2, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_9 Err(e),
                    }) == 12
            );
            assert!(
                (match s2.step(c1) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                }) == StepResult::Done
            );
            assert!(!c1.session.pager.read_lock_held);
            let _ = match c2.exec("PRAGMA wal_checkpoint(TRUNCATE)") {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            Ok(())
        };
        let f2 = cs_finish(s2, c1);
        if let Err(e) = r2 {
            return Err(e.into());
        }
        if let Err(e) = f2 {
            return Err(e.into());
        }
        cs_assert_idle(c1);
        // Read-only connection: COMMIT inside BEGIN while SELECT is active keeps read-mark pinned.
        let _ = c1.exec("INSERT INTO t VALUES(13,'wal_only')")?;
        let ro = Database::open("/cs_tx")?;
        let mut ro_scope = Scoped::new(ro, Database::close);
        let ro = &mut *ro_scope;
        let _ = ro.exec("BEGIN")?;
        let mut rs = ro.prepare("SELECT k FROM t ORDER BY k")?;
        let r3: Result<(), Error> = 'try_10: {
            assert!(
                (match rs.step(ro) {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&rs, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_10 Err(e),
                    }) == 1
            );
            let _ = match ro.exec("COMMIT") {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            assert!(!in_transaction(&ro.session.pager));
            assert!(ro.active_readers == 1 && ro.session.pager.read_lock_held);
            assert!(matches!(
                c2.exec("PRAGMA wal_checkpoint(TRUNCATE)"),
                Err(Error::Busy)
            ));
            match rs.reset(ro) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            assert!(!ro.session.pager.read_lock_held);
            let _ = match c2.exec("PRAGMA wal_checkpoint(TRUNCATE)") {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            Ok(())
        };
        let f3 = cs_finish(rs, ro);
        if let Err(e) = r3 {
            return Err(e.into());
        }
        if let Err(e) = f3 {
            return Err(e.into());
        }
        cs_assert_idle(ro);
        Ok(())
    }
}

#[test]
fn concurrent_error_mid_step_reset_mid_step_and_finalize_mid_step_never_leak_active_readers()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/cs_leak", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(k INTEGER PRIMARY KEY, v INT); INSERT INTO t VALUES(1, 5),(2, -9223372036854775808),(3, 7);")?;
        // Error mid-step with a healthy sibling active.
        let mut keep = db.prepare("SELECT k FROM t ORDER BY k")?;
        let mut boom = match db.prepare("SELECT abs(v) FROM t ORDER BY k") {
            Ok(s) => s,
            Err(e) => {
                let _ = cs_finish(keep, db);
                return Err(e.into());
            }
        };
        let run: Result<(), Error> = 'try_11: {
            assert!(
                (match keep.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&keep, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    }) == 1
            );
            assert!(
                (match boom.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&boom, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    }) == 5
            );
            assert_eq!(db.active_readers, 2);
            // clear_bindings while active fails Usage and does not alter count.
            assert!(matches!(boom.clear_bindings(), Err(Error::Usage)));
            assert_eq!(db.active_readers, 2);
            assert!(matches!(boom.step(db), Err(Error::IntegerOverflow)));
            assert_eq!(db.active_readers, 1);
            // Resetting failed statement reports sticky error once, leaves count at 1.
            assert!(matches!(boom.reset(db), Err(Error::IntegerOverflow)));
            assert_eq!(db.active_readers, 1);
            match boom.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            assert_eq!(db.active_readers, 1);
            // Healthy sibling finishes cleanly.
            assert!(
                (match keep.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&keep, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    }) == 2
            );
            assert!(
                (match keep.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&keep, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    }) == 3
            );
            assert!(
                (match keep.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        let fb = cs_finish(boom, db);
        let fk = cs_finish(keep, db);
        if let Err(e) = run {
            return Err(e.into());
        }
        if let Err(e) = fb {
            return Err(e.into());
        }
        if let Err(e) = fk {
            return Err(e.into());
        }
        cs_assert_idle(db);
        // Finalize mid-step (both primary frame owner and overflow frame owner).
        let mut s1 = db.prepare("SELECT k FROM t ORDER BY k")?;
        let mut s2 = match db.prepare("SELECT k FROM t ORDER BY k DESC") {
            Ok(s) => s,
            Err(e) => {
                let _ = cs_finish(s1, db);
                return Err(e.into());
            }
        };
        let r2: Result<(), Error> = 'try_12: {
            assert!(
                (match s1.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_12 Err(e),
                }) == StepResult::Row
            );
            assert!(
                (match s2.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_12 Err(e),
                }) == StepResult::Row
            );
            assert_eq!(db.active_readers, 2);
            Ok(())
        };
        let f1 = cs_finish(s1, db);
        assert!(db.active_readers == 1 && db.session.frame_owner == 0);
        let f2 = cs_finish(s2, db);
        if let Err(e) = r2 {
            return Err(e.into());
        }
        if let Err(e) = f1 {
            return Err(e.into());
        }
        if let Err(e) = f2 {
            return Err(e.into());
        }
        cs_assert_idle(db);
        // VACUUM and journal_mode change now succeed because active_readers returned to 0.
        let _ = db.exec("VACUUM MAIN")?;
        let _ = db.exec("PRAGMA journal_mode=WAL")?;
        cs_assert_idle(db);
        Ok(())
    }
}

#[test]
fn concurrent_insert_returning_interleaves_with_select_and_blocks_a_second_concurrent_writer()
-> TestResult {
    {
        let _fs = MemRoot::new();

        for &fast in [true, false].iter() {
            let path = if fast { "/cs_ret_1" } else { "/cs_ret_0" };
            let flag = if fast { "1" } else { "0" };
            let db = Database::open_writer(path, "/")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec(&Str::from(format!("PRAGMA bsqlite_fast_paths={flag}; CREATE TABLE t(k INTEGER PRIMARY KEY, v INT); INSERT INTO t VALUES(1,10),(2,20);")))?;
            let mut sel = db.prepare("SELECT k, v FROM t ORDER BY k")?;
            let mut w1 = match db.prepare("INSERT INTO t VALUES(3,30),(4,40) RETURNING k, v") {
                Ok(s) => s,
                Err(e) => {
                    let _ = cs_finish(sel, db);
                    return Err(e.into());
                }
            };
            let mut w2 = match db.prepare("INSERT INTO t VALUES(5,50) RETURNING k") {
                Ok(s) => s,
                Err(e) => {
                    let _ = cs_finish(sel, db);
                    let _ = cs_finish(w1, db);
                    return Err(e.into());
                }
            };
            let run: Result<(), Error> = 'try_13: {
                assert!(
                    (match sel.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_13 Err(e),
                    }) == StepResult::Row
                        && (match cs_int(&sel, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_13 Err(e),
                        }) == 1
                );
                assert!(
                    (match w1.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_13 Err(e),
                    }) == StepResult::Row
                        && (match cs_int(&w1, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_13 Err(e),
                        }) == 3
                );
                assert!(db.active_readers == 1 && db.active_writer == w1.serial);
                // Second concurrent writer and COMMIT fail Busy cleanly.
                assert!(matches!(w2.step(db), Err(Error::Busy)));
                assert!(matches!(
                    db.exec("INSERT INTO t VALUES(6,60)"),
                    Err(Error::Busy)
                ));
                assert!(matches!(db.exec("COMMIT"), Err(Error::Busy)));
                // SELECT and db.query continue cleanly while w1 is parked.
                assert_eq!(
                    match cs_query_int(db, "SELECT count(*) FROM t") {
                        Ok(v) => v,
                        Err(e) => break 'try_13 Err(e),
                    },
                    4
                );
                assert!(
                    (match sel.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_13 Err(e),
                    }) == StepResult::Row
                        && (match cs_int(&sel, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_13 Err(e),
                        }) == 2
                );
                assert!(
                    (match w1.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_13 Err(e),
                    }) == StepResult::Row
                        && (match cs_int(&w1, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_13 Err(e),
                        }) == 4
                );
                // Finish w1 first while sel is still active.
                assert!(
                    (match w1.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_13 Err(e),
                    }) == StepResult::Done
                );
                assert!(db.active_writer == 0 && db.active_readers == 1);
                // Now w2 can run while sel is still active; reset w2 early to finish its commit.
                assert!(
                    (match w2.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_13 Err(e),
                    }) == StepResult::Row
                        && (match cs_int(&w2, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_13 Err(e),
                        }) == 5
                );
                match w2.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                };
                assert!(db.active_writer == 0 && db.active_readers == 1);
                match sel.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                }
                Ok(())
            };
            let fw2 = cs_finish(w2, db);
            let fw1 = cs_finish(w1, db);
            let fs = cs_finish(sel, db);
            if let Err(e) = run {
                return Err(e.into());
            }
            if let Err(e) = fw2 {
                return Err(e.into());
            }
            if let Err(e) = fw1 {
                return Err(e.into());
            }
            if let Err(e) = fs {
                return Err(e.into());
            }
            assert_eq!(cs_query_int(db, "SELECT count(*) FROM t")?, 5);
            cs_assert_idle(db);
        }
        Ok(())
    }
}

#[test]
fn concurrent_ddl_vacuum_reindex_and_mutating_pragmas_return_busy_while_select_is_active()
-> TestResult {
    {
        let _fs = MemRoot::new();

        cs_seed_wal("/cs_ddl")?;
        let db = Database::open_writer("/cs_ddl", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let mut s = db.prepare("SELECT k FROM t ORDER BY k")?;
        let mut drop_st = match db.prepare("DROP TABLE t") {
            Ok(x) => x,
            Err(e) => {
                let _ = cs_finish(s, db);
                return Err(e.into());
            }
        };
        let mut vac_st = match db.prepare("VACUUM MAIN") {
            Ok(x) => x,
            Err(e) => {
                let _ = cs_finish(s, db);
                let _ = cs_finish(drop_st, db);
                return Err(e.into());
            }
        };
        let run: Result<(), Error> = 'try_14: {
            assert!(
                (match s.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&s, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_14 Err(e),
                    }) == 1
            );
            assert!(matches!(drop_st.step(db), Err(Error::Busy)));
            assert!(matches!(vac_st.step(db), Err(Error::Busy)));
            assert!(matches!(db.exec("DROP TABLE t"), Err(Error::Busy)));
            assert!(matches!(db.exec("CREATE TABLE u(x INT)"), Err(Error::Busy)));
            assert!(matches!(
                db.exec("ALTER TABLE t ADD COLUMN z INT"),
                Err(Error::Busy)
            ));
            assert!(matches!(db.exec("VACUUM MAIN"), Err(Error::Busy)));
            assert!(matches!(db.exec("REINDEX"), Err(Error::Busy)));
            assert!(matches!(
                db.exec("PRAGMA journal_mode=DELETE"),
                Err(Error::Busy)
            ));
            assert!(matches!(
                db.exec("PRAGMA wal_checkpoint(PASSIVE)"),
                Err(Error::Busy)
            ));
            assert!(matches!(
                db.exec("PRAGMA bsqlite_fast_paths=0"),
                Err(Error::Busy)
            ));
            assert!(matches!(db.exec("BEGIN"), Err(Error::Busy)));
            // Cursor remains completely intact.
            assert!(
                (match s.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&s, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_14 Err(e),
                    }) == 2
            );
            assert!(
                (match s.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&s, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_14 Err(e),
                    }) == 3
            );
            assert!(
                (match s.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&s, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_14 Err(e),
                    }) == 4
            );
            assert!(
                (match s.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        let fv = cs_finish(vac_st, db);
        let fd = cs_finish(drop_st, db);
        let fs = cs_finish(s, db);
        if let Err(e) = run {
            return Err(e.into());
        }
        if let Err(e) = fv {
            return Err(e.into());
        }
        if let Err(e) = fd {
            return Err(e.into());
        }
        if let Err(e) = fs {
            return Err(e.into());
        }
        cs_assert_idle(db);
        // Succeeds once idle.
        let _ = db.exec("DROP TABLE t")?;
        Ok(())
    }
}

#[test]
fn concurrent_parked_mutating_pragma_preserves_wal_read_mark_and_snapshot_until_drained()
-> TestResult {
    {
        let _fs = MemRoot::new();

        cs_seed_wal("/cs_pragma")?;
        let c1 = Database::open_writer("/cs_pragma", "/")?;
        let mut c1_scope = Scoped::new(c1, Database::close);
        let c1 = &mut *c1_scope;
        let c2 = Database::open_writer("/cs_pragma", "/")?;
        let mut c2_scope = Scoped::new(c2, Database::close);
        let c2 = &mut *c2_scope;
        let _ = c1.exec("INSERT INTO t VALUES(5,'five')")?;
        let mut prag = c1.prepare("PRAGMA busy_timeout=150")?;
        let mut sel = match c1.prepare("SELECT k FROM t ORDER BY k") {
            Ok(s) => s,
            Err(e) => {
                let _ = cs_finish(prag, c1);
                return Err(e.into());
            }
        };
        let mut done_st = match c1.prepare("SELECT k FROM t WHERE k = 999") {
            Ok(s) => s,
            Err(e) => {
                let _ = cs_finish(prag, c1);
                let _ = cs_finish(sel, c1);
                return Err(e.into());
            }
        };
        let run: Result<(), Error> = 'try_15: {
            assert!(
                (match done_st.step(c1) {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                }) == StepResult::Done
            );
            assert!(!c1.session.pager.read_lock_held);
            assert!(
                (match prag.step(c1) {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&prag, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_15 Err(e),
                    }) == 150
            );
            assert!(c1.active_writer == prag.serial && c1.active_readers == 0);
            assert!(c1.session.pager.read_lock_held && !c1.session.pager.tx_write_lock);
            // Peer commits while PRAGMA is parked; sibling queries/steps must keep
            // the pinned read-mark and avoid advancing c1's snapshot.
            let _ = match c2.exec("INSERT INTO t VALUES(6,'six')") {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(e),
            };
            assert_eq!(
                match cs_query_int(c1, "SELECT count(*) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                },
                5
            );
            assert!(c1.session.pager.read_lock_held);
            assert!(
                (match sel.step(c1) {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&sel, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_15 Err(e),
                    }) == 1
            );
            assert!(c1.active_readers == 1 && c1.active_writer == prag.serial);
            match sel.reset(c1) {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(e),
            };
            assert!(c1.active_readers == 0 && c1.active_writer == prag.serial);
            assert!(c1.session.pager.read_lock_held);
            assert!(
                (match done_st.step(c1) {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                }) == StepResult::Done
            );
            assert!(c1.session.pager.read_lock_held);
            assert!(matches!(c1.exec("SELECT count(*) FROM t"), Ok(_)));
            assert!(c1.session.pager.read_lock_held);
            assert!(matches!(
                c2.exec("PRAGMA wal_checkpoint(TRUNCATE)"),
                Err(Error::Busy)
            ));
            // Once the parked PRAGMA finishes, the read-mark drops and c1 sees row 6.
            assert!(
                (match prag.step(c1) {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                }) == StepResult::Done
            );
            assert!(c1.active_writer == 0 && !c1.session.pager.read_lock_held);
            assert_eq!(
                match cs_query_int(c1, "SELECT count(*) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                },
                6
            );
            let _ = match c2.exec("PRAGMA wal_checkpoint(TRUNCATE)") {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(e),
            };
            Ok(())
        };
        let fd = cs_finish(done_st, c1);
        let fs = cs_finish(sel, c1);
        let fp = cs_finish(prag, c1);
        if let Err(e) = run {
            return Err(e.into());
        }
        if let Err(e) = fd {
            return Err(e.into());
        }
        if let Err(e) = fs {
            return Err(e.into());
        }
        if let Err(e) = fp {
            return Err(e.into());
        }
        cs_assert_idle(c1);
        // A parked PRAGMA wal_checkpoint(PASSIVE) followed by a sibling SELECT
        // always leaves the sibling reader pinned on a live WAL read-mark.
        let _ = c1.exec("INSERT INTO t VALUES(7,'seven')")?;
        let mut ck = c1.prepare("PRAGMA wal_checkpoint(PASSIVE)")?;
        let mut s2 = match c1.prepare("SELECT k FROM t ORDER BY k") {
            Ok(s) => s,
            Err(e) => {
                let _ = cs_finish(ck, c1);
                return Err(e.into());
            }
        };
        let r2: Result<(), Error> = 'try_16: {
            assert!(
                (match ck.step(c1) {
                    Ok(v) => v,
                    Err(e) => break 'try_16 Err(e),
                }) == StepResult::Row
            );
            assert!(
                (match s2.step(c1) {
                    Ok(v) => v,
                    Err(e) => break 'try_16 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&s2, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_16 Err(e),
                    }) == 1
            );
            assert!(c1.active_readers == 1 && c1.session.pager.read_lock_held);
            match s2.reset(c1) {
                Ok(v) => v,
                Err(e) => break 'try_16 Err(e),
            };
            match ck.reset(c1) {
                Ok(v) => v,
                Err(e) => break 'try_16 Err(e),
            }
            Ok(())
        };
        let f2 = cs_finish(s2, c1);
        let f1 = cs_finish(ck, c1);
        if let Err(e) = r2 {
            return Err(e.into());
        }
        if let Err(e) = f2 {
            return Err(e.into());
        }
        if let Err(e) = f1 {
            return Err(e.into());
        }
        cs_assert_idle(c1);
        Ok(())
    }
}

#[test]
fn concurrent_begin_immediate_raise_rollback_pins_wal_read_mark_before_dropping_write_lock()
-> TestResult {
    {
        let _fs = MemRoot::new();

        cs_seed_wal("/cs_rb")?;
        let c1 = Database::open_writer("/cs_rb", "/")?;
        let mut c1_scope = Scoped::new(c1, Database::close);
        let c1 = &mut *c1_scope;
        let c2 = Database::open_writer("/cs_rb", "/")?;
        let mut c2_scope = Scoped::new(c2, Database::close);
        let c2 = &mut *c2_scope;
        let _ = c1.exec("CREATE TRIGGER tr_rb BEFORE INSERT ON t WHEN NEW.k < 0 BEGIN SELECT RAISE(ROLLBACK, 'boom'); END;")?;
        let _ = c1.exec("INSERT INTO t VALUES(5,'five')")?;
        let _ = c1.exec("BEGIN IMMEDIATE; INSERT INTO t VALUES(10,'temp');")?;
        assert!(c1.session.pager.tx_write_lock && !c1.session.pager.read_lock_held);
        let mut s = c1.prepare("SELECT k FROM t ORDER BY k")?;
        let run: Result<(), Error> = 'try_17: {
            assert!(
                (match s.step(c1) {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&s, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_17 Err(e),
                    }) == 1
            );
            assert!(
                c1.active_readers == 1
                    && c1.session.pager.tx_write_lock
                    && !c1.session.pager.read_lock_held
            );
            assert!(matches!(
                c1.exec("INSERT INTO t VALUES(-1,'bad')"),
                Err(Error::Constraint)
            ));
            assert!(!in_transaction(&c1.session.pager));
            assert!(!matches!(c1.session.pager.phase, Phase::Poisoned));
            assert!(!c1.session.pager.tx_write_lock);
            assert!(c1.session.pager.read_lock_held);
            // Catalog stayed current after abort (B4) and peer TRUNCATE stays blocked (B3).
            assert_eq!(
                match cs_query_int(c1, "SELECT count(*) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                },
                5
            );
            assert!(matches!(
                c2.exec("PRAGMA wal_checkpoint(TRUNCATE)"),
                Err(Error::Busy)
            ));
            let mut count = 1i64;
            while (match s.step(c1) {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            }) == StepResult::Row
            {
                count += 1;
            }
            assert_eq!(count, 5);
            assert!(!c1.session.pager.read_lock_held);
            let _ = match c2.exec("PRAGMA wal_checkpoint(TRUNCATE)") {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            };
            Ok(())
        };
        let fs = cs_finish(s, c1);
        if let Err(e) = run {
            return Err(e.into());
        }
        if let Err(e) = fs {
            return Err(e.into());
        }
        cs_assert_idle(c1);
        // Nested statement failure inside explicit BEGIN restamps catalog while active.
        let _ = c1.exec("BEGIN")?;
        let mut s2 = c1.prepare("SELECT k FROM t ORDER BY k")?;
        let r2: Result<(), Error> = 'try_18: {
            assert!(
                (match s2.step(c1) {
                    Ok(v) => v,
                    Err(e) => break 'try_18 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&s2, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_18 Err(e),
                    }) == 1
            );
            assert!(matches!(
                c1.exec("INSERT INTO t VALUES(1,'dup')"),
                Err(Error::Constraint)
            ));
            assert_eq!(
                match cs_query_int(c1, "SELECT count(*) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_18 Err(e),
                },
                5
            );
            let _ = match c1.exec("INSERT INTO t VALUES(20,'ok')") {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            let _ = match c1.exec("COMMIT") {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            match s2.reset(c1) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            }
            Ok(())
        };
        let f2 = cs_finish(s2, c1);
        if let Err(e) = r2 {
            return Err(e.into());
        }
        if let Err(e) = f2 {
            return Err(e.into());
        }
        assert_eq!(cs_query_int(c1, "SELECT count(*) FROM t")?, 6);
        cs_assert_idle(c1);
        // Fail-closed: if a live WAL writer with an active reader cannot repin
        // (missing wal_token), release_session_locks poisons instead of leaving
        // the reader unpinned.
        let _ = c1.exec("BEGIN IMMEDIATE")?;
        assert!(c1.session.pager.tx_write_lock && !c1.session.pager.read_lock_held);
        c1.active_readers = 1;
        c1.session.active_readers = 1;
        c1.session.pager.wal_token = None;
        assert!(matches!(
            abort_pager_keep_read(&mut c1.session),
            Err(Error::Io)
        ));
        assert!(matches!(c1.session.pager.phase, Phase::Poisoned));
        assert!(!c1.session.pager.tx_write_lock && !c1.session.pager.read_lock_held);
        c1.active_readers = 0;
        c1.session.active_readers = 0;
        Ok(())
    }
}

#[test]
fn concurrent_overflowing_secondary_index_and_without_rowid_scans_avoid_buf_bytes_aliasing()
-> TestResult {
    {
        let _fs = MemRoot::new();

        for &fast in [true, false].iter() {
            let path = if fast { "/cs_ovf_1" } else { "/cs_ovf_0" };
            let db = Database::open_writer(path, "/")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let flag = if fast { "1" } else { "0" };
            let _ = db.exec(&Str::from(format!("PRAGMA page_size=512; PRAGMA bsqlite_fast_paths={flag}; CREATE TABLE t(k INTEGER PRIMARY KEY, big TEXT, body TEXT); CREATE INDEX ix_big ON t(big);")))?;
            let p_a = cs_pad("k01_");
            let p_b = cs_pad("k02_");
            let p_c = cs_pad("k03_");
            let body = cs_pad("bdy_");
            let _ = db.exec(&Str::from(format!("INSERT INTO t VALUES(1,'{p_a}','{body}'),(2,'{p_b}','{body}'),(3,'{p_c}','{body}');")))?;
            let mut scan =
                db.prepare("SELECT k, big, body FROM t INDEXED BY ix_big WHERE big >= 'k00'")?;
            let run: Result<(), Error> = 'try_19: {
                assert!(
                    (match scan.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_19 Err(e),
                    }) == StepResult::Row
                        && (match cs_int(&scan, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_19 Err(e),
                        }) == 1
                );
                // Split and mutate the index while parked on an overflowing index entry
                // whose base-table row also overflowed into c.buf.bytes.
                for i in 10u64..26 {
                    let tag = cs_pad(&Str::from(format!("z{i}_")));
                    let _ = match db.exec(&Str::from(format!(
                        "INSERT INTO t VALUES({i},'{tag}','{body}')"
                    ))) {
                        Ok(v) => v,
                        Err(e) => break 'try_19 Err(e),
                    };
                }
                let _ = match db.exec("DELETE FROM t WHERE k = 2") {
                    Ok(v) => v,
                    Err(e) => break 'try_19 Err(e),
                };
                let mut seen3 = false;
                let mut total = 1i64;
                while (match scan.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_19 Err(e),
                }) == StepResult::Row
                {
                    let k = match cs_int(&scan, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_19 Err(e),
                    };
                    assert!(k != 1 && k != 2);
                    if k == 3 {
                        seen3 = true;
                    }
                    total += 1;
                }
                assert!(seen3 && total == 18);
                Ok(())
            };
            let fs = cs_finish(scan, db);
            if let Err(e) = run {
                return Err(e.into());
            }
            if let Err(e) = fs {
                return Err(e.into());
            }
            cs_assert_idle(db);
        }
        // WITHOUT ROWID overflowing scan where the trailing overflow column is undemanded.
        {
            let db = Database::open_writer("/cs_wr_ovf", "/")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("PRAGMA page_size=512; CREATE TABLE wr(k TEXT PRIMARY KEY, pad TEXT) WITHOUT ROWID;")?;
            let pad = cs_pad("w_");
            let _ = db.exec(&Str::from(format!(
                "INSERT INTO wr VALUES('a1','{pad}'),('a2','{pad}'),('a3','{pad}');"
            )))?;
            let mut scan = db.prepare("SELECT k FROM wr")?;
            let run: Result<(), Error> = 'try_20: {
                assert!(
                    (match scan.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_20 Err(e),
                    }) == StepResult::Row
                        && (match cs_text_eq(&scan, 0, b"a1") {
                            Ok(v) => v,
                            Err(e) => break 'try_20 Err(e),
                        })
                );
                for i in 10u64..26 {
                    let _ = match db
                        .exec(&Str::from(format!("INSERT INTO wr VALUES('z{i}','{pad}')")))
                    {
                        Ok(v) => v,
                        Err(e) => break 'try_20 Err(e),
                    };
                }
                let _ = match db.exec("DELETE FROM wr WHERE k = 'a2'") {
                    Ok(v) => v,
                    Err(e) => break 'try_20 Err(e),
                };
                let mut seen3 = false;
                let mut total = 1i64;
                while (match scan.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_20 Err(e),
                }) == StepResult::Row
                {
                    if match cs_text_eq(&scan, 0, b"a3") {
                        Ok(v) => v,
                        Err(e) => break 'try_20 Err(e),
                    } {
                        seen3 = true;
                    }
                    total += 1;
                }
                assert!(seen3 && total == 18);
                Ok(())
            };
            let fs = cs_finish(scan, db);
            if let Err(e) = run {
                return Err(e.into());
            }
            if let Err(e) = fs {
                return Err(e.into());
            }
            cs_assert_idle(db);
        }
        // B6: index_cursor_keys rejects expression indexes, unordered clusters,
        // empty cluster terms, and unknown collations instead of corrupting seeks.
        let db = Database::open_writer("/cs_keys", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ =
            db.exec("CREATE TABLE t(k INTEGER PRIMARY KEY, a TEXT); CREATE INDEX ix_a ON t(a);")?;
        fresh_catalog(&mut db.session)?;
        let Some(cat) = &db.session.catalog else {
            return Err(Error::Corrupt.into());
        };
        let s = cat.schema.clone();
        assert_eq!(s.indexes.len() as u64, 1);
        let root = s.indexes[0].root;
        let ix_spec = ScanSpec {
            list_probe: RowidListProbe::Allow,
            table: Some(0),
            index: Some(IndexPlan {
                root,
                arity: 1,
                access: IndexAccess::All,
                tail: IndexTail::Rowid,
                unique_eq: false,
                all_stripped: false,
            }),
            root,
        };
        assert!(matches!(index_cursor_keys(&s, &ix_spec), Some(_)));
        // Expression index: arity > 0, keys empty.
        let mut expr_s = s.clone();
        expr_s.indexes[0].layout = IndexLayout {
            arity: 2,
            keys: Vec::new(),
        };
        assert!(matches!(index_cursor_keys(&expr_s, &ix_spec), None));
        // Unknown collation on an index key.
        let mut unk_s = s.clone();
        unk_s.indexes[0].layout.keys[0].coll = Collation::Unknown;
        assert!(matches!(index_cursor_keys(&unk_s, &ix_spec), None));
        // Non-ordered and empty WITHOUT ROWID cluster keys.
        let wr_spec = ScanSpec {
            list_probe: RowidListProbe::Allow,
            table: Some(0),
            index: None,
            root: s.tables[0].root,
        };
        let mut unord_s = s.clone();
        unord_s.tables[0].cluster = Some(ClusterKey {
            terms: vec![IndexKey {
                column: 0,
                coll: Collation::Binary,
                desc: false,
            }],
            number: None,
            ordered: false,
        });
        assert!(matches!(index_cursor_keys(&unord_s, &wr_spec), None));
        let mut empty_s = s.clone();
        empty_s.tables[0].cluster = Some(ClusterKey {
            terms: Vec::new(),
            number: None,
            ordered: true,
        });
        assert!(matches!(index_cursor_keys(&empty_s, &wr_spec), None));
        Ok(())
    }
}

#[test]
fn concurrent_fast_paths_parity_on_insert_past_the_last_row_of_a_single_leaf() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut out_fast: Vec<i64> = Vec::new();
        let mut out_slow: Vec<i64> = Vec::new();
        for &fast in [true, false].iter() {
            let path = if fast { "/cs_tail_1" } else { "/cs_tail_0" };
            let db = Database::open_writer(path, "/")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let flag = if fast { "1" } else { "0" };
            let _ = db.exec(&Str::from(format!("PRAGMA bsqlite_fast_paths={flag}; CREATE TABLE t(k INTEGER PRIMARY KEY, v TEXT); INSERT INTO t VALUES(1,'a'),(2,'b');")))?;
            let mut s = db.prepare("SELECT k, v FROM t WHERE k >= 1 ORDER BY k")?;
            let mut rows: Vec<i64> = Vec::new();
            let run: Result<(), Error> = 'try_21: {
                assert!(
                    (match s.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_21 Err(e),
                    }) == StepResult::Row
                );
                rows.push(match cs_int(&s, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                });
                assert!(
                    (match s.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_21 Err(e),
                    }) == StepResult::Row
                );
                rows.push(match cs_int(&s, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                });
                // Insert strictly past the last key while parked on k=2.
                let _ = match db.exec("INSERT INTO t VALUES(3,'c')") {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                };
                while (match s.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                }) == StepResult::Row
                {
                    rows.push(match cs_int(&s, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_21 Err(e),
                    });
                }
                Ok(())
            };
            let fs = cs_finish(s, db);
            if let Err(e) = run {
                return Err(e.into());
            }
            if let Err(e) = fs {
                return Err(e.into());
            }
            cs_assert_idle(db);
            if fast {
                out_fast = rows;
            } else {
                out_slow = rows;
            }
        }
        assert!(out_fast.len() == 3 && out_slow.len() == 3);
        for i in 0u64..3 {
            assert!(
                out_fast[i as usize] == out_slow[i as usize]
                    && out_fast[i as usize] == (i + 1) as i64
            );
        }
        Ok(())
    }
}

#[test]
fn concurrent_database_close_with_active_select_and_returning_releases_wal_locks_cleanly()
-> TestResult {
    {
        let _fs = MemRoot::new();

        cs_seed_wal("/cs_close")?;
        let c2 = Database::open_writer("/cs_close", "/")?;
        let mut c2_scope = Scoped::new(c2, Database::close);
        let c2 = &mut *c2_scope;
        // Close with an active SELECT.
        let mut c1 = Database::open_writer("/cs_close", "/")?;
        if let Err(e) = c1.exec("INSERT INTO t VALUES(5,'five')") {
            Database::close(c1);
            return Err(e.into());
        }
        let mut s = match c1.prepare("SELECT k FROM t ORDER BY k") {
            Ok(x) => x,
            Err(e) => {
                Database::close(c1);
                return Err(e.into());
            }
        };
        let stepped = s.step(&mut c1);
        let blocked = matches!(stepped, Ok(_))
            && c1.active_readers == 1
            && c1.session.pager.read_lock_held
            && matches!(c2.exec("PRAGMA wal_checkpoint(TRUNCATE)"), Err(Error::Busy));
        Database::close(c1);
        release_statement(s);
        if let Err(e) = stepped {
            return Err(e.into());
        }
        assert!(blocked);
        let _ = c2.exec("PRAGMA wal_checkpoint(TRUNCATE)")?;
        // Close with an active autocommit INSERT ... RETURNING (must roll back & unlock).
        let mut c3 = Database::open_writer("/cs_close", "/")?;
        let mut w = match c3.prepare("INSERT INTO t VALUES(6,'six'),(7,'seven') RETURNING k") {
            Ok(x) => x,
            Err(e) => {
                Database::close(c3);
                return Err(e.into());
            }
        };
        let wstep = w.step(&mut c3);
        let active_w = matches!(wstep, Ok(_)) && c3.active_writer == w.serial;
        Database::close(c3);
        release_statement(w);
        if let Err(e) = wstep {
            return Err(e.into());
        }
        assert!(active_w);
        assert_eq!(cs_query_int(c2, "SELECT count(*) FROM t")?, 5);
        let _ = c2.exec("INSERT INTO t VALUES(8,'eight')")?;
        Ok(())
    }
}

#[test]
fn concurrent_implicit_rollback_after_ddl_fails_active_cursors_busy_instead_of_reading_stale_roots()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let mut idx = 0i64;
        for &fast in [true, false].iter() {
            for &use_trigger in [true, false].iter() {
                idx += 1;
                let flag = if fast { "1" } else { "0" };
                let trig = if use_trigger {
                    "INSERT INTO guard VALUES(-1)"
                } else {
                    "INSERT OR ROLLBACK INTO guard VALUES(1)"
                };
                // 1) DROP + CREATE (freelist root reuse): scratch must never read victim's restored rows.
                {
                    let db = Database::open_writer(&Str::from(format!("/cs_ddl_dc_{idx}")), "/")?;
                    let mut db_scope = Scoped::new(db, Database::close);
                    let db = &mut *db_scope;
                    let _ = db.exec(&Str::from(format!("PRAGMA bsqlite_fast_paths={flag}; CREATE TABLE victim(k INTEGER PRIMARY KEY, secret TEXT); INSERT INTO victim VALUES(1,'s1'),(2,'s2'),(3,'s3'); CREATE TABLE guard(k INTEGER PRIMARY KEY); INSERT INTO guard VALUES(1); CREATE TRIGGER tr_g BEFORE INSERT ON guard WHEN NEW.k < 0 BEGIN SELECT RAISE(ROLLBACK, 'rb'); END;")))?;
                    let _ = db.exec("BEGIN; DROP TABLE victim; CREATE TABLE scratch(k INTEGER PRIMARY KEY, label TEXT); INSERT INTO scratch VALUES(1,'a'),(2,'b'),(3,'c');")?;
                    let mut s = db.prepare("SELECT k, label FROM scratch ORDER BY k")?;
                    let run: Result<(), Error> = 'try_22: {
                        assert!(
                            (match s.step(db) {
                                Ok(v) => v,
                                Err(e) => break 'try_22 Err(e),
                            }) == StepResult::Row
                                && (match cs_int(&s, 0) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_22 Err(e),
                                }) == 1
                                && (match cs_text_eq(&s, 1, b"a") {
                                    Ok(v) => v,
                                    Err(e) => break 'try_22 Err(e),
                                })
                        );
                        assert!(matches!(db.exec(trig), Err(Error::Constraint)));
                        assert!(!in_transaction(&db.session.pager));
                        assert!(!catalog_current(&db.session));
                        // Subsequent step fails Busy with ABI_BUSY rather than reading victim's reused root.
                        clear_pager_err(&mut db.session.pager);
                        assert!(matches!(s.step(db), Err(Error::Busy)));
                        assert_eq!(db.session.pager.err_primary, ABI_BUSY);
                        assert!(!matches!(db.session.pager.phase, Phase::Poisoned));
                        // Resetting clears the failed state; re-stepping rebinds against restored catalog.
                        assert!(matches!(s.reset(db), Err(Error::Busy)));
                        assert!(matches!(s.step(db), Err(Error::NotFound)));
                        assert!(matches!(s.reset(db), Err(Error::NotFound)));
                        assert_eq!(
                            match cs_query_int(db, "SELECT count(*) FROM victim") {
                                Ok(v) => v,
                                Err(e) => break 'try_22 Err(e),
                            },
                            3
                        );
                        Ok(())
                    };
                    let fs = cs_finish(s, db);
                    if let Err(e) = run {
                        return Err(e.into());
                    }
                    if let Err(e) = fs {
                        return Err(e.into());
                    }
                    cs_assert_idle(db);
                }
                // 2) CREATE only (extended file root vanishes on rollback) + two concurrent readers.
                {
                    let db = Database::open_writer(&Str::from(format!("/cs_ddl_c_{idx}")), "/")?;
                    let mut db_scope = Scoped::new(db, Database::close);
                    let db = &mut *db_scope;
                    let _ = db.exec(&Str::from(format!("PRAGMA bsqlite_fast_paths={flag}; CREATE TABLE guard(k INTEGER PRIMARY KEY); INSERT INTO guard VALUES(1); CREATE TRIGGER tr_g BEFORE INSERT ON guard WHEN NEW.k < 0 BEGIN SELECT RAISE(ROLLBACK, 'rb'); END;")))?;
                    let _ = db.exec("BEGIN; CREATE TABLE scratch(k INTEGER PRIMARY KEY, label TEXT); INSERT INTO scratch VALUES(1,'a'),(2,'b');")?;
                    let mut s1 = db.prepare("SELECT k, label FROM scratch ORDER BY k")?;
                    let mut s2 =
                        match db.prepare("SELECT label, count(*) FROM scratch GROUP BY label") {
                            Ok(x) => x,
                            Err(e) => {
                                let _ = cs_finish(s1, db);
                                return Err(e.into());
                            }
                        };
                    let run: Result<(), Error> = 'try_23: {
                        assert!(
                            (match s1.step(db) {
                                Ok(v) => v,
                                Err(e) => break 'try_23 Err(e),
                            }) == StepResult::Row
                                && (match cs_int(&s1, 0) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_23 Err(e),
                                }) == 1
                        );
                        assert!(
                            (match s2.step(db) {
                                Ok(v) => v,
                                Err(e) => break 'try_23 Err(e),
                            }) == StepResult::Row
                        );
                        assert!(matches!(db.exec(trig), Err(Error::Constraint)));
                        assert!(!in_transaction(&db.session.pager));
                        assert!(matches!(s1.step(db), Err(Error::Busy)));
                        assert_eq!(db.active_readers, 1);
                        assert!(matches!(s2.step(db), Err(Error::Busy)));
                        assert_eq!(db.active_readers, 0);
                        assert!(matches!(s1.reset(db), Err(Error::Busy)));
                        assert!(matches!(s2.reset(db), Err(Error::Busy)));
                        assert!(matches!(db.query("SELECT count(*) FROM guard"), Ok(_)));
                        Ok(())
                    };
                    let f2 = cs_finish(s2, db);
                    let f1 = cs_finish(s1, db);
                    if let Err(e) = run {
                        return Err(e.into());
                    }
                    if let Err(e) = f2 {
                        return Err(e.into());
                    }
                    if let Err(e) = f1 {
                        return Err(e.into());
                    }
                    cs_assert_idle(db);
                }
                // 3) ALTER TABLE ADD COLUMN DEFAULT rolled back must not emit phantom defaults.
                {
                    let db = Database::open_writer(&Str::from(format!("/cs_ddl_a_{idx}")), "/")?;
                    let mut db_scope = Scoped::new(db, Database::close);
                    let db = &mut *db_scope;
                    // ALTER TABLE rejects schemas with existing triggers, so install tr_g after ALTER.
                    let _ = db.exec(&Str::from(format!("PRAGMA bsqlite_fast_paths={flag}; CREATE TABLE t(k INTEGER PRIMARY KEY, v TEXT); INSERT INTO t VALUES(1,'x'),(2,'y'); CREATE TABLE guard(k INTEGER PRIMARY KEY); INSERT INTO guard VALUES(1);")))?;
                    let _ = db.exec("BEGIN; ALTER TABLE t ADD COLUMN z INT NOT NULL DEFAULT 7;")?;
                    if use_trigger {
                        let _ = db.exec("CREATE TRIGGER tr_g BEFORE INSERT ON guard WHEN NEW.k < 0 BEGIN SELECT RAISE(ROLLBACK, 'rb'); END;")?;
                    }
                    let mut s = db.prepare("SELECT k, z FROM t ORDER BY k")?;
                    let run: Result<(), Error> = 'try_24: {
                        assert!(
                            (match s.step(db) {
                                Ok(v) => v,
                                Err(e) => break 'try_24 Err(e),
                            }) == StepResult::Row
                                && (match cs_int(&s, 0) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_24 Err(e),
                                }) == 1
                                && (match cs_int(&s, 1) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_24 Err(e),
                                }) == 7
                        );
                        assert!(matches!(db.exec(trig), Err(Error::Constraint)));
                        assert!(!in_transaction(&db.session.pager));
                        clear_pager_err(&mut db.session.pager);
                        assert!(matches!(s.step(db), Err(Error::Busy)));
                        assert_eq!(db.session.pager.err_primary, ABI_BUSY);
                        assert!(!matches!(db.session.pager.phase, Phase::Poisoned));
                        assert!(matches!(s.reset(db), Err(Error::Busy)));
                        assert!(matches!(s.step(db), Err(Error::NotFound)));
                        assert!(matches!(s.reset(db), Err(Error::NotFound)));
                        assert_eq!(
                            match cs_query_int(db, "SELECT count(*) FROM t") {
                                Ok(v) => v,
                                Err(e) => break 'try_24 Err(e),
                            },
                            2
                        );
                        Ok(())
                    };
                    let fs = cs_finish(s, db);
                    if let Err(e) = run {
                        return Err(e.into());
                    }
                    if let Err(e) = fs {
                        return Err(e.into());
                    }
                    cs_assert_idle(db);
                }
            }
        }
        Ok(())
    }
}

pub const CS_CLOCK_T1_S: i64 = 1800000100;

pub const CS_CLOCK_T2_S: i64 = 1800000200;

pub const CS_CLOCK_T3_S: i64 = 1800000300;

#[test]
fn concurrent_pin_before_release_write_and_ensure_fresh_session_verify_pin_published_when_read_lock_held_is_true()
-> TestResult {
    {
        let _fs = MemRoot::new();

        cs_seed_wal("/cs_pin_pub")?;
        let c1 = Database::open_writer("/cs_pin_pub", "/")?;
        let mut c1_scope = Scoped::new(c1, Database::close);
        let c1 = &mut *c1_scope;
        let peer = Database::open_writer("/cs_pin_pub", "/")?;
        let mut peer_scope = Scoped::new(peer, Database::close);
        let peer = &mut *peer_scope;
        let mut s = c1.prepare("SELECT k FROM t ORDER BY k")?;
        let mut old_pub = Published {
            change: 0,
            end: 0,
            pages: 0,
            size: 0,
            big: false,
            salt1: 0,
            salt2: 0,
            sum1: 0,
            sum2: 0,
        };
        let run: Result<(), Error> = 'try_27: {
            assert!(
                (match s.step(c1) {
                    Ok(v) => v,
                    Err(e) => break 'try_27 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&s, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_27 Err(e),
                    }) == 1
            );
            assert!(c1.active_readers == 1 && c1.session.pager.read_lock_held);
            old_pub = match c1.session.pager.lease.guard {
                Guard::Live(p) => p.published,
                _ => break 'try_27 Err(Error::Corrupt),
            };
            // Commit a new frame so wal_token advances to tok2 != old_pub.
            let _ = match c1.exec("INSERT INTO t VALUES(5,'five')") {
                Ok(v) => v,
                Err(e) => break 'try_27 Err(e),
            };
            let Some(tok2) = c1.session.pager.wal_token else {
                break 'try_27 Err(Error::Corrupt);
            };
            assert!(tok2 != old_pub && has_matching_read_pin(&c1.session.pager));
            // Hold both tx_write_lock and read_lock_held (deferred write upgrade while reader parked).
            match s.reset(c1) {
                Ok(v) => v,
                Err(e) => break 'try_27 Err(e),
            };
            let _ = match c1.exec("BEGIN") {
                Ok(v) => v,
                Err(e) => break 'try_27 Err(e),
            };
            assert!(
                (match s.step(c1) {
                    Ok(v) => v,
                    Err(e) => break 'try_27 Err(e),
                }) == StepResult::Row
                    && (match cs_int(&s, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_27 Err(e),
                    }) == 1
            );
            let _ = match c1.exec("INSERT INTO t VALUES(6,'six')") {
                Ok(v) => v,
                Err(e) => break 'try_27 Err(e),
            };
            assert!(c1.session.pager.tx_write_lock && c1.session.pager.read_lock_held);
            // Simulate a stale pin (pin.published == old_pub != tok2) while preserving the real held slot.
            let cur_pin = match c1.session.pager.lease.guard {
                Guard::Live(p) => p,
                _ => break 'try_27 Err(Error::Corrupt),
            };
            c1.session.pager.lease.guard = Guard::Live(LivePin {
                published: old_pub,
                slot: cur_pin.slot,
                backfill: cur_pin.backfill,
                attempted: cur_pin.attempted,
            });
            assert!(!has_matching_read_pin(&c1.session.pager));
            assert!(pin_before_release_write(&mut c1.session));
            assert!(!matches!(c1.session.pager.phase, Phase::Poisoned));
            assert!(c1.session.pager.tx_write_lock && c1.session.pager.read_lock_held);
            assert!(has_matching_read_pin(&c1.session.pager));
            let _ = match c1.exec("COMMIT") {
                Ok(v) => v,
                Err(e) => break 'try_27 Err(e),
            };
            assert!(!c1.session.pager.tx_write_lock && c1.session.pager.read_lock_held);
            assert!(matches!(
                peer.exec("PRAGMA wal_checkpoint(TRUNCATE)"),
                Err(Error::Busy)
            ));
            match s.reset(c1) {
                Ok(v) => v,
                Err(e) => break 'try_27 Err(e),
            }
            Ok(())
        };
        let fs = cs_finish(s, c1);
        if let Err(e) = run {
            return Err(e.into());
        }
        if let Err(e) = fs {
            return Err(e.into());
        }
        cs_assert_idle(c1);
        let _ = peer.exec("PRAGMA wal_checkpoint(TRUNCATE)")?;
        // Mismatched wal_token (stale vs SHM) while read_lock_held == true fails closed and poisons.
        let mut s2 = c1.prepare("SELECT k FROM t ORDER BY k")?;
        let r2: Result<(), Error> = 'try_28: {
            assert!(
                (match s2.step(c1) {
                    Ok(v) => v,
                    Err(e) => break 'try_28 Err(e),
                }) == StepResult::Row
            );
            assert!(c1.active_readers == 1 && c1.session.pager.read_lock_held);
            c1.session.pager.wal_token = Some(old_pub);
            assert!(matches!(
                ensure_fresh_session(&mut c1.session),
                Err(Error::Io)
            ));
            assert!(matches!(c1.session.pager.phase, Phase::Poisoned));
            assert!(!c1.session.pager.read_lock_held && !c1.session.pager.tx_write_lock);
            Ok(())
        };
        let _ = cs_finish(s2, c1);
        if let Err(e) = r2 {
            return Err(e.into());
        }
        // Missing wal_token (.None) while read_lock_held == true also fails closed and poisons.
        let c3 = Database::open_writer("/cs_pin_pub", "/")?;
        let mut c3_scope = Scoped::new(c3, Database::close);
        let c3 = &mut *c3_scope;
        let mut s3 = c3.prepare("SELECT k FROM t ORDER BY k")?;
        let r3: Result<(), Error> = 'try_29: {
            assert!(
                (match s3.step(c3) {
                    Ok(v) => v,
                    Err(e) => break 'try_29 Err(e),
                }) == StepResult::Row
            );
            assert!(c3.active_readers == 1 && c3.session.pager.read_lock_held);
            c3.session.pager.wal_token = None;
            assert!(!pin_before_release_write(&mut c3.session));
            assert!(matches!(c3.session.pager.phase, Phase::Poisoned));
            assert!(!c3.session.pager.read_lock_held && !c3.session.pager.tx_write_lock);
            Ok(())
        };
        let _ = cs_finish(s3, c3);
        if let Err(e) = r3 {
            return Err(e.into());
        };
        Ok(())
    }
}
