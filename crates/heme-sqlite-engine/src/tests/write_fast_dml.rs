use super::*;

// Prepared UPDATE and DELETE by rowid equality, and INSERT below the right
// edge, apply in one leaf patch inside an open transaction, or rebalance the
// leaf exactly as change_cell does. Every row the fast plan cannot prove
// leaves the page untouched for ordinary DML, which keeps its exact error
// and counters. A mirrored database runs every edit through ordinary DML;
// both must agree row for row, byte for byte and pass integrity_check.
/// Run the statement's fast plan directly: true means the fast path wrote.
pub fn fd_try(st: &mut Statement, db: &mut Database) -> Result<bool, Error> {
    // A Ready step reloads a catalog a rollback or schema change moved.
    fresh_catalog(&mut db.session)?;
    let Some(fast) = &st.plan.fast else {
        return Ok(false);
    };
    let PreparedBody::Data(program) = &st.plan.body else {
        return Ok(false);
    };
    fast_dml(&mut db.session, fast, &**program, &st.values)
}

pub fn fd_kind(db: &mut Database, sql: &str) -> Result<u64, Error> {
    let st = db.prepare(sql)?;
    let kind: u64 = match &st.plan.fast {
        Some(plan) => match plan {
            FastDml::Insert(_) => 1,
            FastDml::Update(_) => 2,
            FastDml::Delete(_) => 3,
            FastDml::UpdateScan(_) => 4,
            FastDml::WrInsert(_) => 5,
            FastDml::Upsert(_) => 6,
            FastDml::UpdateChecked(_) => 7,
        },
        None => 0,
    };
    checked_finish(st, db)?;
    Ok(kind)
}

pub fn fd_step(st: &mut Statement, db: &mut Database) -> Result<StepResult, Error> {
    let result = st.step(db);
    let reset = st.reset(db);
    match result {
        Ok(r) => {
            if let Err(e) = reset {
                return Err(e);
            }
            Ok(r)
        }
        Err(e) => Err(e),
    }
}

pub fn fd_bind2(st: &mut Statement, a: &OwnedVal, b: &OwnedVal) -> Result<(), Error> {
    st.bind(1, a)?;
    st.bind(2, b)
}

pub fn fd_text(db: &mut Database, sql: &str) -> Result<Vec<u8>, Error> {
    let result = db.query(sql)?;
    if matches!(result.cell(0, 0), None) {
        return Err(Error::Corrupt);
    }
    match &result.rows[0].vals[0] {
        OwnedVal::Text(b) => Ok(b.clone()),
        OwnedVal::Null => Ok(Vec::new()),
        _ => Err(Error::Corrupt),
    }
}

pub fn fd_ok(db: &mut Database) -> Result<bool, Error> {
    let mut st = db.prepare("PRAGMA integrity_check")?;
    let checked = 'try_1: {
        if (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        }) != StepResult::Row
        {
            break 'try_1 Err(Error::Corrupt);
        }
        let ok = text_is(
            match st.column(0) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            },
            b"ok",
        );
        Ok(ok
            && (match st.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            }) == StepResult::Done)
    };
    checked_finish(st, db)?;
    match checked {
        Ok(ok) => Ok(ok),
        Err(e) => Err(e),
    }
}

pub fn fd_same(a: &mut Database, b: &mut Database, sql: &str) -> Result<bool, Error> {
    let x = fd_text(a, sql)?;
    let y = fd_text(b, sql)?;
    Ok(matches!(cmp_bytes(&x, &y), Ordering::Equal))
}

pub fn fd_int(v: &OwnedVal) -> i64 {
    match v {
        OwnedVal::Int(n) => *n,
        _ => -1,
    }
}

pub fn fd_pragma(db: &mut Database, sql: &str) -> Result<i64, Error> {
    let mut st = db.prepare(sql)?;
    let read = 'try_2: {
        if (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        }) != StepResult::Row
        {
            break 'try_2 Err(Error::Corrupt);
        }
        Ok(fd_int(match st.column(0) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        }))
    };
    checked_finish(st, db)?;
    match read {
        Ok(n) => Ok(n),
        Err(e) => Err(e),
    }
}

pub fn fd_typeof(db: &mut Database, sql: &str) -> Result<Vec<u8>, Error> {
    fd_text(db, sql)
}

pub fn fd_is(got: &Vec<u8>, want: &[u8]) -> bool {
    matches!(cmp_bytes(got, want), Ordering::Equal)
}

/// Kept unchanged solely for out-of-scope `node_tests.blood` (whose `hits_gap > 10` check depends on this sequence); delete once that file migrates.
pub fn fd_next(x: u64) -> u64 {
    let mut y = x ^ (x << 13);
    y = y ^ (y >> 7);
    y ^ (y << 17)
}

pub fn fd_word(n: u64) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    for i in 0..n {
        out.push(97 + (i % 26) as u8);
    }
    out
}

#[test]
fn fast_update_and_delete_plan_only_plain_rowid_shapes() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE p(id INTEGER PRIMARY KEY, a INT, b TEXT, c REAL); CREATE TABLE ix(id INTEGER PRIMARY KEY, a INT, b INT)")?;
        let _ = db.exec("CREATE INDEX ixb ON ix(b); CREATE TABLE g(id INTEGER PRIMARY KEY, a INT, w INT AS (a * 2)); CREATE TABLE ck(id INTEGER PRIMARY KEY, a INT CHECK(a > 0))")?;
        let _ = db.exec("CREATE TABLE wr(id INT PRIMARY KEY, a INT) WITHOUT ROWID; CREATE TABLE ai(id INTEGER PRIMARY KEY AUTOINCREMENT, a INT)")?;
        for &sql in [
            "UPDATE p SET a = ?1 WHERE id = ?2",
            "UPDATE p SET a = a + ?1, b = ?2 WHERE id = ?3",
            "UPDATE p SET a = ?2 WHERE rowid = ?1",
            "UPDATE OR IGNORE p SET a = 5 WHERE id = 3",
            "UPDATE p SET a = a * 3 WHERE ?1 = id",
            "UPDATE p SET a = 2 + a, c = ?1 WHERE id = ?2",
            "UPDATE OR ABORT p SET c = NULL WHERE id = ?1",
            "UPDATE p SET b = 'x' WHERE id = ?1",
            "UPDATE p SET b = X'0102' WHERE id = ?1",
            "UPDATE ix SET a = ?1 WHERE id = ?2",
            "UPDATE ai SET a = ?1 WHERE id = ?2",
        ]
        .iter()
        {
            assert_eq!(fd_kind(db, sql)?, 2);
        }
        for &sql in [
            "DELETE FROM p WHERE id = ?1",
            "DELETE FROM p WHERE rowid = 7",
            "DELETE FROM ai WHERE id = ?1",
        ]
        .iter()
        {
            assert_eq!(fd_kind(db, sql)?, 3);
        }
        // Any other WHERE a local filter decides, and none, is a scan.
        for &sql in [
            "UPDATE p SET a = ?1 WHERE id > ?2",
            "UPDATE p SET a = ?1 WHERE id = 2.5",
        ]
        .iter()
        {
            assert_eq!(fd_kind(db, sql)?, 4);
        }
        for &sql in [
            "UPDATE ix SET b = ?1 WHERE id = ?2",
            "UPDATE ck SET a = ?1 WHERE id = ?2",
        ]
        .iter()
        {
            assert_eq!(fd_kind(db, sql)?, 7);
        }
        for &sql in [
            "UPDATE p SET id = ?1 WHERE id = ?2",
            "UPDATE p SET a = ?1 WHERE a = ?2",
            "UPDATE p SET a = ?1 WHERE id = ?2 RETURNING a",
            "UPDATE OR REPLACE p SET a = 1 WHERE id = ?1",
            "UPDATE OR FAIL p SET a = 1 WHERE id = ?1",
            "UPDATE p SET a = c + 1 WHERE id = ?1",
            "UPDATE p SET a = ?1 - a WHERE id = ?2",
            "UPDATE p SET a = a / 2 WHERE id = ?1",
            "UPDATE p SET a = a + '1' WHERE id = ?1",
            "UPDATE g SET a = ?1 WHERE id = ?2",
            "UPDATE wr SET a = ?1 WHERE id = ?2",
            "DELETE FROM ix WHERE id = ?1",
            "DELETE FROM p WHERE id = ?1 AND a = 2",
            "DELETE FROM p",
            "DELETE FROM wr WHERE id = ?1",
            "DELETE FROM p WHERE id = ?1 RETURNING a",
        ]
        .iter()
        {
            assert_eq!(fd_kind(db, sql)?, 0);
        }
        Ok(())
    }
}

pub fn fd_seed(db: &mut Database, n: i64) -> Result<(), Error> {
    let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, a INT, b TEXT, c REAL)")?;
    let mut st = db.prepare("INSERT INTO t VALUES(?1, ?2, ?3, ?4)")?;
    let run = 'try_3: {
        let _ = match db.exec("BEGIN") {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        for k in 1..(n + 1) {
            match st.bind(1, &OwnedVal::Int(k)) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(k * 3)) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            match st.bind(3, &OwnedVal::Text(fd_word((k % 40) as u64 + 1))) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            match st.bind(4, &OwnedVal::Real(k as f64 / 2.0)) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            if (match fd_step(&mut st, db) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            }) != StepResult::Done
            {
                break 'try_3 Err(Error::Corrupt);
            }
        }
        let _ = match db.exec("COMMIT") {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        Ok(())
    };
    checked_finish(st, db)?;
    if let Err(e) = run {
        return Err(e);
    };
    Ok(())
}

#[test]
fn fast_update_rewrites_equal_larger_and_smaller_records_with_exact_counters() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fd_seed(db, 400)?;
        let _ = db.exec("BEGIN; INSERT INTO t VALUES(999, 0, 'x', 0)")?;
        let mut st = db.prepare("UPDATE t SET a = ?1, b = ?2 WHERE id = ?3")?;
        let run = 'try_4: {
            let total = db.total_changes();
            match st.bind(1, &OwnedVal::Int(7)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(2, &OwnedVal::Text(fd_word(11))) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(3, &OwnedVal::Int(10)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            assert!(
                (match fd_try(&mut st, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                })
            );
            assert!(
                db.changes() == 1
                    && db.total_changes() == total + 1
                    && db.last_insert_rowid() == 999
            );
            match st.bind(2, &OwnedVal::Text(fd_word(300))) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            assert!(
                (match fd_try(&mut st, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                })
            );
            match st.bind(3, &OwnedVal::Int(11)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(2, &OwnedVal::Text(fd_word(1))) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            assert!(
                (match fd_try(&mut st, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                })
            );
            assert!(db.changes() == 1 && db.total_changes() == total + 3);
            match st.bind(3, &OwnedVal::Int(5000)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            assert!(
                (match fd_try(&mut st, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                })
            );
            assert!(db.changes() == 0 && db.total_changes() == total + 3);
            match st.bind(3, &OwnedVal::Null) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            assert!(
                (match fd_try(&mut st, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                })
            );
            assert_eq!(db.changes(), 0);
            // A text key needs INTEGER affinity first: ordinary DML.
            match st.bind(3, &OwnedVal::Text(vec![49, 50])) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            assert!(
                !(match fd_try(&mut st, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                })
            );
            assert!(
                (match fd_step(&mut st, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == StepResult::Done
            );
            assert!(
                db.changes() == 1
                    && db.total_changes() == total + 4
                    && db.last_insert_rowid() == 999
            );
            // A real binding takes INTEGER affinity; a number for TEXT is ordinary DML.
            match st.bind(1, &OwnedVal::Real(3.0)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(3, &OwnedVal::Int(13)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            assert!(
                (match fd_try(&mut st, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                })
            );
            match st.bind(1, &OwnedVal::Real(2.5)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(3, &OwnedVal::Int(14)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            assert!(
                (match fd_try(&mut st, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                })
            );
            match st.bind(1, &OwnedVal::Text(vec![52, 50])) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(5)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(3, &OwnedVal::Int(15)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            assert!(
                !(match fd_try(&mut st, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                })
            );
            assert!(
                (match fd_step(&mut st, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        assert_eq!(connection_int(db, "SELECT a FROM t WHERE id = 10")?, 7);
        assert_eq!(
            connection_int(db, "SELECT length(b) FROM t WHERE id = 10")?,
            300
        );
        assert_eq!(
            connection_int(db, "SELECT length(b) FROM t WHERE id = 11")?,
            1
        );
        assert_eq!(connection_int(db, "SELECT a FROM t WHERE id = 12")?, 7);
        assert!(fd_is(
            &fd_typeof(db, "SELECT typeof(a) FROM t WHERE id = 13")?,
            b"integer"
        ));
        assert!(fd_is(
            &fd_typeof(db, "SELECT typeof(a) FROM t WHERE id = 14")?,
            b"real"
        ));
        assert!(fd_is(
            &fd_typeof(
                db,
                "SELECT typeof(a) || typeof(b) || b FROM t WHERE id = 15"
            )?,
            b"integertext5"
        ));
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 401);
        assert!(fd_ok(db)?);
        let _ = db.exec("COMMIT")?;
        assert!(fd_ok(db)?);
        Ok(())
    }
}

pub fn fd_seed_splice_rows(db: &mut Database, specs: &[(i64, u64, i64, u64)]) -> Result<(), Error> {
    let _ = db.exec("CREATE TABLE s(id INTEGER PRIMARY KEY, pre TEXT, n INT, suf TEXT);")?;
    let mut ins = db.prepare("INSERT INTO s VALUES(?1, ?2, ?3, ?4)")?;
    let seeded = 'try_5: {
        for &(id, plen, nv, slen) in specs.iter() {
            match ins.bind(1, &OwnedVal::Int(id)) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            match ins.bind(2, &OwnedVal::Text(fd_word(plen))) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            match ins.bind(3, &OwnedVal::Int(nv)) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            match ins.bind(4, &OwnedVal::Text(fd_word(slen))) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            assert!(
                (match fd_step(&mut ins, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
        }
        Ok(())
    };
    checked_finish(ins, db)?;
    if let Err(e) = seeded {
        return Err(e);
    };
    Ok(())
}

#[test]
fn fast_update_single_int_splice_handles_96_byte_stack_and_97_byte_heap_boundary() -> TestResult {
    {
        let _fs = MemRoot::new();

        // 4 columns (id alias + pre + n + suf) => 5-byte record header.
        // Keeping pre and suf <= 57 bytes ensures 1-byte serial types (2*len + 13 <= 127)
        // so fd_update_row takes the single-SET integer fast path.
        // Row 1: 5 + 42 + 0 + 41 = 88B (96B with 8B int: exact stack limit).
        // Row 2: 5 + 42 + 0 + 42 = 89B (97B with 8B int: first heap-staged size).
        // Row 3: 5 + 50 + 8 + 50 = 113B (106B when shrunk to 1B int: heap shrink, delta 7 > 3).
        // Row 4: 5 + 50 + 0 + 0 = 55B (empty tail; 63B with 8B int).
        let specs: [(i64, u64, i64, u64); 4] = [
            (1, 42, 0, 41),
            (2, 42, 0, 42),
            (3, 50, i64::MAX, 50),
            (4, 50, 0, 0),
        ];
        {
            let db0 = Database::open_writer("/fast", "")?;
            let mut db0_scope = Scoped::new(db0, Database::close);
            let db0 = &mut *db0_scope;
            fd_seed_splice_rows(db0, &specs[..4])?;
        }
        let slow = Database::open_writer("/slow", "")?;
        let mut slow_scope = Scoped::new(slow, Database::close);
        let slow = &mut *slow_scope;
        slow.session.pager.fast_paths = false;
        fd_seed_splice_rows(slow, &specs[..4])?;
        // Writes with new_total <= 96 (never allocating s.insert.record.bytes), covering
        // 0/1/3/6/8-byte widths and non-empty/empty tails.
        // 88 -> 96 (8B, exact stack limit)
        // 96 -> 88 (0B, delta 8 > 3)
        // 88 -> 91 (3B)
        // 91 -> 89 (1B, delta 2; stack splice or in-place shrink)
        // 89 -> 94 (6B)
        // 94 -> 96 (8B)
        // 55 -> 63 (8B, empty tail)
        let stack_ops: [(i64, i64); 7] = [
            (1, i64::MAX),
            (1, 0),
            (1, 500_000),
            (1, 5),
            (1, -140_737_488_355_328),
            (1, i64::MAX),
            (4, -0x0102_0304_0506_0708),
        ];
        // Heap-staged writes (new_total >= 97) and transitions back across 96.
        // 89 -> 97 (8B, first heap-staged size)
        // 97 -> 89 (0B, back to stack)
        // 89 -> 95 (6B, stack)
        // 95 -> 97 (8B, heap)
        // 113 -> 106 (1B, heap shrink, delta 7 > 3)
        let heap_ops: [(i64, i64); 5] = [
            (2, i64::MIN),
            (2, 0),
            (2, 0x0102_0304_0506),
            (2, i64::MIN),
            (3, -7),
        ];
        // Reopen so s.insert.record.bytes starts with zero capacity.
        let fast = Database::open_writer("/fast", "")?;
        let mut fast_scope = Scoped::new(fast, Database::close);
        let fast = &mut *fast_scope;
        assert_eq!(fast.session.insert.record.bytes.capacity() as u64, 0);
        let _ = fast.exec("BEGIN IMMEDIATE")?;
        let _ = slow.exec("BEGIN IMMEDIATE")?;
        // Disable class-histogram tracking on n so fd_update_row enters the !tracked single-SET fast path.
        let _ = std::mem::replace(&mut fast.session.facts.current, ClassWork::Unavailable);
        {
            let mut uf = fast.prepare("UPDATE s SET n = ?1 WHERE id = ?2")?;
            let run_f = 'try_6: {
                for &(id, nv) in stack_ops.iter() {
                    match fd_bind2(&mut uf, &OwnedVal::Int(nv), &OwnedVal::Int(id)) {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    };
                    assert!(
                        (match fd_try(&mut uf, fast) {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        })
                    );
                    assert_eq!(fast.session.insert.record.bytes.capacity() as u64, 0);
                    assert_eq!(fast.session.insert.cells.capacity() as u64, 0);
                }
                for &(id, nv) in heap_ops.iter() {
                    match fd_bind2(&mut uf, &OwnedVal::Int(nv), &OwnedVal::Int(id)) {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    };
                    assert!(
                        (match fd_try(&mut uf, fast) {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        })
                    );
                    assert!(fast.session.insert.record.bytes.capacity() >= 97);
                    assert_eq!(fast.session.insert.record.bytes.len() as u64, 0);
                    assert_eq!(fast.session.insert.cells.capacity() as u64, 0);
                }
                Ok(())
            };
            checked_finish(uf, fast)?;
            if let Err(e) = run_f {
                return Err(e.into());
            }
        }
        {
            let mut us = slow.prepare("UPDATE s SET n = ?1 WHERE id = ?2")?;
            let run_s = 'try_7: {
                for &(id, nv) in stack_ops.iter() {
                    match fd_bind2(&mut us, &OwnedVal::Int(nv), &OwnedVal::Int(id)) {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    };
                    assert!(
                        (match fd_step(&mut us, slow) {
                            Ok(v) => v,
                            Err(e) => break 'try_7 Err(e),
                        }) == StepResult::Done
                    );
                }
                for &(id, nv) in heap_ops.iter() {
                    match fd_bind2(&mut us, &OwnedVal::Int(nv), &OwnedVal::Int(id)) {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    };
                    assert!(
                        (match fd_step(&mut us, slow) {
                            Ok(v) => v,
                            Err(e) => break 'try_7 Err(e),
                        }) == StepResult::Done
                    );
                }
                Ok(())
            };
            checked_finish(us, slow)?;
            if let Err(e) = run_s {
                return Err(e.into());
            }
        }
        let cmp_sql = "SELECT group_concat(r, ',') FROM (SELECT id || ':' || length(pre) || ':' || pre || ':' || n || ':' || length(suf) || ':' || suf AS r FROM s ORDER BY id)";
        assert!(fd_same(fast, slow, cmp_sql)?);
        assert!(fd_ok(fast)?);
        let _ = fast.exec("COMMIT")?;
        let _ = slow.exec("COMMIT")?;
        assert!(fd_same(fast, slow, cmp_sql)?);
        assert!(fd_ok(fast)?);
        // put_int_be_slice writes strictly w bytes without zeroing trailing bytes.
        let width_cases: [(u64, i64); 6] = [
            (1, -7),
            (2, 0x1234),
            (3, -500_000),
            (4, i32::MIN as i64),
            (6, 0x0102_0304_0506),
            (8, i64::MIN),
        ];
        for &(w, v) in width_cases.iter() {
            let mut buf = [0xa5u8; 16];
            assert!(put_int_be_slice(&mut buf[..16], 3, v, w));
            for k in 0..3u64 {
                assert_eq!(buf[k as usize], 0xa5);
            }
            for k in (3 + w)..16 {
                assert_eq!(buf[k as usize], 0xa5);
            }
            let mut want = Bytes::new();
            tr_put_int(&mut want, v, w);
            assert!(&buf[3..(3 + w) as usize] == &want);
        }
        Ok(())
    }
}

#[test]
fn fast_update_arithmetic_matches_sqlite_including_null_and_i64_overflow() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fd_seed(db, 50)?;
        let _ = db.exec("BEGIN")?;
        let mut add = db.prepare("UPDATE t SET a = a + ?1 WHERE id = ?2")?;
        let run = 'try_8: {
            match fd_bind2(&mut add, &OwnedVal::Int(5), &OwnedVal::Int(4)) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            assert!(
                (match fd_try(&mut add, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                })
            );
            assert_eq!(
                match connection_int(db, "SELECT a FROM t WHERE id = 4") {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                },
                17
            );
            match fd_bind2(&mut add, &OwnedVal::Int(-20), &OwnedVal::Int(4)) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            assert!(
                (match fd_try(&mut add, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                })
            );
            assert_eq!(
                match connection_int(db, "SELECT a FROM t WHERE id = 4") {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                },
                -3
            );
            let _ = match db.exec("UPDATE t SET a = 9223372036854775806 WHERE id = 5") {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            match fd_bind2(&mut add, &OwnedVal::Int(1), &OwnedVal::Int(5)) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            assert!(
                (match fd_try(&mut add, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                })
            );
            assert_eq!(
                match connection_int(db, "SELECT a = 9223372036854775807 FROM t WHERE id = 5") {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                },
                1
            );
            // MAX + 1 leaves the integers: ordinary DML stores a REAL.
            assert!(
                !(match fd_try(&mut add, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                })
            );
            assert!(
                (match fd_step(&mut add, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(db.changes(), 1);
            assert!(fd_is(
                &(match fd_typeof(db, "SELECT typeof(a) FROM t WHERE id = 5") {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                }),
                b"real"
            ));
            let _ = match db.exec("UPDATE t SET a = NULL WHERE id = 6") {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            match fd_bind2(&mut add, &OwnedVal::Int(1), &OwnedVal::Int(6)) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            assert!(
                (match fd_try(&mut add, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                })
            );
            assert_eq!(
                match connection_int(db, "SELECT a IS NULL FROM t WHERE id = 6") {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                },
                1
            );
            match fd_bind2(&mut add, &OwnedVal::Null, &OwnedVal::Int(7)) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            assert!(
                (match fd_try(&mut add, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                })
            );
            assert_eq!(
                match connection_int(db, "SELECT a IS NULL FROM t WHERE id = 7") {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                },
                1
            );
            match fd_bind2(&mut add, &OwnedVal::Text(vec![55]), &OwnedVal::Int(8)) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            assert!(
                !(match fd_try(&mut add, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                })
            );
            assert!(
                (match fd_step(&mut add, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(
                match connection_int(db, "SELECT a FROM t WHERE id = 8") {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                },
                31
            );
            Ok(())
        };
        checked_finish(add, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        let mut mul = db.prepare("UPDATE t SET a = a * ?1, c = ?1 WHERE id = ?2")?;
        let ran = 'try_9: {
            match fd_bind2(&mut mul, &OwnedVal::Int(-4), &OwnedVal::Int(9)) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            assert!(
                (match fd_try(&mut mul, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                })
            );
            assert_eq!(
                match connection_int(db, "SELECT a FROM t WHERE id = 9") {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                },
                -108
            );
            assert!(fd_is(
                &(match fd_typeof(db, "SELECT typeof(c) FROM t WHERE id = 9") {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                }),
                b"real"
            ));
            let _ = match db.exec("UPDATE t SET a = 4611686018427387904 WHERE id = 10") {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            match fd_bind2(&mut mul, &OwnedVal::Int(2), &OwnedVal::Int(10)) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            assert!(
                !(match fd_try(&mut mul, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                })
            );
            assert!(
                (match fd_step(&mut mul, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                }) == StepResult::Done
            );
            assert!(fd_is(
                &(match fd_typeof(db, "SELECT typeof(a) FROM t WHERE id = 10") {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                }),
                b"real"
            ));
            Ok(())
        };
        checked_finish(mul, db)?;
        if let Err(e) = ran {
            return Err(e.into());
        }
        let mut sub = db.prepare("UPDATE t SET a = a - ?1 WHERE id = ?2")?;
        let subbed = 'try_10: {
            let _ = match db.exec("UPDATE t SET a = -9223372036854775807 WHERE id = 11") {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            match fd_bind2(&mut sub, &OwnedVal::Int(1), &OwnedVal::Int(11)) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            assert!(
                (match fd_try(&mut sub, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                })
            );
            assert_eq!(
                match connection_int(
                    db,
                    "SELECT a = -9223372036854775807 - 1 FROM t WHERE id = 11"
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                },
                1
            );
            let _ = match db.exec("UPDATE t SET a = -9000000000000000000 WHERE id = 11") {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            match fd_bind2(
                &mut sub,
                &OwnedVal::Int(500000000000000000),
                &OwnedVal::Int(11),
            ) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            assert!(
                !(match fd_try(&mut sub, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                })
            );
            assert!(
                (match fd_step(&mut sub, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                }) == StepResult::Done
            );
            assert!(fd_is(
                &(match fd_typeof(db, "SELECT typeof(a) FROM t WHERE id = 11") {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                }),
                b"real"
            ));
            Ok(())
        };
        checked_finish(sub, db)?;
        if let Err(e) = subbed {
            return Err(e.into());
        }
        assert!(fd_ok(db)?);
        let _ = db.exec("COMMIT")?;
        Ok(())
    }
}

#[test]
fn fast_update_leaves_not_null_strict_and_or_ignore_to_ordinary_dml() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE n(id INTEGER PRIMARY KEY, a INT NOT NULL, b TEXT); CREATE TABLE s(id INTEGER PRIMARY KEY, a INT, b TEXT) STRICT")?;
        let _ = db.exec("INSERT INTO n VALUES(1, 1, 'a'), (2, 2, 'b'); INSERT INTO s VALUES(1, 1, 'a'), (2, 2, 'b'); BEGIN")?;
        let mut st = db.prepare("UPDATE n SET a = ?1 WHERE id = ?2")?;
        let run = 'try_11: {
            let total = db.total_changes();
            match fd_bind2(&mut st, &OwnedVal::Null, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            assert!(
                !(match fd_try(&mut st, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                })
            );
            assert!(matches!(fd_step(&mut st, db), Err(Error::Constraint)));
            assert!(db.changes() == 0 && db.total_changes() == total);
            match fd_bind2(&mut st, &OwnedVal::Int(9), &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            assert!(
                (match fd_try(&mut st, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                })
            );
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        let mut ign = db.prepare("UPDATE OR IGNORE n SET a = ?1 WHERE id = ?2")?;
        let ignored = 'try_12: {
            match fd_bind2(&mut ign, &OwnedVal::Null, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
            assert!(
                (match fd_step(&mut ign, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_12 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(db.changes(), 0);
            match fd_bind2(&mut ign, &OwnedVal::Int(5), &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
            assert!(
                (match fd_try(&mut ign, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_12 Err(e),
                })
            );
            assert_eq!(db.changes(), 1);
            Ok(())
        };
        checked_finish(ign, db)?;
        if let Err(e) = ignored {
            return Err(e.into());
        }
        let mut strict = db.prepare("UPDATE s SET a = ?1 WHERE id = ?2")?;
        let typed = 'try_13: {
            match fd_bind2(&mut strict, &OwnedVal::Text(vec![97]), &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            };
            assert!(
                !(match fd_try(&mut strict, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                })
            );
            assert!(matches!(fd_step(&mut strict, db), Err(Error::Constraint)));
            match fd_bind2(
                &mut strict,
                &OwnedVal::Text(vec![49, 50]),
                &OwnedVal::Int(1),
            ) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            };
            assert!(
                (match fd_try(&mut strict, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                })
            );
            match fd_bind2(&mut strict, &OwnedVal::Real(1.5), &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            };
            assert!(
                !(match fd_try(&mut strict, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                })
            );
            assert!(matches!(fd_step(&mut strict, db), Err(Error::Constraint)));
            Ok(())
        };
        checked_finish(strict, db)?;
        if let Err(e) = typed {
            return Err(e.into());
        }
        let _ = db.exec("COMMIT")?;
        assert_eq!(connection_int(db, "SELECT sum(a) FROM n")?, 14);
        assert_eq!(connection_int(db, "SELECT a FROM s WHERE id = 1")?, 12);
        assert!(fd_ok(db)?);
        Ok(())
    }
}

#[test]
fn fast_delete_drops_local_cells_rebalances_underfull_leaves_and_leaves_overflow_to_ordinary_dml()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fd_seed(db, 2000)?;
        let _ = db.exec("INSERT INTO t VALUES(5000, 1, zeroblob(6000), 0)")?;
        let before = fd_pragma(db, "PRAGMA page_count")?;
        let _ = db.exec("BEGIN; INSERT INTO t VALUES(9999, 0, 'z', 0)")?;
        let mut del = db.prepare("DELETE FROM t WHERE id = ?1")?;
        let run = 'try_14: {
            let total = db.total_changes();
            match del.bind(1, &OwnedVal::Int(10)) {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            };
            assert!(
                (match fd_try(&mut del, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                })
            );
            assert!(
                db.changes() == 1
                    && db.total_changes() == total + 1
                    && db.last_insert_rowid() == 9999
            );
            assert!(
                (match fd_try(&mut del, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                })
            );
            assert!(db.changes() == 0 && db.total_changes() == total + 1);
            match del.bind(1, &OwnedVal::Null) {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            };
            assert!(
                (match fd_try(&mut del, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                })
            );
            assert_eq!(db.changes(), 0);
            match del.bind(1, &OwnedVal::Int(5000)) {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            };
            assert!(
                !(match fd_try(&mut del, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                })
            );
            assert!(
                (match fd_step(&mut del, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(db.changes(), 1);
            assert!(
                (match fd_ok(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                })
            );
            let mut fast = 0u64;
            for k in 1u64..1801 {
                match del.bind(1, &OwnedVal::Int(k as i64)) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                };
                if match fd_try(&mut del, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                } {
                    fast += 1;
                } else {
                    assert!(
                        (match fd_step(&mut del, db) {
                            Ok(v) => v,
                            Err(e) => break 'try_14 Err(e),
                        }) == StepResult::Done
                    );
                }
                assert_eq!(db.changes(), if k == 10 { 0 } else { 1 });
            }
            assert_eq!(fast, 1800);
            assert_eq!(
                match connection_int(db, "SELECT count(*) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                },
                201
            );
            assert!(
                (match fd_ok(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                })
            );
            let _ = match db.exec("SAVEPOINT a") {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            };
            for k in 1801u64..1901 {
                match del.bind(1, &OwnedVal::Int(k as i64)) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                };
                assert!(
                    (match fd_step(&mut del, db) {
                        Ok(v) => v,
                        Err(e) => break 'try_14 Err(e),
                    }) == StepResult::Done
                );
            }
            assert_eq!(
                match connection_int(db, "SELECT count(*) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                },
                101
            );
            let _ = match db.exec("ROLLBACK TO a; RELEASE a") {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            };
            assert_eq!(
                match connection_int(db, "SELECT count(*) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                },
                201
            );
            assert!(
                (match fd_ok(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                })
            );
            Ok(())
        };
        checked_finish(del, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        let _ = db.exec("ROLLBACK")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 2001);
        assert_eq!(fd_pragma(db, "PRAGMA page_count")?, before);
        assert!(fd_ok(db)?);
        Ok(())
    }
}

#[test]
fn fast_update_and_delete_respect_savepoint_rollback_to_and_rollback() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fd_seed(db, 300)?;
        let mut up = db.prepare("UPDATE t SET a = ?1 WHERE id = ?2")?;
        let mut del = match db.prepare("DELETE FROM t WHERE id = ?1") {
            Ok(st) => st,
            Err(e) => {
                checked_finish(up, db)?;
                return Err(e.into());
            }
        };
        let run = 'try_15: {
            let _ = match db.exec("BEGIN") {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(e),
            };
            for k in 1u64..101 {
                match fd_bind2(&mut up, &OwnedVal::Int(0), &OwnedVal::Int(k as i64)) {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                };
                assert!(
                    (match fd_step(&mut up, db) {
                        Ok(v) => v,
                        Err(e) => break 'try_15 Err(e),
                    }) == StepResult::Done
                );
            }
            let _ = match db.exec("SAVEPOINT s1") {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(e),
            };
            for k in 101u64..201 {
                match fd_bind2(&mut up, &OwnedVal::Int(0), &OwnedVal::Int(k as i64)) {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                };
                assert!(
                    (match fd_try(&mut up, db) {
                        Ok(v) => v,
                        Err(e) => break 'try_15 Err(e),
                    })
                );
                match del.bind(1, &OwnedVal::Int(k as i64 + 100)) {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                };
                assert!(
                    (match fd_step(&mut del, db) {
                        Ok(v) => v,
                        Err(e) => break 'try_15 Err(e),
                    }) == StepResult::Done
                );
            }
            assert_eq!(
                match connection_int(db, "SELECT count(*) FROM t WHERE a = 0") {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                },
                200
            );
            assert_eq!(
                match connection_int(db, "SELECT count(*) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                },
                200
            );
            let _ = match db.exec("ROLLBACK TO s1") {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(e),
            };
            assert_eq!(
                match connection_int(db, "SELECT count(*) FROM t WHERE a = 0") {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                },
                100
            );
            assert_eq!(
                match connection_int(db, "SELECT count(*) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                },
                300
            );
            match fd_bind2(&mut up, &OwnedVal::Int(0), &OwnedVal::Int(150)) {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(e),
            };
            assert!(
                (match fd_try(&mut up, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                })
            );
            let _ = match db.exec("SAVEPOINT s2") {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(e),
            };
            match del.bind(1, &OwnedVal::Int(151)) {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(e),
            };
            assert!(
                (match fd_try(&mut del, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                })
            );
            let _ = match db.exec("RELEASE s2; RELEASE s1; COMMIT") {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(e),
            };
            assert_eq!(
                match connection_int(db, "SELECT count(*) FROM t WHERE a = 0") {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                },
                101
            );
            assert_eq!(
                match connection_int(db, "SELECT count(*) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                },
                299
            );
            let _ = match db.exec("BEGIN") {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(e),
            };
            for k in 1u64..301 {
                match fd_bind2(&mut up, &OwnedVal::Int(-1), &OwnedVal::Int(k as i64)) {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                };
                assert!(
                    (match fd_step(&mut up, db) {
                        Ok(v) => v,
                        Err(e) => break 'try_15 Err(e),
                    }) == StepResult::Done
                );
                match del.bind(1, &OwnedVal::Int(k as i64)) {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                };
                assert!(
                    (match fd_step(&mut del, db) {
                        Ok(v) => v,
                        Err(e) => break 'try_15 Err(e),
                    }) == StepResult::Done
                );
            }
            assert_eq!(
                match connection_int(db, "SELECT count(*) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                },
                0
            );
            let _ = match db.exec("ROLLBACK") {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(e),
            };
            assert_eq!(
                match connection_int(db, "SELECT count(*) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                },
                299
            );
            assert_eq!(
                match connection_int(db, "SELECT count(*) FROM t WHERE a = 0") {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                },
                101
            );
            Ok(())
        };
        let fu = checked_finish(up, db);
        let fd = checked_finish(del, db);
        if let Err(e) = run {
            return Err(e.into());
        }
        if let Err(e) = fu {
            return Err(e.into());
        }
        if let Err(e) = fd {
            return Err(e.into());
        }
        assert!(fd_ok(db)?);
        Ok(())
    }
}

#[test]
fn triggers_foreign_keys_and_indexes_send_fast_update_and_delete_to_ordinary_dml() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE p(id INTEGER PRIMARY KEY, v INT); CREATE TABLE c(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id)); CREATE TABLE lg(x INT)")?;
        let _ = db.exec("CREATE TABLE tr(id INTEGER PRIMARY KEY, v INT); CREATE TRIGGER tu AFTER UPDATE ON tr BEGIN INSERT INTO lg VALUES(new.v); END")?;
        let _ = db.exec("CREATE TRIGGER td AFTER DELETE ON tr BEGIN INSERT INTO lg VALUES(-old.v); END; CREATE TABLE ix(id INTEGER PRIMARY KEY, a INT, b INT UNIQUE)")?;
        let _ = db.exec("INSERT INTO p VALUES(1, 1), (2, 2); INSERT INTO c VALUES(1, 1); INSERT INTO tr VALUES(1, 10), (2, 20); INSERT INTO ix VALUES(1, 1, 1), (2, 2, 2)")?;
        let _ = db.exec("PRAGMA foreign_keys = ON; BEGIN")?;
        let mut ut = db.prepare("UPDATE tr SET v = ?1 WHERE id = ?2")?;
        let a = 'try_16: {
            match fd_bind2(&mut ut, &OwnedVal::Int(11), &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_16 Err(e),
            };
            assert!(
                !(match fd_try(&mut ut, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_16 Err(e),
                })
            );
            assert!(
                (match fd_step(&mut ut, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_16 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(ut, db)?;
        if let Err(e) = a {
            return Err(e.into());
        }
        let mut dt = db.prepare("DELETE FROM tr WHERE id = ?1")?;
        let b = 'try_17: {
            match dt.bind(1, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            };
            assert!(
                !(match fd_try(&mut dt, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                })
            );
            assert!(
                (match fd_step(&mut dt, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(dt, db)?;
        if let Err(e) = b {
            return Err(e.into());
        }
        assert_eq!(connection_int(db, "SELECT sum(x) FROM lg")?, 11 - 20);
        let mut dp = db.prepare("DELETE FROM p WHERE id = ?1")?;
        let c = 'try_18: {
            match dp.bind(1, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            assert!(
                !(match fd_try(&mut dp, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_18 Err(e),
                })
            );
            assert!(matches!(fd_step(&mut dp, db), Err(Error::Constraint)));
            assert_eq!(db.changes(), 0);
            match dp.bind(1, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            assert!(
                (match fd_step(&mut dp, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_18 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(db.changes(), 1);
            Ok(())
        };
        checked_finish(dp, db)?;
        if let Err(e) = c {
            return Err(e.into());
        }
        let mut uc = db.prepare("UPDATE c SET pid = ?1 WHERE id = ?2")?;
        let d = 'try_19: {
            match fd_bind2(&mut uc, &OwnedVal::Int(99), &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_19 Err(e),
            };
            assert!(
                !(match fd_try(&mut uc, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_19 Err(e),
                })
            );
            assert!(matches!(fd_step(&mut uc, db), Err(Error::Constraint)));
            Ok(())
        };
        checked_finish(uc, db)?;
        if let Err(e) = d {
            return Err(e.into());
        }
        // An UPDATE no index depends on stays fast; the indexed column does not.
        let mut ua = db.prepare("UPDATE ix SET a = ?1 WHERE id = ?2")?;
        let e1 = 'try_20: {
            match fd_bind2(&mut ua, &OwnedVal::Int(7), &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_20 Err(e),
            };
            assert!(
                (match fd_try(&mut ua, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_20 Err(e),
                })
            );
            Ok(())
        };
        checked_finish(ua, db)?;
        if let Err(e) = e1 {
            return Err(e.into());
        }
        let mut ub = db.prepare("UPDATE ix SET b = ?1 WHERE id = ?2")?;
        let e2 = 'try_21: {
            match fd_bind2(&mut ub, &OwnedVal::Int(2), &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            assert!(
                !(match fd_try(&mut ub, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                })
            );
            assert!(matches!(fd_step(&mut ub, db), Err(Error::Constraint)));
            match fd_bind2(&mut ub, &OwnedVal::Int(3), &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            assert!(
                (match fd_step(&mut ub, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(ub, db)?;
        if let Err(e) = e2 {
            return Err(e.into());
        }
        let _ = db.exec("COMMIT")?;
        assert_eq!(
            connection_int(db, "SELECT a * 10 + b FROM ix WHERE id = 1")?,
            73
        );
        assert_eq!(
            connection_int(db, "SELECT count(*) FROM ix WHERE b = 3")?,
            1
        );
        assert!(fd_ok(db)?);
        Ok(())
    }
}

/// A rowid table leaf on a geometry small enough to fragment quickly.
pub fn fd_leaf(id: u32, usable: u64) -> Bytes {
    let mut page = Bytes::new();
    page.resize(usable as usize, 0);
    let low = page_header_off(id);
    page[low as usize] = PAGE_LEAF_TABLE;
    let top: u64 = if usable == MAX_PAGE_SIZE { 0 } else { usable };
    page[(low + 5) as usize] = (top >> 8) as u8;
    page[(low + 6) as usize] = (top & 0xff) as u8;
    page
}

/// The full-image planner the sketch must match byte for byte.
pub fn fd_image(
    page: &[u8],
    low: u64,
    usable: u64,
    n: Node,
    edit: LocalEdit,
    cell: &[u8],
    img: &mut Bytes,
) -> Result<bool, Error> {
    img.clear();
    img.extend_from_slice(&page[low as usize..usable as usize]);
    let (slot, adds, drops) = match edit {
        LocalEdit::Insert(s) => (s as u64, true, false),
        LocalEdit::Remove(s) => (s as u64, false, true),
        LocalEdit::Swap(s) => (s as u64, true, true),
    };
    if drops {
        let begin = be16(page, n.first as u64 + 2 * slot)? as u64;
        let (_, end, whole) = ne_span(&page[low as usize..usable as usize], low, begin, usable)?;
        if adds && whole && end - begin == (cell.len() as u64).max(4) && cell.len() >= 4 {
            copy_bytes(img, begin - low, cell, 0, cell.len() as u64);
            return Ok(true);
        }
        node_free_space(img, b"", low, usable, begin, end - begin)?;
        ne_drop_slot(img, low, usable, 8, slot)?;
    }
    if adds {
        return ne_insert_image(img, low, usable, NodeKind::TableLeaf, slot, cell);
    }
    Ok(true)
}

pub fn fd_churn(id: u32, usable: u64, t: &mut Tape) -> Result<(), Error> {
    let g = Geometry {
        size: usable,
        usable,
    };
    let pid = PageId { raw: id };
    let spec = TreeSpec {
        id: TreeId { raw: 0 },
        root: PageId { raw: id },
        kind: if id == 1 {
            TreeKind::Schema
        } else {
            TreeKind::Rowids(TableId { raw: 0 })
        },
        slots: Vec::new(),
        order: Vec::new(),
        unique: UniquePrefix::None,
        partial: None,
    };
    let low = page_header_off(id);
    let mut page = fd_leaf(id, usable);
    let mut img = Bytes::new();
    let mut out = encoded_new();
    let mut cell = Bytes::new();
    let mut payload = Bytes::new();
    let mut check = layout_new();
    let mut rowid = 0i64;
    let mut sketched = 0u64;
    for step in 0..3000u64 {
        let n = check_node(&page, pid, g, &spec, &mut check)?;
        let r1 = t.pick_any();
        let pick = r1 % 10;
        let slot = if n.count == 0 {
            0u32
        } else {
            ((r1 >> 8) % n.count as u64) as u32
        };
        let r2 = t.pick_any();
        let size = 1 + r2 % (if r2 % 7 == 0 { 300 } else { 40 });
        payload.clear();
        for k in 0..size {
            payload.push((k * 7 + size) as u8);
        }
        rowid += 1;
        cell_body(
            NodeKind::TableLeaf,
            Some(rowid),
            &payload,
            None,
            usable,
            &mut cell,
        )?;
        let edit = if n.count == 0 || pick < 4 {
            LocalEdit::Insert(if n.count == 0 { 0 } else { slot + 1 })
        } else if pick < 7 {
            LocalEdit::Remove(slot)
        } else {
            LocalEdit::Swap(slot)
        };
        let want = fd_image(&page, low, usable, n, edit, &cell, &mut img)?;
        let got = plan_node(&page, pid, g, &spec, n, edit, &cell, &mut out)?;
        if got != want {
            t.show("step", step);
            return Err(Error::Corrupt);
        }
        if !got {
            continue;
        }
        if !out.ops.is_empty() && (out.bytes.len() as u64) < usable - low {
            sketched += 1;
        }
        run_program(&mut page, low, usable, &out.ops, &out.bytes)?;
        if cmp_bytes(&(&page)[low as usize..usable as usize], &img) != Ordering::Equal {
            t.show("step", step);
            return Err(Error::Corrupt);
        }
    }
    if sketched < 1000 {
        t.show("sketched", sketched);
        return Err(Error::Corrupt);
    };
    Ok(())
}

pub fn fd_trial_ok(t: &mut Tape, res: Result<bool, Error>) -> bool {
    match res {
        Ok(ok) => ok,
        Err(err) => {
            t.show("err", err);
            false
        }
    }
}

pub fn fd_churn_trial(id: u32, usable: u64, t: &mut Tape) -> bool {
    let res = match 'try_22: {
        match fd_churn(id, usable, t) {
            Ok(v) => v,
            Err(e) => break 'try_22 Err(e),
        };
        Ok(Ok(true))
    } {
        Ok(v) => v,
        Err(e) => Err(e),
    };
    fd_trial_ok(t, res)
}

#[test]
fn in_place_remove_swap_and_fragmented_insert_match_the_full_image_planner() -> TestResult {
    for &(id, usable, seed) in [
        (3u32, 512u64, 0x9e3779b97f4a7c15u64),
        (1u32, 512u64, 0x2545f4914f6cdd1du64),
        (7u32, 4096u64, 0x1234567u64),
        (1u32, 65536u64, 0xdeadbeefu64),
    ]
    .iter()
    {
        property(
            &Str::from(format!("fd_churn_{id}_{usable}")),
            seed,
            1,
            |t: &mut Tape| {
                t.show("id", id as u64);
                t.show("usable", usable);
                fd_churn_trial(id, usable, t)
            },
        );
    }
    Ok(())
}

/// Mirror every edit: prepared statements on a (fast when provable) and the
/// literal script on b (always ordinary DML).
pub fn fd_mirror(a: &mut Database, b: &mut Database, ops: u64, t: &mut Tape) -> Result<(), Error> {
    let mut ins = a.prepare("INSERT INTO t VALUES(?1, ?2, ?3, ?4)")?;
    let mut up = match a.prepare("UPDATE t SET a = a + ?1, b = ?2 WHERE id = ?3") {
        Ok(st) => st,
        Err(e) => {
            checked_finish(ins, a)?;
            return Err(e);
        }
    };
    let mut del = match a.prepare("DELETE FROM t WHERE id = ?1") {
        Ok(st) => st,
        Err(e) => {
            let _ = checked_finish(ins, a);
            let _ = checked_finish(up, a);
            return Err(e);
        }
    };
    let run = 'try_23: {
        let _ = match a.exec("BEGIN") {
            Ok(v) => v,
            Err(e) => break 'try_23 Err(e),
        };
        let _ = match b.exec("BEGIN") {
            Ok(v) => v,
            Err(e) => break 'try_23 Err(e),
        };
        for i in 0..ops {
            let r1 = t.pick_any();
            let id = (r1 % 6000 + 1) as i64;
            let r2 = t.pick_any();
            let pick = r2 % 10;
            let len = r2 / 16 % (if r2 % 13 == 0 { 900 } else { 60 });
            let word = fd_word(len);
            let text = bytes_to_str(&word).unwrap_or_default();
            let k = (r2 / 1024 % 100) as i64 - 50;
            if pick < 4 {
                match ins.bind(1, &OwnedVal::Int(id)) {
                    Ok(v) => v,
                    Err(e) => break 'try_23 Err(e),
                };
                match ins.bind(2, &OwnedVal::Int(k)) {
                    Ok(v) => v,
                    Err(e) => break 'try_23 Err(e),
                };
                match ins.bind(3, &OwnedVal::Text(word.clone())) {
                    Ok(v) => v,
                    Err(e) => break 'try_23 Err(e),
                };
                match ins.bind(4, &OwnedVal::Real(k as f64 / 4.0)) {
                    Ok(v) => v,
                    Err(e) => break 'try_23 Err(e),
                };
                let one = fd_step(&mut ins, a);
                let two = b.exec(&Str::from(format!(
                    "INSERT INTO t VALUES({id}, {k}, '{text}', {k} / 4.0)"
                )));
                if one.is_ok() != two.is_ok() {
                    t.show("i", i);
                    t.show("id", id);
                    t.show("kind", pick);
                    break 'try_23 Err(Error::Corrupt);
                }
            } else if pick < 8 {
                match up.bind(1, &OwnedVal::Int(k)) {
                    Ok(v) => v,
                    Err(e) => break 'try_23 Err(e),
                };
                match up.bind(2, &OwnedVal::Text(word.clone())) {
                    Ok(v) => v,
                    Err(e) => break 'try_23 Err(e),
                };
                match up.bind(3, &OwnedVal::Int(id)) {
                    Ok(v) => v,
                    Err(e) => break 'try_23 Err(e),
                };
                let _ = match fd_step(&mut up, a) {
                    Ok(v) => v,
                    Err(e) => break 'try_23 Err(e),
                };
                let _ = match b.exec(&Str::from(format!(
                    "UPDATE t SET a = a + {k}, b = '{text}' WHERE id = {id}"
                ))) {
                    Ok(v) => v,
                    Err(e) => break 'try_23 Err(e),
                };
            } else {
                match del.bind(1, &OwnedVal::Int(id)) {
                    Ok(v) => v,
                    Err(e) => break 'try_23 Err(e),
                };
                let _ = match fd_step(&mut del, a) {
                    Ok(v) => v,
                    Err(e) => break 'try_23 Err(e),
                };
                let _ = match b.exec(&Str::from(format!("DELETE FROM t WHERE id = {id}"))) {
                    Ok(v) => v,
                    Err(e) => break 'try_23 Err(e),
                };
            }
            if a.changes() != b.changes()
                || a.total_changes() != b.total_changes()
                || a.last_insert_rowid() != b.last_insert_rowid()
            {
                t.show("i", i);
                t.show("id", id);
                t.show("kind", pick);
                t.show("changes_a", a.changes());
                t.show("changes_b", b.changes());
                t.show("total_a", a.total_changes());
                t.show("total_b", b.total_changes());
                break 'try_23 Err(Error::Corrupt);
            }
            if i % 3000 == 2999 {
                let _ = match a.exec("COMMIT; BEGIN") {
                    Ok(v) => v,
                    Err(e) => break 'try_23 Err(e),
                };
                let _ = match b.exec("COMMIT; BEGIN") {
                    Ok(v) => v,
                    Err(e) => break 'try_23 Err(e),
                };
            }
        }
        let _ = match a.exec("COMMIT") {
            Ok(v) => v,
            Err(e) => break 'try_23 Err(e),
        };
        let _ = match b.exec("COMMIT") {
            Ok(v) => v,
            Err(e) => break 'try_23 Err(e),
        };
        Ok(())
    };
    let f1 = checked_finish(ins, a);
    let f2 = checked_finish(up, a);
    let f3 = checked_finish(del, a);
    if let Err(e) = run {
        return Err(e);
    }
    if let Err(e) = f1 {
        return Err(e);
    }
    if let Err(e) = f2 {
        return Err(e);
    }
    if let Err(e) = f3 {
        return Err(e);
    };
    Ok(())
}

pub fn fd_digest() -> Str {
    Str::lit(
        "SELECT group_concat(id || ':' || quote(a) || ':' || quote(b) || ':' || quote(c), ',') FROM t",
    )
}

pub fn fd_mirror_rollback_run(t: &mut Tape) -> Result<bool, Error> {
    let a = Database::open_writer("/a", "")?;
    let mut a_scope = Scoped::new(a, Database::close);
    let a = &mut *a_scope;
    let b = Database::open_writer("/b", "")?;
    let mut b_scope = Scoped::new(b, Database::close);
    let b = &mut *b_scope;
    fd_seed(a, 3000)?;
    fd_seed(b, 3000)?;
    fd_mirror(a, b, 15000, t)?;
    if !fd_same(a, b, &fd_digest())? {
        t.show("phase", "digest");
        return Ok(false);
    }
    let ca = connection_int(a, "SELECT count(*) FROM t")?;
    let cb = connection_int(b, "SELECT count(*) FROM t")?;
    if ca != cb {
        t.show("phase", "count");
        t.show("a", ca);
        t.show("b", cb);
        return Ok(false);
    }
    if !(fd_ok(a)? && fd_ok(b)?) {
        t.show("phase", "integrity");
        return Ok(false);
    }
    Ok(true)
}

pub fn fd_mirror_rollback_trial(t: &mut Tape) -> bool {
    {
        let _fs = MemRoot::new();

        let res = match 'try_24: {
            Ok(Ok(match fd_mirror_rollback_run(t) {
                Ok(v) => v,
                Err(e) => break 'try_24 Err(e),
            }))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
        fd_trial_ok(t, res)
    }
}

pub fn fd_mirror_wal_run(t: &mut Tape) -> Result<bool, Error> {
    fi_wal_seed("/wa")?;
    fi_wal_seed("/wb")?;
    let a = Database::open_writer("/wa", "/")?;
    let mut a_scope = Scoped::new(a, Database::close);
    let a = &mut *a_scope;
    let b = Database::open_writer("/wb", "/")?;
    let mut b_scope = Scoped::new(b, Database::close);
    let b = &mut *b_scope;
    let _ = a.exec("DROP TABLE t")?;
    let _ = b.exec("DROP TABLE t")?;
    fd_seed(a, 3000)?;
    fd_seed(b, 3000)?;
    fd_mirror(a, b, 15000, t)?;
    if !fd_same(a, b, &fd_digest())? {
        t.show("phase", "digest");
        return Ok(false);
    }
    if !(fd_ok(a)? && fd_ok(b)?) {
        t.show("phase", "integrity");
        return Ok(false);
    }
    let again = Database::open_writer("/wa", "/")?;
    let mut again_scope = Scoped::new(again, Database::close);
    let again = &mut *again_scope;
    if !fd_same(a, again, &fd_digest())? {
        t.show("phase", "reopen");
        return Ok(false);
    }
    Ok(true)
}

pub fn fd_mirror_wal_trial(t: &mut Tape) -> bool {
    {
        let _fs = MemRoot::new();

        let res = match 'try_25: {
            Ok(Ok(match fd_mirror_wal_run(t) {
                Ok(v) => v,
                Err(e) => break 'try_25 Err(e),
            }))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
        fd_trial_ok(t, res)
    }
}

#[test]
fn a_mixed_30k_row_workload_agrees_with_ordinary_dml_in_rollback_and_wal_modes() -> TestResult {
    // 0 shrink replays: each fixed 30k-row DB mirror run takes seconds, so shrinking would exhaust the 30s test timeout before printing the trace.
    property("fd_mirror_rollback", 0x51ed27, 1, |t: &mut Tape| {
        fd_mirror_rollback_trial(t)
    });
    property("fd_mirror_wal", 0xfeed5, 1, |t: &mut Tape| {
        fd_mirror_wal_trial(t)
    });
    Ok(())
}

#[test]
fn multi_row_autoincrement_inserts_read_sqlite_sequence_once_and_match_sqlite() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE ai(id INTEGER PRIMARY KEY AUTOINCREMENT, a INT); CREATE TABLE bi(id INTEGER PRIMARY KEY AUTOINCREMENT, a INT)")?;
        let _ = db.exec("INSERT INTO ai(a) VALUES(1), (2), (3); INSERT INTO bi VALUES(50, 0)")?;
        assert_eq!(
            connection_int(db, "SELECT seq FROM sqlite_sequence WHERE name = 'ai'")?,
            3
        );
        // Explicit ids below, above and between automatic ones.
        let _ = db.exec("INSERT INTO ai VALUES(NULL, 4), (2000, 5), (NULL, 6), (10, 7), (NULL, 8), (-5, 9), (NULL, 10)")?;
        assert!(fd_is(
            &fd_text(
                db,
                "SELECT group_concat(id, ',') FROM (SELECT id FROM ai ORDER BY a)"
            )?,
            b"1,2,3,4,2000,2001,10,2002,-5,2003"
        ));
        assert_eq!(
            connection_int(db, "SELECT seq FROM sqlite_sequence WHERE name = 'ai'")?,
            2003
        );
        assert_eq!(
            connection_int(db, "SELECT seq FROM sqlite_sequence WHERE name = 'bi'")?,
            50
        );
        // A table whose sequence row is gone starts from its largest rowid.
        let _ = db.exec("DELETE FROM sqlite_sequence WHERE name = 'ai'; INSERT INTO ai VALUES(-1, 11), (NULL, 12), (NULL, 13)")?;
        assert_eq!(connection_int(db, "SELECT max(id) FROM ai")?, 2005);
        assert_eq!(
            connection_int(db, "SELECT seq FROM sqlite_sequence WHERE name = 'ai'")?,
            2005
        );
        // A deleted maximum never reuses its id.
        let _ = db.exec("DELETE FROM ai WHERE id > 2000; INSERT INTO ai(a) VALUES(14), (15); INSERT INTO ai(a) SELECT a FROM bi")?;
        assert_eq!(connection_int(db, "SELECT max(id) FROM ai")?, 2008);
        assert_eq!(
            connection_int(db, "SELECT count(*) FROM sqlite_sequence")?,
            2
        );
        // A failed multi-row statement leaves the sequence where it was.
        assert!(matches!(
            db.exec("INSERT INTO ai VALUES(NULL, 16), (2008, 17)"),
            Err(Error::Constraint)
        ));
        assert_eq!(
            connection_int(db, "SELECT seq FROM sqlite_sequence WHERE name = 'ai'")?,
            2008
        );
        let _ = db.exec("INSERT OR IGNORE INTO ai VALUES(NULL, 18), (2009, 19), (NULL, 20)")?;
        assert!(fd_is(
            &fd_text(
                db,
                "SELECT group_concat(id, ',') FROM (SELECT id FROM ai WHERE a >= 16 ORDER BY a)"
            )?,
            b"2009,2010"
        ));
        assert_eq!(
            connection_int(db, "SELECT seq FROM sqlite_sequence WHERE name = 'ai'")?,
            2010
        );
        // An empty table starts at 1 even below a negative sequence, cached or not.
        let _ = db.exec("CREATE TABLE ng(id INTEGER PRIMARY KEY AUTOINCREMENT, a INT); INSERT INTO ng VALUES(7, 0); DELETE FROM ng")?;
        let _ = db.exec("UPDATE sqlite_sequence SET seq = -5 WHERE name = 'ng'; INSERT INTO ng(a) VALUES(1), (2)")?;
        assert!(fd_is(
            &fd_text(db, "SELECT group_concat(id, ',') FROM ng")?,
            b"1,2"
        ));
        assert_eq!(
            connection_int(db, "SELECT seq FROM sqlite_sequence WHERE name = 'ng'")?,
            2
        );
        let _ = db.exec("DELETE FROM ng; UPDATE sqlite_sequence SET seq = -5 WHERE name = 'ng'; INSERT INTO ng(a) VALUES(3) ON CONFLICT DO NOTHING")?;
        assert_eq!(connection_int(db, "SELECT id * 10 + a FROM ng")?, 13);
        assert_eq!(
            connection_int(db, "SELECT seq FROM sqlite_sequence WHERE name = 'ng'")?,
            1
        );
        assert!(fd_ok(db)?);
        Ok(())
    }
}

pub fn fd_scratch_clear(db: &Database) -> bool {
    db.session.insert.row.vals.is_empty()
        && db.session.insert.cells.is_empty()
        && (db.session.insert.record.bytes.capacity() as u64) <= SS_KEEP_BYTES
}

/// Drive the fast plan about one row per leaf until a spill fails: every edit
/// is a private-page spill once the cache is full and every write is EIO.
/// 300-byte rows keep each leaf full enough for an in-place DELETE.
pub fn fd_need(ok: bool) -> Result<(), Error> {
    if !ok {
        return Err(Error::Corrupt);
    };
    Ok(())
}

pub fn fd_spill_fault(db: &mut Database, sql: &str, two: bool) -> Result<(), Error> {
    let _ = db.exec("CREATE TABLE s(id INTEGER PRIMARY KEY, t TEXT)")?;
    let mut ins = db.prepare("INSERT INTO s VALUES(?1, ?2)")?;
    let seeded = 'try_26: {
        let _ = match db.exec("BEGIN") {
            Ok(v) => v,
            Err(e) => break 'try_26 Err(e),
        };
        match ins.bind(2, &OwnedVal::Text(vec![97; 300])) {
            Ok(v) => v,
            Err(e) => break 'try_26 Err(e),
        };
        match fi_rows_text(&mut ins, db, 1, 8000) {
            Ok(v) => v,
            Err(e) => break 'try_26 Err(e),
        };
        let _ = match db.exec("COMMIT") {
            Ok(v) => v,
            Err(e) => break 'try_26 Err(e),
        };
        Ok(())
    };
    checked_finish(ins, db)?;
    if let Err(e) = seeded {
        return Err(e);
    }
    let _ = db.exec("PRAGMA cache_size = 10; BEGIN")?;
    let mut st = db.prepare(sql)?;
    let run = 'try_27: {
        if two {
            match st.bind(1, &OwnedVal::Text(vec![98; 300])) {
                Ok(v) => v,
                Err(e) => break 'try_27 Err(e),
            };
        }
        let slot: u32 = if two { 2 } else { 1 };
        // A real step takes the deferred write lock the fast path requires.
        match st.bind(slot, &OwnedVal::Int(2)) {
            Ok(v) => v,
            Err(e) => break 'try_27 Err(e),
        };
        match fd_need(
            (match fd_step(&mut st, db) {
                Ok(v) => v,
                Err(e) => break 'try_27 Err(e),
            }) == StepResult::Done,
        ) {
            Ok(v) => v,
            Err(e) => break 'try_27 Err(e),
        };
        for k in 0..20i64 {
            match st.bind(slot, &OwnedVal::Int(k * 16 + 1)) {
                Ok(v) => v,
                Err(e) => break 'try_27 Err(e),
            };
            match fd_need(match fd_try(&mut st, db) {
                Ok(v) => v,
                Err(e) => break 'try_27 Err(e),
            }) {
                Ok(v) => v,
                Err(e) => break 'try_27 Err(e),
            };
        }
        match fd_need(db.changes() == 1) {
            Ok(v) => v,
            Err(e) => break 'try_27 Err(e),
        };
        {
            let got = disk::faults(SimFsFaults {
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
        let mut failed: Option<Error> = None;
        let mut k = 20i64;
        while k < 500 && matches!(failed, None) {
            match st.bind(slot, &OwnedVal::Int(k * 16 + 1)) {
                Ok(v) => v,
                Err(e) => break 'try_27 Err(e),
            };
            match fd_try(&mut st, db) {
                Ok(fast) => match fd_need(fast && db.changes() == 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_27 Err(e),
                },
                Err(e) => {
                    failed = Some(e);
                }
            }
            k += 1;
        }
        match fd_need(matches!(failed, Some(Error::Io))) {
            Ok(v) => v,
            Err(e) => break 'try_27 Err(e),
        };
        match fd_need(matches!(db.session.pager.phase, Phase::Poisoned)) {
            Ok(v) => v,
            Err(e) => break 'try_27 Err(e),
        };
        match fd_need(db.changes() == 0 && fd_scratch_clear(db)) {
            Ok(v) => v,
            Err(e) => break 'try_27 Err(e),
        }
        Ok(())
    };
    let _ = checked_finish(st, db);
    if let Err(e) = run {
        return Err(e);
    };
    Ok(())
}

#[test]
fn fast_update_and_delete_keep_the_spill_error_poison_the_pager_and_report_no_changes() -> TestResult
{
    {
        let _layer_0 = provide_disk(TraceDisk::provide());

        {
            let _layer_0 = heme_rt::sys::SimFs::provide();

            let db = Database::open_writer("/db", "/")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            fd_spill_fault(db, "UPDATE s SET t = ?1 WHERE id = ?2", true)?;
        }
    }
    {
        let _layer_0 = provide_disk(TraceDisk::provide());

        {
            let _layer_0 = heme_rt::sys::SimFs::provide();

            let db = Database::open_writer("/db", "/")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            fd_spill_fault(db, "DELETE FROM s WHERE id = ?1", false)?;
            Ok(())
        }
    }
}

#[test]
fn ordinary_update_measures_a_repeated_outsized_binding_before_copying_it_twice() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE u(id INTEGER PRIMARY KEY, a, b); INSERT INTO u VALUES(1, 1, 1); BEGIN; INSERT INTO u VALUES(2, 2, 2)")?;
        let mut st = db.prepare("UPDATE u SET a = ?1, b = ?1 WHERE id = ?2")?;
        let run = 'try_28: {
            assert!(matches!(st.plan.fast, Some(_)));
            let total = db.total_changes();
            assert_eq!(db.changes(), 1);
            match fd_bind2(
                &mut st,
                &OwnedVal::Blob(vec![9; (34 * 1_048_576) as usize]),
                &OwnedVal::Int(1),
            ) {
                Ok(v) => v,
                Err(e) => break 'try_28 Err(e),
            };
            assert!(
                !(match fd_try(&mut st, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_28 Err(e),
                })
            );
            assert!(matches!(fd_step(&mut st, db), Err(Error::ResourceLimit)));
            assert!(db.changes() == 0 && db.total_changes() == total && fd_scratch_clear(db));
            match fd_bind2(&mut st, &OwnedVal::Blob(vec![9; 3]), &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_28 Err(e),
            };
            assert!(
                (match fd_try(&mut st, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_28 Err(e),
                })
            );
            assert_eq!(db.changes(), 1);
            match st.bind(1, &OwnedVal::Null) {
                Ok(v) => v,
                Err(e) => break 'try_28 Err(e),
            }
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        let _ = db.exec("COMMIT")?;
        assert_eq!(
            connection_int(db, "SELECT length(a) + length(b) FROM u WHERE id = 1")?,
            6
        );
        assert!(fd_ok(db)?);
        Ok(())
    }
}

/// A 34 MiB TEXT of one digit then spaces: NUMERIC affinity reads it as that digit.
pub fn fd_padded(digit: u8) -> OwnedVal {
    let mut text = vec![b' '; (34 * 1_048_576) as usize];
    text[0] = digit;
    OwnedVal::Text(text)
}

#[test]
fn fast_update_keeps_ordinary_dml_s_literal_arena_limit_on_matched_and_missing_keys() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, a NUMERIC, b NUMERIC); INSERT INTO t VALUES(1, 8, 9); BEGIN IMMEDIATE")?;
        let mut st = db.prepare("UPDATE t SET a = ?1, b = ?2 WHERE id = ?3")?;
        let run = 'try_29: {
            assert!(matches!(st.plan.fast, Some(_)));
            for &id in [1i64, 999].iter() {
                match fd_bind2(&mut st, &fd_padded(b'3'), &fd_padded(b'4')) {
                    Ok(v) => v,
                    Err(e) => break 'try_29 Err(e),
                };
                match st.bind(3, &OwnedVal::Int(id)) {
                    Ok(v) => v,
                    Err(e) => break 'try_29 Err(e),
                };
                assert!(
                    !(match fd_try(&mut st, db) {
                        Ok(v) => v,
                        Err(e) => break 'try_29 Err(e),
                    })
                );
                assert!(matches!(fd_step(&mut st, db), Err(Error::ResourceLimit)));
                assert!(db.changes() == 0 && fd_scratch_clear(db));
            }
            match fd_bind2(&mut st, &OwnedVal::Null, &OwnedVal::Null) {
                Ok(v) => v,
                Err(e) => break 'try_29 Err(e),
            }
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        let _ = db.exec("COMMIT")?;
        assert_eq!(
            connection_int(db, "SELECT a * 10 + b FROM t WHERE id = 1")?,
            89
        );
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 1);
        assert!(fd_ok(db)?);
        Ok(())
    }
}

/// Create w with n rows and close it: a writer that opens the file admits
/// it and tracks the kind and score class histograms.
pub fn fd_w_seed(path: &str, n: i64) -> Result<(), Error> {
    let db = Database::open_writer(path, "")?;
    let mut db_scope = Scoped::new(db, Database::close);
    let db = &mut *db_scope;
    let _ =
        db.exec("CREATE TABLE w(id INTEGER PRIMARY KEY, kind INT, score INT, val INT, txt TEXT)")?;
    if n == 0 {
        return Ok(());
    }
    let mut st = db.prepare("INSERT INTO w(id, kind, score, val) VALUES(?1, ?2, ?3, ?4)")?;
    let run = 'try_30: {
        let _ = match db.exec("BEGIN") {
            Ok(v) => v,
            Err(e) => break 'try_30 Err(e),
        };
        for k in 1..(n + 1) {
            match st.bind(1, &OwnedVal::Int(k)) {
                Ok(v) => v,
                Err(e) => break 'try_30 Err(e),
            };
            match st.bind(2, &OwnedVal::Int((k - 1) % 100)) {
                Ok(v) => v,
                Err(e) => break 'try_30 Err(e),
            };
            match st.bind(3, &OwnedVal::Int((k * 48271) % 100003 - 50000)) {
                Ok(v) => v,
                Err(e) => break 'try_30 Err(e),
            };
            match st.bind(4, &OwnedVal::Int((k * 1103515245 + 12345) & 0x7fffffff)) {
                Ok(v) => v,
                Err(e) => break 'try_30 Err(e),
            };
            if (match fd_step(&mut st, db) {
                Ok(v) => v,
                Err(e) => break 'try_30 Err(e),
            }) != StepResult::Done
            {
                break 'try_30 Err(Error::Corrupt);
            }
        }
        let _ = match db.exec("COMMIT") {
            Ok(v) => v,
            Err(e) => break 'try_30 Err(e),
        };
        Ok(())
    };
    checked_finish(st, db)?;
    if let Err(e) = run {
        return Err(e);
    };
    Ok(())
}

/// One row of a mirrored workload: prepared on a (fast when provable, else
/// stepped) and the literal script on b. Counts a fast row.
pub fn fd_w_one(
    st: &mut Statement,
    a: &mut Database,
    b: &mut Database,
    sql: &str,
) -> Result<u64, Error> {
    let fast = fd_try(st, a)?;
    if !fast {
        let _ = fd_step(st, a)?;
    }
    let _ = b.exec(sql)?;
    if a.changes() != b.changes()
        || a.total_changes() != b.total_changes()
        || a.last_insert_rowid() != b.last_insert_rowid()
    {
        return Err(Error::Constraint);
    }
    if fast { Ok(1) } else { Ok(0) }
}

/// Every bucket of both tracked histograms (kind, score) of the first
/// tables tables agrees between a and b; the count of ready buckets.
pub fn fd_w_classes(a: &Database, b: &Database, tables: u32) -> Result<u64, Error> {
    let mut ready = 0u64;
    for raw in 0..tables {
        let t = TableId { raw };
        for &col in [1u32, 2].iter() {
            for x in 0..CLASS_BUCKETS {
                let one = class_bound(&a.session.facts, t, ColumnId { raw: col }, x as i64);
                if one != (class_bound(&b.session.facts, t, ColumnId { raw: col }, x as i64)) {
                    return Err(Error::Mismatch);
                }
                if matches!(one, Some(_)) {
                    ready += 1;
                }
            }
        }
    }
    Ok(ready)
}

/// What a mirrored workload observed: fast rows, equal rows, both pass
/// integrity_check, the two file sizes and how many bytes differ (first at).
#[derive(Clone, Copy, Debug)]
pub struct FdPair {
    pub fast: u64,
    pub rows: bool,
    pub ok: bool,
    pub sizes: (u64, u64),
    pub differ: u64,
    pub first: u64,
}

/// Run one workload on fresh databases and require the fast side to match
/// ordinary DML in rows, counters, class histograms and every file byte.
/// mode 0 deletes ids 1..n/2 in order, 1 deletes n/2 scattered ids, 2
/// inserts n rows in scattered order into an empty table, 3 rewrites n/2
/// rows with integers and texts of changing width, 4 rewrites tracked
/// INT columns twice per row, through NULL and back, then retires the kind
/// histogram with one REAL.
pub fn fd_w_pair(mode: u64, n: i64) -> Result<FdPair, Error> {
    let rows: i64 = if mode == 2 { 0 } else { n };
    fd_w_seed("/a", rows)?;
    fd_w_seed("/b", rows)?;
    let a = Database::open_writer("/a", "")?;
    let mut a_scope = Scoped::new(a, Database::close);
    let a = &mut *a_scope;
    let b = Database::open_writer("/b", "")?;
    let mut b_scope = Scoped::new(b, Database::close);
    let b = &mut *b_scope;
    let sql = if mode == 2 {
        "INSERT INTO w(id, kind, score, val) VALUES(?1, ?2, ?3, ?4)"
    } else if mode == 3 {
        "UPDATE w SET val = ?2, txt = ?3 WHERE id = ?1"
    } else if mode == 4 {
        "UPDATE w SET kind = ?2, score = score + ?3 WHERE id = ?1"
    } else {
        "DELETE FROM w WHERE id = ?1"
    };
    let mut st = a.prepare(sql)?;
    let widths = [0i64, 1, 128, 70000, 1, 0, -1, -129, 2147483648];
    let mut fast = 0u64;
    let ops: i64 = if mode == 2 { n } else { n / 2 };
    let run = 'try_31: {
        let _ = match a.exec("BEGIN") {
            Ok(v) => v,
            Err(e) => break 'try_31 Err(e),
        };
        let _ = match b.exec("BEGIN") {
            Ok(v) => v,
            Err(e) => break 'try_31 Err(e),
        };
        for i in 0..ops {
            let id = if mode == 0 {
                i + 1
            } else if mode == 4 {
                (i * 7919) % (n / 4) + 1
            } else {
                (i * 7919) % n + 1
            };
            match st.bind(1, &OwnedVal::Int(id)) {
                Ok(v) => v,
                Err(e) => break 'try_31 Err(e),
            };
            if mode == 2 {
                let kind = (id - 1) % 100;
                let score = (id * 48271) % 100003 - 50000;
                let val = (id * 1103515245 + 12345) & 0x7fffffff;
                match st.bind(2, &OwnedVal::Int(kind)) {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                match st.bind(3, &OwnedVal::Int(score)) {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                match st.bind(4, &OwnedVal::Int(val)) {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                fast += match fd_w_one(
                    &mut st,
                    a,
                    b,
                    &Str::from(format!(
                        "INSERT INTO w(id, kind, score, val) VALUES({id}, {kind}, {score}, {val})"
                    )),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
            } else if mode == 3 {
                let v = widths[(i % 9) as u64 as usize] * (if i % 2 == 0 { 1 } else { 3 });
                let word = fd_word((i % 7 * 11) as u64);
                let text = bytes_to_str(&word).unwrap_or_default();
                match st.bind(2, &OwnedVal::Int(v)) {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                match st.bind(3, &OwnedVal::Text(word.clone())) {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                fast += match fd_w_one(
                    &mut st,
                    a,
                    b,
                    &Str::from(format!(
                        "UPDATE w SET val = {v}, txt = '{text}' WHERE id = {id}"
                    )),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
            } else if mode == 4 {
                // Every row is rewritten twice (ids repeat after n/4), so a
                // NULL kind (i % 11 == 3) later returns to an integer.
                let k = i % 3 - 1;
                match st.bind(3, &OwnedVal::Int(k)) {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                let kind = if i == ops - 1 {
                    Str::lit("1.5")
                } else if i % 11 == 3 {
                    Str::lit("NULL")
                } else if i % 5 == 0 {
                    Str::lit("70000")
                } else {
                    Str::from(format!("{}", i % 13))
                };
                if i == ops - 1 {
                    // Before the REAL retires kind, both histograms are whole.
                    if (match fd_w_classes(a, b, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_31 Err(e),
                    }) != 2 * CLASS_BUCKETS
                    {
                        break 'try_31 Err(Error::NotFound);
                    }
                    match st.bind(2, &OwnedVal::Real(1.5)) {
                        Ok(v) => v,
                        Err(e) => break 'try_31 Err(e),
                    };
                } else if i % 11 == 3 {
                    match st.bind(2, &OwnedVal::Null) {
                        Ok(v) => v,
                        Err(e) => break 'try_31 Err(e),
                    };
                } else {
                    match st.bind(2, &OwnedVal::Int(if i % 5 == 0 { 70000 } else { i % 13 })) {
                        Ok(v) => v,
                        Err(e) => break 'try_31 Err(e),
                    };
                }
                fast += match fd_w_one(
                    &mut st,
                    a,
                    b,
                    &Str::from(format!(
                        "UPDATE w SET kind = {kind}, score = score + {k} WHERE id = {id}"
                    )),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
            } else {
                fast += match fd_w_one(
                    &mut st,
                    a,
                    b,
                    &Str::from(format!("DELETE FROM w WHERE id = {id}")),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
            }
        }
        // The histograms ordinary DML keeps are the ones the fast rows kept:
        // both whole, except kind after mode 4's REAL.
        let whole = if mode == 4 {
            CLASS_BUCKETS
        } else {
            2 * CLASS_BUCKETS
        };
        if (match fd_w_classes(a, b, 1) {
            Ok(v) => v,
            Err(e) => break 'try_31 Err(e),
        }) != whole
        {
            break 'try_31 Err(Error::NotFound);
        }
        let _ = match a.exec("COMMIT") {
            Ok(v) => v,
            Err(e) => break 'try_31 Err(e),
        };
        let _ = match b.exec("COMMIT") {
            Ok(v) => v,
            Err(e) => break 'try_31 Err(e),
        };
        Ok(())
    };
    checked_finish(st, a)?;
    if let Err(e) = run {
        return Err(e);
    }
    let rows = fd_same(
        a,
        b,
        "SELECT group_concat(id || ':' || quote(kind) || ':' || quote(score) || ':' || quote(val) || ':' || quote(txt), ',') FROM w",
    )?;
    let ok = fd_ok(a)? && fd_ok(b)?;
    let x = fs::read("/a").map_err(|_| Error::Corrupt)?;
    let y = fs::read("/b").map_err(|_| Error::Corrupt)?;
    let mut differ = 0u64;
    let mut first = 0u64;
    for i in 0..(x.len() as u64).min(y.len() as u64) {
        if x[i as usize] != y[i as usize] {
            if differ == 0 {
                first = i;
            }
            differ += 1;
        }
    }
    Ok(FdPair {
        fast,
        rows,
        ok,
        sizes: (x.len() as u64, y.len() as u64),
        differ,
        first,
    })
}

pub fn fd_w_check(mode: u64, n: i64, fast: u64) -> Result<(), Error> {
    let r = fd_w_pair(mode, n)?;
    assert_eq!(r.fast, fast);
    assert!(r.rows && r.ok);
    assert_eq!(r.sizes.0, r.sizes.1);
    assert_eq!(r.differ, 0);
    Ok(())
}

#[test]
fn fast_delete_in_order_rebalances_byte_for_byte_like_ordinary_dml() -> TestResult {
    {
        let _fs = MemRoot::new();

        fd_w_check(0, 6000, 3000)?;
        Ok(())
    }
}

#[test]
fn fast_delete_scattered_rebalances_byte_for_byte_like_ordinary_dml() -> TestResult {
    {
        let _fs = MemRoot::new();

        fd_w_check(1, 6000, 3000)?;
        Ok(())
    }
}

#[test]
fn fast_insert_in_scattered_order_splits_leaves_byte_for_byte_like_ordinary_dml() -> TestResult {
    {
        let _fs = MemRoot::new();

        fd_w_check(2, 4000, 4000)?;
        Ok(())
    }
}

#[test]
fn fast_update_of_changing_widths_matches_ordinary_dml_byte_for_byte() -> TestResult {
    {
        let _fs = MemRoot::new();

        fd_w_check(3, 6000, 3000)?;
        Ok(())
    }
}

#[test]
fn fast_update_of_tracked_columns_keeps_class_histograms_and_bytes_like_ordinary_dml() -> TestResult
{
    {
        let _fs = MemRoot::new();

        fd_w_check(4, 6000, 3000)?;
        Ok(())
    }
}

/// One row of the public-step reference model; kind may be NULL.
#[derive(Clone, Copy, Debug)]
pub struct FdRow {
    pub live: bool,
    pub kind: Option<i64>,
    pub score: i64,
    pub tag: i64,
    pub len: u64,
}

/// The highest rowid the public-step workload touches; ids up to 1600 are seeded.
pub const FD_P_IDS: u64 = 2400;

/// The seeded row id: fd_w_seed's kind and score, a tag and a short text.
pub fn fd_p_seeded(id: i64) -> FdRow {
    FdRow {
        live: true,
        kind: Some((id - 1) % 100),
        score: (id * 48271) % 100003 - 50000,
        tag: id % 97,
        len: (id % 30) as u64,
    }
}

/// Create w (indexed on tag, so integrity_check walks real entries) and d
/// (no index, so DELETE is fast too), seed both and close: a writer that
/// opens the file admits it and tracks the kind and score histograms.
pub fn fd_p_seed(path: &str) -> Result<(), Error> {
    let db = Database::open_writer(path, "")?;
    let mut db_scope = Scoped::new(db, Database::close);
    let db = &mut *db_scope;
    let _ = db.exec("CREATE TABLE w(id INTEGER PRIMARY KEY, kind INT, score INT, tag INT, txt TEXT); CREATE INDEX wt ON w(tag)")?;
    let _ = db.exec(
        "CREATE TABLE d(id INTEGER PRIMARY KEY, kind INT, score INT, tag INT, txt TEXT); BEGIN",
    )?;
    for id in 1..1601i64 {
        let r = fd_p_seeded(id);
        let kind = r.kind.unwrap_or(0);
        let word = fd_word(r.len);
        let text = bytes_to_str(&word).unwrap_or_default();
        for &table in ["w", "d"].iter() {
            let _ = db.exec(&Str::from(format!(
                "INSERT INTO {table} VALUES({id}, {kind}, {}, {}, '{text}')",
                r.score, r.tag
            )))?;
        }
    }
    let _ = db.exec("COMMIT")?;
    Ok(())
}

pub fn fd_has(v: &OwnedVal, want: Option<i64>) -> bool {
    match v {
        OwnedVal::Int(n) => want == Some(*n),
        OwnedVal::Null => matches!(want, None),
        _ => false,
    }
}

/// Mixed rows on table: prepared, bound, stepped and reset on a (fast where
/// the plan proves it), the same rows as literal SQL on b (ordinary DML).
/// Inserts split leaves, text rewrites keep, shrink or grow cells past the
/// leaf, deletes underflow it; model follows every row.
pub fn fd_p_run(
    a: &mut Database,
    b: &mut Database,
    table: &str,
    ops: u64,
    t: &mut Tape,
    model: &mut Vec<FdRow>,
) -> Result<(), Error> {
    let mut ins = a.prepare(&Str::from(format!(
        "INSERT INTO {table} VALUES(?1, ?2, ?3, ?4, ?5)"
    )))?;
    let mut up = match a.prepare(&Str::from(format!(
        "UPDATE {table} SET kind = ?2, score = score + ?3, txt = ?4 WHERE id = ?1"
    ))) {
        Ok(st) => st,
        Err(e) => {
            checked_finish(ins, a)?;
            return Err(e);
        }
    };
    let mut del = match a.prepare(&Str::from(format!("DELETE FROM {table} WHERE id = ?1"))) {
        Ok(st) => st,
        Err(e) => {
            let _ = checked_finish(ins, a);
            let _ = checked_finish(up, a);
            return Err(e);
        }
    };
    let run = 'try_32: {
        let _ = match a.exec("BEGIN") {
            Ok(v) => v,
            Err(e) => break 'try_32 Err(e),
        };
        let _ = match b.exec("BEGIN") {
            Ok(v) => v,
            Err(e) => break 'try_32 Err(e),
        };
        for i in 0..ops {
            let r1 = t.pick_any();
            let id = (r1 % FD_P_IDS + 1) as i64;
            let r2 = t.pick_any();
            let pick = r2 % 10;
            let len = r2 / 16 % (if r2 % 13 == 0 { 900 } else { 60 });
            let word = fd_word(len);
            let text = bytes_to_str(&word).unwrap_or_default();
            let k = (r2 / 1024 % 100) as i64 - 50;
            let kind = (k + 50) % 13;
            let row = model[id as u64 as usize];
            // An INSERT of a present id would abort its statement, which
            // retires every histogram: it updates instead.
            if pick < 3 && !row.live {
                match ins.bind(1, &OwnedVal::Int(id)) {
                    Ok(v) => v,
                    Err(e) => break 'try_32 Err(e),
                };
                match ins.bind(2, &OwnedVal::Int(kind)) {
                    Ok(v) => v,
                    Err(e) => break 'try_32 Err(e),
                };
                match ins.bind(3, &OwnedVal::Int(k)) {
                    Ok(v) => v,
                    Err(e) => break 'try_32 Err(e),
                };
                match ins.bind(4, &OwnedVal::Int(k + 50)) {
                    Ok(v) => v,
                    Err(e) => break 'try_32 Err(e),
                };
                match ins.bind(5, &OwnedVal::Text(word.clone())) {
                    Ok(v) => v,
                    Err(e) => break 'try_32 Err(e),
                };
                let _ = match fd_step(&mut ins, a) {
                    Ok(v) => v,
                    Err(e) => break 'try_32 Err(e),
                };
                let _ = match b.exec(&Str::from(format!(
                    "INSERT INTO {table} VALUES({id}, {kind}, {k}, {}, '{text}')",
                    k + 50
                ))) {
                    Ok(v) => v,
                    Err(e) => break 'try_32 Err(e),
                };
                model[id as u64 as usize] = FdRow {
                    live: true,
                    kind: Some(kind),
                    score: k,
                    tag: k + 50,
                    len,
                };
            } else if pick < 7 {
                // A NULL kind leaves the histogram and later returns to an integer.
                let null = i % 11 == 3;
                if null {
                    match up.bind(2, &OwnedVal::Null) {
                        Ok(v) => v,
                        Err(e) => break 'try_32 Err(e),
                    };
                } else {
                    match up.bind(2, &OwnedVal::Int(kind)) {
                        Ok(v) => v,
                        Err(e) => break 'try_32 Err(e),
                    };
                }
                match up.bind(1, &OwnedVal::Int(id)) {
                    Ok(v) => v,
                    Err(e) => break 'try_32 Err(e),
                };
                match up.bind(3, &OwnedVal::Int(k)) {
                    Ok(v) => v,
                    Err(e) => break 'try_32 Err(e),
                };
                match up.bind(4, &OwnedVal::Text(word.clone())) {
                    Ok(v) => v,
                    Err(e) => break 'try_32 Err(e),
                };
                let _ = match fd_step(&mut up, a) {
                    Ok(v) => v,
                    Err(e) => break 'try_32 Err(e),
                };
                let set = if null {
                    Str::lit("NULL")
                } else {
                    Str::from(format!("{kind}"))
                };
                let _ = match b.exec(&Str::from(format!("UPDATE {table} SET kind = {set}, score = score + {k}, txt = '{text}' WHERE id = {id}"))) { Ok(v) => v, Err(e) => break 'try_32 Err(e) };
                if row.live {
                    model[id as u64 as usize] = FdRow {
                        live: true,
                        kind: if null { None } else { Some(kind) },
                        score: row.score + k,
                        tag: row.tag,
                        len,
                    };
                }
            } else {
                match del.bind(1, &OwnedVal::Int(id)) {
                    Ok(v) => v,
                    Err(e) => break 'try_32 Err(e),
                };
                let _ = match fd_step(&mut del, a) {
                    Ok(v) => v,
                    Err(e) => break 'try_32 Err(e),
                };
                let _ = match b.exec(&Str::from(format!("DELETE FROM {table} WHERE id = {id}"))) {
                    Ok(v) => v,
                    Err(e) => break 'try_32 Err(e),
                };
                model[id as u64 as usize] = FdRow {
                    live: false,
                    kind: None,
                    score: 0,
                    tag: 0,
                    len: 0,
                };
            }
            let wrote = pick < 3 || row.live;
            if a.changes() != (if wrote { 1 } else { 0 })
                || a.changes() != b.changes()
                || a.total_changes() != b.total_changes()
                || a.last_insert_rowid() != b.last_insert_rowid()
            {
                t.show("table", table);
                t.show("i", i);
                t.show("id", id);
                t.show("pick", pick);
                t.show("changes_a", a.changes());
                t.show("changes_b", b.changes());
                t.show("total_a", a.total_changes());
                t.show("total_b", b.total_changes());
                t.show("last_a", a.last_insert_rowid());
                t.show("last_b", b.last_insert_rowid());
                break 'try_32 Err(Error::Corrupt);
            }
            if i % 2000 == 1999 {
                let _ = match a.exec("COMMIT; BEGIN") {
                    Ok(v) => v,
                    Err(e) => break 'try_32 Err(e),
                };
                let _ = match b.exec("COMMIT; BEGIN") {
                    Ok(v) => v,
                    Err(e) => break 'try_32 Err(e),
                };
            }
        }
        let _ = match a.exec("COMMIT") {
            Ok(v) => v,
            Err(e) => break 'try_32 Err(e),
        };
        let _ = match b.exec("COMMIT") {
            Ok(v) => v,
            Err(e) => break 'try_32 Err(e),
        };
        Ok(())
    };
    let f1 = checked_finish(ins, a);
    let f2 = checked_finish(up, a);
    let f3 = checked_finish(del, a);
    if let Err(e) = run {
        return Err(e);
    }
    if let Err(e) = f1 {
        return Err(e);
    }
    if let Err(e) = f2 {
        return Err(e);
    }
    if let Err(e) = f3 {
        return Err(e);
    };
    Ok(())
}

/// Every row of table equals the live rows of model in rowid order, and the
/// count and score total, and a tag range (an index scan on w), agree.
pub fn fd_p_rows(db: &mut Database, table: &str, model: &[FdRow]) -> Result<bool, Error> {
    let result = db.query(&Str::from(format!(
        "SELECT id, kind, score, tag, length(txt) FROM {table} ORDER BY id"
    )))?;
    let mut r = 0u64;
    let mut total = 0i64;
    let mut ranged = 0i64;
    for id in 0..model.len() as u64 {
        let row = model[id as usize];
        if !row.live {
            continue;
        }
        if r >= result.rows.len() as u64 {
            return Ok(false);
        }
        if !fd_has(&result.rows[r as usize].vals[0], Some(id as i64))
            || !fd_has(&result.rows[r as usize].vals[1], row.kind)
            || !fd_has(&result.rows[r as usize].vals[2], Some(row.score))
            || !fd_has(&result.rows[r as usize].vals[3], Some(row.tag))
            || !fd_has(&result.rows[r as usize].vals[4], Some(row.len as i64))
        {
            return Ok(false);
        }
        total += row.score;
        if row.tag >= 10 && row.tag <= 40 {
            ranged += 1;
        }
        r += 1;
    }
    if r != result.rows.len() as u64
        || connection_int(db, &Str::from(format!("SELECT count(*) FROM {table}")))? != r as i64
    {
        return Ok(false);
    }
    Ok(
        connection_int(db, &Str::from(format!("SELECT sum(score) FROM {table}")))? == total
            && connection_int(
                db,
                &Str::from(format!(
                    "SELECT count(*) FROM {table} WHERE tag BETWEEN 10 AND 40"
                )),
            )? == ranged,
    )
}

pub fn fd_p_run_both(t: &mut Tape) -> Result<bool, Error> {
    fd_p_seed("/a")?;
    fd_p_seed("/b")?;
    let a = Database::open_writer("/a", "")?;
    let mut a_scope = Scoped::new(a, Database::close);
    let a = &mut *a_scope;
    let b = Database::open_writer("/b", "")?;
    let mut b_scope = Scoped::new(b, Database::close);
    let b = &mut *b_scope;
    // w takes fast UPDATE only (its index sends INSERT and DELETE to
    // ordinary DML); d takes every fast plan.
    if fd_kind(a, "INSERT INTO w VALUES(?1, ?2, ?3, ?4, ?5)")? != 0
        || fd_kind(a, "DELETE FROM w WHERE id = ?1")? != 0
    {
        t.show("phase", "w-kind");
        return Ok(false);
    }
    if fd_kind(
        a,
        "UPDATE w SET kind = ?2, score = score + ?3, txt = ?4 WHERE id = ?1",
    )? != 2
    {
        t.show("phase", "w-update-kind");
        return Ok(false);
    }
    if fd_kind(a, "INSERT INTO d VALUES(?1, ?2, ?3, ?4, ?5)")? != 1
        || fd_kind(a, "DELETE FROM d WHERE id = ?1")? != 3
    {
        t.show("phase", "d-kind");
        return Ok(false);
    }
    let gone = FdRow {
        live: false,
        kind: None,
        score: 0,
        tag: 0,
        len: 0,
    };
    let mut w: Vec<FdRow> = Vec::new();
    for id in 0..(FD_P_IDS + 1) {
        w.push(if id >= 1 && id <= 1600 {
            fd_p_seeded(id as i64)
        } else {
            gone
        });
    }
    let mut d = w.clone();
    fd_p_run(a, b, "w", 6000, t, &mut w)?;
    // Keep d's original independent 0xfeed5 stream in the same open a/b session (continuing t shifts d onto 0x51ed27's tail).
    let mut td = Tape::fresh(0xfeed5);
    let run_d = fd_p_run(a, b, "d", 6000, &mut td, &mut d);
    if let Err(e) = run_d {
        return Err(e);
    }
    // Admission on the first write tracks kind and score of both tables.
    if fd_w_classes(a, b, 2)? != 4 * CLASS_BUCKETS {
        t.show("phase", "classes");
        return Ok(false);
    }
    if !(fd_p_rows(a, "w", &w)? && fd_p_rows(b, "w", &w)?) {
        t.show("phase", "rows-w");
        return Ok(false);
    }
    if !(fd_p_rows(a, "d", &d)? && fd_p_rows(b, "d", &d)?) {
        t.show("phase", "rows-d");
        return Ok(false);
    }
    if !(fd_ok(a)? && fd_ok(b)?) {
        t.show("phase", "integrity");
        return Ok(false);
    }
    let x = fs::read("/a").map_err(|_| Error::Corrupt)?;
    let y = fs::read("/b").map_err(|_| Error::Corrupt)?;
    if !matches!(cmp_bytes(&x, &y), Ordering::Equal) {
        t.show("phase", "bytes");
        return Ok(false);
    }
    Ok(true)
}

pub fn fd_p_run_trial(t: &mut Tape) -> bool {
    {
        let _fs = MemRoot::new();

        let res = match 'try_33: {
            Ok(Ok(match fd_p_run_both(t) {
                Ok(v) => v,
                Err(e) => break 'try_33 Err(e),
            }))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
        fd_trial_ok(t, res)
    }
}

#[test]
fn public_step_mixed_dml_on_indexed_and_plain_tables_matches_ordinary_dml_and_a_model() -> TestResult
{
    // 0 shrink replays: each fixed 12k-op + 6.4k-seed run takes seconds, so shrinking would exhaust the 30s test timeout before printing the trace.
    property("fd_p_run", 0x51ed27, 1, |t: &mut Tape| fd_p_run_trial(t));
    Ok(())
}

/// One table leaf at page 2 (512-byte pages): rowids 1, 2, 3, where rowid 2's
/// payload claims 100 bytes past the end of the page. Its key still reads.
pub fn fd_bad_leaf() -> Result<Vec<u8>, Error> {
    let mut image = tt_image(512, 0, &[PAGE_LEAF_TABLE], 0)?;
    let at = 512u64;
    let cells: Vec<(u64, &[u8])> = vec![
        (497, &[3, 3, 2, 1, 5]),
        (502, &[3, 1, 2, 1, 5]),
        (507, &[100, 2, 2, 1, 5]),
    ];
    for &(off, bytes) in cells.iter() {
        for k in 0..bytes.len() as u64 {
            image[(at + off + k) as usize] = bytes[k as usize];
        }
    }
    let head: &[u8] = &[
        PAGE_LEAF_TABLE,
        0,
        0,
        0,
        3,
        1,
        241,
        0,
        1,
        246,
        1,
        251,
        1,
        241,
    ];
    for k in 0..head.len() as u64 {
        image[(at + k) as usize] = head[k as usize];
    }
    Ok(image)
}

#[test]
fn seek_on_an_unproven_snapshot_checks_every_probed_cell_a_bad_payload_extent_is_corrupt()
-> TestResult {
    let tmp = TempDir::with_prefix("fd-probe")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let image = fd_bad_leaf()?;
    let p = tt_open(dir, "db", &image, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    // The search for rowid 3 probes slot 1 (rowid 2) before landing on
    // slot 2; a key-only probe would skip the bad cell and find rowid 3.
    let run = tt_seek(p, &tt_table(2), Direction::Asc, 3, BoundKind::Lower);
    let corrupt = match run {
        Ok(_) => false,
        Err(e) => e == Error::Corrupt,
    };
    assert!(corrupt);
    Ok(())
}

/// Drive fast rows that each split a full leaf until a write fails: 300-byte
/// rows at even ids fill every leaf, and rows 100 ids apart never share a
/// balance sibling, so each fast row splits. insert adds an odd id; otherwise a row's text grows to 600
/// bytes. The failing row must poison the pager mid-balance, report no
/// changes and leave the scratch clear.
pub fn fd_split_fault(db: &mut Database, insert: bool) -> Result<(), Error> {
    let _ = db.exec("CREATE TABLE s(id INTEGER PRIMARY KEY, t TEXT)")?;
    let mut ins = db.prepare("INSERT INTO s VALUES(?1, ?2)")?;
    let seeded = 'try_34: {
        let _ = match db.exec("BEGIN") {
            Ok(v) => v,
            Err(e) => break 'try_34 Err(e),
        };
        match ins.bind(2, &OwnedVal::Text(vec![97; 300])) {
            Ok(v) => v,
            Err(e) => break 'try_34 Err(e),
        };
        for k in 1..4001i64 {
            match ins.bind(1, &OwnedVal::Int(2 * k)) {
                Ok(v) => v,
                Err(e) => break 'try_34 Err(e),
            };
            match fd_need(
                (match fd_step(&mut ins, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_34 Err(e),
                }) == StepResult::Done,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_34 Err(e),
            };
        }
        let _ = match db.exec("COMMIT") {
            Ok(v) => v,
            Err(e) => break 'try_34 Err(e),
        };
        Ok(())
    };
    checked_finish(ins, db)?;
    if let Err(e) = seeded {
        return Err(e);
    }
    let _ = db.exec("PRAGMA cache_size = 10; BEGIN")?;
    let sql = if insert {
        "INSERT INTO s VALUES(?1, ?2)"
    } else {
        "UPDATE s SET t = ?2 WHERE id = ?1"
    };
    let width: u64 = if insert { 300 } else { 600 };
    let mut st = db.prepare(sql)?;
    let run = 'try_35: {
        match st.bind(2, &OwnedVal::Text(vec![98; width as usize])) {
            Ok(v) => v,
            Err(e) => break 'try_35 Err(e),
        };
        let lift: i64 = if insert { 1 } else { 2 };
        // A real step takes the deferred write lock the fast path requires.
        match st.bind(1, &OwnedVal::Int(lift)) {
            Ok(v) => v,
            Err(e) => break 'try_35 Err(e),
        };
        match fd_need(
            (match fd_step(&mut st, db) {
                Ok(v) => v,
                Err(e) => break 'try_35 Err(e),
            }) == StepResult::Done,
        ) {
            Ok(v) => v,
            Err(e) => break 'try_35 Err(e),
        };
        let before = match fd_pragma(db, "PRAGMA page_count") {
            Ok(v) => v,
            Err(e) => break 'try_35 Err(e),
        };
        for k in 1..21i64 {
            match st.bind(1, &OwnedVal::Int(100 * k + lift)) {
                Ok(v) => v,
                Err(e) => break 'try_35 Err(e),
            };
            match fd_need(
                (match fd_try(&mut st, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_35 Err(e),
                }) && db.changes() == 1,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_35 Err(e),
            };
        }
        // Every fast row split its leaf: each took a new page.
        match fd_need(
            (match fd_pragma(db, "PRAGMA page_count") {
                Ok(v) => v,
                Err(e) => break 'try_35 Err(e),
            }) >= before + 20,
        ) {
            Ok(v) => v,
            Err(e) => break 'try_35 Err(e),
        };
        {
            let got = disk::faults(SimFsFaults {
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
        let mut failed: Option<Error> = None;
        let mut k = 21i64;
        while k < 79 && matches!(failed, None) {
            match st.bind(1, &OwnedVal::Int(100 * k + lift)) {
                Ok(v) => v,
                Err(e) => break 'try_35 Err(e),
            };
            match fd_try(&mut st, db) {
                Ok(fast) => match fd_need(fast && db.changes() == 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_35 Err(e),
                },
                Err(e) => {
                    failed = Some(e);
                }
            }
            k += 1;
        }
        match fd_need(matches!(failed, Some(Error::Io))) {
            Ok(v) => v,
            Err(e) => break 'try_35 Err(e),
        };
        match fd_need(matches!(db.session.pager.phase, Phase::Poisoned)) {
            Ok(v) => v,
            Err(e) => break 'try_35 Err(e),
        };
        match fd_need(db.changes() == 0 && fd_scratch_clear(db)) {
            Ok(v) => v,
            Err(e) => break 'try_35 Err(e),
        }
        Ok(())
    };
    let _ = checked_finish(st, db);
    if let Err(e) = run {
        return Err(e);
    };
    Ok(())
}

#[test]
fn a_write_fault_inside_a_fast_split_poisons_the_pager_and_reports_no_changes() -> TestResult {
    {
        let _layer_0 = provide_disk(TraceDisk::provide());

        {
            let _layer_0 = heme_rt::sys::SimFs::provide();

            let db = Database::open_writer("/db", "/")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            fd_split_fault(db, true)?;
        }
    }
    {
        let _layer_0 = provide_disk(TraceDisk::provide());

        {
            let _layer_0 = heme_rt::sys::SimFs::provide();

            let db = Database::open_writer("/db", "/")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            fd_split_fault(db, false)?;
            Ok(())
        }
    }
}

#[test]
fn fast_update_scans_plan_only_local_filters_the_set_cannot_reach() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE p(id INTEGER PRIMARY KEY, a INT, b TEXT, c REAL); CREATE TABLE ix(id INTEGER PRIMARY KEY, a INT, b INT); CREATE INDEX ixb ON ix(b)")?;
        for &sql in [
            "UPDATE p SET a = a + 7",
            "UPDATE p SET c = ?1 WHERE a > 5",
            "UPDATE p SET a = a * 2 WHERE id BETWEEN 3 AND 9 AND c IS NOT NULL",
            "UPDATE OR ABORT p SET c = NULL WHERE a IS NULL",
            "UPDATE p SET a = ?1 WHERE rowid >= ?2 AND rowid < ?3",
            "UPDATE ix SET a = a + 1",
        ]
        .iter()
        {
            assert_eq!(fd_kind(db, sql)?, 4);
        }
        for &sql in [
            "UPDATE OR IGNORE p SET a = 1",
            "UPDATE p SET a = a + 1 WHERE a > 5",
            "UPDATE p SET c = 1 WHERE id > 2 AND a IS NULL AND c > 0",
            "UPDATE ix SET b = b + 1",
            "UPDATE p SET id = id + 1",
            "UPDATE p SET a = 1 RETURNING a",
            "UPDATE p SET a = 1 WHERE b = 'x'",
            "UPDATE p SET c = 1 WHERE a IN (1, 2)",
            "UPDATE p SET c = 1 WHERE a = ?1",
            "UPDATE OR REPLACE p SET a = 1",
        ]
        .iter()
        {
            assert_eq!(fd_kind(db, sql)?, 0);
        }
        Ok(())
    }
}

/// Run sql (?1 bound to arg[0] when given) on db through its fast scan plan,
/// else through ordinary DML; true when the scan wrote.
pub fn fd_s_try(db: &mut Database, sql: &str, arg: &[OwnedVal]) -> Result<bool, Error> {
    let mut st = db.prepare(sql)?;
    let ran = 'try_36: {
        if !matches!(st.plan.fast, Some(FastDml::UpdateScan(_))) {
            break 'try_36 Err(Error::Unsupported);
        }
        if !arg.is_empty() {
            match st.bind(1, &arg[0].clone()) {
                Ok(v) => v,
                Err(e) => break 'try_36 Err(e),
            };
        }
        let fast = match fd_try(&mut st, db) {
            Ok(v) => v,
            Err(e) => break 'try_36 Err(e),
        };
        if !fast {
            let _ = match fd_step(&mut st, db) {
                Ok(v) => v,
                Err(e) => break 'try_36 Err(e),
            };
        }
        Ok(fast)
    };
    checked_finish(st, db)?;
    match ran {
        Ok(fast) => Ok(fast),
        Err(e) => Err(e),
    }
}

/// Execute lit on db through ordinary run_sql_dml, bypassing try_bound_update_scan,
/// so parity tests always compare the fast scan against the generic DML executor.
pub fn fd_s_ordinary(db: &mut Database, lit: &str) -> Result<(), Error> {
    let boundary = begin_statement(&mut db.session)?;
    let Some(cat) = &db.session.catalog else {
        return Err(Error::Corrupt);
    };
    let prog = compile_session(lit, cat, &[], &db.session.rules.cache.views)?;
    bind_slots(&prog, lit, &[], &mut db.session.exec)?;
    let mut out = Output {
        destination: Destination::Discard,
        buf: Bytes::new(),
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
    let done = run_sql_dml(
        &mut db.session.pager,
        cat,
        &prog,
        lit,
        &mut db.session.exec,
        &mut db.session.facts,
        &mut db.session.rules,
        &mut db.session.work,
        &mut db.session.tree,
        false,
        &mut out,
    )?;
    accept_statement(&mut db.session, boundary)?;
    db.session.pager.sql.changes = done.changes;
    db.session.pager.sql.total_changes = done.total_changes;
    db.session.pager.sql.last_insert_rowid = done.last_insert_rowid;
    Ok(())
}

/// sql on a through its fast scan plan and lit (sql with ?1 spelled out) on
/// b through ordinary DML: true when the scan ran and both count alike.
pub fn fd_s_pair(
    a: &mut Database,
    b: &mut Database,
    sql: &str,
    arg: &[OwnedVal],
    lit: &str,
) -> Result<bool, Error> {
    let fast = fd_s_try(a, sql, arg)?;
    fd_s_ordinary(b, lit)?;
    Ok(fast
        && a.changes() == b.changes()
        && a.total_changes() == b.total_changes()
        && a.last_insert_rowid() == b.last_insert_rowid())
}

#[test]
fn fast_update_scans_grow_shrink_split_and_rebalance_leaves_like_ordinary_dml() -> TestResult {
    {
        let _fs = MemRoot::new();

        fd_w_seed("/a", 6000)?;
        fd_w_seed("/b", 6000)?;
        let a = Database::open_writer("/a", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/b", "")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        let _ = a.exec("BEGIN")?;
        let _ = b.exec("BEGIN")?;
        // Equal size, then 4 -> 0, 0 -> 7, 7 -> 127, 127 -> 134, 134 -> 120,
        // 7 -> 0, 120 -> 0 and 32767 -> 32774 bytes of val; tracked kind and
        // score through integers and NULL; a no-op and an empty range.
        for &sql in [
            "UPDATE w SET val = val + 7",
            "UPDATE w SET val = val * 0 WHERE id > 1000",
            "UPDATE w SET val = val + 7 WHERE id > 1000",
            "UPDATE w SET val = val + 120 WHERE id > 2000",
            "UPDATE w SET val = val + 7 WHERE id > 2000 AND kind < 50",
            "UPDATE w SET val = val - 14 WHERE id > 2000 AND kind < 50",
            "UPDATE w SET val = val - 7 WHERE id BETWEEN 1001 AND 1500",
            "UPDATE w SET val = val - 120 WHERE id > 2000 AND kind < 50 AND score > 0",
            "UPDATE w SET val = 32767 WHERE id > 5000",
            "UPDATE w SET val = val + 7 WHERE id > 5000",
            "UPDATE w SET kind = kind + 1, score = score * 2 WHERE val IS NOT NULL AND id < 4000",
            "UPDATE w SET score = NULL WHERE kind = 7",
            "UPDATE w SET val = val * 1",
            "UPDATE w SET val = 1 WHERE id > 100000",
        ]
        .iter()
        {
            assert!(fd_s_pair(a, b, sql, &[], sql)?);
        }
        assert_eq!(a.changes(), 0);
        // Long texts split leaves; short ones leave them underfull.
        for &len in [300u64, 1].iter() {
            let word = fd_word(len);
            let text = bytes_to_str(&word).unwrap_or_default();
            assert!(fd_s_pair(
                a,
                b,
                "UPDATE w SET txt = ?1 WHERE kind < 9",
                &[OwnedVal::Text(word.clone())],
                &Str::from(format!("UPDATE w SET txt = '{text}' WHERE kind < 9"))
            )?);
        }
        assert_eq!(fd_w_classes(a, b, 1)?, 2 * CLASS_BUCKETS);
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(id || ':' || quote(kind) || ':' || quote(score) || ':' || quote(val) || ':' || quote(txt), ',') FROM w"
        )?);
        assert!(fd_ok(a)? && fd_ok(b)?);
        let x = fs::read("/a").map_err(|_| Error::Corrupt)?;
        let y = fs::read("/b").map_err(|_| Error::Corrupt)?;
        assert!(matches!(cmp_bytes(&x, &y), Ordering::Equal));
        Ok(())
    }
}

#[test]
fn fast_update_scans_hand_every_unprovable_statement_to_ordinary_dml_untouched() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fd_seed(db, 600)?;
        let _ = db.exec("CREATE TABLE n(id INTEGER PRIMARY KEY, a INT NOT NULL); CREATE TABLE s(id INTEGER PRIMARY KEY, a INT) STRICT; CREATE TABLE e(id INTEGER PRIMARY KEY, a INT)")?;
        let _ = db.exec("CREATE TABLE m(id INTEGER PRIMARY KEY, a INT); CREATE TABLE z(id INTEGER PRIMARY KEY, a INT); INSERT INTO z VALUES(1, 1), (2, 2)")?;
        let _ =
            db.exec("ALTER TABLE z ADD COLUMN y INT; ALTER TABLE z ADD COLUMN x INT DEFAULT 5")?;
        let _ = db.exec(
            "INSERT INTO n VALUES(1, 1), (2, 2); INSERT INTO s VALUES(1, 1), (2, 2); BEGIN",
        )?;
        let all = "SELECT group_concat(quote(a) || quote(c), ',') FROM t";
        let mut rows = fd_text(db, all)?;
        let _ = db.exec("SAVEPOINT sp")?;
        assert!(fd_s_try(db, "UPDATE t SET a = a * 2 WHERE id < 300", &[])?);
        assert_eq!(db.changes(), 299);
        let _ = db.exec("ROLLBACK TO sp; RELEASE sp")?;
        assert!(fd_is(&fd_text(db, all)?, &rows));
        // MAX + 1 on the last row: the proving walk refuses before any write.
        let _ = db.exec("UPDATE t SET a = 9223372036854775807 WHERE id = 600")?;
        rows = fd_text(db, all)?;
        let mut st = db.prepare("UPDATE t SET a = a + 1")?;
        let late = fd_try(&mut st, db);
        checked_finish(st, db)?;
        assert!(matches!(late, Ok(false)) && fd_is(&fd_text(db, all)?, &rows));
        let total = db.total_changes();
        assert!(!fd_s_try(db, "UPDATE t SET a = a + 1", &[])?);
        assert!(db.changes() == 600 && db.total_changes() == total + 600);
        assert!(fd_is(
            &fd_typeof(db, "SELECT typeof(a) FROM t WHERE id = 600")?,
            b"real"
        ));
        assert_eq!(connection_int(db, "SELECT a FROM t WHERE id = 1")?, 4);
        assert!(matches!(
            fd_s_try(db, "UPDATE n SET a = ?1", &[OwnedVal::Null]),
            Err(Error::Constraint)
        ));
        assert!(matches!(
            fd_s_try(
                db,
                "UPDATE s SET a = ?1 WHERE id > 0",
                &[OwnedVal::Text(vec![97])]
            ),
            Err(Error::Constraint)
        ));
        assert_eq!(
            connection_int(db, "SELECT sum(a) FROM n")?
                + connection_int(db, "SELECT sum(a) FROM s")?,
            6
        );
        // An overflowing row in range, or a record a later ADD COLUMN
        // leaves short, is ordinary DML's.
        let mut ins = db.prepare("INSERT INTO t VALUES(?1, 1, ?2, 0)")?;
        let put = 'try_37: {
            match fd_bind2(&mut ins, &OwnedVal::Int(690), &OwnedVal::Text(fd_word(3))) {
                Ok(v) => v,
                Err(e) => break 'try_37 Err(e),
            };
            let _ = match fd_step(&mut ins, db) {
                Ok(v) => v,
                Err(e) => break 'try_37 Err(e),
            };
            match fd_bind2(
                &mut ins,
                &OwnedVal::Int(700),
                &OwnedVal::Text(fd_word(5000)),
            ) {
                Ok(v) => v,
                Err(e) => break 'try_37 Err(e),
            };
            let _ = match fd_step(&mut ins, db) {
                Ok(v) => v,
                Err(e) => break 'try_37 Err(e),
            };
            Ok(())
        };
        checked_finish(ins, db)?;
        if let Err(e) = put {
            return Err(e.into());
        }
        assert!(!fd_s_try(db, "UPDATE t SET c = 2 WHERE id > 600", &[])?);
        assert_eq!(db.changes(), 2);
        assert!(fd_s_try(
            db,
            "UPDATE t SET c = 3 WHERE id > 600 AND id < 700",
            &[]
        )?);
        assert!(
            db.changes() == 1
                && connection_int(db, "SELECT sum(c) = 5 FROM t WHERE id > 600")? == 1
        );
        assert!(!fd_s_try(db, "UPDATE z SET a = a + 1", &[])?);
        assert!(db.changes() == 2 && connection_int(db, "SELECT sum(x) FROM z")? == 10);
        // A bound rowid edge narrows the walk; NULL matches no row.
        assert!(fd_s_try(
            db,
            "UPDATE t SET c = 7 WHERE id > ?1 AND id <= 10",
            &[OwnedVal::Int(5)]
        )?);
        assert!(
            db.changes() == 5
                && connection_int(db, "SELECT count(*) FROM t WHERE c = 7 AND id <= 10")? == 5
        );
        assert!(fd_s_try(
            db,
            "UPDATE t SET c = 8 WHERE id > ?1",
            &[OwnedVal::Null]
        )?);
        assert!(db.changes() == 0 && db.last_insert_rowid() == 700);
        assert!(fd_s_try(db, "UPDATE e SET a = 1", &[])?);
        assert_eq!(db.changes(), 0);
        // 127 -> 134 resizes every row, the last at rowid MAX.
        let _ = db.exec(
            "INSERT INTO m VALUES(1, 127), (9223372036854775806, 127), (9223372036854775807, 127)",
        )?;
        assert!(fd_s_try(db, "UPDATE m SET a = a + 7", &[])?);
        assert!(db.changes() == 3 && connection_int(db, "SELECT sum(a) FROM m")? == 402);
        assert!(fd_s_try(
            db,
            "UPDATE m SET a = a - 7 WHERE id > 9223372036854775805",
            &[]
        )?);
        assert!(db.changes() == 2 && connection_int(db, "SELECT sum(a) FROM m")? == 388);
        assert!(fd_ok(db)?);
        let _ = db.exec("COMMIT")?;
        assert!(fd_ok(db)?);
        Ok(())
    }
}

#[test]
fn autocommit_exec_bulk_update_matches_ordinary_dml_and_respects_cached_operand_holes() -> TestResult
{
    {
        let _fs = MemRoot::new();

        fd_w_seed("/a", 500)?;
        fd_w_seed("/b", 500)?;
        let a = Database::open_writer("/a", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/b", "")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        let _ = a.exec("PRAGMA journal_mode=WAL")?;
        let _ = b.exec("PRAGMA journal_mode=WAL")?;
        // Autocommit exec on a hole-free UPDATE (WHERE id + 0 >= 0 forces ordinary DML on b).
        let o1 = a.exec("UPDATE w SET val = val + 7")?;
        let _ = b.exec("UPDATE w SET val = val + 7 WHERE id + 0 >= 0")?;
        assert!(o1.changes == 500 && a.changes() == 500 && a.changes() == b.changes());
        // Cached SS_OPERAND template must substitute each execution's literal, not reuse 100.
        assert_eq!(
            a.exec("UPDATE w SET val = val + 3 WHERE id > 100")?.changes,
            400
        );
        assert_eq!(
            a.exec("UPDATE w SET val = val + 3 WHERE id > 400")?.changes,
            100
        );
        let _ = b.exec("UPDATE w SET val = val + 3 WHERE id + 0 > 100")?;
        let _ = b.exec("UPDATE w SET val = val + 3 WHERE id + 0 > 400")?;
        assert!(a.changes() == b.changes() && a.total_changes() == b.total_changes());
        assert!(fd_same(a, b, "SELECT count(*) || ':' || sum(val) FROM w")?);
        // Verify try_bound_update_scan accepts a hole-free UPDATE inside a fresh boundary
        // and declines a cached SS_OPERAND program with holes.
        let boundary = begin_statement(&mut a.session)?;
        let cat_ref = a.session.catalog.clone();
        let Some(cat) = &cat_ref else {
            return Err(Error::Corrupt.into());
        };
        let p_plain = compile_session("UPDATE w SET val = val + 1", cat, &[], &[])?;
        let p_hole = compile_session("UPDATE w SET val = val + 1 WHERE id > 10", cat, &[], &[])?;
        assert!(p_plain.holes.is_empty() && p_hole.holes.len() == 1);
        assert!(matches!(
            try_bound_update_scan(&mut a.session, cat, &p_hole, &[])?,
            None
        ));
        assert!(matches!(
            try_bound_update_scan(&mut a.session, cat, &p_plain, &[])?,
            Some(_)
        ));
        cancel_statement(&mut a.session, boundary)?;
        assert!(fd_ok(a)? && fd_ok(b)?);
        Ok(())
    }
}

#[test]
fn autocommit_exec_bulk_update_still_rejects_unresolved_foreign_key_parent_references() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fk", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE p(id INTEGER PRIMARY KEY, a INT); INSERT INTO p VALUES(1, 10); CREATE TABLE c(x INT REFERENCES p(a)); PRAGMA foreign_keys = ON")?;
        let fast_res = db.exec("UPDATE p SET a = a + 1");
        let slow_res = db.exec("UPDATE p SET a = a + 1 WHERE id + 0 >= 0");
        assert!(matches!(fast_res, Err(Error::Sql(..))) && matches!(slow_res, Err(Error::Sql(..))));
        let val = fd_text(db, "SELECT '' || a FROM p WHERE id = 1")?;
        assert!(&val == b"10");
        Ok(())
    }
}

pub fn fd_exec_pair(
    st: &mut Statement,
    a: &mut Database,
    b: &mut Database,
    lit: &str,
) -> Result<(), Error> {
    assert!(fd_try(st, a)?);
    let _ = b.exec(lit)?;
    assert!(a.changes() == b.changes() && a.total_changes() == b.total_changes());
    Ok(())
}

pub fn fd_files_equal(p1: &str, p2: &str) -> Result<bool, Error> {
    let x = fs::read(p1).map_err(|_| Error::Corrupt)?;
    let y = fs::read(p2).map_err(|_| Error::Corrupt)?;
    Ok(matches!(cmp_bytes(&x, &y), Ordering::Equal))
}

#[test]
fn fast_dml_direct_slab_diff_size_swap_freeblock_coalescing_and_delete_to_empty_match_ordinary_dml()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/sa", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/sb", "")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        for &sql in [
            "PRAGMA page_size = 512",
            "CREATE TABLE t(id INTEGER PRIMARY KEY, a INT, b TEXT)",
            "BEGIN",
        ]
        .iter()
        {
            let _ = a.exec(sql)?;
            let _ = b.exec(sql)?;
        }
        let mut ins = a.prepare("INSERT INTO t VALUES(?1, ?2, ?3)")?;
        let mut upd = match a.prepare("UPDATE t SET a = ?2, b = ?3 WHERE id = ?1") {
            Ok(st) => st,
            Err(e) => {
                checked_finish(ins, a)?;
                return Err(e.into());
            }
        };
        let mut del = match a.prepare("DELETE FROM t WHERE id = ?1") {
            Ok(st) => st,
            Err(e) => {
                let _ = checked_finish(ins, a);
                checked_finish(upd, a)?;
                return Err(e.into());
            }
        };
        let run = 'try_38: {
            // Seed both files identically so the comparison isolates the edits below.
            for i in 1..121i64 {
                let w = fd_word(12 + (i % 5) as u64);
                let s = bytes_to_str(&w).unwrap_or_default();
                let q = Str::from(format!("INSERT INTO t VALUES({i}, {i}, '{s}')"));
                let _ = match a.exec(&q) {
                    Ok(v) => v,
                    Err(e) => break 'try_38 Err(e),
                };
                let _ = match b.exec(&q) {
                    Ok(v) => v,
                    Err(e) => break 'try_38 Err(e),
                };
            }
            // Interleaved deletes then bridging deletes force freeblock coalescing and fragment absorption.
            for i in 1..40i64 {
                if i % 2 == 0 {
                    match del.bind(1, &OwnedVal::Int(i)) {
                        Ok(v) => v,
                        Err(e) => break 'try_38 Err(e),
                    };
                    match fd_exec_pair(
                        &mut del,
                        a,
                        b,
                        &Str::from(format!("DELETE FROM t WHERE id = {i}")),
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_38 Err(e),
                    };
                }
            }
            for i in 1..40i64 {
                if i % 2 == 1 {
                    match del.bind(1, &OwnedVal::Int(i)) {
                        Ok(v) => v,
                        Err(e) => break 'try_38 Err(e),
                    };
                    match fd_exec_pair(
                        &mut del,
                        a,
                        b,
                        &Str::from(format!("DELETE FROM t WHERE id = {i}")),
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_38 Err(e),
                    };
                }
            }
            // Diff-size swaps: shrink to empty/tiny, no-op same bytes, equal-size change, grow into coalesced hole, force split.
            let lens: &[u64] = &[0, 1, 14, 14, 29, 3, 2, 1, 0, 260, 5];
            let ids: &[i64] = &[40, 41, 42, 42, 43, 44, 45, 46, 47, 50, 50];
            for k in 0..lens.len() as u64 {
                let w = fd_word(lens[k as usize]);
                let s = bytes_to_str(&w).unwrap_or_default();
                let v = if k == 3 {
                    ids[k as usize]
                } else {
                    k as i64 * 100
                };
                match upd.bind(1, &OwnedVal::Int(ids[k as usize])) {
                    Ok(v) => v,
                    Err(e) => break 'try_38 Err(e),
                };
                match upd.bind(2, &OwnedVal::Int(v)) {
                    Ok(v) => v,
                    Err(e) => break 'try_38 Err(e),
                };
                match upd.bind(3, &OwnedVal::Text(w.clone())) {
                    Ok(v) => v,
                    Err(e) => break 'try_38 Err(e),
                };
                match fd_exec_pair(
                    &mut upd,
                    a,
                    b,
                    &Str::from(format!(
                        "UPDATE t SET a = {v}, b = '{s}' WHERE id = {}",
                        ids[k as usize]
                    )),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_38 Err(e),
                };
            }
            // Delete every remaining row down to an empty root leaf.
            for i in 40..121i64 {
                match del.bind(1, &OwnedVal::Int(i)) {
                    Ok(v) => v,
                    Err(e) => break 'try_38 Err(e),
                };
                match fd_exec_pair(
                    &mut del,
                    a,
                    b,
                    &Str::from(format!("DELETE FROM t WHERE id = {i}")),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_38 Err(e),
                };
            }
            assert_eq!(
                match connection_int(a, "SELECT count(*) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_38 Err(e),
                },
                0
            );
            // Re-insert single row and delete root leaf back to empty, then append fresh rows.
            match ins.bind(1, &OwnedVal::Int(7)) {
                Ok(v) => v,
                Err(e) => break 'try_38 Err(e),
            };
            match ins.bind(2, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_38 Err(e),
            };
            match ins.bind(3, &OwnedVal::Text(Vec::new())) {
                Ok(v) => v,
                Err(e) => break 'try_38 Err(e),
            };
            match fd_exec_pair(&mut ins, a, b, "INSERT INTO t VALUES(7, 1, '')") {
                Ok(v) => v,
                Err(e) => break 'try_38 Err(e),
            };
            match del.bind(1, &OwnedVal::Int(7)) {
                Ok(v) => v,
                Err(e) => break 'try_38 Err(e),
            };
            match fd_exec_pair(&mut del, a, b, "DELETE FROM t WHERE id = 7") {
                Ok(v) => v,
                Err(e) => break 'try_38 Err(e),
            };
            assert_eq!(
                match connection_int(a, "SELECT count(*) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_38 Err(e),
                },
                0
            );
            for &i in [10i64, 20, 15, 30].iter() {
                match ins.bind(1, &OwnedVal::Int(i)) {
                    Ok(v) => v,
                    Err(e) => break 'try_38 Err(e),
                };
                match ins.bind(2, &OwnedVal::Int(i * 2)) {
                    Ok(v) => v,
                    Err(e) => break 'try_38 Err(e),
                };
                match ins.bind(3, &OwnedVal::Text(fd_word(8))) {
                    Ok(v) => v,
                    Err(e) => break 'try_38 Err(e),
                };
                match fd_exec_pair(
                    &mut ins,
                    a,
                    b,
                    &Str::from(format!("INSERT INTO t VALUES({i}, {}, 'abcdefgh')", i * 2)),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_38 Err(e),
                };
            }
            Ok(())
        };
        let r1 = checked_finish(ins, a);
        let r2 = checked_finish(upd, a);
        checked_finish(del, a)?;
        if let Err(e) = r1 {
            return Err(e.into());
        }
        if let Err(e) = r2 {
            return Err(e.into());
        }
        if let Err(e) = run {
            return Err(e.into());
        }
        assert!(fd_ok(a)? && fd_ok(b)?);
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
        assert!(fd_ok(a)? && fd_ok(b)?);
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(id || ':' || a || ':' || b, ',') FROM t"
        )?);
        assert!(fd_files_equal("/sa", "/sb")?);
        Ok(())
    }
}

#[test]
fn fast_update_same_width_integer_boundaries_multi_set_and_overflow_fallback() -> TestResult {
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/ba", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/bb", "")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        let ddl = "CREATE TABLE t(id INTEGER PRIMARY KEY, a INT, b INT, r REAL, s TEXT); CREATE TABLE st(id INTEGER PRIMARY KEY, a INT) STRICT";
        for sql in [ddl.to_text(), Str::lit("BEGIN")].iter() {
            let _ = a.exec(sql)?;
            let _ = b.exec(sql)?;
        }
        let seed: &[i64] = &[
            0,
            1,
            2,
            -128,
            127,
            128,
            -32768,
            32767,
            32768,
            8388607,
            2147483647,
            140737488355327,
            140737488355328,
        ];
        for k in 0..seed.len() as u64 {
            let id = (k + 1) as i64;
            let v = seed[k as usize];
            let q = Str::from(format!("INSERT INTO t VALUES({id}, {v}, {v}, 1.5, 'ok')"));
            let _ = a.exec(&q)?;
            let _ = b.exec(&q)?;
            let qs = Str::from(format!("INSERT INTO st VALUES({id}, {v})"));
            let _ = a.exec(&qs)?;
            let _ = b.exec(&qs)?;
        }
        let _ = a.exec("INSERT INTO t VALUES(99, 9223372036854775807, 0, 1.0, 'max')")?;
        let _ = b.exec("INSERT INTO t VALUES(99, 9223372036854775807, 0, 1.0, 'max')")?;
        // Point UPDATE across every serial-width boundary (0->0, 0->1, 1->2, 127->128, -128->-129, 32767->32768, etc.).
        let mut u1 = a.prepare("UPDATE t SET a = ?2 WHERE id = ?1")?;
        let mut u2 = match a.prepare("UPDATE t SET a = a + 1 WHERE id = ?1") {
            Ok(st) => st,
            Err(e) => {
                checked_finish(u1, a)?;
                return Err(e.into());
            }
        };
        let run = 'try_39: {
            let pairs: &[(i64, i64)] = &[
                (1, 0),
                (1, 1),
                (1, 0),
                (2, 1),
                (2, 2),
                (2, 0),
                (3, -128),
                (3, 127),
                (3, 128),
                (4, -129),
                (5, 128),
                (5, 127),
                (7, -32769),
                (8, 32768),
                (8, 32767),
                (10, 8388608),
                (11, 2147483648),
                (12, 140737488355328),
                (13, 9223372036854775806),
            ];
            for &(id, v) in pairs.iter() {
                match u1.bind(1, &OwnedVal::Int(id)) {
                    Ok(v) => v,
                    Err(e) => break 'try_39 Err(e),
                };
                match u1.bind(2, &OwnedVal::Int(v)) {
                    Ok(v) => v,
                    Err(e) => break 'try_39 Err(e),
                };
                match fd_exec_pair(
                    &mut u1,
                    a,
                    b,
                    &Str::from(format!("UPDATE t SET a = {v} WHERE id = {id}")),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_39 Err(e),
                };
            }
            // Scan UPDATE: no-op (+0), same-width + boundary-crossing (+1 and -1), multi-SET, and STRICT.
            for &sql in [
                "UPDATE t SET a = a + 0 WHERE id < 99",
                "UPDATE t SET a = a + 1, b = b - 1 WHERE id < 99",
                "UPDATE t SET a = a - 1, b = b + 1 WHERE id < 99",
                "UPDATE st SET a = a + 1 WHERE id > 0",
            ]
            .iter()
            {
                assert!(
                    (match fd_s_try(a, sql, &[]) {
                        Ok(v) => v,
                        Err(e) => break 'try_39 Err(e),
                    })
                );
                match fd_s_ordinary(b, sql) {
                    Ok(v) => v,
                    Err(e) => break 'try_39 Err(e),
                };
            }
            // REAL and TEXT affinity columns fall back cleanly to fd_splice / ordinary DML.
            for &sql in [
                "UPDATE t SET r = 5 WHERE id < 5",
                "UPDATE t SET s = 5 WHERE id < 5",
            ]
            .iter()
            {
                let _ = match a.exec(sql) {
                    Ok(v) => v,
                    Err(e) => break 'try_39 Err(e),
                };
                match fd_s_ordinary(b, sql) {
                    Ok(v) => v,
                    Err(e) => break 'try_39 Err(e),
                };
            }
            // i64::MAX + 1 overflows to REAL; fast point UPDATE declines cleanly and ordinary DML matches.
            match u2.bind(1, &OwnedVal::Int(99)) {
                Ok(v) => v,
                Err(e) => break 'try_39 Err(e),
            };
            assert!(
                !(match fd_try(&mut u2, a) {
                    Ok(v) => v,
                    Err(e) => break 'try_39 Err(e),
                })
            );
            assert!(
                (match fd_step(&mut u2, a) {
                    Ok(v) => v,
                    Err(e) => break 'try_39 Err(e),
                }) == StepResult::Done
            );
            let _ = match b.exec("UPDATE t SET a = a + 1 WHERE id = 99") {
                Ok(v) => v,
                Err(e) => break 'try_39 Err(e),
            };
            assert!(fd_is(
                &(match fd_typeof(a, "SELECT typeof(a) FROM t WHERE id = 99") {
                    Ok(v) => v,
                    Err(e) => break 'try_39 Err(e),
                }),
                b"real"
            ));
            // STRICT refusal still fails Constraint without altering rows.
            assert!(matches!(
                fd_s_try(
                    a,
                    "UPDATE st SET a = ?1 WHERE id > 0",
                    &[OwnedVal::Text(vec![120])]
                ),
                Err(Error::Constraint)
            ));
            Ok(())
        };
        let r1 = checked_finish(u1, a);
        checked_finish(u2, a)?;
        if let Err(e) = r1 {
            return Err(e.into());
        }
        if let Err(e) = run {
            return Err(e.into());
        }
        let check = "SELECT group_concat(id || ':' || typeof(a) || ':' || a || ':' || b || ':' || typeof(r) || ':' || r || ':' || typeof(s) || ':' || s, ',') FROM t";
        assert!(fd_same(a, b, check)?);
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(id || ':' || a, ',') FROM st"
        )?);
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
        assert!(fd_ok(a)? && fd_ok(b)?);
        Ok(())
    }
}

#[test]
fn fast_dml_writable_known_respects_savepoints_and_rollback_to() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/sp", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, a INT, b TEXT); INSERT INTO t VALUES(1, 10, 'one'), (2, 20, 'two'); BEGIN")?;
        let mut ins = db.prepare("INSERT INTO t VALUES(?1, ?2, ?3)")?;
        let mut upd = match db.prepare("UPDATE t SET a = ?2, b = ?3 WHERE id = ?1") {
            Ok(st) => st,
            Err(e) => {
                checked_finish(ins, db)?;
                return Err(e.into());
            }
        };
        let mut del = match db.prepare("DELETE FROM t WHERE id = ?1") {
            Ok(st) => st,
            Err(e) => {
                let _ = checked_finish(ins, db);
                checked_finish(upd, db)?;
                return Err(e.into());
            }
        };
        let run = 'try_40: {
            match upd.bind(1, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_40 Err(e),
            };
            match upd.bind(2, &OwnedVal::Int(11)) {
                Ok(v) => v,
                Err(e) => break 'try_40 Err(e),
            };
            match upd.bind(3, &OwnedVal::Text(vec![111, 110, 101])) {
                Ok(v) => v,
                Err(e) => break 'try_40 Err(e),
            };
            assert!(
                (match fd_try(&mut upd, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_40 Err(e),
                })
            );
            match ins.bind(1, &OwnedVal::Int(3)) {
                Ok(v) => v,
                Err(e) => break 'try_40 Err(e),
            };
            match ins.bind(2, &OwnedVal::Int(30)) {
                Ok(v) => v,
                Err(e) => break 'try_40 Err(e),
            };
            match ins.bind(3, &OwnedVal::Text(fd_word(5))) {
                Ok(v) => v,
                Err(e) => break 'try_40 Err(e),
            };
            assert!(
                (match fd_try(&mut ins, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_40 Err(e),
                })
            );
            let snap = match fd_text(
                db,
                "SELECT group_concat(id || ':' || a || ':' || b, ',') FROM t",
            ) {
                Ok(v) => v,
                Err(e) => break 'try_40 Err(e),
            };
            let _ = match db.exec("SAVEPOINT sp1") {
                Ok(v) => v,
                Err(e) => break 'try_40 Err(e),
            };
            // All three fast ops touch the same private leaf inside a nested savepoint and must fork.
            match upd.bind(1, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_40 Err(e),
            };
            match upd.bind(2, &OwnedVal::Int(999)) {
                Ok(v) => v,
                Err(e) => break 'try_40 Err(e),
            };
            match upd.bind(3, &OwnedVal::Text(fd_word(40))) {
                Ok(v) => v,
                Err(e) => break 'try_40 Err(e),
            };
            assert!(
                (match fd_try(&mut upd, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_40 Err(e),
                })
            );
            match del.bind(1, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_40 Err(e),
            };
            assert!(
                (match fd_try(&mut del, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_40 Err(e),
                })
            );
            match ins.bind(1, &OwnedVal::Int(4)) {
                Ok(v) => v,
                Err(e) => break 'try_40 Err(e),
            };
            match ins.bind(2, &OwnedVal::Int(40)) {
                Ok(v) => v,
                Err(e) => break 'try_40 Err(e),
            };
            match ins.bind(3, &OwnedVal::Text(fd_word(6))) {
                Ok(v) => v,
                Err(e) => break 'try_40 Err(e),
            };
            assert!(
                (match fd_try(&mut ins, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_40 Err(e),
                })
            );
            let _ = match db.exec("ROLLBACK TO sp1") {
                Ok(v) => v,
                Err(e) => break 'try_40 Err(e),
            };
            assert!(fd_is(
                &(match fd_text(
                    db,
                    "SELECT group_concat(id || ':' || a || ':' || b, ',') FROM t"
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_40 Err(e),
                }),
                &snap
            ));
            assert!(
                (match fd_ok(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_40 Err(e),
                })
            );
            let _ = match db.exec("RELEASE sp1") {
                Ok(v) => v,
                Err(e) => break 'try_40 Err(e),
            };
            Ok(())
        };
        let r1 = checked_finish(ins, db);
        let r2 = checked_finish(upd, db);
        checked_finish(del, db)?;
        if let Err(e) = r1 {
            return Err(e.into());
        }
        if let Err(e) = r2 {
            return Err(e.into());
        }
        if let Err(e) = run {
            return Err(e.into());
        }
        let _ = db.exec("COMMIT")?;
        assert!(fd_ok(db)?);
        Ok(())
    }
}

#[test]
fn fast_update_scan_same_serial_integer_path_handles_filters_swaps_duplicates_short_records_and_strict()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/ua", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/ub", "")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        let ddl = "CREATE TABLE t(id INTEGER PRIMARY KEY, a INT, b INT, k INT, pad TEXT); CREATE TABLE sb(id INTEGER PRIMARY KEY, x BLOB) STRICT";
        for sql in [
            Str::lit("PRAGMA page_size = 512"),
            ddl.to_text(),
            Str::lit("BEGIN"),
        ]
        .iter()
        {
            let _ = a.exec(sql)?;
            let _ = b.exec(sql)?;
        }
        let seed_vals: &[i64] = &[
            0,
            1,
            2,
            -50,
            50,
            127,
            -128,
            300,
            40000,
            9000000,
            200000000000,
            -500000000000000,
        ];
        for i in 1..121i64 {
            let v = seed_vals[((i as u64 - 1) % seed_vals.len() as u64) as usize];
            let w = fd_word(60 + (i % 7) as u64);
            let s = bytes_to_str(&w).unwrap_or_default();
            let q = Str::from(format!(
                "INSERT INTO t VALUES({i}, {v}, {}, {}, '{s}')",
                v / 2,
                i % 3
            ));
            let _ = a.exec(&q)?;
            let _ = b.exec(&q)?;
        }
        let _ = a.exec("INSERT INTO t VALUES(200, NULL, 5, 1, 'nullrow')")?;
        let _ = b.exec("INSERT INTO t VALUES(200, NULL, 5, 1, 'nullrow')")?;
        let _ = a.exec("INSERT INTO sb VALUES(1, X'0102')")?;
        let _ = b.exec("INSERT INTO sb VALUES(1, X'0102')")?;
        // set_need <= filter.need (filter reads k at slot 3, SET writes a at slot 1).
        assert!(fd_s_try(
            a,
            "UPDATE t SET a = a + 1 WHERE k = 1 AND id <= 120",
            &[]
        )?);
        fd_s_ordinary(b, "UPDATE t SET a = a + 1 WHERE k = 1 AND id <= 120")?;
        // set_need > filter.need (no filter, SET writes k at slot 3 and swaps a/b simultaneously).
        assert!(fd_s_try(
            a,
            "UPDATE t SET a = b + 2, b = a - 2, k = k + 0 WHERE id <= 120",
            &[]
        )?);
        fd_s_ordinary(
            b,
            "UPDATE t SET a = b + 2, b = a - 2, k = k + 0 WHERE id <= 120",
        )?;
        // Duplicate SET field falls back cleanly to fd_splice.
        assert!(fd_s_try(
            a,
            "UPDATE t SET a = a + 1, a = a + 5 WHERE id <= 40",
            &[]
        )?);
        fd_s_ordinary(b, "UPDATE t SET a = a + 1, a = a + 5 WHERE id <= 40")?;
        // Mixed NULL + width-crossing + same-serial scan.
        assert!(fd_s_try(
            a,
            "UPDATE t SET a = a + 1, b = b + 1 WHERE id > 0",
            &[]
        )?);
        fd_s_ordinary(b, "UPDATE t SET a = a + 1, b = b + 1 WHERE id > 0")?;
        // STRICT BLOB refuses integer write before mutating any row.
        assert!(matches!(
            fd_s_try(a, "UPDATE sb SET x = 7 WHERE id > 0", &[]),
            Err(Error::Constraint)
        ));
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(id || ':' || coalesce(a,'N') || ':' || coalesce(b,'N') || ':' || k, ',') FROM t"
        )?);
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
        assert!(fd_files_equal("/ua", "/ub")?);
        // Post-ALTER TABLE ADD COLUMN short record declines to ordinary DML cleanly.
        for &sql in ["ALTER TABLE t ADD COLUMN z INT DEFAULT 9", "BEGIN"].iter() {
            let _ = a.exec(sql)?;
            let _ = b.exec(sql)?;
        }
        let _ = a.exec("UPDATE t SET a = a + 1 WHERE id <= 10")?;
        fd_s_ordinary(b, "UPDATE t SET a = a + 1 WHERE id <= 10")?;
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(id || ':' || coalesce(a,'N') || ':' || z, ',') FROM t WHERE id <= 10"
        )?);
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
        assert!(fd_ok(a)? && fd_ok(b)?);
        Ok(())
    }
}

#[test]
fn fast_insert_single_pass_and_direct_leaf_payload_match_ordinary_dml_across_tables_with_and_without_rowid_alias()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/ia", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/ib", "")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        let ddl = "CREATE TABLE no_pk(x INT NOT NULL, y TEXT DEFAULT 'd'); CREATE TABLE pk(id INTEGER PRIMARY KEY, a INT, b TEXT) STRICT";
        for sql in [
            Str::lit("PRAGMA page_size = 512"),
            ddl.to_text(),
            Str::lit("BEGIN"),
        ]
        .iter()
        {
            let _ = a.exec(sql)?;
            let _ = b.exec(sql)?;
        }
        let mut ins1 = a.prepare("INSERT INTO no_pk(x, y) VALUES(?1, ?2)")?;
        let mut ins2 = match a.prepare("INSERT INTO pk(id, a, b) VALUES(?1, ?2, ?3)") {
            Ok(st) => st,
            Err(e) => {
                checked_finish(ins1, a)?;
                return Err(e.into());
            }
        };
        let run = 'try_41: {
            // Seed high key so subsequent inserts exercise fast_insert_inside direct leaf payload (DirectGap + fragmented).
            let _ = match a.exec("INSERT INTO pk VALUES(1000, 1000, 'top')") {
                Ok(v) => v,
                Err(e) => break 'try_41 Err(e),
            };
            let _ = match b.exec("INSERT INTO pk VALUES(1000, 1000, 'top')") {
                Ok(v) => v,
                Err(e) => break 'try_41 Err(e),
            };
            for i in 1..60i64 {
                match ins1.bind(1, &OwnedVal::Int(i)) {
                    Ok(v) => v,
                    Err(e) => break 'try_41 Err(e),
                };
                match ins1.bind(2, &OwnedVal::Text(fd_word(4 + (i % 9) as u64))) {
                    Ok(v) => v,
                    Err(e) => break 'try_41 Err(e),
                };
                assert!(
                    (match fd_try(&mut ins1, a) {
                        Ok(v) => v,
                        Err(e) => break 'try_41 Err(e),
                    })
                );
                let w1 = fd_word(4 + (i % 9) as u64);
                let s = bytes_to_str(&w1).unwrap_or_default();
                let _ = match b.exec(&Str::from(format!(
                    "INSERT INTO no_pk(x, y) VALUES({i}, '{s}')"
                ))) {
                    Ok(v) => v,
                    Err(e) => break 'try_41 Err(e),
                };
            }
            for &i in [
                50i64, -5, 10, 99, 25, 1, -100, 77, 33, 12, 88, 44, 66, 22, 11, 5, 95, 55, 35, 75,
            ]
            .iter()
            {
                let w = fd_word(if i % 4 == 0 {
                    0
                } else {
                    15 + ((i * i) % 30) as u64
                });
                let s = bytes_to_str(&w).unwrap_or_default();
                match ins2.bind(1, &OwnedVal::Int(i)) {
                    Ok(v) => v,
                    Err(e) => break 'try_41 Err(e),
                };
                match ins2.bind(2, &OwnedVal::Int(i * 3)) {
                    Ok(v) => v,
                    Err(e) => break 'try_41 Err(e),
                };
                match ins2.bind(3, &OwnedVal::Text(w.clone())) {
                    Ok(v) => v,
                    Err(e) => break 'try_41 Err(e),
                };
                match fd_exec_pair(
                    &mut ins2,
                    a,
                    b,
                    &Str::from(format!(
                        "INSERT INTO pk(id, a, b) VALUES({i}, {}, '{s}')",
                        i * 3
                    )),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_41 Err(e),
                };
            }
            // NOT NULL and STRICT refusals still return false from fast path without mutating.
            match ins1.bind(1, &OwnedVal::Null) {
                Ok(v) => v,
                Err(e) => break 'try_41 Err(e),
            };
            match ins1.bind(2, &OwnedVal::Text(Vec::new())) {
                Ok(v) => v,
                Err(e) => break 'try_41 Err(e),
            };
            assert!(
                !(match fd_try(&mut ins1, a) {
                    Ok(v) => v,
                    Err(e) => break 'try_41 Err(e),
                })
            );
            match ins2.bind(1, &OwnedVal::Int(500)) {
                Ok(v) => v,
                Err(e) => break 'try_41 Err(e),
            };
            match ins2.bind(2, &OwnedVal::Text(vec![120])) {
                Ok(v) => v,
                Err(e) => break 'try_41 Err(e),
            };
            match ins2.bind(3, &OwnedVal::Text(Vec::new())) {
                Ok(v) => v,
                Err(e) => break 'try_41 Err(e),
            };
            assert!(
                !(match fd_try(&mut ins2, a) {
                    Ok(v) => v,
                    Err(e) => break 'try_41 Err(e),
                })
            );
            Ok(())
        };
        let r1 = checked_finish(ins1, a);
        checked_finish(ins2, a)?;
        if let Err(e) = r1 {
            return Err(e.into());
        }
        if let Err(e) = run {
            return Err(e.into());
        }
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(rowid || ':' || x || ':' || y, ',') FROM no_pk"
        )?);
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(id || ':' || a || ':' || b, ',') FROM pk"
        )?);
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
        assert!(fd_ok(a)? && fd_ok(b)?);
        Ok(())
    }
}

pub fn fd_bs_err_tag(e: Error) -> u8 {
    match e {
        Error::Io => 10,
        Error::Truncated => 11,
        Error::Corrupt => 12,
        Error::InvalidHeader => 13,
        Error::Unsupported => 14,
        Error::Sql(..) => 15,
        Error::NotFound => 16,
        Error::Usage => 17,
        Error::Ambiguous => 18,
        Error::IntegerOverflow => 19,
        Error::ResourceLimit => 20,
        Error::Full => 21,
        Error::BrokenPipe => 22,
        Error::Busy => 23,
        Error::Constraint => 24,
        Error::Mismatch => 25,
        Error::Transaction => 26,
    }
}

pub fn fd_err_tag(r: Result<StepResult, Error>) -> u8 {
    match r {
        Ok(StepResult::Done) => 1,
        Ok(StepResult::Row) => 2,
        Err(e) => fd_bs_err_tag(e),
    }
}

pub fn fd_reset_tag(r: Result<(), Error>) -> u8 {
    match r {
        Ok(_) => 0,
        Err(e) => fd_bs_err_tag(e),
    }
}

pub fn fd_bind_all(st: &mut Statement, vals: &[OwnedVal]) -> Result<(), Error> {
    for i in 0..vals.len() as u64 {
        st.bind((i + 1) as u32, &vals[i as usize].clone())?;
    }
    Ok(())
}

pub fn fd_pair_step(
    sa: &mut Statement,
    a: &mut Database,
    sb: &mut Statement,
    b: &mut Database,
    vals: &[OwnedVal],
) -> Result<(), Error> {
    fd_bind_all(sa, vals)?;
    fd_bind_all(sb, vals)?;
    let ra = sa.step(a);
    let ea = a.session.pager.err_ext;
    let pa = matches!(a.session.pager.phase, Phase::Poisoned);
    let xa = sa.reset(a);
    let rb = sb.step(b);
    let eb = b.session.pager.err_ext;
    let pb = matches!(b.session.pager.phase, Phase::Poisoned);
    let xb = sb.reset(b);
    let ta = fd_err_tag(ra);
    assert_eq!(ta, fd_err_tag(rb));
    assert_eq!(fd_reset_tag(xa), fd_reset_tag(xb));
    if matches!(ra, Ok(_)) {
        assert!(matches!(xa, Ok(_)));
    } else {
        assert_eq!(fd_reset_tag(xa), ta);
    }
    if matches!(ra, Err(Error::Constraint)) {
        assert!(ea == eb && ea != 0);
    } else {
        assert_eq!(ea, eb);
    }
    assert!(pa == pb && !pa);
    assert!(
        !matches!(a.session.pager.phase, Phase::Poisoned)
            && !matches!(b.session.pager.phase, Phase::Poisoned)
    );
    assert_eq!(a.changes(), b.changes());
    assert_eq!(a.total_changes(), b.total_changes());
    assert_eq!(a.last_insert_rowid(), b.last_insert_rowid());
    if matches!(ra, Err(_)) {
        assert_eq!(a.query("SELECT 1")?.rows.len() as u64, 1);
        assert_eq!(b.query("SELECT 1")?.rows.len() as u64, 1);
    };
    Ok(())
}

pub fn fd_pair_one(
    a: &mut Database,
    b: &mut Database,
    sql: &str,
    vals: &[OwnedVal],
) -> Result<(), Error> {
    let mut sa = a.prepare(sql)?;
    let mut sb = match b.prepare(sql) {
        Ok(st) => st,
        Err(e) => {
            checked_finish(sa, a)?;
            return Err(e);
        }
    };
    let res = fd_pair_step(&mut sa, a, &mut sb, b, vals);
    let r1 = checked_finish(sa, a);
    checked_finish(sb, b)?;
    if let Err(e) = r1 {
        return Err(e);
    }
    if let Err(e) = res {
        return Err(e);
    };
    Ok(())
}

pub fn fd_try_one(db: &mut Database, sql: &str, vals: &[OwnedVal]) -> Result<bool, Error> {
    let mut st = db.prepare(sql)?;
    let res = 'try_42: {
        match fd_bind_all(&mut st, vals) {
            Ok(v) => v,
            Err(e) => break 'try_42 Err(e),
        };
        Ok(match fd_try(&mut st, db) {
            Ok(v) => v,
            Err(e) => break 'try_42 Err(e),
        })
    };
    checked_finish(st, db)?;
    match res {
        Ok(v) => Ok(v),
        Err(e) => Err(e),
    }
}

pub fn fd_key_bytes(prefix: &[u8], n: i64) -> Vec<u8> {
    let s = Str::from(format!("{n}"));
    let mut out: Vec<u8> = Vec::new();
    for &b in prefix.iter() {
        out.push(b);
    }
    let pad = if s.len() < 6 { 6 - s.len() as u64 } else { 0 };
    for _ in 0..pad {
        out.push(48);
    }
    for i in 0..s.len() as u64 {
        out.push(s.as_bytes()[i as usize]);
    }
    out
}

#[test]
fn fast_wrinsert_and_upsert_plan_selection_and_direct_execution() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fdu_plan", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE wr(k TEXT PRIMARY KEY, v INT, pad TEXT) WITHOUT ROWID; CREATE TABLE wr2(k TEXT PRIMARY KEY, v INT, u INT UNIQUE, pad TEXT) WITHOUT ROWID; CREATE INDEX ix_wr2_v ON wr2(v)")?;
        let _ = db.exec("CREATE TABLE ipk(id INTEGER PRIMARY KEY, v INT, tag TEXT); CREATE TABLE uq(id INT PRIMARY KEY, v INT, tag TEXT); CREATE TABLE puq(id INT, v INT); CREATE UNIQUE INDEX ix_puq ON puq(id) WHERE id > 0")?;
        let _ = db.exec("CREATE TABLE ai(id INTEGER PRIMARY KEY AUTOINCREMENT, v INT); CREATE TABLE ck(k TEXT PRIMARY KEY, v INT CHECK(v > 0)) WITHOUT ROWID; CREATE TABLE gen(k TEXT PRIMARY KEY, v INT, g INT AS (v * 2)) WITHOUT ROWID")?;
        let _ = db.exec("CREATE TABLE tr(k TEXT PRIMARY KEY, v INT) WITHOUT ROWID; CREATE TABLE lg(x INT); CREATE TRIGGER tr_i AFTER INSERT ON tr BEGIN INSERT INTO lg VALUES(new.v); END")?;
        assert_eq!(
            fd_kind(db, "INSERT INTO wr(k, v, pad) VALUES(?1, ?2, ?3)")?,
            5
        );
        assert_eq!(
            fd_kind(db, "INSERT OR IGNORE INTO wr VALUES(?1, ?2, ?3)")?,
            5
        );
        assert_eq!(fd_kind(db, "INSERT INTO wr2 VALUES(?1, ?2, ?3, ?4)")?, 5);
        assert_eq!(
            fd_kind(
                db,
                "INSERT INTO ipk VALUES(?1, ?2, ?3) ON CONFLICT(id) DO NOTHING"
            )?,
            6
        );
        assert_eq!(
            fd_kind(
                db,
                "INSERT INTO ipk VALUES(?1, ?2, ?3) ON CONFLICT(id) DO UPDATE SET v = v + excluded.v, tag = excluded.tag"
            )?,
            6
        );
        assert_eq!(
            fd_kind(
                db,
                "INSERT INTO uq VALUES(?1, ?2, ?3) ON CONFLICT(id) DO NOTHING"
            )?,
            6
        );
        assert_eq!(
            fd_kind(
                db,
                "INSERT INTO uq VALUES(?1, ?2, ?3) ON CONFLICT(id) DO UPDATE SET v = v + excluded.v, tag = excluded.tag"
            )?,
            6
        );
        assert_eq!(
            fd_kind(
                db,
                "INSERT INTO uq VALUES(?1, ?2, ?3) ON CONFLICT DO UPDATE SET v = excluded.v"
            )?,
            6
        );
        assert_eq!(
            fd_kind(
                db,
                "INSERT INTO wr VALUES(?1, ?2, ?3) ON CONFLICT(k) DO NOTHING"
            )?,
            6
        );
        assert_eq!(
            fd_kind(
                db,
                "INSERT INTO wr VALUES(?1, ?2, ?3) ON CONFLICT(k) DO UPDATE SET v = v + excluded.v, pad = excluded.pad"
            )?,
            6
        );
        for &sql in [
            "INSERT OR REPLACE INTO wr VALUES(?1, ?2, ?3)",
            "INSERT INTO wr VALUES(?1, ?2, ?3) RETURNING k",
            "INSERT INTO wr VALUES(?1, ?2, ?3), ('b', 1, 'x')",
            "INSERT INTO wr VALUES(?1, ?2 + 1, ?3)",
            "INSERT INTO ck VALUES(?1, ?2)",
            "INSERT INTO gen(k, v) VALUES(?1, ?2)",
            "INSERT INTO ai VALUES(?1, ?2) ON CONFLICT(id) DO NOTHING",
            "INSERT INTO puq VALUES(?1, ?2) ON CONFLICT(id) WHERE id > 0 DO NOTHING",
            "INSERT INTO ipk VALUES(?1, ?2, ?3) ON CONFLICT(id) DO UPDATE SET id = excluded.id + 1",
            "INSERT INTO ipk VALUES(?1, ?2, ?3) ON CONFLICT(id) DO UPDATE SET v = 1 WHERE v > 0",
            "INSERT INTO ipk VALUES(?1, ?2, ?3) ON CONFLICT(id) DO UPDATE SET v = 1, v = 2",
            "INSERT INTO uq VALUES(?1, ?2, ?3) ON CONFLICT(id) DO UPDATE SET id = excluded.id + 1",
            "INSERT INTO uq(rowid, id, v, tag) VALUES(?1, ?2, ?3, ?4) ON CONFLICT(id) DO NOTHING",
            "INSERT INTO uq VALUES(?1, ?2, ?3) ON CONFLICT(id) DO UPDATE SET v = excluded.rowid",
            "INSERT INTO uq VALUES(?1, ?2, ?3) ON CONFLICT(rowid) DO NOTHING",
            "INSERT INTO wr VALUES(?1, ?2, ?3) ON CONFLICT(k) DO UPDATE SET k = excluded.k",
            "INSERT INTO ipk VALUES(?1, ?2, ?3) ON CONFLICT(id) DO NOTHING ON CONFLICT DO NOTHING",
        ]
        .iter()
        {
            assert_eq!(fd_kind(db, sql)?, 0);
        }
        match db.prepare("INSERT INTO wr(k, k, v, pad) VALUES(?1, ?2, ?3, ?4)") {
            Ok(st) => {
                assert!(matches!(st.plan.fast, None));
                checked_finish(st, db)?;
            }
            Err(_) => {}
        }
        let _ = db.exec(
            "BEGIN; INSERT INTO ipk VALUES(100, 1, 'seed'); INSERT INTO uq VALUES(100, 1, 'seed')",
        )?;
        // Certify uq unique index with one ordinary upsert.
        db.session.pager.fast_paths = false;
        let _ = db.exec("INSERT INTO uq VALUES(100, 0, 'seed') ON CONFLICT(id) DO NOTHING")?;
        db.session.pager.fast_paths = true;
        // WR insert (fresh + duplicate decline).
        assert!(fd_try_one(
            db,
            "INSERT INTO wr VALUES(?1, ?2, ?3)",
            &[
                OwnedVal::Text(vec![97]),
                OwnedVal::Int(10),
                OwnedVal::Text(vec![120, 121])
            ]
        )?);
        assert!(!fd_try_one(
            db,
            "INSERT INTO wr VALUES(?1, ?2, ?3)",
            &[
                OwnedVal::Text(vec![97]),
                OwnedVal::Int(10),
                OwnedVal::Text(vec![120, 121])
            ]
        )?);
        // WR upsert: miss + DO UPDATE + DO NOTHING.
        let q_wru = "INSERT INTO wr VALUES(?1, ?2, ?3) ON CONFLICT(k) DO UPDATE SET v = v + excluded.v, pad = excluded.pad";
        assert!(fd_try_one(
            db,
            q_wru,
            &[
                OwnedVal::Text(vec![98]),
                OwnedVal::Int(5),
                OwnedVal::Text(vec![112])
            ]
        )?);
        assert!(fd_try_one(
            db,
            q_wru,
            &[
                OwnedVal::Text(vec![98]),
                OwnedVal::Int(7),
                OwnedVal::Text(vec![113, 114])
            ]
        )?);
        assert!(fd_try_one(
            db,
            "INSERT INTO wr VALUES(?1, ?2, ?3) ON CONFLICT(k) DO NOTHING",
            &[
                OwnedVal::Text(vec![98]),
                OwnedVal::Int(99),
                OwnedVal::Text(vec![122])
            ]
        )?);
        assert_eq!(db.changes(), 0);
        // IPK upsert: miss + DO UPDATE + DO NOTHING.
        let q_ipku = "INSERT INTO ipk VALUES(?1, ?2, ?3) ON CONFLICT(id) DO UPDATE SET v = v + excluded.v, tag = excluded.tag";
        assert!(fd_try_one(
            db,
            q_ipku,
            &[
                OwnedVal::Int(10),
                OwnedVal::Int(3),
                OwnedVal::Text(vec![116])
            ]
        )?);
        assert!(db.last_insert_rowid() == 10 && db.changes() == 1);
        assert!(fd_try_one(
            db,
            q_ipku,
            &[
                OwnedVal::Int(10),
                OwnedVal::Int(4),
                OwnedVal::Text(vec![117, 118])
            ]
        )?);
        assert!(db.last_insert_rowid() == 10 && db.changes() == 1);
        assert!(fd_try_one(
            db,
            "INSERT INTO ipk VALUES(?1, ?2, ?3) ON CONFLICT(id) DO NOTHING",
            &[
                OwnedVal::Int(10),
                OwnedVal::Int(9),
                OwnedVal::Text(vec![119])
            ]
        )?);
        assert_eq!(db.changes(), 0);
        // Unique-index upsert: miss + DO UPDATE + DO NOTHING.
        let q_uqu = "INSERT INTO uq VALUES(?1, ?2, ?3) ON CONFLICT(id) DO UPDATE SET v = v + excluded.v, tag = excluded.tag";
        assert!(fd_try_one(
            db,
            q_uqu,
            &[
                OwnedVal::Int(50),
                OwnedVal::Int(2),
                OwnedVal::Text(vec![109])
            ]
        )?);
        let last_u = db.last_insert_rowid();
        assert!(last_u != 10 && db.changes() == 1);
        assert!(fd_try_one(
            db,
            q_uqu,
            &[
                OwnedVal::Int(50),
                OwnedVal::Int(8),
                OwnedVal::Text(vec![110, 111])
            ]
        )?);
        assert!(db.last_insert_rowid() == last_u && db.changes() == 1);
        assert!(fd_try_one(
            db,
            "INSERT INTO uq VALUES(?1, ?2, ?3) ON CONFLICT(id) DO NOTHING",
            &[
                OwnedVal::Int(50),
                OwnedVal::Int(99),
                OwnedVal::Text(vec![112])
            ]
        )?);
        assert_eq!(db.changes(), 0);
        // Trigger table declines at runtime without writing.
        assert!(!fd_try_one(
            db,
            "INSERT INTO tr VALUES(?1, ?2)",
            &[OwnedVal::Text(vec![97]), OwnedVal::Int(1)]
        )?);
        assert_eq!(connection_int(db, "SELECT count(*) FROM tr")?, 0);
        let _ = db.exec("COMMIT")?;
        assert_eq!(connection_int(db, "SELECT v FROM wr WHERE k = 'b'")?, 12);
        assert_eq!(connection_int(db, "SELECT v FROM ipk WHERE id = 10")?, 7);
        assert_eq!(connection_int(db, "SELECT v FROM uq WHERE id = 50")?, 10);
        assert!(fd_ok(db)?);
        Ok(())
    }
}

#[test]
fn fast_without_rowid_insert_matches_fast_paths_0_across_splits_collations_secondaries_and_edge_cases()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/wra", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/wrb", "")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        let ddl1 = "CREATE TABLE w(k TEXT PRIMARY KEY, v INT NOT NULL DEFAULT 7, pad TEXT DEFAULT 'd') WITHOUT ROWID; CREATE TABLE comp(a INT, b TEXT COLLATE NOCASE, c TEXT COLLATE RTRIM, v INT, PRIMARY KEY(a DESC, b ASC, c)) WITHOUT ROWID";
        let ddl2 = "CREATE TABLE ws(k TEXT PRIMARY KEY, v INT, u INT UNIQUE, pad TEXT) WITHOUT ROWID; CREATE INDEX ix_ws_v ON ws(v); CREATE INDEX ix_ws_vk ON ws(v DESC, pad); CREATE TABLE st(k TEXT PRIMARY KEY, v INT) STRICT, WITHOUT ROWID";
        for sql in [
            Str::lit("PRAGMA page_size = 512"),
            Str::lit("PRAGMA cache_size = 4"),
            ddl1.to_text(),
            ddl2.to_text(),
            Str::lit("BEGIN"),
        ]
        .iter()
        {
            let _ = a.exec(sql)?;
            let _ = b.exec(sql)?;
        }
        b.session.pager.fast_paths = false;
        let _ =
            a.exec("CREATE TABLE anchor(id INTEGER PRIMARY KEY); INSERT INTO anchor VALUES(42)")?;
        let _ =
            b.exec("CREATE TABLE anchor(id INTEGER PRIMARY KEY); INSERT INTO anchor VALUES(42)")?;
        let q_w = "INSERT INTO w VALUES(?1, ?2, ?3)";
        let mut sa = a.prepare(q_w)?;
        let mut sb = match b.prepare(q_w) {
            Ok(s) => s,
            Err(e) => {
                checked_finish(sa, a)?;
                return Err(e.into());
            }
        };
        let run1 = 'try_43: {
            let mut rng = Rng { state: 0x12345678 };
            for i in 1..140i64 {
                let key = if i <= 70 {
                    fd_key_bytes(b"s", i)
                } else {
                    fd_key_bytes(b"r", (rng.next() % 5000) as i64)
                };
                let pad = fd_word(4 + (i % 19) as u64);
                match fd_pair_step(
                    &mut sa,
                    a,
                    &mut sb,
                    b,
                    &[
                        OwnedVal::Text(key),
                        OwnedVal::Int(i * 3),
                        OwnedVal::Text(pad),
                    ],
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_43 Err(e),
                };
            }
            assert!(a.last_insert_rowid() == 42 && b.last_insert_rowid() == 42);
            match fd_pair_step(
                &mut sa,
                a,
                &mut sb,
                b,
                &[
                    OwnedVal::Text(fd_key_bytes(b"s", 1)),
                    OwnedVal::Int(1),
                    OwnedVal::Text(fd_word(2)),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_43 Err(e),
            };
            match fd_pair_step(
                &mut sa,
                a,
                &mut sb,
                b,
                &[OwnedVal::Null, OwnedVal::Int(1), OwnedVal::Text(Vec::new())],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_43 Err(e),
            };
            match fd_pair_step(
                &mut sa,
                a,
                &mut sb,
                b,
                &[
                    OwnedVal::Text(fd_key_bytes(b"n", 1)),
                    OwnedVal::Null,
                    OwnedVal::Text(Vec::new()),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_43 Err(e),
            };
            match fd_pair_step(
                &mut sa,
                a,
                &mut sb,
                b,
                &[
                    OwnedVal::Int(777),
                    OwnedVal::Text(vec![53, 48]),
                    OwnedVal::Int(99),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_43 Err(e),
            };
            match fd_pair_step(
                &mut sa,
                a,
                &mut sb,
                b,
                &[
                    OwnedVal::Text(fd_key_bytes(b"f", 1)),
                    OwnedVal::Real(12.0),
                    OwnedVal::Blob(vec![1, 2, 3]),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_43 Err(e),
            };
            match fd_pair_step(
                &mut sa,
                a,
                &mut sb,
                b,
                &[
                    OwnedVal::Text(fd_key_bytes(b"ov", 1)),
                    OwnedVal::Int(5),
                    OwnedVal::Text(fd_word(300)),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_43 Err(e),
            }
            Ok(())
        };
        let r1 = checked_finish(sa, a);
        checked_finish(sb, b)?;
        if let Err(e) = r1 {
            return Err(e.into());
        }
        if let Err(e) = run1 {
            return Err(e.into());
        }
        fd_pair_one(
            a,
            b,
            "INSERT OR IGNORE INTO w VALUES(?1, ?2, ?3)",
            &[
                OwnedVal::Text(fd_key_bytes(b"s", 1)),
                OwnedVal::Int(1),
                OwnedVal::Text(fd_word(2)),
            ],
        )?;
        fd_pair_one(
            a,
            b,
            "INSERT OR IGNORE INTO w VALUES(?1, ?2, ?3)",
            &[
                OwnedVal::Text(fd_key_bytes(b"n", 2)),
                OwnedVal::Null,
                OwnedVal::Text(Vec::new()),
            ],
        )?;
        fd_pair_one(
            a,
            b,
            "INSERT INTO w(k) VALUES(?1)",
            &[OwnedVal::Text(fd_key_bytes(b"def", 1))],
        )?;
        let q_c = "INSERT INTO comp VALUES(?1, ?2, ?3, ?4)";
        fd_pair_one(
            a,
            b,
            q_c,
            &[
                OwnedVal::Int(1),
                OwnedVal::Text(vec![65, 66]),
                OwnedVal::Text(vec![99, 32]),
                OwnedVal::Int(10),
            ],
        )?;
        fd_pair_one(
            a,
            b,
            q_c,
            &[
                OwnedVal::Int(1),
                OwnedVal::Text(vec![97, 98]),
                OwnedVal::Text(vec![99]),
                OwnedVal::Int(20),
            ],
        )?;
        fd_pair_one(
            a,
            b,
            q_c,
            &[
                OwnedVal::Int(2),
                OwnedVal::Text(vec![97, 98]),
                OwnedVal::Text(vec![99]),
                OwnedVal::Int(30),
            ],
        )?;
        fd_pair_one(
            a,
            b,
            q_c,
            &[
                OwnedVal::Int(1),
                OwnedVal::Text(vec![97, 99]),
                OwnedVal::Text(vec![99]),
                OwnedVal::Int(40),
            ],
        )?;
        let q_ws = "INSERT INTO ws VALUES(?1, ?2, ?3, ?4)";
        let mut ssa = a.prepare(q_ws)?;
        let mut ssb = match b.prepare(q_ws) {
            Ok(s) => s,
            Err(e) => {
                checked_finish(ssa, a)?;
                return Err(e.into());
            }
        };
        let run2 = 'try_44: {
            for i in 1..60i64 {
                let uval = if i % 7 == 0 {
                    OwnedVal::Null
                } else {
                    OwnedVal::Int(i)
                };
                match fd_pair_step(
                    &mut ssa,
                    a,
                    &mut ssb,
                    b,
                    &[
                        OwnedVal::Text(fd_key_bytes(b"k", i)),
                        OwnedVal::Int(i % 11),
                        uval,
                        OwnedVal::Text(fd_word(3 + (i % 8) as u64)),
                    ],
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_44 Err(e),
                };
            }
            match fd_pair_step(
                &mut ssa,
                a,
                &mut ssb,
                b,
                &[
                    OwnedVal::Text(fd_key_bytes(b"dup", 1)),
                    OwnedVal::Int(1),
                    OwnedVal::Int(5),
                    OwnedVal::Text(Vec::new()),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_44 Err(e),
            };
            match fd_pair_step(
                &mut ssa,
                a,
                &mut ssb,
                b,
                &[
                    OwnedVal::Text(fd_key_bytes(b"ov2", 1)),
                    OwnedVal::Int(1),
                    OwnedVal::Int(999),
                    OwnedVal::Text(fd_word(250)),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_44 Err(e),
            }
            Ok(())
        };
        let r2 = checked_finish(ssa, a);
        checked_finish(ssb, b)?;
        if let Err(e) = r2 {
            return Err(e.into());
        }
        if let Err(e) = run2 {
            return Err(e.into());
        }
        fd_pair_one(
            a,
            b,
            "INSERT INTO st VALUES(?1, ?2)",
            &[OwnedVal::Text(vec![97]), OwnedVal::Int(1)],
        )?;
        fd_pair_one(
            a,
            b,
            "INSERT INTO st VALUES(?1, ?2)",
            &[OwnedVal::Text(vec![98]), OwnedVal::Text(vec![120])],
        )?;
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(k || ':' || v || ':' || typeof(pad) || ':' || length(pad), ',') FROM w"
        )?);
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(a || ':' || b || ':' || c || ':' || v, ',') FROM comp"
        )?);
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(k || ':' || v || ':' || coalesce(u, -1), ',') FROM ws"
        )?);
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(k || ':' || v, ',') FROM st"
        )?);
        let _ = a.exec("ALTER TABLE w ADD COLUMN z INT DEFAULT 99")?;
        let _ = b.exec("ALTER TABLE w ADD COLUMN z INT DEFAULT 99")?;
        fd_pair_one(
            a,
            b,
            "INSERT INTO w(k, v) VALUES(?1, ?2)",
            &[OwnedVal::Text(fd_key_bytes(b"post", 1)), OwnedVal::Int(5)],
        )?;
        assert!(fd_same(a, b, "SELECT count(*) || ':' || sum(z) FROM w")?);
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
        assert!(fd_ok(a)? && fd_ok(b)?);
        Ok(())
    }
}

#[test]
fn fast_upsert_ipk_matches_fast_paths_0_across_insert_update_do_nothing_overflow_savepoint_and_fallback()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/uia", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/uib", "")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        let ddl1 = "CREATE TABLE u(id INTEGER PRIMARY KEY, v INT, tag TEXT); CREATE TABLE nn(id INTEGER PRIMARY KEY, v INT NOT NULL) STRICT";
        let ddl2 = "CREATE TABLE p(id INTEGER PRIMARY KEY); INSERT INTO p VALUES(1); CREATE TABLE ch(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id)); CREATE TABLE tr(id INTEGER PRIMARY KEY, v INT); CREATE TABLE lg(x INT); CREATE TRIGGER tr_u AFTER UPDATE ON tr BEGIN INSERT INTO lg VALUES(new.v); END";
        for sql in [
            Str::lit("PRAGMA page_size = 512"),
            Str::lit("PRAGMA cache_size = 4"),
            ddl1.to_text(),
            ddl2.to_text(),
            Str::lit("BEGIN"),
        ]
        .iter()
        {
            let _ = a.exec(sql)?;
            let _ = b.exec(sql)?;
        }
        b.session.pager.fast_paths = false;
        let q_u = "INSERT INTO u(id, v, tag) VALUES(?1, ?2, ?3) ON CONFLICT(id) DO UPDATE SET v = v + excluded.v, tag = excluded.tag";
        let mut sua = a.prepare(q_u)?;
        let mut sub = match b.prepare(q_u) {
            Ok(s) => s,
            Err(e) => {
                checked_finish(sua, a)?;
                return Err(e.into());
            }
        };
        let run = 'try_45: {
            for i in 1..61i64 {
                match fd_pair_step(
                    &mut sua,
                    a,
                    &mut sub,
                    b,
                    &[
                        OwnedVal::Int(i),
                        OwnedVal::Int(i * 10),
                        OwnedVal::Text(fd_word(4 + (i % 6) as u64)),
                    ],
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_45 Err(e),
                };
            }
            let mut rng = Rng { state: 0x9e3779b9 };
            for i in 1..160i64 {
                let id = (rng.next() % 120) as i64 + 1;
                let len = if i % 5 == 0 {
                    4 + (id % 6) as u64
                } else {
                    1 + (i % 35) as u64
                };
                match fd_pair_step(
                    &mut sua,
                    a,
                    &mut sub,
                    b,
                    &[
                        OwnedVal::Int(id),
                        OwnedVal::Int(i - 80),
                        OwnedVal::Text(fd_word(len)),
                    ],
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_45 Err(e),
                };
            }
            match fd_pair_step(
                &mut sua,
                a,
                &mut sub,
                b,
                &[OwnedVal::Null, OwnedVal::Int(5), OwnedVal::Text(fd_word(2))],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_45 Err(e),
            };
            match fd_pair_step(
                &mut sua,
                a,
                &mut sub,
                b,
                &[
                    OwnedVal::Int(0),
                    OwnedVal::Int(0),
                    OwnedVal::Text(Vec::new()),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_45 Err(e),
            };
            match fd_pair_step(
                &mut sua,
                a,
                &mut sub,
                b,
                &[
                    OwnedVal::Int(-50),
                    OwnedVal::Int(10),
                    OwnedVal::Text(fd_word(3)),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_45 Err(e),
            };
            match fd_pair_step(
                &mut sua,
                a,
                &mut sub,
                b,
                &[
                    OwnedVal::Int(i64::MIN),
                    OwnedVal::Int(i64::MAX),
                    OwnedVal::Text(fd_word(3)),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_45 Err(e),
            };
            match fd_pair_step(
                &mut sua,
                a,
                &mut sub,
                b,
                &[
                    OwnedVal::Int(i64::MIN),
                    OwnedVal::Int(1),
                    OwnedVal::Text(fd_word(4)),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_45 Err(e),
            };
            match fd_pair_step(
                &mut sua,
                a,
                &mut sub,
                b,
                &[
                    OwnedVal::Int(-50),
                    OwnedVal::Null,
                    OwnedVal::Text(fd_word(3)),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_45 Err(e),
            };
            match fd_pair_step(
                &mut sua,
                a,
                &mut sub,
                b,
                &[
                    OwnedVal::Int(-50),
                    OwnedVal::Int(5),
                    OwnedVal::Text(fd_word(3)),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_45 Err(e),
            };
            match fd_pair_step(
                &mut sua,
                a,
                &mut sub,
                b,
                &[
                    OwnedVal::Int(2),
                    OwnedVal::Int(1),
                    OwnedVal::Text(fd_word(600)),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_45 Err(e),
            };
            match fd_pair_step(
                &mut sua,
                a,
                &mut sub,
                b,
                &[
                    OwnedVal::Int(2),
                    OwnedVal::Int(1),
                    OwnedVal::Text(fd_word(4)),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_45 Err(e),
            };
            let _ = match a.exec("SAVEPOINT sp") {
                Ok(v) => v,
                Err(e) => break 'try_45 Err(e),
            };
            let _ = match b.exec("SAVEPOINT sp") {
                Ok(v) => v,
                Err(e) => break 'try_45 Err(e),
            };
            match fd_pair_step(
                &mut sua,
                a,
                &mut sub,
                b,
                &[
                    OwnedVal::Int(3),
                    OwnedVal::Int(500),
                    OwnedVal::Text(fd_word(12)),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_45 Err(e),
            };
            match fd_pair_step(
                &mut sua,
                a,
                &mut sub,
                b,
                &[
                    OwnedVal::Int(999),
                    OwnedVal::Int(1),
                    OwnedVal::Text(fd_word(5)),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_45 Err(e),
            };
            let _ = match a.exec("ROLLBACK TO sp; RELEASE sp") {
                Ok(v) => v,
                Err(e) => break 'try_45 Err(e),
            };
            let _ = match b.exec("ROLLBACK TO sp; RELEASE sp") {
                Ok(v) => v,
                Err(e) => break 'try_45 Err(e),
            };
            match fd_pair_step(
                &mut sua,
                a,
                &mut sub,
                b,
                &[
                    OwnedVal::Int(i64::MAX),
                    OwnedVal::Int(7),
                    OwnedVal::Text(fd_word(1)),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_45 Err(e),
            }
            Ok(())
        };
        let r1 = checked_finish(sua, a);
        checked_finish(sub, b)?;
        if let Err(e) = r1 {
            return Err(e.into());
        }
        if let Err(e) = run {
            return Err(e.into());
        }
        fd_pair_one(
            a,
            b,
            "INSERT INTO u(id, v, tag) VALUES(?1, ?2, ?3) ON CONFLICT(id) DO NOTHING",
            &[
                OwnedVal::Int(10),
                OwnedVal::Int(999),
                OwnedVal::Text(fd_word(3)),
            ],
        )?;
        assert!(a.changes() == 0 && b.changes() == 0);
        fd_pair_one(
            a,
            b,
            "INSERT INTO u(id, v, tag) VALUES(?1, ?2, ?3) ON CONFLICT(id) DO UPDATE SET v = v + ?4",
            &[
                OwnedVal::Int(1),
                OwnedVal::Int(0),
                OwnedVal::Text(Vec::new()),
                OwnedVal::Int(100),
            ],
        )?;
        fd_pair_one(
            a,
            b,
            "INSERT INTO u(id, v, tag) VALUES(?1, ?2, ?3) ON CONFLICT(id) DO UPDATE SET v = 1, v = 2",
            &[
                OwnedVal::Int(4),
                OwnedVal::Int(0),
                OwnedVal::Text(Vec::new()),
            ],
        )?;
        let q_nn = "INSERT INTO nn VALUES(?1, ?2) ON CONFLICT(id) DO UPDATE SET v = ?3";
        fd_pair_one(
            a,
            b,
            q_nn,
            &[OwnedVal::Int(1), OwnedVal::Int(10), OwnedVal::Int(20)],
        )?;
        fd_pair_one(
            a,
            b,
            q_nn,
            &[OwnedVal::Int(1), OwnedVal::Int(10), OwnedVal::Null],
        )?;
        fd_pair_one(
            a,
            b,
            q_nn,
            &[
                OwnedVal::Int(1),
                OwnedVal::Int(10),
                OwnedVal::Text(vec![120]),
            ],
        )?;
        let _ = a.exec("COMMIT; PRAGMA foreign_keys = ON; BEGIN; INSERT INTO ch VALUES(1, 1); INSERT INTO tr VALUES(1, 10)")?;
        let _ = b.exec("COMMIT; PRAGMA foreign_keys = ON; BEGIN; INSERT INTO ch VALUES(1, 1); INSERT INTO tr VALUES(1, 10)")?;
        fd_pair_one(
            a,
            b,
            "INSERT INTO ch VALUES(?1, ?2) ON CONFLICT(id) DO UPDATE SET pid = excluded.pid",
            &[OwnedVal::Int(1), OwnedVal::Int(99)],
        )?;
        fd_pair_one(
            a,
            b,
            "INSERT INTO tr VALUES(?1, ?2) ON CONFLICT(id) DO UPDATE SET v = excluded.v",
            &[OwnedVal::Int(1), OwnedVal::Int(25)],
        )?;
        assert!(!fd_try_one(
            a,
            q_u,
            &[OwnedVal::Null, OwnedVal::Int(8), OwnedVal::Text(fd_word(1))]
        )?);
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(s, ',') FROM (SELECT id || ':' || typeof(v) || ':' || coalesce(v,'N') || ':' || length(tag) AS s FROM u ORDER BY id)"
        )?);
        let _ = a.exec("INSERT INTO u(id, v, tag) VALUES(NULL, 8, 'a') ON CONFLICT(id) DO UPDATE SET v = v + excluded.v")?;
        let _ = b.exec("INSERT INTO u(id, v, tag) VALUES(NULL, 8, 'a') ON CONFLICT(id) DO UPDATE SET v = v + excluded.v")?;
        assert!(
            a.changes() == 1
                && b.changes() == 1
                && connection_int(a, "SELECT count(*) FROM u")?
                    == connection_int(b, "SELECT count(*) FROM u")?
        );
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(id || ':' || v, ',') FROM nn"
        )?);
        assert!(fd_same(a, b, "SELECT group_concat(x, ',') FROM lg")?);
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
        assert!(fd_ok(a)? && fd_ok(b)?);
        Ok(())
    }
}

#[test]
fn fast_upsert_unique_index_matches_fast_paths_0_across_nulls_desc_nocase_splits_alter_and_savepoint()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/uqa", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/uqb", "")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        let ddl = "CREATE TABLE u(id INT PRIMARY KEY, v INT, tag TEXT); CREATE TABLE nc(k TEXT COLLATE NOCASE, v INT); CREATE UNIQUE INDEX ix_nc ON nc(k DESC)";
        for sql in [
            Str::lit("PRAGMA page_size = 512"),
            Str::lit("PRAGMA cache_size = 4"),
            ddl.to_text(),
            Str::lit("BEGIN"),
        ]
        .iter()
        {
            let _ = a.exec(sql)?;
            let _ = b.exec(sql)?;
        }
        b.session.pager.fast_paths = false;
        let q_u = "INSERT INTO u(id, v, tag) VALUES(?1, ?2, ?3) ON CONFLICT(id) DO UPDATE SET v = v + excluded.v, tag = excluded.tag";
        let mut sua = a.prepare(q_u)?;
        let mut sub = match b.prepare(q_u) {
            Ok(s) => s,
            Err(e) => {
                checked_finish(sua, a)?;
                return Err(e.into());
            }
        };
        let run = 'try_46: {
            for i in 1..61i64 {
                match fd_pair_step(
                    &mut sua,
                    a,
                    &mut sub,
                    b,
                    &[
                        OwnedVal::Int(i),
                        OwnedVal::Int(i * 5),
                        OwnedVal::Text(fd_word(5 + (i % 7) as u64)),
                    ],
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_46 Err(e),
                };
            }
            let mut rng = Rng { state: 0xfeedface };
            for i in 1..180i64 {
                let id = (rng.next() % 120) as i64 + 1;
                let len = 2 + (i % 25) as u64;
                match fd_pair_step(
                    &mut sua,
                    a,
                    &mut sub,
                    b,
                    &[
                        OwnedVal::Int(id),
                        OwnedVal::Int(i),
                        OwnedVal::Text(fd_word(len)),
                    ],
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_46 Err(e),
                };
            }
            match fd_pair_step(
                &mut sua,
                a,
                &mut sub,
                b,
                &[
                    OwnedVal::Int(500),
                    OwnedVal::Int(1),
                    OwnedVal::Text(fd_word(600)),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_46 Err(e),
            };
            match fd_pair_step(
                &mut sua,
                a,
                &mut sub,
                b,
                &[
                    OwnedVal::Int(5),
                    OwnedVal::Int(1),
                    OwnedVal::Text(fd_word(600)),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_46 Err(e),
            };
            let _ = match a.exec("SAVEPOINT sp") {
                Ok(v) => v,
                Err(e) => break 'try_46 Err(e),
            };
            let _ = match b.exec("SAVEPOINT sp") {
                Ok(v) => v,
                Err(e) => break 'try_46 Err(e),
            };
            match fd_pair_step(
                &mut sua,
                a,
                &mut sub,
                b,
                &[
                    OwnedVal::Int(6),
                    OwnedVal::Int(999),
                    OwnedVal::Text(fd_word(15)),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_46 Err(e),
            };
            match fd_pair_step(
                &mut sua,
                a,
                &mut sub,
                b,
                &[
                    OwnedVal::Int(777),
                    OwnedVal::Int(9),
                    OwnedVal::Text(fd_word(8)),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_46 Err(e),
            };
            let _ = match a.exec("ROLLBACK TO sp; RELEASE sp") {
                Ok(v) => v,
                Err(e) => break 'try_46 Err(e),
            };
            let _ = match b.exec("ROLLBACK TO sp; RELEASE sp") {
                Ok(v) => v,
                Err(e) => break 'try_46 Err(e),
            };
            Ok(())
        };
        let r1 = checked_finish(sua, a);
        checked_finish(sub, b)?;
        if let Err(e) = r1 {
            return Err(e.into());
        }
        if let Err(e) = run {
            return Err(e.into());
        }
        fd_pair_one(
            a,
            b,
            "INSERT INTO u(id, v, tag) VALUES(?1, ?2, ?3) ON CONFLICT(id) DO NOTHING",
            &[
                OwnedVal::Int(15),
                OwnedVal::Int(1),
                OwnedVal::Text(fd_word(2)),
            ],
        )?;
        fd_pair_one(
            a,
            b,
            "INSERT INTO u(id, v, tag) VALUES(?1, ?2, ?3) ON CONFLICT DO UPDATE SET v = v + 1",
            &[
                OwnedVal::Int(15),
                OwnedVal::Int(1),
                OwnedVal::Text(fd_word(2)),
            ],
        )?;
        let q_nc = "INSERT INTO nc VALUES(?1, ?2) ON CONFLICT(k) DO UPDATE SET v = v + excluded.v";
        fd_pair_one(a, b, q_nc, &[OwnedVal::Null, OwnedVal::Int(1)])?;
        fd_pair_one(a, b, q_nc, &[OwnedVal::Null, OwnedVal::Int(2)])?;
        fd_pair_one(
            a,
            b,
            q_nc,
            &[OwnedVal::Text(vec![65, 98, 99]), OwnedVal::Int(10)],
        )?;
        fd_pair_one(
            a,
            b,
            q_nc,
            &[OwnedVal::Text(vec![97, 66, 99]), OwnedVal::Int(5)],
        )?;
        fd_pair_one(
            a,
            b,
            q_nc,
            &[OwnedVal::Text(vec![122, 122]), OwnedVal::Int(7)],
        )?;
        let _ = a.exec("ALTER TABLE u ADD COLUMN z INT DEFAULT 11")?;
        let _ = b.exec("ALTER TABLE u ADD COLUMN z INT DEFAULT 11")?;
        let q_u2 = "INSERT INTO u(id, v, tag) VALUES(?1, ?2, ?3) ON CONFLICT(id) DO UPDATE SET v = v + excluded.v";
        fd_pair_one(
            a,
            b,
            q_u2,
            &[
                OwnedVal::Int(1),
                OwnedVal::Int(3),
                OwnedVal::Text(fd_word(2)),
            ],
        )?;
        fd_pair_one(
            a,
            b,
            q_u2,
            &[
                OwnedVal::Int(888),
                OwnedVal::Int(4),
                OwnedVal::Text(fd_word(2)),
            ],
        )?;
        // i64::MAX rowid edge fallback on auto-assign (random rowid differs with mutation counter).
        let _ =
            a.exec("INSERT INTO u(rowid, id, v, tag) VALUES(9223372036854775807, 99999, 1, 'm')")?;
        let _ =
            b.exec("INSERT INTO u(rowid, id, v, tag) VALUES(9223372036854775807, 99999, 1, 'm')")?;
        assert!(!fd_try_one(
            a,
            q_u2,
            &[
                OwnedVal::Int(100000),
                OwnedVal::Int(2),
                OwnedVal::Text(fd_word(2))
            ]
        )?);
        let _ = a.exec("INSERT INTO u(id, v, tag) VALUES(100000, 2, 'ab') ON CONFLICT(id) DO UPDATE SET v = v + excluded.v")?;
        let _ = b.exec("INSERT INTO u(id, v, tag) VALUES(100000, 2, 'ab') ON CONFLICT(id) DO UPDATE SET v = v + excluded.v")?;
        assert!(a.changes() == 1 && b.changes() == 1 && a.total_changes() == b.total_changes());
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(s, ',') FROM (SELECT id || ':' || v || ':' || length(tag) || ':' || z AS s FROM u ORDER BY id)"
        )?);
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(s, ',') FROM (SELECT coalesce(k, 'N') || ':' || v AS s FROM nc ORDER BY rowid)"
        )?);
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
        assert!(fd_ok(a)? && fd_ok(b)?);
        Ok(())
    }
}

#[test]
fn fast_upsert_without_rowid_matches_fast_paths_0_across_composite_pk_desc_nocase_splits_and_overflow()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/uwa", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/uwb", "")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        let ddl = "CREATE TABLE anchor(id INTEGER PRIMARY KEY); INSERT INTO anchor VALUES(77); CREATE TABLE wr(k TEXT PRIMARY KEY, v INT, tag TEXT) WITHOUT ROWID; CREATE TABLE wc(a INT, b TEXT COLLATE NOCASE, v INT, PRIMARY KEY(a DESC, b ASC)) WITHOUT ROWID";
        for sql in [
            Str::lit("PRAGMA page_size = 512"),
            Str::lit("PRAGMA cache_size = 4"),
            ddl.to_text(),
            Str::lit("BEGIN"),
        ]
        .iter()
        {
            let _ = a.exec(sql)?;
            let _ = b.exec(sql)?;
        }
        b.session.pager.fast_paths = false;
        let q_u = "INSERT INTO wr(k, v, tag) VALUES(?1, ?2, ?3) ON CONFLICT(k) DO UPDATE SET v = v + excluded.v, tag = excluded.tag";
        let mut sua = a.prepare(q_u)?;
        let mut sub = match b.prepare(q_u) {
            Ok(s) => s,
            Err(e) => {
                checked_finish(sua, a)?;
                return Err(e.into());
            }
        };
        let run = 'try_47: {
            for i in 1..81i64 {
                match fd_pair_step(
                    &mut sua,
                    a,
                    &mut sub,
                    b,
                    &[
                        OwnedVal::Text(fd_key_bytes(b"k", i)),
                        OwnedVal::Int(i),
                        OwnedVal::Text(fd_word(4 + (i % 6) as u64)),
                    ],
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_47 Err(e),
                };
            }
            let mut rng = Rng { state: 0xcafebabe };
            for i in 1..200i64 {
                let k = (rng.next() % 140) as i64 + 1;
                let tag = if i % 7 == 0 {
                    OwnedVal::Blob(fd_word(4 + (k % 6) as u64))
                } else if i % 11 == 0 {
                    OwnedVal::Text(fd_word(4 + (k % 6) as u64))
                } else {
                    OwnedVal::Text(fd_word(1 + (i % 28) as u64))
                };
                match fd_pair_step(
                    &mut sua,
                    a,
                    &mut sub,
                    b,
                    &[
                        OwnedVal::Text(fd_key_bytes(b"k", k)),
                        OwnedVal::Int(i - 50),
                        tag,
                    ],
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_47 Err(e),
                };
            }
            assert!(a.last_insert_rowid() == 77 && b.last_insert_rowid() == 77);
            match fd_pair_step(
                &mut sua,
                a,
                &mut sub,
                b,
                &[
                    OwnedVal::Text(fd_key_bytes(b"big", 1)),
                    OwnedVal::Int(i64::MAX),
                    OwnedVal::Text(fd_word(2)),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_47 Err(e),
            };
            match fd_pair_step(
                &mut sua,
                a,
                &mut sub,
                b,
                &[
                    OwnedVal::Text(fd_key_bytes(b"big", 1)),
                    OwnedVal::Int(1),
                    OwnedVal::Text(fd_word(3)),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_47 Err(e),
            };
            match fd_pair_step(
                &mut sua,
                a,
                &mut sub,
                b,
                &[
                    OwnedVal::Text(fd_key_bytes(b"k", 2)),
                    OwnedVal::Null,
                    OwnedVal::Text(fd_word(2)),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_47 Err(e),
            };
            match fd_pair_step(
                &mut sua,
                a,
                &mut sub,
                b,
                &[
                    OwnedVal::Text(fd_key_bytes(b"k", 3)),
                    OwnedVal::Int(1),
                    OwnedVal::Text(fd_word(300)),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_47 Err(e),
            };
            match fd_pair_step(
                &mut sua,
                a,
                &mut sub,
                b,
                &[
                    OwnedVal::Text(fd_key_bytes(b"k", 3)),
                    OwnedVal::Int(1),
                    OwnedVal::Text(fd_word(2)),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_47 Err(e),
            };
            let _ = match a.exec("SAVEPOINT sp") {
                Ok(v) => v,
                Err(e) => break 'try_47 Err(e),
            };
            let _ = match b.exec("SAVEPOINT sp") {
                Ok(v) => v,
                Err(e) => break 'try_47 Err(e),
            };
            match fd_pair_step(
                &mut sua,
                a,
                &mut sub,
                b,
                &[
                    OwnedVal::Text(fd_key_bytes(b"k", 4)),
                    OwnedVal::Int(999),
                    OwnedVal::Text(fd_word(20)),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_47 Err(e),
            };
            match fd_pair_step(
                &mut sua,
                a,
                &mut sub,
                b,
                &[
                    OwnedVal::Text(fd_key_bytes(b"new", 1)),
                    OwnedVal::Int(5),
                    OwnedVal::Text(fd_word(5)),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_47 Err(e),
            };
            let _ = match a.exec("ROLLBACK TO sp; RELEASE sp") {
                Ok(v) => v,
                Err(e) => break 'try_47 Err(e),
            };
            let _ = match b.exec("ROLLBACK TO sp; RELEASE sp") {
                Ok(v) => v,
                Err(e) => break 'try_47 Err(e),
            };
            Ok(())
        };
        let r1 = checked_finish(sua, a);
        checked_finish(sub, b)?;
        if let Err(e) = r1 {
            return Err(e.into());
        }
        if let Err(e) = run {
            return Err(e.into());
        }
        fd_pair_one(
            a,
            b,
            "INSERT INTO wr(k, v, tag) VALUES(?1, ?2, ?3) ON CONFLICT(k) DO NOTHING",
            &[
                OwnedVal::Text(fd_key_bytes(b"k", 1)),
                OwnedVal::Int(1),
                OwnedVal::Text(fd_word(1)),
            ],
        )?;
        let q_c =
            "INSERT INTO wc VALUES(?1, ?2, ?3) ON CONFLICT(a, b) DO UPDATE SET v = v + excluded.v";
        fd_pair_one(
            a,
            b,
            q_c,
            &[
                OwnedVal::Int(10),
                OwnedVal::Text(vec![72, 105]),
                OwnedVal::Int(1),
            ],
        )?;
        fd_pair_one(
            a,
            b,
            q_c,
            &[
                OwnedVal::Int(10),
                OwnedVal::Text(vec![104, 73]),
                OwnedVal::Int(2),
            ],
        )?;
        fd_pair_one(
            a,
            b,
            q_c,
            &[
                OwnedVal::Int(5),
                OwnedVal::Text(vec![72, 105]),
                OwnedVal::Int(3),
            ],
        )?;
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(k || ':' || typeof(v) || ':' || coalesce(v,'N') || ':' || typeof(tag) || ':' || length(tag), ',') FROM wr"
        )?);
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(a || ':' || b || ':' || v, ',') FROM wc"
        )?);
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
        assert!(fd_ok(a)? && fd_ok(b)?);
        Ok(())
    }
}

pub fn fd_bytes(s: &str) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    for i in 0..s.len() as u64 {
        out.push(s.as_bytes()[i as usize]);
    }
    out
}

pub fn fd_expect_notnull(
    a: &mut Database,
    b: &mut Database,
    sql: &str,
    vals: &[OwnedVal],
) -> Result<(), Error> {
    let mut sa = a.prepare(sql)?;
    let mut sb = match b.prepare(sql) {
        Ok(st) => st,
        Err(e) => {
            checked_finish(sa, a)?;
            return Err(e);
        }
    };
    let res = 'try_48: {
        match fd_bind_all(&mut sa, vals) {
            Ok(v) => v,
            Err(e) => break 'try_48 Err(e),
        };
        match fd_bind_all(&mut sb, vals) {
            Ok(v) => v,
            Err(e) => break 'try_48 Err(e),
        };
        let ra = sa.step(a);
        let ea = a.session.pager.err_ext;
        let xa = sa.reset(a);
        let rb = sb.step(b);
        let eb = b.session.pager.err_ext;
        let xb = sb.reset(b);
        let ok_err = matches!(ra, Err(Error::Constraint)) && matches!(rb, Err(Error::Constraint));
        let ok_rst = matches!(xa, Err(Error::Constraint)) && matches!(xb, Err(Error::Constraint));
        let ok_ext = ea == EXT_CONSTRAINT_NOTNULL && eb == EXT_CONSTRAINT_NOTNULL;
        let ok_live = !matches!(a.session.pager.phase, Phase::Poisoned)
            && !matches!(b.session.pager.phase, Phase::Poisoned);
        let ok_cnt = a.changes() == b.changes()
            && a.total_changes() == b.total_changes()
            && a.last_insert_rowid() == b.last_insert_rowid();
        let ok_q = (match a.query("SELECT 1") {
            Ok(v) => v,
            Err(e) => break 'try_48 Err(e),
        })
        .rows
        .len()
            == 1
            && (match b.query("SELECT 1") {
                Ok(v) => v,
                Err(e) => break 'try_48 Err(e),
            })
            .rows
            .len()
                == 1;
        Ok(ok_err && ok_rst && ok_ext && ok_live && ok_cnt && ok_q)
    };
    let r1 = checked_finish(sa, a);
    checked_finish(sb, b)?;
    if let Err(e) = r1 {
        return Err(e);
    }
    match res {
        Ok(ok) => {
            {
                assert!(ok);
            };
            Ok(())
        }
        Err(e) => Err(e),
    }
}

#[test]
fn fast_upsert_enforces_not_null_when_excluded_column_is_omitted_nullable_default() -> TestResult {
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/nna", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/nnb", "")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        let ddl1 = "CREATE TABLE ui(id INTEGER PRIMARY KEY, opt INT, opt_d INT DEFAULT NULL, v INT NOT NULL); CREATE TABLE uis(id INTEGER PRIMARY KEY, opt INT, opt_d INT DEFAULT NULL, v INT NOT NULL) STRICT";
        let ddl2 = "CREATE TABLE uq(k TEXT UNIQUE, opt INT, opt_d INT DEFAULT NULL, v INT NOT NULL); CREATE TABLE uqs(k TEXT UNIQUE, opt INT, opt_d INT DEFAULT NULL, v INT NOT NULL) STRICT";
        let ddl3 = "CREATE TABLE uw(k TEXT PRIMARY KEY, opt INT, opt_d INT DEFAULT NULL, v INT NOT NULL) WITHOUT ROWID; CREATE TABLE uws(k TEXT PRIMARY KEY, opt INT, opt_d INT DEFAULT NULL, v INT NOT NULL) STRICT, WITHOUT ROWID";
        let seed = "BEGIN; INSERT INTO ui VALUES(1, 0, 0, 10); INSERT INTO uis VALUES(1, 0, 0, 10); INSERT INTO uq VALUES('a', 0, 0, 10); INSERT INTO uqs VALUES('a', 0, 0, 10); INSERT INTO uw VALUES('a', 0, 0, 10); INSERT INTO uws VALUES('a', 0, 0, 10)";
        for sql in [
            ddl1.to_text(),
            ddl2.to_text(),
            ddl3.to_text(),
            seed.to_text(),
        ]
        .iter()
        {
            let _ = a.exec(sql)?;
            let _ = b.exec(sql)?;
        }
        // Certify unique secondary indexes so .Unique executes fast_upsert_unique.
        a.session.pager.fast_paths = false;
        b.session.pager.fast_paths = false;
        let cert_nn = "INSERT INTO uq(k, v) VALUES('a', 10) ON CONFLICT(k) DO NOTHING; INSERT INTO uqs(k, v) VALUES('a', 10) ON CONFLICT(k) DO NOTHING";
        let _ = a.exec(cert_nn)?;
        let _ = b.exec(cert_nn)?;
        a.session.pager.fast_paths = true;
        for &sql in ["INSERT INTO ui(id, v) VALUES(?1, ?2) ON CONFLICT(id) DO UPDATE SET v = excluded.opt", "INSERT INTO ui(id, v) VALUES(?1, ?2) ON CONFLICT(id) DO UPDATE SET v = excluded.opt_d", "INSERT INTO uis(id, v) VALUES(?1, ?2) ON CONFLICT(id) DO UPDATE SET v = excluded.opt", "INSERT INTO uis(id, v) VALUES(?1, ?2) ON CONFLICT(id) DO UPDATE SET v = excluded.opt_d"].iter() {
assert_eq!(fd_kind(a, sql)?, 6);
let m0 = a.session.pager.mutation;
assert!(!fd_try_one(a, sql, &[OwnedVal::Int(1), OwnedVal::Int(20)])?);
assert!(a.session.pager.mutation == m0);
fd_expect_notnull(a, b, sql, &[OwnedVal::Int(1), OwnedVal::Int(20)])?;
}
        for &sql in [
            "INSERT INTO uq(k, v) VALUES(?1, ?2) ON CONFLICT(k) DO UPDATE SET v = excluded.opt",
            "INSERT INTO uq(k, v) VALUES(?1, ?2) ON CONFLICT(k) DO UPDATE SET v = excluded.opt_d",
            "INSERT INTO uqs(k, v) VALUES(?1, ?2) ON CONFLICT(k) DO UPDATE SET v = excluded.opt",
            "INSERT INTO uqs(k, v) VALUES(?1, ?2) ON CONFLICT(k) DO UPDATE SET v = excluded.opt_d",
            "INSERT INTO uw(k, v) VALUES(?1, ?2) ON CONFLICT(k) DO UPDATE SET v = excluded.opt",
            "INSERT INTO uw(k, v) VALUES(?1, ?2) ON CONFLICT(k) DO UPDATE SET v = excluded.opt_d",
            "INSERT INTO uws(k, v) VALUES(?1, ?2) ON CONFLICT(k) DO UPDATE SET v = excluded.opt",
            "INSERT INTO uws(k, v) VALUES(?1, ?2) ON CONFLICT(k) DO UPDATE SET v = excluded.opt_d",
        ]
        .iter()
        {
            assert_eq!(fd_kind(a, sql)?, 6);
            let m0 = a.session.pager.mutation;
            assert!(!fd_try_one(
                a,
                sql,
                &[OwnedVal::Text(fd_bytes("a")), OwnedVal::Int(20)]
            )?);
            assert!(a.session.pager.mutation == m0);
            fd_expect_notnull(
                a,
                b,
                sql,
                &[OwnedVal::Text(fd_bytes("a")), OwnedVal::Int(20)],
            )?;
        }
        // Explicitly supplying a non-null opt value still takes the fast path.
        assert!(fd_try_one(
            a,
            "INSERT INTO ui(id, opt, v) VALUES(?1, ?2, ?3) ON CONFLICT(id) DO UPDATE SET v = excluded.opt",
            &[OwnedVal::Int(1), OwnedVal::Int(42), OwnedVal::Int(20)]
        )?);
        let _ = b.exec("INSERT INTO ui(id, opt, v) VALUES(1, 42, 20) ON CONFLICT(id) DO UPDATE SET v = excluded.opt")?;
        // INSERT OR IGNORE ... ON CONFLICT DO UPDATE failing NOT NULL must abort, not ignore.
        for &sql in ["INSERT OR IGNORE INTO ui(id, v) VALUES(?1, ?2) ON CONFLICT(id) DO UPDATE SET v = NULL", "INSERT OR IGNORE INTO ui(id, v) VALUES(?1, ?2) ON CONFLICT(id) DO UPDATE SET v = excluded.opt"].iter() {
fd_expect_notnull(a, b, sql, &[OwnedVal::Int(1), OwnedVal::Int(20)])?;
}
        for &sql in ["INSERT OR IGNORE INTO uq(k, v) VALUES(?1, ?2) ON CONFLICT(k) DO UPDATE SET v = excluded.opt", "INSERT OR IGNORE INTO uw(k, v) VALUES(?1, ?2) ON CONFLICT(k) DO UPDATE SET v = excluded.opt"].iter() {
fd_expect_notnull(a, b, sql, &[OwnedVal::Text(fd_bytes("a")), OwnedVal::Int(20)])?;
}
        assert!(fd_same(a, b, "SELECT id || ':' || v FROM ui")?);
        assert!(fd_same(a, b, "SELECT id || ':' || v FROM uis")?);
        assert!(fd_same(a, b, "SELECT k || ':' || v FROM uq")?);
        assert!(fd_same(a, b, "SELECT k || ':' || v FROM uqs")?);
        assert!(fd_same(a, b, "SELECT k || ':' || v FROM uw")?);
        assert!(fd_same(a, b, "SELECT k || ':' || v FROM uws")?);
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
        assert!(fd_ok(a)? && fd_ok(b)?);
        Ok(())
    }
}

#[test]
fn fast_upsert_unique_index_rejects_rowid_alias_in_secondary_index_and_keeps_non_alias_unique_fast()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/ria", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/rib", "")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        let ddl1 = "CREATE TABLE u_hit(id INTEGER PRIMARY KEY, v INT, w INT); CREATE UNIQUE INDEX ix_uh ON u_hit(id, v); CREATE TABLE u_miss(id INTEGER PRIMARY KEY, v INT, w INT); CREATE UNIQUE INDEX ix_um ON u_miss(id, v)";
        let ddl2 = "CREATE TABLE u2_hit(id INTEGER PRIMARY KEY, v INT, w INT); CREATE UNIQUE INDEX ix_u2h ON u2_hit(v, id); CREATE TABLE u2_miss(id INTEGER PRIMARY KEY, v INT, w INT); CREATE UNIQUE INDEX ix_u2m ON u2_miss(v, id)";
        let ddl3 = "CREATE TABLE u3_hit(id INTEGER PRIMARY KEY, v INT); CREATE UNIQUE INDEX ix_u3h ON u3_hit(id); CREATE TABLE u3_miss(id INTEGER PRIMARY KEY, v INT); CREATE UNIQUE INDEX ix_u3m ON u3_miss(id)";
        let ddl4 = "CREATE TABLE u_ok(id INTEGER PRIMARY KEY, k TEXT UNIQUE, v INT)";
        let seed = "BEGIN; INSERT INTO u_hit VALUES(1, 10, 1); INSERT INTO u_miss VALUES(2, 10, 1); INSERT INTO u2_hit VALUES(1, 10, 1); INSERT INTO u2_miss VALUES(2, 10, 1); INSERT INTO u3_hit VALUES(1, 10); INSERT INTO u3_miss VALUES(2, 10); INSERT INTO u_ok VALUES(1, 'seed', 5)";
        for sql in [
            ddl1.to_text(),
            ddl2.to_text(),
            ddl3.to_text(),
            ddl4.to_text(),
            seed.to_text(),
        ]
        .iter()
        {
            let _ = a.exec(sql)?;
            let _ = b.exec(sql)?;
        }
        // Any unique secondary indexing rowid_alias must decline FastDml.
        for &sql in ["INSERT INTO u_hit(v, w) VALUES(?1, ?2) ON CONFLICT(id, v) DO UPDATE SET w = 99", "INSERT INTO u_hit(v, w) VALUES(?1, ?2) ON CONFLICT(id, v) DO NOTHING", "INSERT INTO u_hit(v, w) VALUES(?1, ?2) ON CONFLICT DO NOTHING", "INSERT INTO u2_hit(v, w) VALUES(?1, ?2) ON CONFLICT(v, id) DO UPDATE SET w = 99", "INSERT INTO u2_hit(v, w) VALUES(?1, ?2) ON CONFLICT(v, id) DO NOTHING", "INSERT INTO u3_hit(v) VALUES(?1) ON CONFLICT(id) DO NOTHING", "INSERT INTO u3_hit(v) VALUES(?1) ON CONFLICT DO UPDATE SET v = 99", "INSERT INTO u_ok(id, k, v) VALUES(?1, ?2, ?3) ON CONFLICT(k) DO UPDATE SET v = excluded.v", "INSERT INTO u_ok(k, v) VALUES(?1, ?2) ON CONFLICT(k) DO UPDATE SET v = excluded.id"].iter() {
assert_eq!(fd_kind(a, sql)?, 0);
}
        // Non-alias unique secondary on a rowid_alias table still plans as FastDml.Upsert(.Unique).
        let q_ok =
            "INSERT INTO u_ok(k, v) VALUES(?1, ?2) ON CONFLICT(k) DO UPDATE SET v = excluded.v";
        let st_ok = a.prepare(q_ok)?;
        let is_unique = match &st_ok.plan.fast {
            Some(FastDml::Upsert(up)) => matches!(up.kind, UpsertKind::Unique),
            _ => false,
        };
        checked_finish(st_ok, a)?;
        assert!(is_unique);
        // Certify all secondary indexes before parity checks.
        a.session.pager.fast_paths = false;
        b.session.pager.fast_paths = false;
        for &csql in [
            "INSERT INTO u_hit VALUES(1, 10, 0) ON CONFLICT(id, v) DO NOTHING",
            "INSERT INTO u_miss VALUES(2, 10, 0) ON CONFLICT(id, v) DO NOTHING",
            "INSERT INTO u2_hit VALUES(1, 10, 0) ON CONFLICT(v, id) DO NOTHING",
            "INSERT INTO u2_miss VALUES(2, 10, 0) ON CONFLICT(v, id) DO NOTHING",
            "INSERT INTO u3_hit VALUES(1, 0) ON CONFLICT DO NOTHING",
            "INSERT INTO u3_miss VALUES(2, 0) ON CONFLICT DO NOTHING",
            "INSERT INTO u_ok(k, v) VALUES('seed', 0) ON CONFLICT(k) DO NOTHING",
        ]
        .iter()
        {
            let _ = a.exec(csql)?;
            let _ = b.exec(csql)?;
        }
        a.session.pager.fast_paths = true;
        // Hit cases (id=1 present) and miss cases (id=2 present, no id=1).
        fd_pair_one(
            a,
            b,
            "INSERT INTO u_hit(v, w) VALUES(?1, ?2) ON CONFLICT(id, v) DO UPDATE SET w = 99",
            &[OwnedVal::Int(10), OwnedVal::Int(2)],
        )?;
        fd_pair_one(
            a,
            b,
            "INSERT INTO u_hit(v, w) VALUES(?1, ?2) ON CONFLICT(id, v) DO NOTHING",
            &[OwnedVal::Int(10), OwnedVal::Int(3)],
        )?;
        fd_pair_one(
            a,
            b,
            "INSERT INTO u_miss(v, w) VALUES(?1, ?2) ON CONFLICT(id, v) DO NOTHING",
            &[OwnedVal::Int(10), OwnedVal::Int(2)],
        )?;
        fd_pair_one(
            a,
            b,
            "INSERT INTO u2_hit(v, w) VALUES(?1, ?2) ON CONFLICT(v, id) DO UPDATE SET w = 99",
            &[OwnedVal::Int(10), OwnedVal::Int(2)],
        )?;
        fd_pair_one(
            a,
            b,
            "INSERT INTO u2_hit(v, w) VALUES(?1, ?2) ON CONFLICT(v, id) DO NOTHING",
            &[OwnedVal::Int(10), OwnedVal::Int(3)],
        )?;
        fd_pair_one(
            a,
            b,
            "INSERT INTO u2_miss(v, w) VALUES(?1, ?2) ON CONFLICT(v, id) DO NOTHING",
            &[OwnedVal::Int(10), OwnedVal::Int(2)],
        )?;
        fd_pair_one(
            a,
            b,
            "INSERT INTO u3_hit(v) VALUES(?1) ON CONFLICT DO UPDATE SET v = 99",
            &[OwnedVal::Int(20)],
        )?;
        fd_pair_one(
            a,
            b,
            "INSERT INTO u3_miss(v) VALUES(?1) ON CONFLICT DO NOTHING",
            &[OwnedVal::Int(20)],
        )?;
        // Verify fast_upsert_unique still handles u_ok miss and hit directly.
        assert!(fd_try_one(
            a,
            q_ok,
            &[OwnedVal::Text(fd_bytes("k2")), OwnedVal::Int(11)]
        )?);
        assert!(fd_try_one(
            a,
            q_ok,
            &[OwnedVal::Text(fd_bytes("k2")), OwnedVal::Int(22)]
        )?);
        let _ = b.exec(
            "INSERT INTO u_ok(k, v) VALUES('k2', 11) ON CONFLICT(k) DO UPDATE SET v = excluded.v",
        )?;
        let _ = b.exec(
            "INSERT INTO u_ok(k, v) VALUES('k2', 22) ON CONFLICT(k) DO UPDATE SET v = excluded.v",
        )?;
        assert!(fd_is(
            &fd_text(
                a,
                "SELECT group_concat(id || ':' || v || ':' || w, ',') FROM (SELECT id, v, w FROM u_hit ORDER BY id)"
            )?,
            b"1:10:1,2:10:2,3:10:3"
        ));
        assert!(fd_is(
            &fd_text(
                a,
                "SELECT group_concat(id || ':' || v || ':' || w, ',') FROM (SELECT id, v, w FROM u_miss ORDER BY id)"
            )?,
            b"2:10:1,3:10:2"
        ));
        for &tbl in ["u_hit", "u_miss", "u2_hit", "u2_miss"].iter() {
            assert!(fd_same(
                a,
                b,
                &Str::from(format!(
                    "SELECT group_concat(id || ':' || v || ':' || w, ',') FROM (SELECT id, v, w FROM {tbl} ORDER BY id)"
                ))
            )?);
        }
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(id || ':' || v, ',') FROM (SELECT id, v FROM u3_hit ORDER BY id)"
        )?);
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(id || ':' || v, ',') FROM (SELECT id, v FROM u3_miss ORDER BY id)"
        )?);
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(id || ':' || k || ':' || v, ',') FROM (SELECT id, k, v FROM u_ok ORDER BY id)"
        )?);
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
        assert!(fd_ok(a)? && fd_ok(b)?);
        Ok(())
    }
}

#[test]
fn fast_upsert_excluded_re_coerces_i64_min_boundary_real_text_matching_fast_paths_0() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/b3a", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/b3b", "")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        let ddl1 = "CREATE TABLE ui(id INTEGER PRIMARY KEY, v INT); CREATE TABLE un(id INTEGER PRIMARY KEY, v NUMERIC); CREATE TABLE ud1(id INTEGER PRIMARY KEY, v INT DEFAULT '-9223372036854775808.0'); CREATE TABLE ud2(id INTEGER PRIMARY KEY, v INT DEFAULT '-9223372036854775809')";
        let ddl2 = "CREATE TABLE uq(k TEXT UNIQUE, v INT); CREATE TABLE uw(k TEXT PRIMARY KEY, v INT) WITHOUT ROWID";
        let seed = "BEGIN; INSERT INTO ui VALUES(1, 0),(2, 0),(3, 0),(4, 0),(5, 0),(6, 0),(7, 0); INSERT INTO un VALUES(1, 0); INSERT INTO ud1 VALUES(1, 0); INSERT INTO ud2 VALUES(1, 0); INSERT INTO uq VALUES('a', 0); INSERT INTO uw VALUES('a', 0)";
        for sql in [ddl1.to_text(), ddl2.to_text(), seed.to_text()].iter() {
            let _ = a.exec(sql)?;
            let _ = b.exec(sql)?;
        }
        a.session.pager.fast_paths = false;
        b.session.pager.fast_paths = false;
        let _ = a.exec("INSERT INTO uq VALUES('a', 0) ON CONFLICT(k) DO NOTHING")?;
        let _ = b.exec("INSERT INTO uq VALUES('a', 0) ON CONFLICT(k) DO NOTHING")?;
        a.session.pager.fast_paths = true;
        let q_ui = "INSERT INTO ui VALUES(?1, ?2) ON CONFLICT(id) DO UPDATE SET v = excluded.v";
        assert_eq!(fd_kind(a, q_ui)?, 6);
        assert_eq!(
            fd_kind(
                a,
                "INSERT INTO ud1(id) VALUES(?1) ON CONFLICT(id) DO UPDATE SET v = excluded.v"
            )?,
            6
        );
        // Bound text cases: -2^63 as real string, -2^63 - 1, -0.0, 1.0, and miss (no conflict).
        assert!(fd_try_one(
            a,
            q_ui,
            &[
                OwnedVal::Int(1),
                OwnedVal::Text(fd_bytes("-9223372036854775808.0"))
            ]
        )?);
        let _ = b.exec("INSERT INTO ui VALUES(1, '-9223372036854775808.0') ON CONFLICT(id) DO UPDATE SET v = excluded.v")?;
        fd_pair_one(
            a,
            b,
            q_ui,
            &[
                OwnedVal::Int(2),
                OwnedVal::Text(fd_bytes("-9223372036854775809")),
            ],
        )?;
        fd_pair_one(
            a,
            b,
            q_ui,
            &[OwnedVal::Int(3), OwnedVal::Text(fd_bytes("-0.0"))],
        )?;
        fd_pair_one(
            a,
            b,
            q_ui,
            &[OwnedVal::Int(4), OwnedVal::Text(fd_bytes("1.0"))],
        )?;
        fd_pair_one(
            a,
            b,
            q_ui,
            &[
                OwnedVal::Int(99),
                OwnedVal::Text(fd_bytes("-9223372036854775808.0")),
            ],
        )?;
        // Literal cases.
        fd_pair_one(
            a,
            b,
            "INSERT INTO ui VALUES(5, '-9223372036854775808.0') ON CONFLICT(id) DO UPDATE SET v = excluded.v",
            &[],
        )?;
        fd_pair_one(
            a,
            b,
            "INSERT INTO ui VALUES(6, '-9223372036854775809') ON CONFLICT(id) DO UPDATE SET v = excluded.v",
            &[],
        )?;
        // Bound RHS parameter (single-pass .Text affinity stays real).
        fd_pair_one(
            a,
            b,
            "INSERT INTO ui VALUES(?1, 0) ON CONFLICT(id) DO UPDATE SET v = ?2",
            &[
                OwnedVal::Int(7),
                OwnedVal::Text(fd_bytes("-9223372036854775808.0")),
            ],
        )?;
        // NUMERIC affinity, DEFAULT cases, .Unique, and .Wr.
        fd_pair_one(
            a,
            b,
            "INSERT INTO un VALUES(?1, ?2) ON CONFLICT(id) DO UPDATE SET v = excluded.v",
            &[
                OwnedVal::Int(1),
                OwnedVal::Text(fd_bytes("-9223372036854775808.0")),
            ],
        )?;
        fd_pair_one(
            a,
            b,
            "INSERT INTO ud1(id) VALUES(?1) ON CONFLICT(id) DO UPDATE SET v = excluded.v",
            &[OwnedVal::Int(1)],
        )?;
        fd_pair_one(
            a,
            b,
            "INSERT INTO ud2(id) VALUES(?1) ON CONFLICT(id) DO UPDATE SET v = excluded.v",
            &[OwnedVal::Int(1)],
        )?;
        fd_pair_one(
            a,
            b,
            "INSERT INTO uq VALUES(?1, ?2) ON CONFLICT(k) DO UPDATE SET v = excluded.v",
            &[
                OwnedVal::Text(fd_bytes("a")),
                OwnedVal::Text(fd_bytes("-9223372036854775808.0")),
            ],
        )?;
        fd_pair_one(
            a,
            b,
            "INSERT INTO uw VALUES(?1, ?2) ON CONFLICT(k) DO UPDATE SET v = excluded.v",
            &[
                OwnedVal::Text(fd_bytes("a")),
                OwnedVal::Text(fd_bytes("-9223372036854775808.0")),
            ],
        )?;
        assert!(fd_is(
            &fd_typeof(a, "SELECT typeof(v) FROM ui WHERE id = 1")?,
            b"integer"
        ));
        assert!(fd_is(
            &fd_typeof(a, "SELECT typeof(v) FROM ui WHERE id = 2")?,
            b"integer"
        ));
        assert!(fd_is(
            &fd_typeof(a, "SELECT typeof(v) FROM ui WHERE id = 3")?,
            b"real"
        ));
        assert!(fd_is(
            &fd_typeof(a, "SELECT typeof(v) FROM ui WHERE id = 4")?,
            b"integer"
        ));
        assert!(fd_is(
            &fd_typeof(a, "SELECT typeof(v) FROM ui WHERE id = 5")?,
            b"integer"
        ));
        assert!(fd_is(
            &fd_typeof(a, "SELECT typeof(v) FROM ui WHERE id = 6")?,
            b"integer"
        ));
        assert!(fd_is(
            &fd_typeof(a, "SELECT typeof(v) FROM ui WHERE id = 99")?,
            b"real"
        ));
        assert!(fd_is(
            &fd_typeof(a, "SELECT typeof(v) FROM un WHERE id = 1")?,
            b"integer"
        ));
        assert!(fd_is(
            &fd_typeof(a, "SELECT typeof(v) FROM ud1 WHERE id = 1")?,
            b"integer"
        ));
        assert!(fd_is(
            &fd_typeof(a, "SELECT typeof(v) FROM ud2 WHERE id = 1")?,
            b"integer"
        ));
        assert!(fd_is(
            &fd_typeof(a, "SELECT typeof(v) FROM uq WHERE k = 'a'")?,
            b"integer"
        ));
        assert!(fd_is(
            &fd_typeof(a, "SELECT typeof(v) FROM uw WHERE k = 'a'")?,
            b"integer"
        ));
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(id || ':' || typeof(v) || ':' || v, ',') FROM (SELECT id, v FROM ui ORDER BY id)"
        )?);
        assert!(fd_same(a, b, "SELECT typeof(v) || ':' || v FROM un")?);
        assert!(fd_same(a, b, "SELECT typeof(v) || ':' || v FROM ud1")?);
        assert!(fd_same(a, b, "SELECT typeof(v) || ':' || v FROM ud2")?);
        assert!(fd_same(a, b, "SELECT typeof(v) || ':' || v FROM uq")?);
        assert!(fd_same(a, b, "SELECT typeof(v) || ':' || v FROM uw")?);
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
        assert!(fd_ok(a)? && fd_ok(b)?);
        Ok(())
    }
}

#[test]
fn fast_wrinsert_and_upsert_direct_edge_paths_no_op_mutation_arith_overflow_and_clock_default()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/ena", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let ddl1 = "CREATE TABLE wr(k TEXT PRIMARY KEY, v INT) WITHOUT ROWID; CREATE TABLE wr2(k TEXT PRIMARY KEY, v INT, u INT UNIQUE) WITHOUT ROWID; CREATE INDEX ix_wr2_v ON wr2(v)";
        let ddl2 = "CREATE TABLE ipk(id INTEGER PRIMARY KEY, x INT, y INT, v INT); CREATE TABLE clk(k TEXT PRIMARY KEY, ts TEXT DEFAULT CURRENT_TIMESTAMP) WITHOUT ROWID; CREATE TABLE clku(id INTEGER PRIMARY KEY, v INT, ts TEXT DEFAULT CURRENT_TIMESTAMP)";
        for sql in [ddl1.to_text(), ddl2.to_text(), Str::lit("BEGIN")].iter() {
            let _ = a.exec(sql)?;
        }
        // Clock defaults decline fast path.
        assert_eq!(fd_kind(a, "INSERT INTO clk(k) VALUES(?1)")?, 0);
        assert_eq!(
            fd_kind(a, "INSERT INTO clk(k) VALUES(?1) ON CONFLICT(k) DO NOTHING")?,
            0
        );
        assert_eq!(
            fd_kind(
                a,
                "INSERT INTO clku(id, v) VALUES(?1, ?2) ON CONFLICT(id) DO UPDATE SET v = excluded.v"
            )?,
            0
        );
        // Certify wr2 unique secondary index before calling fd_try_one directly.
        a.session.pager.fast_paths = false;
        let _ = a.exec("INSERT INTO wr2 VALUES('k0', 1, 100)")?;
        a.session.pager.fast_paths = true;
        assert!(fd_try_one(
            a,
            "INSERT INTO wr2 VALUES(?1, ?2, ?3)",
            &[
                OwnedVal::Text(fd_bytes("k1")),
                OwnedVal::Int(2),
                OwnedVal::Int(101)
            ]
        )?);
        assert!(!fd_try_one(
            a,
            "INSERT INTO wr2 VALUES(?1, ?2, ?3)",
            &[
                OwnedVal::Text(fd_bytes("k2")),
                OwnedVal::Int(3),
                OwnedVal::Int(101)
            ]
        )?);
        // INSERT OR IGNORE INTO wr conflict returns Ok(true) with changes=0 and last_insert_rowid unchanged.
        let _ = a.exec("INSERT INTO ipk VALUES(50, 1, 2, 10)")?;
        assert!(fd_try_one(
            a,
            "INSERT INTO wr VALUES(?1, ?2)",
            &[OwnedVal::Text(fd_bytes("a")), OwnedVal::Int(1)]
        )?);
        assert!(fd_try_one(
            a,
            "INSERT OR IGNORE INTO wr VALUES(?1, ?2)",
            &[OwnedVal::Text(fd_bytes("a")), OwnedVal::Int(99)]
        )?);
        assert!(a.changes() == 0 && a.last_insert_rowid() == 50);
        // IPK auto-assign (NULL) append and explicit id > last append.
        let q_ipk =
            "INSERT INTO ipk VALUES(?1, ?2, ?3, ?4) ON CONFLICT(id) DO UPDATE SET v = excluded.v";
        assert!(fd_try_one(
            a,
            q_ipk,
            &[
                OwnedVal::Null,
                OwnedVal::Int(0),
                OwnedVal::Int(0),
                OwnedVal::Int(11)
            ]
        )?);
        assert!(a.last_insert_rowid() == 51 && a.changes() == 1);
        assert!(fd_try_one(
            a,
            q_ipk,
            &[
                OwnedVal::Int(100),
                OwnedVal::Int(0),
                OwnedVal::Int(0),
                OwnedVal::Int(12)
            ]
        )?);
        assert!(a.last_insert_rowid() == 100 && a.changes() == 1);
        // DO UPDATE no-op (SET v = v): changes() == 1, total_changes() += 1, pager.mutation unchanged.
        let rev_before = a.session.pager.mutation;
        let tot_before = a.total_changes();
        assert!(fd_try_one(
            a,
            "INSERT INTO ipk VALUES(?1, ?2, ?3, ?4) ON CONFLICT(id) DO UPDATE SET v = v",
            &[
                OwnedVal::Int(100),
                OwnedVal::Int(0),
                OwnedVal::Int(0),
                OwnedVal::Int(999)
            ]
        )?);
        assert!(
            a.changes() == 1
                && a.total_changes() == tot_before + 1
                && a.session.pager.mutation == rev_before
        );
        // Corrupt non-int trailing rowid in fd_sec_trailing_rowid fails with Corrupt.
        let bad_rec: Vec<u8> = vec![3, 1, 0, 5];
        assert!(matches!(
            fd_sec_trailing_rowid(&bad_rec, 2, &mut a.session.exec.decode.right),
            Err(Error::Corrupt)
        ));
        let _ = a.exec("COMMIT")?;
        assert!(fd_ok(a)?);
        // Subtraction and multiplication overflow parity on fresh matched connections.
        {
            let oa = Database::open_writer("/enoa", "")?;
            let mut oa_scope = Scoped::new(oa, Database::close);
            let oa = &mut *oa_scope;
            let ob = Database::open_writer("/enob", "")?;
            let mut ob_scope = Scoped::new(ob, Database::close);
            let ob = &mut *ob_scope;
            let oseed = "CREATE TABLE ipk(id INTEGER PRIMARY KEY, x INT, y INT, v INT); BEGIN; INSERT INTO ipk VALUES(200, -9223372036854775808, 1, 0),(201, 9223372036854775807, 2, 0),(202, -9223372036854775808, -1, 0),(203, -9223372036854775808, 10000, 0)";
            let _ = oa.exec(oseed)?;
            let _ = ob.exec(oseed)?;
            ob.session.pager.fast_paths = false;
            fd_pair_one(
                oa,
                ob,
                "INSERT INTO ipk VALUES(?1, 0, 0, 0) ON CONFLICT(id) DO UPDATE SET v = x - y",
                &[OwnedVal::Int(200)],
            )?;
            fd_pair_one(
                oa,
                ob,
                "INSERT INTO ipk VALUES(?1, 0, 0, 0) ON CONFLICT(id) DO UPDATE SET v = x * y",
                &[OwnedVal::Int(201)],
            )?;
            fd_pair_one(
                oa,
                ob,
                "INSERT INTO ipk VALUES(?1, 0, 0, 0) ON CONFLICT(id) DO UPDATE SET v = x * y",
                &[OwnedVal::Int(202)],
            )?;
            fd_pair_one(
                oa,
                ob,
                "INSERT INTO ipk VALUES(?1, 0, 0, 0) ON CONFLICT(id) DO UPDATE SET v = x - y",
                &[OwnedVal::Int(203)],
            )?;
            assert!(fd_is(
                &fd_typeof(oa, "SELECT typeof(v) FROM ipk WHERE id = 200")?,
                b"integer"
            ));
            assert!(fd_is(
                &fd_typeof(oa, "SELECT typeof(v) FROM ipk WHERE id = 201")?,
                b"real"
            ));
            assert!(fd_is(
                &fd_typeof(oa, "SELECT typeof(v) FROM ipk WHERE id = 202")?,
                b"real"
            ));
            assert!(fd_is(
                &fd_typeof(oa, "SELECT typeof(v) FROM ipk WHERE id = 203")?,
                b"real"
            ));
            assert!(fd_same(
                oa,
                ob,
                "SELECT group_concat(id || ':' || typeof(v) || ':' || v, ',') FROM (SELECT id, v FROM ipk ORDER BY id)"
            )?);
            let _ = oa.exec("COMMIT")?;
            let _ = ob.exec("COMMIT")?;
            assert!(fd_ok(oa)? && fd_ok(ob)?);
            Ok(())
        }
    }
}

#[test]
fn fast_wrinsert_and_upsert_preserve_tracked_class_histograms_like_fast_paths_0() -> TestResult {
    {
        let _fs = MemRoot::new();

        let ddl = "CREATE TABLE w(id INTEGER PRIMARY KEY, kind INT, score INT); CREATE TABLE uq(k TEXT PRIMARY KEY, kind INT, score INT); CREATE TABLE wr(k TEXT PRIMARY KEY, kind INT, score INT) WITHOUT ROWID";
        for &path in ["/ha", "/hb"].iter() {
            let db = Database::open_writer(path, "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec(ddl)?;
            let _ = db.exec("BEGIN")?;
            for i in 1..11i64 {
                let _ = db.exec(&Str::from(format!(
                    "INSERT INTO w VALUES({i}, {}, {})",
                    i % 5,
                    i * 10
                )))?;
                let _ = db.exec(&Str::from(format!(
                    "INSERT INTO uq VALUES('k{i}', {}, {})",
                    i % 5,
                    i * 10
                )))?;
                let _ = db.exec(&Str::from(format!(
                    "INSERT INTO wr VALUES('k{i}', {}, {})",
                    i % 5,
                    i * 10
                )))?;
            }
            let _ = db.exec("COMMIT")?;
        }
        let a = Database::open_writer("/ha", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/hb", "")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        let _ = a.exec("BEGIN")?;
        let _ = b.exec("BEGIN")?;
        assert_eq!(fd_w_classes(a, b, 3)?, 6 * CLASS_BUCKETS);
        // Certify uq unique secondary index before fast execution.
        a.session.pager.fast_paths = false;
        b.session.pager.fast_paths = false;
        let _ = a.exec("INSERT INTO uq VALUES('k1', 1, 10) ON CONFLICT(k) DO NOTHING")?;
        let _ = b.exec("INSERT INTO uq VALUES('k1', 1, 10) ON CONFLICT(k) DO NOTHING")?;
        a.session.pager.fast_paths = true;
        // Fast WR insert (fresh row).
        assert!(fd_try_one(
            a,
            "INSERT INTO wr VALUES(?1, ?2, ?3)",
            &[
                OwnedVal::Text(fd_bytes("k11")),
                OwnedVal::Int(7),
                OwnedVal::Int(110)
            ]
        )?);
        let _ = b.exec("INSERT INTO wr VALUES('k11', 7, 110)")?;
        // Fast IPK upsert (insert, update, NULL, return to int).
        let q_w = "INSERT INTO w VALUES(?1, ?2, ?3) ON CONFLICT(id) DO UPDATE SET kind = excluded.kind, score = score + excluded.score";
        assert!(fd_try_one(
            a,
            q_w,
            &[OwnedVal::Int(11), OwnedVal::Int(3), OwnedVal::Int(50)]
        )?);
        assert!(fd_try_one(
            a,
            q_w,
            &[OwnedVal::Int(1), OwnedVal::Null, OwnedVal::Int(5)]
        )?);
        assert!(fd_try_one(
            a,
            q_w,
            &[OwnedVal::Int(1), OwnedVal::Int(9), OwnedVal::Int(5)]
        )?);
        let _ = b.exec("INSERT INTO w VALUES(11, 3, 50) ON CONFLICT(id) DO UPDATE SET kind = excluded.kind, score = score + excluded.score")?;
        let _ = b.exec("INSERT INTO w VALUES(1, NULL, 5) ON CONFLICT(id) DO UPDATE SET kind = excluded.kind, score = score + excluded.score")?;
        let _ = b.exec("INSERT INTO w VALUES(1, 9, 5) ON CONFLICT(id) DO UPDATE SET kind = excluded.kind, score = score + excluded.score")?;
        // Fast Unique upsert (insert, update).
        let q_u = "INSERT INTO uq VALUES(?1, ?2, ?3) ON CONFLICT(k) DO UPDATE SET kind = excluded.kind, score = score + excluded.score";
        assert!(fd_try_one(
            a,
            q_u,
            &[
                OwnedVal::Text(fd_bytes("k11")),
                OwnedVal::Int(4),
                OwnedVal::Int(60)
            ]
        )?);
        assert!(fd_try_one(
            a,
            q_u,
            &[
                OwnedVal::Text(fd_bytes("k2")),
                OwnedVal::Int(8),
                OwnedVal::Int(10)
            ]
        )?);
        let _ = b.exec("INSERT INTO uq VALUES('k11', 4, 60) ON CONFLICT(k) DO UPDATE SET kind = excluded.kind, score = score + excluded.score")?;
        let _ = b.exec("INSERT INTO uq VALUES('k2', 8, 10) ON CONFLICT(k) DO UPDATE SET kind = excluded.kind, score = score + excluded.score")?;
        // Fast WR upsert (update).
        let q_wr = "INSERT INTO wr VALUES(?1, ?2, ?3) ON CONFLICT(k) DO UPDATE SET kind = excluded.kind, score = score + excluded.score";
        assert!(fd_try_one(
            a,
            q_wr,
            &[
                OwnedVal::Text(fd_bytes("k3")),
                OwnedVal::Null,
                OwnedVal::Int(20)
            ]
        )?);
        let _ = b.exec("INSERT INTO wr VALUES('k3', NULL, 20) ON CONFLICT(k) DO UPDATE SET kind = excluded.kind, score = score + excluded.score")?;
        assert_eq!(fd_w_classes(a, b, 3)?, 6 * CLASS_BUCKETS);
        // Writing a REAL value retires that column's histogram identically on both connections.
        fd_pair_one(
            a,
            b,
            q_wr,
            &[
                OwnedVal::Text(fd_bytes("k4")),
                OwnedVal::Real(1.5),
                OwnedVal::Int(1),
            ],
        )?;
        assert_eq!(fd_w_classes(a, b, 3)?, 5 * CLASS_BUCKETS);
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
        assert!(fd_ok(a)? && fd_ok(b)?);
        Ok(())
    }
}

pub fn fd_expect_reslimit(
    a: &mut Database,
    b: &mut Database,
    sql: &str,
    vals: &[OwnedVal],
) -> Result<(), Error> {
    let mut sa = a.prepare(sql)?;
    let mut sb = match b.prepare(sql) {
        Ok(st) => st,
        Err(e) => {
            checked_finish(sa, a)?;
            return Err(e);
        }
    };
    let res = 'try_49: {
        match fd_bind_all(&mut sa, vals) {
            Ok(v) => v,
            Err(e) => break 'try_49 Err(e),
        };
        match fd_bind_all(&mut sb, vals) {
            Ok(v) => v,
            Err(e) => break 'try_49 Err(e),
        };
        let ra = sa.step(a);
        let ea = a.session.pager.err_ext;
        let xa = sa.reset(a);
        let rb = sb.step(b);
        let eb = b.session.pager.err_ext;
        let xb = sb.reset(b);
        let ok_err =
            matches!(ra, Err(Error::ResourceLimit)) && matches!(rb, Err(Error::ResourceLimit));
        let ok_rst =
            matches!(xa, Err(Error::ResourceLimit)) && matches!(xb, Err(Error::ResourceLimit));
        let ok_live = !matches!(a.session.pager.phase, Phase::Poisoned)
            && !matches!(b.session.pager.phase, Phase::Poisoned);
        let ok_cnt = ea == eb
            && a.changes() == 0
            && b.changes() == 0
            && a.total_changes() == b.total_changes()
            && a.last_insert_rowid() == b.last_insert_rowid()
            && fd_scratch_clear(a);
        let ok_q = (match a.query("SELECT 1") {
            Ok(v) => v,
            Err(e) => break 'try_49 Err(e),
        })
        .rows
        .len()
            == 1
            && (match b.query("SELECT 1") {
                Ok(v) => v,
                Err(e) => break 'try_49 Err(e),
            })
            .rows
            .len()
                == 1;
        Ok(ok_err && ok_rst && ok_live && ok_cnt && ok_q)
    };
    let r1 = checked_finish(sa, a);
    checked_finish(sb, b)?;
    if let Err(e) = r1 {
        return Err(e);
    }
    match res {
        Ok(ok) => {
            {
                assert!(ok);
            };
            Ok(())
        }
        Err(e) => Err(e),
    }
}

#[test]
fn fast_wrinsert_secondary_index_64_mib_probe_does_not_poison_transaction() -> TestResult {
    // Single secondary index whose repeated-column entry exceeds 64 MiB.
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/d1a", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/d1b", "")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        b.session.pager.fast_paths = false;
        let ddl = "CREATE TABLE w(k INTEGER PRIMARY KEY, v BLOB) WITHOUT ROWID; CREATE INDEX ix ON w(v, v); CREATE TABLE probe(x INT); BEGIN IMMEDIATE; INSERT INTO w VALUES(1, zeroblob(33554432))";
        let _ = a.exec(ddl)?;
        let _ = b.exec(ddl)?;
        let ins = "INSERT INTO w VALUES(?1, ?2)";
        assert_eq!(fd_kind(a, ins)?, 5);
        let m0 = a.session.pager.mutation;
        fd_expect_reslimit(a, b, ins, &[OwnedVal::Int(2), OwnedVal::Null])?;
        assert!(a.session.pager.mutation == m0);
        assert!(matches!(
            a.query("SELECT count(*) FROM w")?.rows[0].vals[0],
            OwnedVal::Int(1)
        ));
        assert!(matches!(
            b.query("SELECT count(*) FROM w")?.rows[0].vals[0],
            OwnedVal::Int(1)
        ));
        assert!(fd_same(a, b, "SELECT k || '' FROM w")?);
        // Transaction remains usable after the failed statement.
        let _ = a.exec("INSERT INTO probe VALUES(10); COMMIT")?;
        let _ = b.exec("INSERT INTO probe VALUES(10); COMMIT")?;
        assert!(fd_same(a, b, "SELECT x || '' FROM probe")?);
        assert!(matches!(
            a.query("SELECT count(*) FROM w")?.rows[0].vals[0],
            OwnedVal::Int(1)
        ));
    }
    // Two secondary indexes: small first index, >64 MiB second index.
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/d1c", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/d1d", "")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        b.session.pager.fast_paths = false;
        let ddl = "CREATE TABLE w(k INTEGER PRIMARY KEY, v BLOB) WITHOUT ROWID; CREATE INDEX ix1 ON w(k); CREATE INDEX ix2 ON w(v, v); BEGIN IMMEDIATE; INSERT INTO w VALUES(1, zeroblob(33554432))";
        let _ = a.exec(ddl)?;
        let _ = b.exec(ddl)?;
        let ins = "INSERT INTO w VALUES(?1, ?2)";
        assert_eq!(fd_kind(a, ins)?, 5);
        let m0 = a.session.pager.mutation;
        fd_expect_reslimit(a, b, ins, &[OwnedVal::Int(2), OwnedVal::Null])?;
        assert!(a.session.pager.mutation == m0);
        assert!(matches!(
            a.query("SELECT count(*) FROM w")?.rows[0].vals[0],
            OwnedVal::Int(1)
        ));
        let _ = a.exec("ROLLBACK")?;
        let _ = b.exec("ROLLBACK")?;
        assert!(matches!(
            a.query("SELECT count(*) FROM w")?.rows[0].vals[0],
            OwnedVal::Int(0)
        ));
        assert!(matches!(
            b.query("SELECT count(*) FROM w")?.rows[0].vals[0],
            OwnedVal::Int(0)
        ));
    }
    // Two secondary indexes: >64 MiB first index, small second index.
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/d1r1", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/d1r2", "")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        b.session.pager.fast_paths = false;
        let ddl = "CREATE TABLE w(k INTEGER PRIMARY KEY, v BLOB) WITHOUT ROWID; CREATE INDEX ix1 ON w(v, v); CREATE INDEX ix2 ON w(k); BEGIN IMMEDIATE; INSERT INTO w VALUES(1, zeroblob(33554432))";
        let _ = a.exec(ddl)?;
        let _ = b.exec(ddl)?;
        let ins = "INSERT INTO w VALUES(?1, ?2)";
        assert_eq!(fd_kind(a, ins)?, 5);
        let m0 = a.session.pager.mutation;
        fd_expect_reslimit(a, b, ins, &[OwnedVal::Int(2), OwnedVal::Null])?;
        assert!(a.session.pager.mutation == m0);
        assert!(matches!(
            a.query("SELECT count(*) FROM w")?.rows[0].vals[0],
            OwnedVal::Int(1)
        ));
        let _ = a.exec("ROLLBACK")?;
        let _ = b.exec("ROLLBACK")?;
    }
    // Sibling: fast_upsert_unique miss with repeated-column >64 MiB unique index.
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/d1e", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/d1f", "")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        b.session.pager.fast_paths = false;
        let ddl = "CREATE TABLE u(k INT, v BLOB); CREATE UNIQUE INDEX ux ON u(v, v); BEGIN IMMEDIATE; INSERT INTO u VALUES(1, zeroblob(33554432))";
        let _ = a.exec(ddl)?;
        let _ = b.exec(ddl)?;
        let up = "INSERT INTO u(k, v) VALUES(?1, ?2) ON CONFLICT DO NOTHING";
        assert_eq!(fd_kind(a, up)?, 6);
        fd_expect_reslimit(a, b, up, &[OwnedVal::Int(2), OwnedVal::Blob(vec![1])])?;
        assert!(matches!(
            a.query("SELECT count(*) FROM u")?.rows[0].vals[0],
            OwnedVal::Int(1)
        ));
        assert!(matches!(
            b.query("SELECT count(*) FROM u")?.rows[0].vals[0],
            OwnedVal::Int(1)
        ));
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
    }
    // Two-secondary WITHOUT ROWID local + split parity through preflighted fast_wr_insert.
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/d1g", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/d1h", "")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        b.session.pager.fast_paths = false;
        let ddl = "CREATE TABLE w2(k TEXT PRIMARY KEY, x INT, y INT, pad TEXT) WITHOUT ROWID; CREATE INDEX ixx ON w2(x); CREATE INDEX ixy ON w2(y); BEGIN IMMEDIATE";
        let _ = a.exec(ddl)?;
        let _ = b.exec(ddl)?;
        let sql = "INSERT INTO w2 VALUES(?1, ?2, ?3, ?4)";
        assert_eq!(fd_kind(a, sql)?, 5);
        assert!(fd_try_one(
            a,
            sql,
            &[
                OwnedVal::Text(fd_bytes("k000")),
                OwnedVal::Int(0),
                OwnedVal::Int(0),
                OwnedVal::Text(fd_bytes("seed-pad-000"))
            ]
        )?);
        let _ = b.exec("INSERT INTO w2 VALUES('k000', 0, 0, 'seed-pad-000')")?;
        let mut sa = a.prepare(sql)?;
        let mut sb = match b.prepare(sql) {
            Ok(s) => s,
            Err(e) => {
                checked_finish(sa, a)?;
                return Err(e.into());
            }
        };
        let run = 'try_50: {
            for i in 1..251i64 {
                match fd_pair_step(
                    &mut sa,
                    a,
                    &mut sb,
                    b,
                    &[
                        OwnedVal::Text(fd_key_bytes(b"k", i)),
                        OwnedVal::Int((i * 37) % 100),
                        OwnedVal::Int((i * 73) % 100),
                        OwnedVal::Text(fd_word(40)),
                    ],
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_50 Err(e),
                };
            }
            Ok(())
        };
        let r1 = checked_finish(sa, a);
        checked_finish(sb, b)?;
        if let Err(e) = r1 {
            return Err(e.into());
        }
        if let Err(e) = run {
            return Err(e.into());
        }
        assert!(fd_same(
            a,
            b,
            "SELECT count(*) || ':' || sum(x) || ':' || sum(y) FROM w2"
        )?);
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
        assert!(fd_ok(a)? && fd_ok(b)?);
        Ok(())
    }
}

#[test]
fn fast_wrinsert_and_upsert_enforce_raw_values_tuple_budget_before_coercion() -> TestResult {
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/d2a", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/d2b", "")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        b.session.pager.fast_paths = false;
        let ddl = "CREATE TABLE w(k INTEGER PRIMARY KEY, v INTEGER) WITHOUT ROWID; CREATE TABLE ui(k INTEGER PRIMARY KEY, v INTEGER); CREATE TABLE uq(k INTEGER UNIQUE, v INTEGER); CREATE TABLE uw(k INTEGER PRIMARY KEY, v INTEGER) WITHOUT ROWID; BEGIN IMMEDIATE";
        let _ = a.exec(ddl)?;
        let _ = b.exec(ddl)?;
        // Certify uq unique index so fast_upsert_unique is entered.
        let cert = "INSERT INTO uq(k, v) VALUES(99, 99) ON CONFLICT(k) DO NOTHING";
        let _ = a.exec(cert)?;
        let _ = b.exec(cert)?;
        let pad_vals: Vec<OwnedVal> = vec![fd_padded(b'3')];
        let pv = &pad_vals;
        let q_wr = "INSERT INTO w VALUES(?1, ?1)";
        let q_ipk = "INSERT INTO ui VALUES(?1, ?1) ON CONFLICT(k) DO NOTHING";
        let q_uq = "INSERT INTO uq(k, v) VALUES(?1, ?1) ON CONFLICT(k) DO NOTHING";
        let q_uwr = "INSERT INTO uw VALUES(?1, ?1) ON CONFLICT(k) DO NOTHING";
        assert_eq!(fd_kind(a, q_wr)?, 5);
        assert_eq!(fd_kind(a, q_ipk)?, 6);
        assert_eq!(fd_kind(a, q_uq)?, 6);
        assert_eq!(fd_kind(a, q_uwr)?, 6);
        for sql in [
            q_wr.to_text(),
            q_ipk.to_text(),
            q_uq.to_text(),
            q_uwr.to_text(),
        ]
        .iter()
        {
            let m0 = a.session.pager.mutation;
            assert!(!fd_try_one(a, sql, pv)?);
            assert!(a.session.pager.mutation == m0);
            fd_expect_reslimit(a, b, sql, pv)?;
        }
        // Single 34 MiB occurrence is within the 64 MiB tuple budget and succeeds.
        fd_pair_one(a, b, "INSERT INTO w VALUES(?1, 1)", pv)?;
        assert!(fd_same(
            a,
            b,
            "SELECT k || ':' || v || ':' || typeof(k) FROM w"
        )?);
        assert!(fd_same(a, b, "SELECT count(*) || '' FROM ui")?);
        assert!(fd_same(a, b, "SELECT count(*) || '' FROM uq")?);
        assert!(fd_same(a, b, "SELECT count(*) || '' FROM uw")?);
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
        assert!(fd_ok(a)? && fd_ok(b)?);
        Ok(())
    }
}

#[test]
fn fast_unique_upsert_do_nothing_enforces_existing_primary_record_limit() -> TestResult {
    // Unique secondary index: victim payload header pushes total past 64 MiB.
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/d3a", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/d3b", "")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        b.session.pager.fast_paths = false;
        let ddl = "CREATE TABLE u(k INT UNIQUE, a BLOB, b BLOB); BEGIN IMMEDIATE; INSERT INTO u VALUES(1, zeroblob(33554432), zeroblob(33554432))";
        let _ = a.exec(ddl)?;
        let _ = b.exec(ddl)?;
        // Certify unique secondary index with stepped=false so mu_coverage_exact holds.
        let cert = "INSERT INTO u(k) VALUES(1) ON CONFLICT(k) DO NOTHING";
        let _ = a.exec(cert)?;
        let _ = b.exec(cert)?;
        let sql = "INSERT INTO u(k) VALUES(?1) ON CONFLICT(k) DO NOTHING";
        assert_eq!(fd_kind(a, sql)?, 6);
        let m0 = a.session.pager.mutation;
        assert!(!fd_try_one(a, sql, &[OwnedVal::Int(1)])?);
        assert!(a.session.pager.mutation == m0);
        fd_expect_reslimit(a, b, sql, &[OwnedVal::Int(1)])?;
        assert!(matches!(
            a.query("SELECT count(*) FROM u")?.rows[0].vals[0],
            OwnedVal::Int(1)
        ));
        assert!(matches!(
            b.query("SELECT count(*) FROM u")?.rows[0].vals[0],
            OwnedVal::Int(1)
        ));
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
    }
    // Sibling IPK >64 MiB victim: DO NOTHING matches ordinary DML (Done), DO UPDATE fails ResourceLimit.
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/d3c", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/d3d", "")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        b.session.pager.fast_paths = false;
        let ddl = "CREATE TABLE ui(k INTEGER PRIMARY KEY, a BLOB, b BLOB); BEGIN IMMEDIATE; INSERT INTO ui VALUES(1, zeroblob(33554432), zeroblob(33554432))";
        let _ = a.exec(ddl)?;
        let _ = b.exec(ddl)?;
        let q_dn = "INSERT INTO ui(k) VALUES(?1) ON CONFLICT(k) DO NOTHING";
        assert_eq!(fd_kind(a, q_dn)?, 6);
        fd_pair_one(a, b, q_dn, &[OwnedVal::Int(1)])?;
        let q_du = "INSERT INTO ui(k) VALUES(?1) ON CONFLICT(k) DO UPDATE SET a = ?2";
        assert_eq!(fd_kind(a, q_du)?, 6);
        fd_expect_reslimit(a, b, q_du, &[OwnedVal::Int(1), OwnedVal::Blob(vec![1])])?;
        assert!(matches!(
            a.query("SELECT count(*) FROM ui")?.rows[0].vals[0],
            OwnedVal::Int(1)
        ));
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
    }
    // Sibling WR >64 MiB victim: DO NOTHING fails ResourceLimit without poisoning.
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/d3e", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/d3f", "")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        b.session.pager.fast_paths = false;
        let ddl = "CREATE TABLE uw(k INTEGER PRIMARY KEY, a BLOB, b BLOB) WITHOUT ROWID; BEGIN IMMEDIATE; INSERT INTO uw VALUES(1, zeroblob(33554432), zeroblob(33554432))";
        let _ = a.exec(ddl)?;
        let _ = b.exec(ddl)?;
        let q_dn = "INSERT INTO uw(k) VALUES(?1) ON CONFLICT(k) DO NOTHING";
        assert_eq!(fd_kind(a, q_dn)?, 6);
        let m0 = a.session.pager.mutation;
        fd_expect_reslimit(a, b, q_dn, &[OwnedVal::Int(1)])?;
        assert!(a.session.pager.mutation == m0);
        assert!(matches!(
            a.query("SELECT count(*) FROM uw")?.rows[0].vals[0],
            OwnedVal::Int(1)
        ));
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
        Ok(())
    }
}

#[test]
fn fast_wrinsert_probes_primary_before_unique_secondary_on_pk_conflict() -> TestResult {
    {
        let _fs = MemRoot::new();

        {
            let a = Database::open_writer("/r3b1a", "")?;
            let mut a_scope = Scoped::new(a, Database::close);
            let a = &mut *a_scope;
            let b = Database::open_writer("/r3b1b", "")?;
            let mut b_scope = Scoped::new(b, Database::close);
            let b = &mut *b_scope;
            b.session.pager.fast_paths = false;
            let ddl = "CREATE TABLE w(k INTEGER PRIMARY KEY, v BLOB) WITHOUT ROWID; CREATE UNIQUE INDEX ux ON w(v, v); BEGIN IMMEDIATE; INSERT INTO w VALUES(1, zeroblob(33554432))";
            let _ = a.exec(ddl)?;
            let _ = b.exec(ddl)?;
            assert!(
                a.session.facts.coverage.len() == 1
                    && coverage_matches(
                        a.session.facts.coverage[0],
                        a.session.pager.schema_epoch,
                        a.session.pager.mutation
                    )
            );
            assert!(
                b.session.facts.coverage.len() == 1
                    && coverage_matches(
                        b.session.facts.coverage[0],
                        b.session.pager.schema_epoch,
                        b.session.pager.mutation
                    )
            );
            let ins = "INSERT INTO w VALUES(?1, ?2)";
            let ign = "INSERT OR IGNORE INTO w VALUES(?1, ?2)";
            assert_eq!(fd_kind(a, ins)?, 5);
            assert_eq!(fd_kind(a, ign)?, 5);
            let m0 = a.session.pager.mutation;
            // Direct fast_dml on PK hit: delegates INSERT (false) and handles IGNORE (true) with no mutation.
            assert!(!fd_try_one(
                a,
                ins,
                &[OwnedVal::Int(1), OwnedVal::Blob(vec![1])]
            )?);
            assert!(a.session.pager.mutation == m0);
            // INSERT OR IGNORE resolves on primary hit with Done and changes() == 0 without probing ux.
            let mut ga = a.prepare(ign)?;
            let mut gb = match b.prepare(ign) {
                Ok(st) => st,
                Err(e) => {
                    checked_finish(ga, a)?;
                    return Err(e.into());
                }
            };
            let rg = 'try_51: {
                match fd_bind_all(&mut ga, &[OwnedVal::Int(1), OwnedVal::Blob(vec![1])]) {
                    Ok(v) => v,
                    Err(e) => break 'try_51 Err(e),
                };
                match fd_bind_all(&mut gb, &[OwnedVal::Int(1), OwnedVal::Blob(vec![1])]) {
                    Ok(v) => v,
                    Err(e) => break 'try_51 Err(e),
                };
                let ra = ga.step(a);
                let ea = a.session.pager.err_ext;
                let xa = ga.reset(a);
                let rb = gb.step(b);
                let eb = b.session.pager.err_ext;
                let xb = gb.reset(b);
                assert!(matches!(ra, Ok(StepResult::Done)) && matches!(rb, Ok(StepResult::Done)));
                assert!(matches!(xa, Ok(_)) && matches!(xb, Ok(_)));
                assert!(ea == 0 && eb == 0);
                assert!(
                    !matches!(a.session.pager.phase, Phase::Poisoned)
                        && !matches!(b.session.pager.phase, Phase::Poisoned)
                );
                assert!(a.session.pager.mutation == m0 && fd_scratch_clear(a));
                assert!(a.changes() == 0 && b.changes() == 0);
                assert!(
                    a.total_changes() == b.total_changes()
                        && a.last_insert_rowid() == b.last_insert_rowid()
                );
                Ok(())
            };
            let r1 = checked_finish(ga, a);
            checked_finish(gb, b)?;
            if let Err(e) = r1 {
                return Err(e.into());
            }
            if let Err(e) = rg {
                return Err(e.into());
            }
            assert!(fd_try_one(
                a,
                ign,
                &[OwnedVal::Int(1), OwnedVal::Blob(vec![1])]
            )?);
            assert!(a.session.pager.mutation == m0);
            // Both connections stay certified (.Pending inside BEGIN IMMEDIATE) across INSERT OR IGNORE (accept_statement advances coverage).
            assert!(coverage_matches(
                a.session.facts.coverage[0],
                a.session.pager.schema_epoch,
                a.session.pager.mutation
            ));
            assert!(coverage_matches(
                b.session.facts.coverage[0],
                b.session.pager.schema_epoch,
                b.session.pager.mutation
            ));
            // PK hit on INSERT delegates before probing ux -> Constraint / EXT_CONSTRAINT_PRIMARYKEY on both.
            let mut sa = a.prepare(ins)?;
            let mut sb = match b.prepare(ins) {
                Ok(st) => st,
                Err(e) => {
                    checked_finish(sa, a)?;
                    return Err(e.into());
                }
            };
            let ri = 'try_52: {
                match fd_bind_all(&mut sa, &[OwnedVal::Int(1), OwnedVal::Blob(vec![1])]) {
                    Ok(v) => v,
                    Err(e) => break 'try_52 Err(e),
                };
                match fd_bind_all(&mut sb, &[OwnedVal::Int(1), OwnedVal::Blob(vec![1])]) {
                    Ok(v) => v,
                    Err(e) => break 'try_52 Err(e),
                };
                let ra = sa.step(a);
                let ea = a.session.pager.err_ext;
                let xa = sa.reset(a);
                let rb = sb.step(b);
                let eb = b.session.pager.err_ext;
                let xb = sb.reset(b);
                assert!(
                    matches!(ra, Err(Error::Constraint)) && matches!(rb, Err(Error::Constraint))
                );
                assert!(
                    matches!(xa, Err(Error::Constraint)) && matches!(xb, Err(Error::Constraint))
                );
                assert!(ea == EXT_CONSTRAINT_PRIMARYKEY && eb == EXT_CONSTRAINT_PRIMARYKEY);
                assert!(
                    !matches!(a.session.pager.phase, Phase::Poisoned)
                        && !matches!(b.session.pager.phase, Phase::Poisoned)
                );
                assert!(fd_scratch_clear(a));
                assert!(
                    a.changes() == b.changes()
                        && a.total_changes() == b.total_changes()
                        && a.last_insert_rowid() == b.last_insert_rowid()
                );
                assert!(
                    (match a.query("SELECT 1") {
                        Ok(v) => v,
                        Err(e) => break 'try_52 Err(e),
                    })
                    .rows
                    .len()
                        == 1
                        && (match b.query("SELECT 1") {
                            Ok(v) => v,
                            Err(e) => break 'try_52 Err(e),
                        })
                        .rows
                        .len()
                            == 1
                );
                Ok(())
            };
            let r2 = checked_finish(sa, a);
            checked_finish(sb, b)?;
            if let Err(e) = r2 {
                return Err(e.into());
            }
            if let Err(e) = ri {
                return Err(e.into());
            }
            assert!(matches!(
                a.query("SELECT count(*) FROM w")?.rows[0].vals[0],
                OwnedVal::Int(1)
            ));
            assert!(matches!(
                b.query("SELECT count(*) FROM w")?.rows[0].vals[0],
                OwnedVal::Int(1)
            ));
            let _ = a.exec("COMMIT")?;
            let _ = b.exec("COMMIT")?;
        }
        // Reopen read-only after close and verify PRAGMA integrity_check = ok (stepped = false;
        // open_writer's admit_writer rejects >64 MiB cells with Unsupported).
        for &path in ["/r3b1a", "/r3b1b"].iter() {
            let db = Database::open(path)?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let mut out = Output::memory();
            let _ = execute_one(&mut db.session, "PRAGMA integrity_check", false, &mut out)?;
            assert!(&out.buf == b"ok\n");
        }
    }
    // Distinct PK misses primary and reaches ux, failing ResourceLimit cleanly on both.
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/r3b1c", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/r3b1d", "")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        b.session.pager.fast_paths = false;
        let ddl = "CREATE TABLE w(k INTEGER PRIMARY KEY, v BLOB) WITHOUT ROWID; CREATE UNIQUE INDEX ux ON w(v, v); BEGIN IMMEDIATE; INSERT INTO w VALUES(1, zeroblob(33554432))";
        let _ = a.exec(ddl)?;
        let _ = b.exec(ddl)?;
        assert!(
            a.session.facts.coverage.len() == 1
                && coverage_matches(
                    a.session.facts.coverage[0],
                    a.session.pager.schema_epoch,
                    a.session.pager.mutation
                )
        );
        let ins = "INSERT INTO w VALUES(?1, ?2)";
        let m0 = a.session.pager.mutation;
        fd_expect_reslimit(a, b, ins, &[OwnedVal::Int(2), OwnedVal::Blob(vec![1])])?;
        assert!(a.session.pager.mutation == m0);
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
        Ok(())
    }
}

#[test]
fn fast_updatechecked_mirrors_ordinary_dml_across_check_fk_unique_trigger_and_resize_edges()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/uc_a", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/uc_b", "")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        b.session.pager.fast_paths = false;
        let ddl = "PRAGMA foreign_keys=ON; CREATE TABLE parent(id INTEGER PRIMARY KEY, name TEXT); CREATE TABLE child(id INTEGER PRIMARY KEY, pid INT REFERENCES parent(id), code TEXT UNIQUE, val INT CHECK(val >= 0)); CREATE TABLE audit(id INTEGER PRIMARY KEY AUTOINCREMENT, cid INT, old_v INT, new_v INT); CREATE TRIGGER tr_u AFTER UPDATE ON child BEGIN INSERT INTO audit(cid, old_v, new_v) VALUES(NEW.id, OLD.val, NEW.val); END; INSERT INTO parent VALUES(1,'p1'),(2,'p2'); INSERT INTO child VALUES(1,1,'c1',10),(2,1,'c2',20),(3,NULL,NULL,0);";
        let _ = a.exec(ddl)?;
        let _ = b.exec(ddl)?;
        let _ = a.exec("INSERT INTO audit(cid,old_v,new_v) VALUES(0,0,0);")?;
        let _ = b.exec("INSERT INTO audit(cid,old_v,new_v) VALUES(0,0,0);")?;
        let upd = "UPDATE child SET pid=?1, val=val+?2, code=?3 WHERE id=?4";
        assert_eq!(fd_kind(a, upd)?, 7);
        assert_eq!(fd_kind(b, upd)?, 0);
        let _ = a.exec("BEGIN;")?;
        let _ = b.exec("BEGIN;")?;
        let mut sa = a.prepare(upd)?;
        let run_ok: Result<(), Error> = 'try_53: {
            let mut sb = match b.prepare(upd) {
                Ok(v) => v,
                Err(e) => break 'try_53 Err(e),
            };
            let inner: Result<(), Error> = 'try_54: {
                let cases: [(OwnedVal, OwnedVal, OwnedVal, OwnedVal, bool); 12] = [
                    (
                        OwnedVal::Int(2),
                        OwnedVal::Int(5),
                        OwnedVal::Text(own_bytes(b"u1")),
                        OwnedVal::Int(1),
                        true,
                    ),
                    (
                        OwnedVal::Int(2),
                        OwnedVal::Int(0),
                        OwnedVal::Text(own_bytes(b"u1")),
                        OwnedVal::Int(1),
                        true,
                    ),
                    (
                        OwnedVal::Int(2),
                        OwnedVal::Int(-20),
                        OwnedVal::Text(own_bytes(b"bad_ck")),
                        OwnedVal::Int(1),
                        false,
                    ),
                    (
                        OwnedVal::Int(1),
                        OwnedVal::Null,
                        OwnedVal::Text(own_bytes(b"u1_null")),
                        OwnedVal::Int(1),
                        true,
                    ),
                    (
                        OwnedVal::Int(999),
                        OwnedVal::Int(1),
                        OwnedVal::Text(own_bytes(b"bad_fk")),
                        OwnedVal::Int(2),
                        false,
                    ),
                    (
                        OwnedVal::Null,
                        OwnedVal::Int(3),
                        OwnedVal::Text(own_bytes(b"u2_nullfk")),
                        OwnedVal::Int(2),
                        true,
                    ),
                    (
                        OwnedVal::Int(1),
                        OwnedVal::Int(1),
                        OwnedVal::Text(own_bytes(b"u1_null")),
                        OwnedVal::Int(2),
                        false,
                    ),
                    (
                        OwnedVal::Int(1),
                        OwnedVal::Int(1),
                        OwnedVal::Null,
                        OwnedVal::Int(2),
                        true,
                    ),
                    (
                        OwnedVal::Int(2),
                        OwnedVal::Int(7),
                        OwnedVal::Text(own_bytes(b"u2_much_longer_code_0123456789")),
                        OwnedVal::Int(2),
                        true,
                    ),
                    (
                        OwnedVal::Int(1),
                        OwnedVal::Int(1),
                        OwnedVal::Text(own_bytes(b"z")),
                        OwnedVal::Int(2),
                        true,
                    ),
                    (
                        OwnedVal::Int(1),
                        OwnedVal::Int(1),
                        OwnedVal::Text(own_bytes(b"nope")),
                        OwnedVal::Int(9999),
                        true,
                    ),
                    (
                        OwnedVal::Int(1),
                        OwnedVal::Int(1),
                        OwnedVal::Text(own_bytes(b"nope2")),
                        OwnedVal::Null,
                        true,
                    ),
                ];
                for ci in 0u64..12 {
                    let (p1, p2, p3, p4, want_ok) = &cases[ci as usize];
                    match sa.bind(1, &p1.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'try_54 Err(e),
                    };
                    match sa.bind(2, &p2.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'try_54 Err(e),
                    };
                    match sa.bind(3, &p3.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'try_54 Err(e),
                    };
                    match sa.bind(4, &p4.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'try_54 Err(e),
                    };
                    match sb.bind(1, &p1.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'try_54 Err(e),
                    };
                    match sb.bind(2, &p2.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'try_54 Err(e),
                    };
                    match sb.bind(3, &p3.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'try_54 Err(e),
                    };
                    match sb.bind(4, &p4.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'try_54 Err(e),
                    };
                    let ra = fd_step(&mut sa, a);
                    let rb = fd_step(&mut sb, b);
                    if *want_ok {
                        assert!(
                            matches!(ra, Ok(StepResult::Done))
                                && matches!(rb, Ok(StepResult::Done))
                        );
                    } else {
                        assert!(matches!(ra, Err(_)) && matches!(rb, Err(_)));
                    }
                    assert_eq!(a.session.pager.sql.changes, b.session.pager.sql.changes);
                    assert_eq!(
                        a.session.pager.sql.total_changes,
                        b.session.pager.sql.total_changes
                    );
                    assert_eq!(
                        a.session.pager.sql.last_insert_rowid,
                        b.session.pager.sql.last_insert_rowid
                    );
                }
                for k in 0i64..130 {
                    let mut cbuf = own_bytes(b"s_");
                    cbuf.push((48 + (k / 100) % 10) as u8);
                    cbuf.push((48 + (k / 10) % 10) as u8);
                    cbuf.push((48 + k % 10) as u8);
                    match sa.bind(1, &OwnedVal::Int(1)) {
                        Ok(v) => v,
                        Err(e) => break 'try_54 Err(e),
                    };
                    match sa.bind(2, &OwnedVal::Int(1)) {
                        Ok(v) => v,
                        Err(e) => break 'try_54 Err(e),
                    };
                    match sa.bind(3, &OwnedVal::Text(cbuf.clone())) {
                        Ok(v) => v,
                        Err(e) => break 'try_54 Err(e),
                    };
                    match sa.bind(4, &OwnedVal::Int(3)) {
                        Ok(v) => v,
                        Err(e) => break 'try_54 Err(e),
                    };
                    match sb.bind(1, &OwnedVal::Int(1)) {
                        Ok(v) => v,
                        Err(e) => break 'try_54 Err(e),
                    };
                    match sb.bind(2, &OwnedVal::Int(1)) {
                        Ok(v) => v,
                        Err(e) => break 'try_54 Err(e),
                    };
                    match sb.bind(3, &OwnedVal::Text(cbuf)) {
                        Ok(v) => v,
                        Err(e) => break 'try_54 Err(e),
                    };
                    match sb.bind(4, &OwnedVal::Int(3)) {
                        Ok(v) => v,
                        Err(e) => break 'try_54 Err(e),
                    };
                    assert!(
                        (match fd_step(&mut sa, a) {
                            Ok(v) => v,
                            Err(e) => break 'try_54 Err(e),
                        }) == StepResult::Done
                    );
                    assert!(
                        (match fd_step(&mut sb, b) {
                            Ok(v) => v,
                            Err(e) => break 'try_54 Err(e),
                        }) == StepResult::Done
                    );
                }
                Ok(())
            };
            match checked_finish(sb, b) {
                Ok(v) => v,
                Err(e) => break 'try_53 Err(e),
            };
            if let Err(e) = inner {
                break 'try_53 Err(e);
            }
            Ok(())
        };
        checked_finish(sa, a)?;
        if let Err(e) = run_ok {
            return Err(e.into());
        }
        let _ = a.exec("COMMIT;")?;
        let _ = b.exec("COMMIT;")?;
        let _ = a.exec("PRAGMA foreign_keys=OFF; BEGIN;")?;
        let _ = b.exec("PRAGMA foreign_keys=OFF; BEGIN;")?;
        let mut sa2 = a.prepare(upd)?;
        let r2: Result<(), Error> = 'try_55: {
            let mut sb2 = match b.prepare(upd) {
                Ok(v) => v,
                Err(e) => break 'try_55 Err(e),
            };
            let inner2: Result<(), Error> = 'try_56: {
                match sa2.bind(1, &OwnedVal::Int(777)) {
                    Ok(v) => v,
                    Err(e) => break 'try_56 Err(e),
                };
                match sa2.bind(2, &OwnedVal::Int(2)) {
                    Ok(v) => v,
                    Err(e) => break 'try_56 Err(e),
                };
                match sa2.bind(3, &OwnedVal::Text(own_bytes(b"fkoff"))) {
                    Ok(v) => v,
                    Err(e) => break 'try_56 Err(e),
                };
                match sa2.bind(4, &OwnedVal::Int(2)) {
                    Ok(v) => v,
                    Err(e) => break 'try_56 Err(e),
                };
                match sb2.bind(1, &OwnedVal::Int(777)) {
                    Ok(v) => v,
                    Err(e) => break 'try_56 Err(e),
                };
                match sb2.bind(2, &OwnedVal::Int(2)) {
                    Ok(v) => v,
                    Err(e) => break 'try_56 Err(e),
                };
                match sb2.bind(3, &OwnedVal::Text(own_bytes(b"fkoff"))) {
                    Ok(v) => v,
                    Err(e) => break 'try_56 Err(e),
                };
                match sb2.bind(4, &OwnedVal::Int(2)) {
                    Ok(v) => v,
                    Err(e) => break 'try_56 Err(e),
                };
                assert!(
                    (match fd_step(&mut sa2, a) {
                        Ok(v) => v,
                        Err(e) => break 'try_56 Err(e),
                    }) == StepResult::Done
                );
                assert!(
                    (match fd_step(&mut sb2, b) {
                        Ok(v) => v,
                        Err(e) => break 'try_56 Err(e),
                    }) == StepResult::Done
                );
                Ok(())
            };
            match checked_finish(sb2, b) {
                Ok(v) => v,
                Err(e) => break 'try_55 Err(e),
            };
            if let Err(e) = inner2 {
                break 'try_55 Err(e);
            }
            Ok(())
        };
        checked_finish(sa2, a)?;
        if let Err(e) = r2 {
            return Err(e.into());
        }
        let _ = a.exec("COMMIT;")?;
        let _ = b.exec("COMMIT;")?;
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(id || ':' || coalesce(pid,'N') || ':' || coalesce(code,'N') || ':' || coalesce(val,'N'), '|') FROM (SELECT * FROM child ORDER BY id)"
        )?);
        assert!(fd_same(
            a,
            b,
            "SELECT count(*) || ':' || max(id) || ':' || sum(cid + coalesce(old_v,0) + coalesce(new_v,0)) FROM audit"
        )?);
        assert!(fd_same(
            a,
            b,
            "SELECT seq || '' FROM sqlite_sequence WHERE name='audit'"
        )?);
        assert!(fd_ok(a)? && fd_ok(b)?);
        Ok(())
    }
}

#[test]
fn fast_updatechecked_bails_on_incoming_fk_before_trigger_and_plans_non_autoincrement_trigger()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/uc_bail", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE p(id INTEGER PRIMARY KEY, u INT UNIQUE, v INT CHECK(v>=0)); CREATE TABLE gc(id INTEGER PRIMARY KEY, pu INT REFERENCES p(u));")?;
        assert_eq!(fd_kind(db, "UPDATE p SET u=?1 WHERE id=?2")?, 0);
        let _ = db.exec("CREATE TABLE bt(id INTEGER PRIMARY KEY, v INT CHECK(v>=0)); CREATE TABLE log(id INTEGER PRIMARY KEY, v INT); CREATE TRIGGER tr_b BEFORE UPDATE ON bt BEGIN INSERT INTO log(v) VALUES(NEW.v); END;")?;
        assert_eq!(fd_kind(db, "UPDATE bt SET v=?1 WHERE id=?2")?, 0);
        let _ = db.exec("CREATE TABLE at(id INTEGER PRIMARY KEY, v INT CHECK(v>=0)); CREATE TRIGGER tr_a AFTER UPDATE ON at BEGIN INSERT INTO log(v) VALUES(NEW.v); END; INSERT INTO at VALUES(1,10);")?;
        assert_eq!(fd_kind(db, "UPDATE at SET v=?1 WHERE id=?2")?, 7);
        let _ = db
            .exec("BEGIN; UPDATE at SET v=25 WHERE id=1; UPDATE at SET v=30 WHERE id=1; COMMIT;")?;
        assert!(fd_is(
            &fd_text(
                db,
                "SELECT group_concat(v, ',') FROM (SELECT v FROM log ORDER BY id)"
            )?,
            b"25,30"
        ));
        assert!(fd_ok(db)?);
        Ok(())
    }
}

pub fn fd_set_row_raw(db: &mut Database, table: &str, rowid: i64, raw: &[u8]) -> Result<(), Error> {
    fresh_catalog(&mut db.session)?;
    begin(&mut db.session.pager, Transaction::Auto)?;
    let Some(cat) = &db.session.catalog else {
        return Err(Error::Corrupt);
    };
    let mut ti = 0u64;
    while ti < cat.schema.tables.len() as u64
        && !name_eq(&cat.schema.tables[ti as usize].name, table)
    {
        ti += 1;
    }
    if ti >= cat.schema.tables.len() as u64 {
        return Err(Error::Corrupt);
    }
    let spec = &cat.trees[cat.tables[ti as usize].primary.raw as usize];
    change_cell(
        &mut db.session.pager,
        spec,
        Change::Remove(Key::Rowid(rowid)),
        &mut db.session.tree,
    )?;
    change_cell(
        &mut db.session.pager,
        spec,
        Change::Add(Key::Rowid(rowid), raw),
        &mut db.session.tree,
    )?;
    commit_session(&mut db.session)
}

#[test]
fn fast_updatechecked_preserves_real_affinity_coercions_negative_sqlite_sequence_and_real_check_bailout()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/uc_r2_sem", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        // 1a. Integral REAL NEW.r into INTEGER/NUMERIC trigger target bails out and converts to integer:5.
        let _ =
            db.exec("CREATE TABLE src1(id INTEGER PRIMARY KEY, r REAL, v INT CHECK(v >= 0));")?;
        let _ = db.exec("CREATE TABLE dst1(id INTEGER PRIMARY KEY, i INT, n NUMERIC);")?;
        let _ = db.exec("CREATE TRIGGER tr1 AFTER UPDATE ON src1 BEGIN INSERT INTO dst1(i, n) VALUES(NEW.r, NEW.r); END;")?;
        let _ = db.exec("INSERT INTO src1 VALUES(1, 1.5, 1);")?;
        let u1 = "UPDATE src1 SET r = ?1, v = ?2 WHERE id = ?3";
        assert_eq!(fd_kind(db, u1)?, 7);
        let _ = db.exec("BEGIN;")?;
        let mut st1 = db.prepare(u1)?;
        let r1: Result<(), Error> = 'try_57: {
            match st1.bind(1, &OwnedVal::Real(5.0)) {
                Ok(v) => v,
                Err(e) => break 'try_57 Err(e),
            };
            match st1.bind(2, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_57 Err(e),
            };
            match st1.bind(3, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_57 Err(e),
            };
            assert!(
                !(match fd_try(&mut st1, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_57 Err(e),
                })
            );
            assert!(
                (match fd_step(&mut st1, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_57 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(st1, db)?;
        if let Err(e) = r1 {
            return Err(e.into());
        }
        let _ = db.exec("COMMIT;")?;
        assert!(fd_is(
            &fd_text(
                db,
                "SELECT typeof(i) || ':' || i || ':' || typeof(n) || ':' || n FROM dst1"
            )?,
            b"integer:5:integer:5"
        ));
        // 1b. Standalone NUMERIC target exercises fd_aff_allows_serial(.Numeric, 7) independently of .Integer.
        let _ =
            db.exec("CREATE TABLE src1n(id INTEGER PRIMARY KEY, r REAL, v INT CHECK(v >= 0));")?;
        let _ = db.exec("CREATE TABLE dst1n(id INTEGER PRIMARY KEY, n NUMERIC);")?;
        let _ = db.exec("CREATE TRIGGER tr1n AFTER UPDATE ON src1n BEGIN INSERT INTO dst1n(n) VALUES(NEW.r); END;")?;
        let _ = db.exec("INSERT INTO src1n VALUES(1, 1.5, 1);")?;
        let u1n = "UPDATE src1n SET r = ?1, v = ?2 WHERE id = ?3";
        assert_eq!(fd_kind(db, u1n)?, 7);
        let _ = db.exec("BEGIN;")?;
        let mut st1n = db.prepare(u1n)?;
        let r1n: Result<(), Error> = 'try_58: {
            match st1n.bind(1, &OwnedVal::Real(5.0)) {
                Ok(v) => v,
                Err(e) => break 'try_58 Err(e),
            };
            match st1n.bind(2, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_58 Err(e),
            };
            match st1n.bind(3, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_58 Err(e),
            };
            assert!(
                !(match fd_try(&mut st1n, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_58 Err(e),
                })
            );
            assert!(
                (match fd_step(&mut st1n, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_58 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(st1n, db)?;
        if let Err(e) = r1n {
            return Err(e.into());
        }
        let _ = db.exec("COMMIT;")?;
        assert!(fd_is(
            &fd_text(db, "SELECT typeof(n) || ':' || n FROM dst1n")?,
            b"integer:5"
        ));
        // 1c. REAL NEW.r into BLOB takes the fast path for finite values, while raw NaN bails to NULL.
        let _ =
            db.exec("CREATE TABLE src1b(id INTEGER PRIMARY KEY, r REAL, v INT CHECK(v >= 0));")?;
        let _ = db.exec("CREATE TABLE dst1b(id INTEGER PRIMARY KEY, b BLOB);")?;
        let _ = db.exec("CREATE TRIGGER tr1b AFTER UPDATE ON src1b BEGIN INSERT INTO dst1b(b) VALUES(NEW.r); END;")?;
        let _ = db.exec("INSERT INTO src1b VALUES(1, 1.5, 1), (2, 1.5, 1), (3, 1.5, 1);")?;
        let u1b = "UPDATE src1b SET r = ?1, v = ?2 WHERE id = ?3";
        assert_eq!(fd_kind(db, u1b)?, 7);
        let _ = db.exec("BEGIN;")?;
        let mut st1b = db.prepare(u1b)?;
        let r1b: Result<(), Error> = 'try_59: {
            match st1b.bind(1, &OwnedVal::Real(5.0)) {
                Ok(v) => v,
                Err(e) => break 'try_59 Err(e),
            };
            match st1b.bind(2, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_59 Err(e),
            };
            match st1b.bind(3, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_59 Err(e),
            };
            assert!(
                (match fd_try(&mut st1b, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_59 Err(e),
                })
            );
            // Inject raw NaN past set_binding's NaN->NULL check to hit fd_encode_trig_rec's NaN guard.
            match st1b.bind(1, &OwnedVal::Null) {
                Ok(v) => v,
                Err(e) => break 'try_59 Err(e),
            };
            st1b.values[0] = OwnedVal::Real(0.0 / 0.0);
            match st1b.bind(2, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_59 Err(e),
            };
            match st1b.bind(3, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_59 Err(e),
            };
            assert!(
                !(match fd_try(&mut st1b, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_59 Err(e),
                })
            );
            assert!(
                (match fd_step(&mut st1b, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_59 Err(e),
                }) == StepResult::Done
            );
            // Public bind normalizes NaN to NULL and stays on the fast path.
            match st1b.bind(1, &OwnedVal::Real(0.0 / 0.0)) {
                Ok(v) => v,
                Err(e) => break 'try_59 Err(e),
            };
            match st1b.bind(2, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_59 Err(e),
            };
            match st1b.bind(3, &OwnedVal::Int(3)) {
                Ok(v) => v,
                Err(e) => break 'try_59 Err(e),
            };
            assert!(
                (match fd_try(&mut st1b, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_59 Err(e),
                })
            );
            Ok(())
        };
        checked_finish(st1b, db)?;
        if let Err(e) = r1b {
            return Err(e.into());
        }
        let _ = db.exec("COMMIT;")?;
        assert!(fd_is(
            &fd_text(
                db,
                "SELECT group_concat(typeof(b), ',') FROM (SELECT b FROM dst1b ORDER BY id)"
            )?,
            b"real,null,null"
        ));
        // 2a. Stored REAL (raw_ty == 7, compact int serial 0x01 and 0x05, and raw NaN) OLD.r/NEW.r bail out.
        let _ =
            db.exec("CREATE TABLE src2(id INTEGER PRIMARY KEY, r REAL, v INT CHECK(v >= 0));")?;
        let _ = db.exec("CREATE TABLE dst2(id INTEGER PRIMARY KEY, ob BLOB, nb);")?;
        let _ = db.exec("CREATE TRIGGER tr2 AFTER UPDATE ON src2 BEGIN INSERT INTO dst2(ob, nb) VALUES(OLD.r, NEW.r); END;")?;
        let _ = db.exec("INSERT INTO src2 VALUES(1, 5.0, 1), (2, 5.0, 1), (3, 5.0, 1), (4, 5.0, 1), (5, NULL, 1);")?;
        // Header len 4, col0=NULL (0x00, rowid alias), col1=r, col2=1 (0x09).
        fd_set_row_raw(db, "src2", 2, &[0x04, 0x00, 0x01, 0x09, 0x05])?;
        fd_set_row_raw(
            db,
            "src2",
            3,
            &[0x04, 0x00, 0x05, 0x09, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00],
        )?;
        fd_set_row_raw(
            db,
            "src2",
            4,
            &[
                0x04, 0x00, 0x07, 0x09, 0x7f, 0xf8, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            ],
        )?;
        let u2 = "UPDATE src2 SET v = ?1 WHERE id = ?2";
        assert_eq!(fd_kind(db, u2)?, 7);
        let _ = db.exec("BEGIN;")?;
        let mut st2 = db.prepare(u2)?;
        let r2: Result<(), Error> = 'try_60: {
            for &rid in [1i64, 2i64, 3i64, 4i64].iter() {
                match fd_bind2(&mut st2, &OwnedVal::Int(2), &OwnedVal::Int(rid)) {
                    Ok(v) => v,
                    Err(e) => break 'try_60 Err(e),
                };
                assert!(
                    !(match fd_try(&mut st2, db) {
                        Ok(v) => v,
                        Err(e) => break 'try_60 Err(e),
                    })
                );
                assert!(
                    (match fd_step(&mut st2, db) {
                        Ok(v) => v,
                        Err(e) => break 'try_60 Err(e),
                    }) == StepResult::Done
                );
            }
            // Control: NULL in REAL column does not bail.
            match fd_bind2(&mut st2, &OwnedVal::Int(2), &OwnedVal::Int(5)) {
                Ok(v) => v,
                Err(e) => break 'try_60 Err(e),
            };
            assert!(
                (match fd_try(&mut st2, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_60 Err(e),
                })
            );
            Ok(())
        };
        checked_finish(st2, db)?;
        if let Err(e) = r2 {
            return Err(e.into());
        }
        let _ = db.exec("COMMIT;")?;
        assert!(fd_is(
            &fd_text(
                db,
                "SELECT typeof(ob) || ':' || typeof(nb) FROM dst2 WHERE id = 1"
            )?,
            b"real:real"
        ));
        assert!(fd_is(
            &fd_text(
                db,
                "SELECT typeof(ob) || ':' || typeof(nb) FROM dst2 WHERE id = 2"
            )?,
            b"real:real"
        ));
        assert!(fd_is(
            &fd_text(
                db,
                "SELECT typeof(ob) || ':' || typeof(nb) FROM dst2 WHERE id = 3"
            )?,
            b"real:real"
        ));
        assert!(fd_is(
            &fd_text(
                db,
                "SELECT typeof(ob) || ':' || typeof(nb) FROM dst2 WHERE id = 4"
            )?,
            b"null:null"
        ));
        assert!(fd_is(
            &fd_text(
                db,
                "SELECT typeof(ob) || ':' || typeof(nb) FROM dst2 WHERE id = 5"
            )?,
            b"null:null"
        ));
        // 2b. Unchanged NEW.r alone exercises the .NewCol(c) unchanged branch independently of .OldCol(c).
        let _ =
            db.exec("CREATE TABLE src2n(id INTEGER PRIMARY KEY, r REAL, v INT CHECK(v >= 0));")?;
        let _ = db.exec("CREATE TABLE dst2n(id INTEGER PRIMARY KEY, nb BLOB);")?;
        let _ = db.exec("CREATE TRIGGER tr2n AFTER UPDATE ON src2n BEGIN INSERT INTO dst2n(nb) VALUES(NEW.r); END;")?;
        let _ = db
            .exec("INSERT INTO src2n VALUES(1, 5.0, 1), (2, 5.0, 1), (3, 5.0, 1), (4, NULL, 1);")?;
        fd_set_row_raw(db, "src2n", 2, &[0x04, 0x00, 0x01, 0x09, 0x05])?;
        fd_set_row_raw(
            db,
            "src2n",
            3,
            &[
                0x04, 0x00, 0x07, 0x09, 0x7f, 0xf8, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            ],
        )?;
        let u2n = "UPDATE src2n SET v = ?1 WHERE id = ?2";
        assert_eq!(fd_kind(db, u2n)?, 7);
        let _ = db.exec("BEGIN;")?;
        let mut st2n = db.prepare(u2n)?;
        let r2n: Result<(), Error> = 'try_61: {
            for &rid in [1i64, 2i64, 3i64].iter() {
                match fd_bind2(&mut st2n, &OwnedVal::Int(2), &OwnedVal::Int(rid)) {
                    Ok(v) => v,
                    Err(e) => break 'try_61 Err(e),
                };
                assert!(
                    !(match fd_try(&mut st2n, db) {
                        Ok(v) => v,
                        Err(e) => break 'try_61 Err(e),
                    })
                );
                assert!(
                    (match fd_step(&mut st2n, db) {
                        Ok(v) => v,
                        Err(e) => break 'try_61 Err(e),
                    }) == StepResult::Done
                );
            }
            match fd_bind2(&mut st2n, &OwnedVal::Int(2), &OwnedVal::Int(4)) {
                Ok(v) => v,
                Err(e) => break 'try_61 Err(e),
            };
            assert!(
                (match fd_try(&mut st2n, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_61 Err(e),
                })
            );
            Ok(())
        };
        checked_finish(st2n, db)?;
        if let Err(e) = r2n {
            return Err(e.into());
        }
        let _ = db.exec("COMMIT;")?;
        assert!(fd_is(
            &fd_text(
                db,
                "SELECT group_concat(typeof(nb), ',') FROM (SELECT nb FROM dst2n ORDER BY id)"
            )?,
            b"real,real,null,null"
        ));
        // 3. Empty AUTOINCREMENT trigger target with negative sqlite_sequence.seq starts at 1 on the fast path.
        let _ = db.exec("CREATE TABLE src3(id INTEGER PRIMARY KEY, v INT CHECK(v >= 0));")?;
        let _ = db.exec("CREATE TABLE aud3(id INTEGER PRIMARY KEY AUTOINCREMENT, v INT);")?;
        let _ = db.exec(
            "CREATE TRIGGER tr3 AFTER UPDATE ON src3 BEGIN INSERT INTO aud3(v) VALUES(NEW.v); END;",
        )?;
        let _ = db.exec("INSERT INTO aud3(v) VALUES(9); DELETE FROM aud3; UPDATE sqlite_sequence SET seq = -5 WHERE name = 'aud3';")?;
        let _ = db.exec("INSERT INTO src3 VALUES(1, 10);")?;
        let u3 = "UPDATE src3 SET v = ?1 WHERE id = ?2";
        assert_eq!(fd_kind(db, u3)?, 7);
        let _ = db.exec("BEGIN;")?;
        let mut st3 = db.prepare(u3)?;
        let r3: Result<(), Error> = 'try_62: {
            match fd_bind2(&mut st3, &OwnedVal::Int(20), &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_62 Err(e),
            };
            assert!(
                (match fd_try(&mut st3, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_62 Err(e),
                })
            );
            Ok(())
        };
        checked_finish(st3, db)?;
        if let Err(e) = r3 {
            return Err(e.into());
        }
        let _ = db.exec("COMMIT;")?;
        assert!(fd_is(
            &fd_text(db, "SELECT id || ':' || v FROM aud3")?,
            b"1:20"
        ));
        assert!(fd_is(
            &fd_text(
                db,
                "SELECT seq || '' FROM sqlite_sequence WHERE name = 'aud3'"
            )?,
            b"1"
        ));
        // 4. REAL-affinity column in CHECK bails out of FastUpdateChecked.
        let _ =
            db.exec("CREATE TABLE src4(id INTEGER PRIMARY KEY, r REAL CHECK(r >= 0), v INT);")?;
        assert_eq!(fd_kind(db, "UPDATE src4 SET v = ?1 WHERE id = ?2")?, 0);
        assert!(fd_ok(db)?);
        Ok(())
    }
}

pub fn fd_w9_find_table(db: &Database, table: &str) -> Result<u64, Error> {
    let Some(cat) = &db.session.catalog else {
        return Err(Error::Corrupt);
    };
    let mut ti = 0u64;
    while ti < cat.schema.tables.len() as u64
        && !name_eq(&cat.schema.tables[ti as usize].name, table)
    {
        ti += 1;
    }
    if ti >= cat.schema.tables.len() as u64 {
        return Err(Error::Corrupt);
    }
    Ok(ti)
}

pub fn fd_w9_cert_fast(db: &mut Database, table: &str, ix_idx: u64) -> Result<bool, Error> {
    fresh_catalog(&mut db.session)?;
    let Some(cat) = &db.session.catalog else {
        return Err(Error::Corrupt);
    };
    let ti = fd_w9_find_table(db, table)?;
    let rules = &cat.tables[ti as usize];
    let primary = &cat.trees[rules.primary.raw as usize];
    let ix = &cat.trees[rules.secondaries[ix_idx as usize].raw as usize];
    let t = &cat.schema.tables[ti as usize];
    mu_certify_lockstep_fast(&mut db.session.pager, t, primary, ix, &mut db.session.tree)
}

pub fn fd_w9_make_idx_leaf(cells: &[&[u8]], usable: u64) -> Vec<u8> {
    let mut raw = Vec::with_capacity(usable as usize);
    for _ in 0..usable {
        raw.push(0);
    }
    raw[0] = 0x0a;
    let n = cells.len() as u64;
    raw[3] = ((n >> 8) & 0xff) as u8;
    raw[4] = (n & 0xff) as u8;
    let mut pos = usable;
    for i in 0..n {
        let c = cells[i as usize];
        let need = c.len() as u64 + 1;
        pos -= need;
        raw[pos as usize] = c.len() as u64 as u8;
        for j in 0..c.len() as u64 {
            raw[(pos + 1 + j) as usize] = c[j as usize];
        }
        let ptr = 8 + (i << 1);
        raw[ptr as usize] = ((pos >> 8) & 0xff) as u8;
        raw[(ptr + 1) as usize] = (pos & 0xff) as u8;
    }
    raw[5] = ((pos >> 8) & 0xff) as u8;
    raw[6] = (pos & 0xff) as u8;
    raw
}

pub fn fd_w9_txt_rec(s: &[u8], rid: u8) -> Bytes {
    let mut b = Bytes::new();
    b.push(3);
    b.push((((s.len() as u64) << 1) + 13) as u8);
    if rid == 0 {
        b.push(8);
    } else if rid == 1 {
        b.push(9);
    } else {
        b.push(1);
    }
    for i in 0..s.len() as u64 {
        b.push(s[i as usize]);
    }
    if rid != 0 && rid != 1 {
        b.push(rid);
    }
    b
}

#[test]
fn mu_certify_lockstep_fast_hits_and_bailout_guards() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/w9_cert", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        // 1. Empty table returns true.
        let _ = db.exec("CREATE TABLE e0(id INTEGER PRIMARY KEY, k INT UNIQUE, v INT);")?;
        assert!(fd_w9_cert_fast(db, "e0", 0)?);
        // 2. Multi-page strictly ascending INT index (covers 0, 1, 1/2/4/8B, i64::MIN/MAX, IndexBranch + IndexLeaf).
        let _ = db.exec("CREATE TABLE ti(id INTEGER PRIMARY KEY, k INT UNIQUE, pad TEXT);")?;
        let _ = db.exec("BEGIN;")?;
        let _ = db.exec("INSERT INTO ti VALUES(1, -9223372036854775808, 'min');")?;
        let _ = db.exec("INSERT INTO ti VALUES(2, 0, 'z');")?;
        let _ = db.exec("INSERT INTO ti VALUES(3, 1, 'o');")?;
        let mut sti = db.prepare(
            "INSERT INTO ti VALUES(?1, ?2, 'pppppppppppppppppppppppppppppppppppppppppppppppp')",
        )?;
        let ri: Result<(), Error> = 'try_63: {
            for i in 4i64..420 {
                match sti.bind(1, &OwnedVal::Int(i)) {
                    Ok(v) => v,
                    Err(e) => break 'try_63 Err(e),
                };
                match sti.bind(2, &OwnedVal::Int(i * 1000)) {
                    Ok(v) => v,
                    Err(e) => break 'try_63 Err(e),
                };
                assert!(
                    (match fd_step(&mut sti, db) {
                        Ok(v) => v,
                        Err(e) => break 'try_63 Err(e),
                    }) == StepResult::Done
                );
            }
            Ok(())
        };
        checked_finish(sti, db)?;
        if let Err(e) = ri {
            return Err(e.into());
        }
        let _ = db.exec("INSERT INTO ti VALUES(421, 9223372036854775807, 'max');")?;
        let _ = db.exec("COMMIT;")?;
        assert!(fd_w9_cert_fast(db, "ti", 0)?);
        // fast_paths = false bails out and restores seek mark.
        let req_before = db.session.pager.requests;
        db.session.pager.fast_paths = false;
        assert!(!fd_w9_cert_fast(db, "ti", 0)?);
        assert_eq!(db.session.pager.requests, req_before);
        db.session.pager.fast_paths = true;
        // 3. Multi-page strictly ascending TEXT index (including empty string "").
        let _ = db.exec("CREATE TABLE tt(id INTEGER PRIMARY KEY, k TEXT UNIQUE, pad TEXT);")?;
        let _ = db.exec("BEGIN;")?;
        let _ = db.exec("INSERT INTO tt VALUES(1, '', 'empty');")?;
        let mut stt = db.prepare(
            "INSERT INTO tt VALUES(?1, ?2, 'qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq')",
        )?;
        let rt: Result<(), Error> = 'try_64: {
            for i in 2i64..360 {
                let d0 = 48 + ((i / 100) % 10) as u8;
                let d1 = 48 + ((i / 10) % 10) as u8;
                let d2 = 48 + (i % 10) as u8;
                match stt.bind(1, &OwnedVal::Int(i)) {
                    Ok(v) => v,
                    Err(e) => break 'try_64 Err(e),
                };
                match stt.bind(2, &OwnedVal::Text(vec![107, d0, d1, d2, 95, 120])) {
                    Ok(v) => v,
                    Err(e) => break 'try_64 Err(e),
                };
                assert!(
                    (match fd_step(&mut stt, db) {
                        Ok(v) => v,
                        Err(e) => break 'try_64 Err(e),
                    }) == StepResult::Done
                );
            }
            Ok(())
        };
        checked_finish(stt, db)?;
        if let Err(e) = rt {
            return Err(e.into());
        }
        let _ = db.exec("COMMIT;")?;
        assert!(fd_w9_cert_fast(db, "tt", 0)?);
        // 4. Mixed INT < TEXT succeeds; TEXT then INT bails out.
        let _ = db.exec("CREATE TABLE tm_ok(id INTEGER PRIMARY KEY, k ANY UNIQUE);")?;
        let _ = db.exec("INSERT INTO tm_ok VALUES(1, 5), (2, 'abc');")?;
        assert!(fd_w9_cert_fast(db, "tm_ok", 0)?);
        let _ = db.exec("CREATE TABLE tm_bad(id INTEGER PRIMARY KEY, k ANY UNIQUE);")?;
        let _ = db.exec("INSERT INTO tm_bad VALUES(1, 'abc'), (2, 5);")?;
        assert!(!fd_w9_cert_fast(db, "tm_bad", 0)?);
        // 5. Bailout guards: REAL affinity, NULL, REAL, BLOB, DESC, NOCASE, partial, out-of-order, non-canonical int, duplicate, generated.
        let _ = db.exec("CREATE TABLE tr(id INTEGER PRIMARY KEY, k REAL UNIQUE); INSERT INTO tr VALUES(1, 1.0);")?;
        assert!(!fd_w9_cert_fast(db, "tr", 0)?);
        let _ = db.exec("CREATE TABLE tn(id INTEGER PRIMARY KEY, k INT UNIQUE); INSERT INTO tn VALUES(1, NULL);")?;
        assert!(!fd_w9_cert_fast(db, "tn", 0)?);
        let _ = db.exec(
            "CREATE TABLE tf(id INTEGER PRIMARY KEY, k INT UNIQUE); INSERT INTO tf VALUES(1, 1.5);",
        )?;
        assert!(!fd_w9_cert_fast(db, "tf", 0)?);
        let _ = db.exec("CREATE TABLE tb(id INTEGER PRIMARY KEY, k INT UNIQUE); INSERT INTO tb VALUES(1, X'0102');")?;
        assert!(!fd_w9_cert_fast(db, "tb", 0)?);
        let _ = db.exec("CREATE TABLE td(id INTEGER PRIMARY KEY, k INT); CREATE UNIQUE INDEX td_k ON td(k DESC); INSERT INTO td VALUES(1, 1);")?;
        assert!(!fd_w9_cert_fast(db, "td", 0)?);
        let _ = db.exec("CREATE TABLE tc(id INTEGER PRIMARY KEY, k TEXT COLLATE NOCASE UNIQUE); INSERT INTO tc VALUES(1, 'a');")?;
        assert!(!fd_w9_cert_fast(db, "tc", 0)?);
        let _ = db.exec("CREATE TABLE tp(id INTEGER PRIMARY KEY, k INT); CREATE UNIQUE INDEX tp_k ON tp(k) WHERE k IS NOT NULL; INSERT INTO tp VALUES(1, 1);")?;
        assert!(!fd_w9_cert_fast(db, "tp", 0)?);
        let _ = db.exec("CREATE TABLE to_(id INTEGER PRIMARY KEY, k INT UNIQUE); INSERT INTO to_ VALUES(1, 10), (2, 5);")?;
        assert!(!fd_w9_cert_fast(db, "to_", 0)?);
        let _ = db.exec("CREATE TABLE tdup(id INTEGER PRIMARY KEY, k INT); CREATE INDEX tdup_k ON tdup(k); INSERT INTO tdup VALUES(1, 5), (2, 5);")?;
        assert!(!fd_w9_cert_fast(db, "tdup", 0)?);
        let _ = db.exec("CREATE TABLE tgen(id INTEGER PRIMARY KEY, k INT UNIQUE, g INT GENERATED ALWAYS AS (k + 1) VIRTUAL); INSERT INTO tgen(id, k) VALUES(1, 1);")?;
        assert!(!fd_w9_cert_fast(db, "tgen", 0)?);
        // Non-canonical integer 0 stored as serial type 1 (1 byte 0x00) instead of 8, and NaN serial type 7.
        let _ = db.exec(
            "CREATE TABLE tnc(id INTEGER PRIMARY KEY, k INT UNIQUE); INSERT INTO tnc VALUES(1, 0);",
        )?;
        assert!(fd_w9_cert_fast(db, "tnc", 0)?);
        fd_set_row_raw(db, "tnc", 1, &[0x03, 0x00, 0x01, 0x00])?;
        assert!(!fd_w9_cert_fast(db, "tnc", 0)?);
        let _ = db.exec("CREATE TABLE tnan(id INTEGER PRIMARY KEY, k INT UNIQUE); INSERT INTO tnan VALUES(1, 2);")?;
        fd_set_row_raw(
            db,
            "tnan",
            1,
            &[
                0x03, 0x00, 0x07, 0x7f, 0xf8, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            ],
        )?;
        assert!(!fd_w9_cert_fast(db, "tnan", 0)?);
        let _ = db.exec("DROP TABLE tnan; DROP TABLE tnc;")?;
        // Corrupt primary-vs-index mismatch bails out of lockstep fast path and full mu_certify fails with Corrupt.
        let _ = db.exec("CREATE TABLE tbad(id INTEGER PRIMARY KEY, k INT UNIQUE); INSERT INTO tbad VALUES(1, 10), (2, 20);")?;
        assert!(fd_w9_cert_fast(db, "tbad", 0)?);
        fd_set_row_raw(db, "tbad", 2, &[0x03, 0x00, 0x01, 21])?;
        assert!(!fd_w9_cert_fast(db, "tbad", 0)?);
        let cert_res: Result<(), Error> = 'try_65: {
            match fresh_catalog(&mut db.session) {
                Ok(v) => v,
                Err(e) => break 'try_65 Err(e),
            };
            let Some(cat) = &db.session.catalog else {
                break 'try_65 Err(Error::Corrupt);
            };
            let ti2 = match fd_w9_find_table(db, "tbad") {
                Ok(v) => v,
                Err(e) => break 'try_65 Err(e),
            };
            let tid = TableId { raw: ti2 as u32 };
            let ix2 = &cat.trees[cat.tables[ti2 as usize].secondaries[0].raw as usize];
            match mu_certify(&mut db.session.pager, cat, tid, ix2, &mut db.session.tree) {
                Ok(v) => v,
                Err(e) => break 'try_65 Err(e),
            }
            Ok(())
        };
        assert!(matches!(cert_res, Err(Error::Corrupt)));
        let _ = db.exec("DROP TABLE tbad;")?;
        assert!(fd_ok(db)?);
        Ok(())
    }
}

#[test]
fn seek_page_and_kp_slot_boundary_guards_4_7_and_8_16_fast_paths_and_fd_find_tracked() -> TestResult
{
    {
        let _fs = MemRoot::new();

        // 1. Empty and undersized slices bail out cleanly without panicking.
        let empty: [u8; 0] = [];
        let tiny = [0u8; 16];
        let meta_bad = (8u64 << 36) | (8 << 16) | 1;
        assert_eq!(
            (seek_page_text_bin(&empty, b"k000001", meta_bad, 0, 0) >> 32),
            4
        );
        assert_eq!(
            (seek_page_text_bin(&tiny, b"k000001", meta_bad, 0, 0) >> 32),
            4
        );
        assert_eq!((seek_page_int_eq(&empty, meta_bad, 1) >> 32), 4);
        assert_eq!((seek_page_int_eq(&tiny, meta_bad, 1) >> 32), 4);
        assert_eq!((seek_page_int_range(&empty, meta_bad, 0, 10) >> 32), 4);
        let (mut lo0, mut hi0, mut eq0) = (0u32, 1u32, NO_FRAME);
        assert!(!kp_slot_text1(
            &empty,
            2,
            0,
            8,
            8,
            1,
            SlotKind::Leaf,
            127,
            b"k000001",
            0,
            &mut lo0,
            &mut hi0,
            &mut eq0
        ));
        assert!(!kp_slot_text1(
            &tiny,
            2,
            0,
            8,
            8,
            1,
            SlotKind::Leaf,
            127,
            b"k000001",
            0,
            &mut lo0,
            &mut hi0,
            &mut eq0
        ));
        assert!(!kp_slot_int1(
            &empty,
            2,
            0,
            8,
            8,
            1,
            SlotKind::Leaf,
            127,
            1,
            0,
            &mut lo0,
            &mut hi0,
            &mut eq0
        ));
        assert_eq!((seek_page_text_bin_4_7(&empty, 8, 8, 1, 7, 0, 0) >> 32), 4);
        // 2. seek_page_text_bin_4_7 + seek_page_text_bin on uniform 7-byte and mixed-length pages (4096B and 512B).
        let r0 = fd_w9_txt_rec(b"k000001", 1);
        let r1 = fd_w9_txt_rec(b"k000005", 2);
        let r2 = fd_w9_txt_rec(b"k000009", 3);
        let pg = fd_w9_make_idx_leaf(&[&r0, &r1, &r2], 4096);
        let pb = &pg;
        let content = load_u16_be(pb, 5) as u64;
        let meta = (8u64 << 36) | (content << 16) | 3;
        let p_hit = seek_page_text_bin(pb, b"k000005", meta, 0, 0);
        assert!((p_hit & 0xffff) == 1 && ((p_hit >> 16) & 0xffff) == 1 && (p_hit >> 32) == 0);
        let p_uhit = seek_page_text_bin(pb, b"k000005", meta | (1 << 52), 0, 0);
        assert!((p_uhit & 0xffff) == 1 && ((p_uhit >> 16) & 0xffff) == 1 && (p_uhit >> 32) == 0);
        let p_miss = seek_page_text_bin(pb, b"k000003", meta, 0, 0);
        assert!((p_miss & 0xffff) == 1 && (p_miss >> 32) == 1);
        let p_end = seek_page_text_bin(pb, b"k000099", meta, 0, 0);
        assert!((p_end & 0xffff) == 3 && (p_end >> 32) == 2);
        // Mixed-length keys (3B, 7B, 10B) trigger 4..7 loop break and preserve exact hi_ord.
        let rm0 = fd_w9_txt_rec(b"aaa", 1);
        let rm1 = fd_w9_txt_rec(b"k000005", 2);
        let rm2 = fd_w9_txt_rec(b"zzzzzzzzzz", 3);
        let pgm = fd_w9_make_idx_leaf(&[&rm0, &rm1, &rm2], 4096);
        let pbm = &pgm;
        let cm = load_u16_be(pbm, 5) as u64;
        let mm = (8u64 << 36) | (cm << 16) | 3;
        let pm_hit = seek_page_text_bin(pbm, b"k000005", mm, 0, 0);
        assert!((pm_hit & 0xffff) == 1 && (pm_hit >> 32) == 0);
        // kp_slot_text1 on 4..7B and 8..16B keys (strict & non-strict) and hlen == 3 internal serial 10 bailout.
        let (mut l1, mut h1, mut e1) = (0u32, 3u32, NO_FRAME);
        assert!(kp_slot_text1(
            pb,
            2,
            0,
            8,
            content,
            3,
            SlotKind::Leaf,
            127,
            b"k000005",
            0,
            &mut l1,
            &mut h1,
            &mut e1
        ));
        assert!(l1 == 1 && e1 == 1);
        let (mut l2, mut h2, mut e2) = (0u32, 3u32, NO_FRAME);
        assert!(kp_slot_text1(
            pb,
            2,
            0,
            8,
            content,
            3,
            SlotKind::Leaf,
            127,
            b"k000005",
            1,
            &mut l2,
            &mut h2,
            &mut e2
        ));
        assert!(l2 == 2 && e2 == NO_FRAME);
        let rl0 = fd_w9_txt_rec(b"c-000001-1", 1);
        let rl1 = fd_w9_txt_rec(b"c-000005-1", 2);
        let pgl = fd_w9_make_idx_leaf(&[&rl0, &rl1], 4096);
        let pbl = &pgl;
        let cl = load_u16_be(pbl, 5) as u64;
        let (mut l3, mut h3, mut e3) = (0u32, 2u32, NO_FRAME);
        assert!(kp_slot_text1(
            pbl,
            2,
            0,
            8,
            cl,
            2,
            SlotKind::Leaf,
            127,
            b"c-000005-1",
            0,
            &mut l3,
            &mut h3,
            &mut e3
        ));
        assert!(l3 == 1 && e3 == 1);
        let (mut l3s, mut h3s, mut e3s) = (0u32, 2u32, NO_FRAME);
        assert!(kp_slot_text1(
            pbl,
            2,
            0,
            8,
            cl,
            2,
            SlotKind::Leaf,
            127,
            b"c-000005-1",
            1,
            &mut l3s,
            &mut h3s,
            &mut e3s
        ));
        assert!(l3s == 2 && e3s == NO_FRAME);
        let bad_tail = [3u8, 27u8, 10u8, 107u8, 48u8, 48u8, 48u8, 48u8, 48u8, 49u8];
        let pgb = fd_w9_make_idx_leaf(&[&bad_tail], 4096);
        let pbb = &pgb;
        let cb = load_u16_be(pbb, 5) as u64;
        let (mut l4, mut h4, mut e4) = (0u32, 1u32, NO_FRAME);
        assert!(!kp_slot_text1(
            pbb,
            2,
            0,
            8,
            cb,
            1,
            SlotKind::Leaf,
            127,
            b"k000001",
            0,
            &mut l4,
            &mut h4,
            &mut e4
        ));
        // Direct boundary checks for kp_tail_fast, page_int_tail, and seek_page_text_bin_4_7.
        assert!(!kp_tail_fast(&empty, 0, 0, 0, 0));
        assert!(!kp_tail_fast(&empty, 0, 1, 0, 0));
        assert!(!kp_tail_fast(&empty, 0, 2, 2, 2));
        assert!(!kp_tail_fast(&empty, 0, 3, 0, 0));
        assert!(!kp_tail_fast(&empty, 0, 4, 0, 0));
        assert!(!kp_tail_fast(&empty, 0, 5, 0, 0));
        let b2 = [0u8, 0u8];
        assert!(!kp_tail_fast(&b2, 0, 0, 0, 0));
        assert!(!kp_tail_fast(&b2, 0, 1, 1, 1));
        assert!(!kp_tail_fast(&b2, u64::MAX, 3, 0, 0));
        assert!(kp_tail_fast(&b2, 0, 2, 2, 2));
        assert!(!kp_tail_fast(&b2, 0, 2, 1, 0));
        assert!(!kp_tail_fast(&b2, 0, 2, u64::MAX, u64::MAX - 1));
        let b3 = [0u8, 0u8, 1u8];
        assert!(!kp_tail_fast(&b3, 0, 3, u64::MAX, 0));
        assert!(!kp_tail_fast(&b3, 0, 3, 2, 2));
        assert!(kp_tail_fast(&b3, 0, 3, 3, 4));
        assert!(!kp_tail_fast(&[0, 0, 10], 0, 3, 3, 3));
        let b4 = [0u8, 0u8, 1u8, 1u8];
        assert!(!kp_tail_fast(&b4, 0, 4, u64::MAX, 1));
        assert!(!kp_tail_fast(&b4, 0, 4, 4, 5));
        assert!(kp_tail_fast(&b4, 0, 4, 4, 6));
        assert!(!kp_tail_fast(&[0, 0, 1, 11], 0, 4, 4, 5));
        let b5 = [0u8, 0u8, 0u8, 0u8, 0u8];
        assert!(!kp_tail_fast(&b5, 0, 5, 1, 0));
        assert!(!kp_tail_fast(&b5, 0, 5, 0, 4));
        assert!(kp_tail_fast(&b5, 0, 5, 5, 5));
        assert!(!kp_tail_fast(&[0, 0, 10, 0, 0], 0, 5, 0, u64::MAX));
        let p8 = [
            0x80u8, 0x01u8, 0x23u8, 0x45u8, 0x67u8, 0x89u8, 0xabu8, 0xcdu8,
        ];
        assert_eq!(page_int_tail(&p8, 0, 0), 0);
        assert_eq!(page_int_tail(&p8, 0, 7), 0);
        assert_eq!(page_int_tail(&p8, 0, 8), 0);
        assert_eq!(page_int_tail(&p8, 0, 9), 1);
        assert_eq!(page_int_tail(&p8, 0, 10), 0);
        assert_eq!(page_int_tail(&p8, 0, 255), 0);
        assert_eq!(page_int_tail(&empty, 0, 8), 0);
        assert_eq!(page_int_tail(&empty, 0, 9), 1);
        assert_eq!(page_int_tail(&p8, u64::MAX, 1), 0);
        assert_eq!(page_int_tail(&p8, u64::MAX, 5), 0);
        assert_eq!(page_int_tail(&p8, u64::MAX, 6), 0);
        assert_eq!(page_int_tail(&p8, 8, 1), 0);
        assert_eq!(page_int_tail(&p8, 3, 5), 0);
        assert_eq!(page_int_tail(&p8, 1, 6), 0);
        for &tv in [1u8, 2u8, 3u8, 4u8, 5u8, 6u8, 8u8, 9u8].iter() {
            let wv = int_width(tv);
            let off_tail = 8 - wv;
            assert_eq!(
                page_int_tail(&p8, off_tail, tv),
                read_int_fast(&p8, off_tail, tv)
            );
            assert_eq!(page_int_tail(&p8, 0, tv), read_int_fast(&p8, 0, tv));
        }
        assert_eq!(
            (seek_page_text_bin_4_7(&empty, 8, 8, 0x1_0000, 7, 0, 0) >> 32),
            4
        );
        assert_eq!(
            (seek_page_text_bin_4_7(&empty, 8, 8, u64::MAX, 7, 0, 0) >> 32),
            4
        );
        assert_eq!(
            (seek_page_text_bin_4_7(pb, 8, content, 0x1_0000, 7, 0, 0) >> 32),
            4
        );
        assert_eq!(
            (seek_page_text_bin_4_7(pb, 8, content, u64::MAX, 7, 0, 0) >> 32),
            4
        );
        // 3. Fast DML fast-path execution via db.prepare + fd_try == true:
        //    fast_wr_insert (7B + 10B TEXT PK, multi-page splits), fast_upsert_unique (INT hit/miss/i64::MIN/NULL + TEXT-affinity coercion), fast_upsert_wr.
        let db = Database::open_writer("/w9_fd", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE wr(k TEXT PRIMARY KEY, v INT, pad TEXT) WITHOUT ROWID;")?;
        let _ = db.exec("BEGIN;")?;
        let mut swr = db.prepare(
            "INSERT INTO wr VALUES(?1, ?2, 'pppppppppppppppppppppppppppppppppppppppppppppppp')",
        )?;
        let rwr: Result<(), Error> = 'try_66: {
            for i in 0i64..260 {
                let d0 = 48 + ((i / 100) % 10) as u8;
                let d1 = 48 + ((i / 10) % 10) as u8;
                let d2 = 48 + (i % 10) as u8;
                match swr.bind(1, &OwnedVal::Text(vec![107, 48, 48, 48, d0, d1, d2])) {
                    Ok(v) => v,
                    Err(e) => break 'try_66 Err(e),
                };
                match swr.bind(2, &OwnedVal::Int(i)) {
                    Ok(v) => v,
                    Err(e) => break 'try_66 Err(e),
                };
                assert!(
                    (match fd_try(&mut swr, db) {
                        Ok(v) => v,
                        Err(e) => break 'try_66 Err(e),
                    })
                );
            }
            match swr.bind(1, &OwnedVal::Text(b"k000000001".to_vec())) {
                Ok(v) => v,
                Err(e) => break 'try_66 Err(e),
            };
            match swr.bind(2, &OwnedVal::Int(300)) {
                Ok(v) => v,
                Err(e) => break 'try_66 Err(e),
            };
            assert!(
                (match fd_try(&mut swr, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_66 Err(e),
                })
            );
            Ok(())
        };
        checked_finish(swr, db)?;
        if let Err(e) = rwr {
            return Err(e.into());
        }
        let mut suwr = db.prepare(
            "INSERT INTO wr VALUES(?1, ?2, 'x') ON CONFLICT(k) DO UPDATE SET v = excluded.v + 10",
        )?;
        let ruwr: Result<(), Error> = 'try_67: {
            match suwr.bind(1, &OwnedVal::Text(b"k000042".to_vec())) {
                Ok(v) => v,
                Err(e) => break 'try_67 Err(e),
            };
            match suwr.bind(2, &OwnedVal::Int(7)) {
                Ok(v) => v,
                Err(e) => break 'try_67 Err(e),
            };
            assert!(
                (match fd_try(&mut suwr, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_67 Err(e),
                })
            );
            match suwr.bind(1, &OwnedVal::Text(b"k000999".to_vec())) {
                Ok(v) => v,
                Err(e) => break 'try_67 Err(e),
            };
            match suwr.bind(2, &OwnedVal::Int(9)) {
                Ok(v) => v,
                Err(e) => break 'try_67 Err(e),
            };
            assert!(
                (match fd_try(&mut suwr, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_67 Err(e),
                })
            );
            Ok(())
        };
        checked_finish(suwr, db)?;
        if let Err(e) = ruwr {
            return Err(e.into());
        }
        let _ = db.exec("COMMIT;")?;
        assert!(fd_is(
            &fd_text(db, "SELECT v || '' FROM wr WHERE k = 'k000042'")?,
            b"17"
        ));
        assert!(fd_is(
            &fd_text(db, "SELECT v || '' FROM wr WHERE k = 'k000999'")?,
            b"9"
        ));
        assert!(fd_is(
            &fd_text(db, "SELECT v || '' FROM wr WHERE k = 'k000000001'")?,
            b"300"
        ));
        // fast_upsert_unique with INT key (hit + miss), NULL bailout, and TEXT-affinity unique col bound with INT.
        let _ = db.exec("CREATE TABLE uq(k INT UNIQUE, v INT);")?;
        let _ = db.exec("INSERT INTO uq(k, v) VALUES(1, 1);")?;
        assert_eq!(
            fd_kind(
                db,
                "INSERT INTO uq(k, v) VALUES(?1, ?2) ON CONFLICT(k) DO UPDATE SET v = v + excluded.v"
            )?,
            6
        );
        let _ = db.exec("BEGIN;")?;
        let mut suq = db.prepare(
            "INSERT INTO uq(k, v) VALUES(?1, ?2) ON CONFLICT(k) DO UPDATE SET v = v + excluded.v",
        )?;
        let ruq: Result<(), Error> = 'try_68: {
            // Seed coverage certificate with one ordinary upsert if needed, then verify fast_upsert_unique hits & misses via fd_try == true.
            match suq.bind(1, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_68 Err(e),
            };
            match suq.bind(2, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_68 Err(e),
            };
            if !(match fd_try(&mut suq, db) {
                Ok(v) => v,
                Err(e) => break 'try_68 Err(e),
            }) {
                assert!(
                    (match fd_step(&mut suq, db) {
                        Ok(v) => v,
                        Err(e) => break 'try_68 Err(e),
                    }) == StepResult::Done
                );
            }
            match suq.bind(1, &OwnedVal::Int(10)) {
                Ok(v) => v,
                Err(e) => break 'try_68 Err(e),
            };
            match suq.bind(2, &OwnedVal::Int(3)) {
                Ok(v) => v,
                Err(e) => break 'try_68 Err(e),
            };
            assert!(
                (match fd_try(&mut suq, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_68 Err(e),
                })
            );
            match suq.bind(1, &OwnedVal::Int(10)) {
                Ok(v) => v,
                Err(e) => break 'try_68 Err(e),
            };
            match suq.bind(2, &OwnedVal::Int(4)) {
                Ok(v) => v,
                Err(e) => break 'try_68 Err(e),
            };
            assert!(
                (match fd_try(&mut suq, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_68 Err(e),
                })
            );
            match suq.bind(1, &OwnedVal::Int(-9223372036854775808)) {
                Ok(v) => v,
                Err(e) => break 'try_68 Err(e),
            };
            match suq.bind(2, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_68 Err(e),
            };
            assert!(
                (match fd_try(&mut suq, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_68 Err(e),
                })
            );
            match suq.bind(1, &OwnedVal::Null) {
                Ok(v) => v,
                Err(e) => break 'try_68 Err(e),
            };
            match suq.bind(2, &OwnedVal::Int(5)) {
                Ok(v) => v,
                Err(e) => break 'try_68 Err(e),
            };
            assert!(
                !(match fd_try(&mut suq, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_68 Err(e),
                })
            );
            assert!(
                (match fd_step(&mut suq, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_68 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(suq, db)?;
        if let Err(e) = ruq {
            return Err(e.into());
        }
        let _ = db.exec("COMMIT;")?;
        assert!(fd_is(
            &fd_text(db, "SELECT v || '' FROM uq WHERE k = 10")?,
            b"7"
        ));
        // TEXT-affinity unique column with integer bound argument must coerce to TEXT '42', not probe INT 42.
        let _ = db.exec("CREATE TABLE uqt(id INTEGER PRIMARY KEY, k TEXT UNIQUE, v INT);")?;
        let _ = db.exec("INSERT INTO uqt(k, v) VALUES('42', 1);")?;
        let _ = db.exec("BEGIN;")?;
        let mut suqt = db.prepare(
            "INSERT INTO uqt(k, v) VALUES(?1, ?2) ON CONFLICT(k) DO UPDATE SET v = v + excluded.v",
        )?;
        let ruqt: Result<(), Error> = 'try_69: {
            // Seed coverage certificate first, then prove fast_upsert_unique executes (fd_try == true).
            match suqt.bind(1, &OwnedVal::Text(b"seed".to_vec())) {
                Ok(v) => v,
                Err(e) => break 'try_69 Err(e),
            };
            match suqt.bind(2, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_69 Err(e),
            };
            if !(match fd_try(&mut suqt, db) {
                Ok(v) => v,
                Err(e) => break 'try_69 Err(e),
            }) {
                assert!(
                    (match fd_step(&mut suqt, db) {
                        Ok(v) => v,
                        Err(e) => break 'try_69 Err(e),
                    }) == StepResult::Done
                );
            }
            match suqt.bind(1, &OwnedVal::Int(42)) {
                Ok(v) => v,
                Err(e) => break 'try_69 Err(e),
            };
            match suqt.bind(2, &OwnedVal::Int(9)) {
                Ok(v) => v,
                Err(e) => break 'try_69 Err(e),
            };
            assert!(
                (match fd_try(&mut suqt, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_69 Err(e),
                })
            );
            Ok(())
        };
        checked_finish(suqt, db)?;
        if let Err(e) = ruqt {
            return Err(e.into());
        }
        let _ = db.exec("COMMIT;")?;
        assert!(fd_is(
            &fd_text(db, "SELECT count(*) || ':' || max(v) FROM uqt")?,
            b"2:10"
        ));
        assert!(fd_is(
            &fd_text(db, "SELECT v || '' FROM uqt WHERE k = '42'")?,
            b"10"
        ));
        // 4. fd_tracked / fd_tracked_upsert skip .Unavailable and return true for .Ready / .Collecting;
        //    fast_counted_opt preserves .Unavailable -> .Active([]) and saturates total_changes at i64.MAX.
        let none_sets: [FastSet; 0] = [];
        let tid_u = TableId { raw: 99 };
        let usets0 = [FastUpsertSet {
            col: 0,
            field: 0,
            rhs: FastUpsertRhs::Atom(FastAtom::Int(1)),
            dst_aff: Affinity::Integer,
        }];
        let ev_unavail = Evidence {
            coverage: Vec::new(),
            committed: vec![Classes {
                table: tid_u,
                column: ColumnId { raw: 0 },
                state: ClassCounts::Unavailable,
            }],
            current: ClassWork::Same,
            trusted: false,
        };
        let ev_ready = Evidence {
            coverage: Vec::new(),
            committed: vec![Classes {
                table: tid_u,
                column: ColumnId { raw: 0 },
                state: ClassCounts::Ready(Vec::new()),
            }],
            current: ClassWork::Same,
            trusted: false,
        };
        let ev_collect = Evidence {
            coverage: Vec::new(),
            committed: vec![Classes {
                table: tid_u,
                column: ColumnId { raw: 0 },
                state: ClassCounts::Collecting(Vec::new()),
            }],
            current: ClassWork::Same,
            trusted: false,
        };
        assert!(!fd_tracked(&ev_unavail, tid_u, &none_sets, true));
        assert!(!fd_tracked_upsert(&ev_unavail, tid_u, &usets0));
        assert!(fd_tracked(&ev_ready, tid_u, &none_sets, true));
        assert!(fd_tracked(&ev_collect, tid_u, &none_sets, true));
        assert!(fd_tracked_upsert(&ev_ready, tid_u, &usets0));
        assert!(fd_tracked_upsert(&ev_collect, tid_u, &usets0));
        let prev_cur = std::mem::replace(&mut db.session.facts.current, ClassWork::Unavailable);
        let ep = db.session.pager.schema_epoch;
        let mut0 = db.session.pager.mutation;
        fast_counted_opt(&mut db.session, tid_u, ep, mut0, 77, false);
        assert!(matches!(db.session.facts.current, ClassWork::Active(_)));
        let prev_total = db.session.pager.sql.total_changes;
        db.session.pager.sql.total_changes = i64::MAX;
        fast_counted_opt(&mut db.session, tid_u, ep, mut0, 78, false);
        assert_eq!(db.session.pager.sql.total_changes, i64::MAX);
        db.session.pager.sql.total_changes = prev_total;
        db.session.facts.current = prev_cur;
        // 5. 512B page (u < 620) skips seek_page_text_bin_4_7 and still finds exact slot;
        //    seek_page_int_eq / seek_page_int_range / kp_slot_int1 handle final-7-byte cells (page_int_tail),
        //    NULL, st=8 (0), st=9 (1), and i64::MIN/MAX.
        let pg512 = fd_w9_make_idx_leaf(&[&r0, &r1], 512);
        let pb512 = &pg512;
        let c512 = load_u16_be(pb512, 5) as u64;
        let m512 = (8u64 << 36) | (c512 << 16) | 2;
        let p512 = seek_page_text_bin(pb512, b"k000005", m512, 0, 0);
        assert!((p512 & 0xffff) == 1 && (p512 >> 32) == 0);
        let ic_null = [3u8, 0u8, 1u8, 1u8];
        let ic_min = [3u8, 6u8, 9u8, 0x80u8, 0u8, 0u8, 0u8, 0u8, 0u8, 0u8, 0u8];
        let ic_zero = [3u8, 8u8, 1u8, 2u8];
        let ic_one = [3u8, 9u8, 1u8, 3u8];
        let ic_tail = [3u8, 1u8, 9u8, 42u8];
        let ic_max = [
            3u8, 6u8, 1u8, 0x7fu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 5u8,
        ];
        let pgi = fd_w9_make_idx_leaf(
            &[&ic_null, &ic_min, &ic_zero, &ic_one, &ic_tail, &ic_max],
            512,
        );
        // Construct a 1-cell page whose single 1-byte int lands at offset 511 (512 - 1, at > u - 8 -> page_int_tail).
        let pgi_tail = fd_w9_make_idx_leaf(&[&ic_tail], 512);
        let pbt = &pgi_tail;
        let ct = load_u16_be(pbt, 5) as u64;
        let mt = (8u64 << 36) | (ct << 16) | 1;
        let pt_hit = seek_page_int_eq(pbt, mt, 42);
        assert!((pt_hit & 0xffff) == 0 && (pt_hit >> 32) == 0);
        let (mut lt, mut ht, mut et) = (0u32, 1u32, NO_FRAME);
        assert!(kp_slot_int1(
            pbt,
            2,
            0,
            8,
            ct,
            1,
            SlotKind::Leaf,
            127,
            42,
            0,
            &mut lt,
            &mut ht,
            &mut et
        ));
        assert!(lt == 0 && et == 0);
        let pbi = &pgi;
        let ci = load_u16_be(pbi, 5) as u64;
        let mi = (8u64 << 36) | (ci << 16) | 6;
        let p_min = seek_page_int_eq(pbi, mi, -9223372036854775808);
        assert!((p_min & 0xffff) == 1 && (p_min >> 32) == 0);
        assert_eq!((seek_page_int_eq(pbi, mi, 0) & 0xffff), 2);
        assert_eq!((seek_page_int_eq(pbi, mi, 1) & 0xffff), 3);
        assert_eq!((seek_page_int_eq(pbi, mi, 42) & 0xffff), 4);
        let p_max = seek_page_int_eq(pbi, mi, 9223372036854775807);
        assert!((p_max & 0xffff) == 5 && (p_max >> 32) == 0);
        let mr = mi
            | ((SF_HAS_LO as u64) << 44)
            | ((SF_LO_INC as u64) << 44)
            | ((SF_HAS_HI as u64) << 44)
            | ((SF_HI_INC as u64) << 44);
        let pr = seek_page_int_range(pbi, mr, 0, 1);
        assert!((pr & 0xffff) == 2 && (pr >> 32) == 0);
        // 6. fd_find_index_int1 / text1 reject fast_paths=false and .Rowids specs; fd_find_record_fast handles empty/malformed rec.
        fresh_catalog(&mut db.session)?;
        let Some(cat2) = &db.session.catalog else {
            return Err(Error::Corrupt.into());
        };
        let ti_u = fd_w9_find_table(db, "uq")?;
        let pri_u = &cat2.trees[cat2.tables[ti_u as usize].primary.raw as usize];
        let sec_u = &cat2.trees[cat2.tables[ti_u as usize].secondaries[0].raw as usize];
        assert!(matches!(
            fd_find_index_int1(&mut db.session.pager, pri_u, 10, 0, &mut db.session.tree)?,
            None
        ));
        assert!(matches!(
            fd_find_index_text1(&mut db.session.pager, pri_u, b"a", 0, &mut db.session.tree)?,
            None
        ));
        db.session.pager.fast_paths = false;
        assert!(matches!(
            fd_find_index_int1(&mut db.session.pager, sec_u, 10, 0, &mut db.session.tree)?,
            None
        ));
        assert!(matches!(
            fd_find_index_text1(&mut db.session.pager, sec_u, b"a", 0, &mut db.session.tree)?,
            None
        ));
        db.session.pager.fast_paths = true;
        let bad_rec = [3u8, 1u8, 10u8, 10u8];
        assert!(matches!(
            fd_find_record_fast(
                &mut db.session.pager,
                sec_u,
                &bad_rec,
                1,
                &mut db.session.tree
            ),
            Err(_)
        ));
        assert!(matches!(
            fd_find_record_fast(
                &mut db.session.pager,
                sec_u,
                &empty,
                1,
                &mut db.session.tree
            ),
            Err(_)
        ));
        assert!(fd_ok(db)?);
        Ok(())
    }
}

// Targeted tests for Wave 10 optimizations:
// - verify_seek_table_fast / verify_seek_leaf_fast / verify_seek_leaf_wide + parity with slow path
// - lazy occupied bitmap in begin_layout / layout_claim / check_node / layout_init_bitmap
// - point_cells_fast direct decoding & bailouts (leaving cells untouched)
// - kp_slot_text_int2 / kp_slot_int_int2 (4..7B, 8..16B, mixed, ASC/DESC, strict, bounds)
// - seek_page_text_bin_4_7 branchless cmov parity & duplicates
// - seek_page_int_eq_arity1 ASC/DESC hit/miss/end/bailout & bounds
// - record_prefix_fast parity & exact error propagation
// - fa_put_int_buf, mu_account_ints, fast_append_ints end-to-end & bailouts
// - fd_find_adj_index_cell & fast_update_checked in-place unique index updates (and fallback parity)
// - CachedJoinSteps 2-slot cached_alt, fk==5 BETWEEN point, empty-range .Done
pub fn w10_int_int_rec(a: i64, b: i64) -> Bytes {
    let mut out = Bytes::new();
    let ta = serial_int(a);
    let tb = serial_int(b);
    out.push(3);
    out.push(ta as u8);
    out.push(tb as u8);
    tr_put_int(&mut out, a, tr_int_width(ta));
    tr_put_int(&mut out, b, tr_int_width(tb));
    out
}

pub fn w10_txt_int_rec(s: &[u8], b: i64, extra_null: bool) -> Bytes {
    let mut out = Bytes::new();
    let tb = serial_int(b);
    out.push(if extra_null { 4 } else { 3 });
    out.push((((s.len() as u64) << 1u64) + 13) as u8);
    out.push(tb as u8);
    if extra_null {
        out.push(0);
    }
    for i in 0..s.len() as u64 {
        out.push(s[i as usize]);
    }
    tr_put_int(&mut out, b, tr_int_width(tb));
    out
}

pub fn w10_make_table_branch(page_size: u64, right_child: u32, pairs: &[(u32, i64)]) -> Vec<u8> {
    let mut raw = vec![0; page_size as usize];
    raw[0] = PAGE_INTERIOR_TABLE;
    let n = pairs.len() as u64;
    raw[3] = ((n >> 8u64) & 0xff) as u8;
    raw[4] = (n & 0xff) as u8;
    raw[8] = ((right_child >> 24u32) & 0xff) as u8;
    raw[9] = ((right_child >> 16u32) & 0xff) as u8;
    raw[10] = ((right_child >> 8u32) & 0xff) as u8;
    raw[11] = (right_child & 0xff) as u8;
    let mut pos = page_size;
    for i in 0..n {
        let (ch, key) = pairs[i as usize];
        let mut vb = Bytes::new();
        put_varint(&mut vb, key as u64);
        let csize = 4 + vb.len() as u64;
        pos -= csize;
        raw[pos as usize] = ((ch >> 24u32) & 0xff) as u8;
        raw[(pos + 1) as usize] = ((ch >> 16u32) & 0xff) as u8;
        raw[(pos + 2) as usize] = ((ch >> 8u32) & 0xff) as u8;
        raw[(pos + 3) as usize] = (ch & 0xff) as u8;
        let vv = &vb;
        for j in 0..vv.len() as u64 {
            raw[(pos + 4 + j) as usize] = vv[j as usize];
        }
        let ptr = 12 + (i << 1u64);
        raw[ptr as usize] = ((pos >> 8u64) & 0xff) as u8;
        raw[(ptr + 1) as usize] = (pos & 0xff) as u8;
    }
    raw[5] = ((pos >> 8u64) & 0xff) as u8;
    raw[6] = (pos & 0xff) as u8;
    raw
}

pub fn w10_assert_seek_eq(
    page: &[u8],
    id: PageId,
    g: Geometry,
    expect_fast: bool,
) -> Result<(), Error> {
    let mut tmp = layout_new();
    let fast = verify_seek_table_fast(page, id, g);
    let slow = verify_seek_page_slow(page, id, g, &mut tmp)?;
    if expect_fast {
        let Some(fl) = fast else {
            assert!(false);
            return Ok(());
        };
        assert_eq!(fl.low, slow.low);
        assert_eq!(fl.high, slow.high);
        assert_eq!(fl.header.kind, slow.header.kind);
        assert_eq!(fl.header.first, slow.header.first);
        assert_eq!(fl.header.count, slow.header.count);
        assert_eq!(fl.header.content, slow.header.content);
        Ok(())
    } else {
        assert!(matches!(fast, None));
        Ok(())
    }
}

pub fn w10_make_plan(count: u64, need: u64, fields: [PointField; 8]) -> FastPoint {
    FastPoint {
        slot: 0,
        root: 2,
        table: 0,
        budget: 1024,
        count,
        need,
        fields,
        key: PointKey::Rowid,
    }
}

pub fn w10_query_digest(
    db: &mut Database,
    sql: &str,
    params: &[OwnedVal],
) -> Result<(u64, u64), Error> {
    let res = db.query_params(sql, params)?;
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let n = res.rows.len() as u64;
    for r in res.rows.iter() {
        for v in r.vals.iter() {
            match v {
                OwnedVal::Null => {
                    h = (h ^ 1).wrapping_mul(0x100_0000_01b3);
                }
                OwnedVal::Int(i) => {
                    h = (h ^ 2 ^ *i as u64).wrapping_mul(0x100_0000_01b3);
                }
                OwnedVal::Real(x) => {
                    h = (h ^ 3 ^ (*x).to_bits()).wrapping_mul(0x100_0000_01b3);
                }
                OwnedVal::Text(b) => {
                    h = (h ^ 4).wrapping_mul(0x100_0000_01b3);
                    for &byte in b.iter() {
                        h = (h ^ byte as u64).wrapping_mul(0x100_0000_01b3);
                    }
                }
                OwnedVal::Blob(b) => {
                    h = (h ^ 5).wrapping_mul(0x100_0000_01b3);
                    for &byte in b.iter() {
                        h = (h ^ byte as u64).wrapping_mul(0x100_0000_01b3);
                    }
                }
            }
        }
    }
    Ok((n, h))
}

#[test]
fn verify_seek_table_fast_matches_slow_path_across_widths_branches_frag_and_bailouts() -> TestResult
{
    let g4 = geometry(4096, 0)?;
    let g5 = geometry(512, 0)?;
    // 1. Leaf covering 1-byte padded payload (b0==1), 1B/2B/3B/4B rowids, and 2B payload length.
    let p_mix = ne_table(
        2,
        4096,
        0,
        &[
            (0, 1),
            (5, 10),
            (127, 12),
            (128, 15),
            (16_384, 20),
            (2_097_152, 24),
            (2_097_200, 200),
        ],
    )?;
    w10_assert_seek_eq(&p_mix, pg(2), g4, true)?;
    // 2. Single-cell leaf (count == 1) and page 1 (hdr == 100).
    let p_one = ne_table(2, 512, 0, &[(42_000, 8)])?;
    w10_assert_seek_eq(&p_one, pg(2), g5, true)?;
    let p_root = ne_table(1, 512, 0, &[(10, 6), (200, 6), (30_000, 6)])?;
    w10_assert_seek_eq(&p_root, pg(1), g5, true)?;
    // 3. Valid fragmented bytes (frag == 5 -> content shifted down by 5) still hits fast path.
    let mut p_frag = (&p_one).to_vec();
    let orig_c = load_u16_be(&p_frag, 5) as u64;
    p_frag[5] = (((orig_c - 5) >> 8u64) & 0xff) as u8;
    p_frag[6] = ((orig_c - 5) & 0xff) as u8;
    p_frag[7] = 5;
    w10_assert_seek_eq(&p_frag, pg(2), g5, true)?;
    // 4. frag > 60 bails to slow path (which rejects).
    let mut p_bad_frag = (&p_frag).to_vec();
    p_bad_frag[7] = 61;
    assert!(matches!(
        verify_seek_table_fast(&p_bad_frag, pg(2), g5),
        None
    ));
    // 5. first_free != 0 and count == 0 bail to slow path.
    let mut p_ff = (&p_one).to_vec();
    p_ff[1] = 0;
    p_ff[2] = 100;
    assert!(matches!(verify_seek_table_fast(&p_ff, pg(2), g5), None));
    let mut p_empty = vec![0; 512];
    p_empty[0] = PAGE_LEAF_TABLE;
    p_empty[5] = 2;
    assert!(matches!(verify_seek_table_fast(&p_empty, pg(1), g5), None));
    // 6. Contiguous table branch with 1..4B rowids matches slow path.
    let br = w10_make_table_branch(512, 9, &[(3, 10), (4, 500), (5, 50_000), (6, 3_000_000)]);
    w10_assert_seek_eq(&br, pg(2), g5, true)?;
    // 7. Invalid branch children (self, page 1, page 0, bad right child) bail.
    let mut br_self = (&br).to_vec();
    br_self[11] = 2;
    assert!(matches!(verify_seek_table_fast(&br_self, pg(2), g5), None));
    let mut br_one = (&br).to_vec();
    br_one[11] = 1;
    assert!(matches!(verify_seek_table_fast(&br_one, pg(2), g5), None));
    let mut br_zero = (&br).to_vec();
    br_zero[11] = 0;
    assert!(matches!(verify_seek_table_fast(&br_zero, pg(2), g5), None));
    // 8. Overlapping / non-monotone / gap leaves bail and verify_seek_page rejects.
    let p_two = ne_table(2, 512, 0, &[(100, 16), (200, 16)])?;
    let mut p_dup = (&p_two).to_vec();
    let c0 = load_u16_be(&p_dup, 8);
    p_dup[10] = ((c0 as u64 >> 8u64) & 0xff) as u8;
    p_dup[11] = (c0 as u64 & 0xff) as u8;
    assert!(matches!(verify_seek_table_fast(&p_dup, pg(2), g5), None));
    let mut tmp = layout_new();
    assert!(
        (match 'try_70: {
            let _ = match verify_seek_page(&p_dup, pg(2), g5, &mut tmp) {
                Ok(v) => v,
                Err(e) => break 'try_70 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    // 9. Direct-call boundary guards on verify_seek_leaf_fast / verify_seek_leaf_wide / verify_seek_table_fast.
    let empty: [u8; 0] = [];
    assert!(matches!(verify_seek_table_fast(&empty, pg(2), g5), None));
    assert!(matches!(
        verify_seek_table_fast(&p_one, PageId { raw: 0 }, g5),
        None
    ));
    assert!(matches!(
        verify_seek_leaf_fast(&empty, 512, 8, 1, 500, 500),
        None
    ));
    assert!(matches!(
        verify_seek_leaf_fast(&p_one, 64, 8, 1, 60, 60),
        None
    ));
    assert!(matches!(
        verify_seek_leaf_fast(&p_one, 1024, 8, 1, 500, 500),
        None
    ));
    assert!(matches!(
        verify_seek_leaf_fast(&p_one, 512, 8, 0, 500, 500),
        None
    ));
    assert!(matches!(
        verify_seek_leaf_fast(&p_one, 512, 8, 32769, 500, 500),
        None
    ));
    assert!(matches!(
        verify_seek_leaf_fast(&p_one, 512, 8, u64::MAX, 500, 500),
        None
    ));
    assert!(matches!(
        verify_seek_leaf_fast(&p_one, 512, 501, 1, 500, 500),
        None
    ));
    assert!(matches!(
        verify_seek_leaf_fast(&p_one, 512, 8, 1, 500, 499),
        None
    ));
    assert!(matches!(
        verify_seek_leaf_fast(&p_one, 512, 8, 1, 500, 513),
        None
    ));
    assert_eq!(verify_seek_leaf_wide(&empty, 0, 0, 100), -1);
    assert_eq!(verify_seek_leaf_wide(&p_one, 0, 513, 100), -1);
    assert_eq!(verify_seek_leaf_wide(&p_one, 100, 100, 100), -1);
    assert_eq!(verify_seek_leaf_wide(&p_one, 100, 103, 100), -1);
    assert_eq!(verify_seek_leaf_wide(&p_one, 0, 10, u64::MAX), -1);
    Ok(())
}

#[test]
fn verify_seek_leaf_wide_rejects_1_byte_payload_exceeding_max_local() -> TestResult {
    let mut buf = vec![0; 64];
    // 1-byte payload (total=20) + 1-byte rowid (42) at off=4, top=26.
    buf[4] = 20;
    buf[5] = 42;
    assert_eq!(verify_seek_leaf_wide(&buf, 4, 26, 10), -1);
    assert_eq!(verify_seek_leaf_wide(&buf, 4, 26, 19), -1);
    assert_eq!(verify_seek_leaf_wide(&buf, 4, 26, 20), 42);
    assert_eq!(verify_seek_leaf_wide(&buf, 4, 26, 100), 42);
    // 1-byte payload (total=20) + 4-byte rowid ((1<<21)|5 = 2097157) at off=4, top=29.
    buf[4] = 20;
    buf[5] = 0x81;
    buf[6] = 0x80;
    buf[7] = 0x80;
    buf[8] = 0x05;
    assert_eq!(verify_seek_leaf_wide(&buf, 4, 29, 19), -1);
    assert_eq!(verify_seek_leaf_wide(&buf, 4, 29, 20), 2097157);
    Ok(())
}

#[test]
fn lazy_occupied_bitmap_stays_empty_on_contiguous_leaves_and_materializes_on_non_contiguous_or_check_node()
-> TestResult {
    let g = geometry(512, 0)?;
    let spec = tt_table(2);
    let page = ne_table(2, 512, 0, &[(1, 20), (2, 20), (3, 20)])?;
    let mut scratch = layout_new();
    let mut pass = begin_layout(&page, pg(2), g, &spec, &mut scratch)?;
    assert_eq!(scratch.occupied.len() as u64, 0);
    let mut leaf = LocalLeaf {
        rowid: 0,
        body: 0,
        total: 0,
    };
    for _ in 0..3u64 {
        assert!(layout_local(&page, &mut scratch, &mut pass, &mut leaf)?);
    }
    assert_eq!(scratch.occupied.len() as u64, 0);
    // check_node must materialize the bitmap for public callers.
    let _ = check_node(&page, pg(2), g, &spec, &mut scratch)?;
    assert_eq!(scratch.occupied.len() as u64, 8);
    // layout_init_bitmap ignores oversized u safely.
    scratch.occupied.clear();
    layout_init_bitmap(&mut scratch, MAX_PAGE_SIZE + 1);
    assert_eq!(scratch.occupied.len() as u64, 0);
    Ok(())
}

#[test]
fn point_cells_fast_decodes_types_directly_and_leaves_cells_untouched_on_bailout() -> TestResult {
    let def_fields = [PointField::Rowid; 8];
    // 1. need == 0 emits Rowid and Null for Stored.
    let mut f0 = def_fields;
    f0[0] = PointField::Rowid;
    f0[1] = PointField::Stored {
        slot: 0,
        affinity: Affinity::Integer,
    };
    let mut cells: Vec<OwnedVal> = Vec::new();
    assert!(point_cells_fast(
        &w10_make_plan(2, 0, f0),
        b"",
        77,
        &mut cells
    )?);
    assert_eq!(cells.len() as u64, 2);
    assert!(matches!(&cells[0], OwnedVal::Int(v) if *v == 77));
    assert!(matches!(cells[1], OwnedVal::Null));
    // 2. Mixed NULL, INT (0, 1, -500, 70000), empty TEXT (13), empty BLOB (12), TEXT ("hi"), BLOB (0xab,0xcd), Real promotion, short record.
    let mut rec = Bytes::new();
    rec.push(9); // header len: 1 + 8 serials
    rec.push(0); // NULL
    rec.push(8); // 0
    rec.push(9); // 1
    rec.push(2); // -500 (2B)
    rec.push(13); // ""
    rec.push(12); // b""
    rec.push(17); // "hi"
    rec.push(16); // b"\xab\xcd"
    tr_put_int(&mut rec, -500, 2);
    rec.push(b'h');
    rec.push(b'i');
    rec.push(0xab);
    rec.push(0xcd);
    let mut f1 = def_fields;
    f1[0] = PointField::Stored {
        slot: 0,
        affinity: Affinity::Blob,
    };
    f1[1] = PointField::Stored {
        slot: 1,
        affinity: Affinity::Integer,
    };
    f1[2] = PointField::Stored {
        slot: 2,
        affinity: Affinity::Real,
    };
    f1[3] = PointField::Stored {
        slot: 3,
        affinity: Affinity::Integer,
    };
    f1[4] = PointField::Stored {
        slot: 4,
        affinity: Affinity::Text,
    };
    f1[5] = PointField::Stored {
        slot: 5,
        affinity: Affinity::Blob,
    };
    f1[6] = PointField::Stored {
        slot: 6,
        affinity: Affinity::Text,
    };
    f1[7] = PointField::Stored {
        slot: 7,
        affinity: Affinity::Blob,
    };
    cells.clear();
    assert!(point_cells_fast(
        &w10_make_plan(8, 8, f1),
        &rec,
        9,
        &mut cells
    )?);
    assert_eq!(cells.len() as u64, 8);
    assert!(matches!(cells[0], OwnedVal::Null));
    assert!(matches!(&cells[1], OwnedVal::Int(v) if *v == 0));
    assert!(matches!(&cells[2], OwnedVal::Real(r) if *r == 1.0));
    assert!(matches!(&cells[3], OwnedVal::Int(v) if *v == -500));
    assert!(matches!(&cells[4], OwnedVal::Text(s) if s.is_empty()));
    assert!(matches!(&cells[5], OwnedVal::Blob(b) if b.is_empty()));
    assert!(matches!(&cells[6], OwnedVal::Text(s) if s == b"hi"));
    assert!(matches!(&cells[7], OwnedVal::Blob(b) if b == b"\xab\xcd"));
    // 3. Bailouts leave cells untouched (including sentinel element).
    cells.clear();
    cells.push(OwnedVal::Int(1234));
    assert!(!point_cells_fast(
        &w10_make_plan(9, 1, f1),
        &rec,
        1,
        &mut cells
    )?);
    assert!(!point_cells_fast(
        &w10_make_plan(1, 9, f1),
        &rec,
        1,
        &mut cells
    )?);
    assert!(!point_cells_fast(
        &w10_make_plan(1, 1, f1),
        b"",
        1,
        &mut cells
    )?);
    assert!(!point_cells_fast(
        &w10_make_plan(1, 1, f1),
        b"\x01",
        1,
        &mut cells
    )?);
    assert!(!point_cells_fast(
        &w10_make_plan(1, 1, f1),
        b"\x80\x02\x00",
        1,
        &mut cells
    )?);
    assert!(!point_cells_fast(
        &w10_make_plan(1, 1, f1),
        b"\x02\x07\x00\x00\x00\x00\x00\x00\x00\x00",
        1,
        &mut cells
    )?);
    assert!(!point_cells_fast(
        &w10_make_plan(1, 1, f1),
        b"\x02\x0a",
        1,
        &mut cells
    )?);
    assert!(!point_cells_fast(
        &w10_make_plan(1, 1, f1),
        b"\x02\x0b",
        1,
        &mut cells
    )?);
    assert!(!point_cells_fast(
        &w10_make_plan(1, 1, f1),
        b"\x02\x02\x01",
        1,
        &mut cells
    )?);
    assert!(!point_cells_fast(
        &w10_make_plan(1, 1, f1),
        b"\x02\x09\xff",
        1,
        &mut cells
    )?);
    assert!(cells.len() == 1 && matches!(&cells[0], OwnedVal::Int(v) if *v == 1234));
    // 4. Full point_cells fallback succeeds on REAL and returns Unsupported on serial 10.
    let real_rec: [u8; 10] = [2, 7, 0x3f, 0xf8, 0, 0, 0, 0, 0, 0];
    cells.clear();
    point_cells(&w10_make_plan(1, 1, f1), &real_rec, 1, &mut cells)?;
    assert!(cells.len() == 1 && matches!(&cells[0], OwnedVal::Real(r) if *r == 1.5));
    cells.clear();
    assert!(
        (match 'try_71: {
            match point_cells(&w10_make_plan(1, 1, f1), b"\x02\x0a", 1, &mut cells) {
                Ok(v) => v,
                Err(e) => break 'try_71 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Unsupported),
        })
    );
    Ok(())
}

#[test]
fn kp_slot_text_int2_kp_slot_int_int2_seek_page_text_bin_4_7_and_seek_page_int_eq_arity1()
-> TestResult {
    // 1. (TEXT BINARY, INT) 4..7B and 8..16B keys with tie-break and extra trailing column.
    let t0 = w10_txt_int_rec(b"alpha01", 10, false);
    let t1 = w10_txt_int_rec(b"alpha01", 20, true);
    let t2 = w10_txt_int_rec(b"beta_long_01", -5, false);
    let t3 = w10_txt_int_rec(b"beta_long_01", 1000, false);
    let pg_t = fd_w9_make_idx_leaf(&[&t0, &t1, &t2, &t3], 4096);
    let pbt = &pg_t;
    let ct = load_u16_be(pbt, 5) as u64;
    let (mut lo, mut hi, mut eq) = (0u32, 4u32, NO_FRAME);
    assert!(kp_slot_text_int2(
        pbt,
        2,
        0,
        8,
        ct,
        4,
        SlotKind::Leaf,
        500,
        b"alpha01",
        20,
        0,
        &mut lo,
        &mut hi,
        &mut eq
    ));
    assert!(lo == 1 && eq == 1);
    lo = 0;
    hi = 4;
    eq = NO_FRAME;
    assert!(kp_slot_text_int2(
        pbt,
        2,
        0,
        8,
        ct,
        4,
        SlotKind::Leaf,
        500,
        b"alpha01",
        20,
        1,
        &mut lo,
        &mut hi,
        &mut eq
    ));
    assert!(lo == 2 && eq == NO_FRAME);
    lo = 0;
    hi = 4;
    eq = NO_FRAME;
    assert!(kp_slot_text_int2(
        pbt,
        2,
        0,
        8,
        ct,
        4,
        SlotKind::Leaf,
        500,
        b"beta_long_01",
        -5,
        0,
        &mut lo,
        &mut hi,
        &mut eq
    ));
    assert!(lo == 2 && eq == 2);
    lo = 0;
    hi = 4;
    eq = NO_FRAME;
    assert!(kp_slot_text_int2(
        pbt,
        2,
        0,
        8,
        ct,
        4,
        SlotKind::Leaf,
        500,
        b"beta_long_01",
        500,
        0,
        &mut lo,
        &mut hi,
        &mut eq
    ));
    assert!(lo == 3 && eq == NO_FRAME);
    // Direct-call boundary guards on kp_slot_text_int2 / kp_slot_int_int2.
    let empty: [u8; 0] = [];
    lo = 0;
    hi = 1;
    eq = NO_FRAME;
    assert!(!kp_slot_text_int2(
        &empty,
        2,
        0,
        8,
        8,
        1,
        SlotKind::Leaf,
        500,
        b"abcd",
        1,
        0,
        &mut lo,
        &mut hi,
        &mut eq
    ));
    assert!(!kp_slot_text_int2(
        pbt,
        2,
        0,
        8,
        ct,
        32769,
        SlotKind::Leaf,
        500,
        b"abcd",
        1,
        0,
        &mut lo,
        &mut hi,
        &mut eq
    ));
    assert!(!kp_slot_int_int2(
        &empty,
        2,
        0,
        8,
        8,
        1,
        SlotKind::Leaf,
        500,
        1,
        1,
        0,
        &mut lo,
        &mut hi,
        &mut eq
    ));
    lo = 3;
    hi = 2;
    assert!(!kp_slot_int_int2(
        pbt,
        2,
        0,
        8,
        ct,
        4,
        SlotKind::Leaf,
        500,
        1,
        1,
        0,
        &mut lo,
        &mut hi,
        &mut eq
    ));
    // 2. (INT, INT) and seek_page_int_eq_arity1 (ASC and DESC).
    let i0 = w10_int_int_rec(-100, 11);
    let i1 = w10_int_int_rec(0, 1);
    let i2 = w10_int_int_rec(1, 0);
    let i3 = w10_int_int_rec(50_000, 999_999);
    let pg_i = fd_w9_make_idx_leaf(&[&i0, &i1, &i2, &i3], 4096);
    let pbi = &pg_i;
    let ci = load_u16_be(pbi, 5) as u64;
    lo = 0;
    hi = 4;
    eq = NO_FRAME;
    assert!(kp_slot_int_int2(
        pbi,
        2,
        0,
        8,
        ci,
        4,
        SlotKind::Leaf,
        500,
        1,
        0,
        0,
        &mut lo,
        &mut hi,
        &mut eq
    ));
    assert!(lo == 2 && eq == 2);
    let h_asc = PageLayout {
        kind: PAGE_LEAF_INDEX,
        first: 8,
        count: 4,
        content: ci,
    };
    let mut rid = -1i64;
    assert!(seek_page_int_eq_arity1(pbi, h_asc, false, -100, &mut rid) == 1 && rid == 11);
    assert!(seek_page_int_eq_arity1(pbi, h_asc, false, 0, &mut rid) == 1 && rid == 1);
    assert!(seek_page_int_eq_arity1(pbi, h_asc, false, 1, &mut rid) == 1 && rid == 0);
    assert!(seek_page_int_eq_arity1(pbi, h_asc, false, 50_000, &mut rid) == 1 && rid == 999_999);
    assert_eq!(
        seek_page_int_eq_arity1(pbi, h_asc, false, -200, &mut rid),
        0
    );
    assert_eq!(seek_page_int_eq_arity1(pbi, h_asc, false, 42, &mut rid), 0);
    assert_eq!(
        seek_page_int_eq_arity1(pbi, h_asc, false, 60_000, &mut rid),
        -1
    );
    let pg_d = fd_w9_make_idx_leaf(&[&i3, &i2, &i1, &i0], 4096);
    let pbd = &pg_d;
    let cd = load_u16_be(pbd, 5) as u64;
    let h_desc = PageLayout {
        kind: PAGE_LEAF_INDEX,
        first: 8,
        count: 4,
        content: cd,
    };
    assert!(seek_page_int_eq_arity1(pbd, h_desc, true, 50_000, &mut rid) == 1 && rid == 999_999);
    assert_eq!(seek_page_int_eq_arity1(pbd, h_desc, true, 42, &mut rid), 0);
    assert_eq!(
        seek_page_int_eq_arity1(pbd, h_desc, true, -200, &mut rid),
        -1
    );
    // Direct-call boundary guards on seek_page_int_eq_arity1.
    assert_eq!(
        seek_page_int_eq_arity1(&empty, h_asc, false, 0, &mut rid),
        -1
    );
    assert_eq!(
        seek_page_int_eq_arity1(
            pbi,
            PageLayout {
                kind: PAGE_INTERIOR_INDEX,
                first: 8,
                count: 4,
                content: ci
            },
            false,
            0,
            &mut rid
        ),
        -1
    );
    assert_eq!(
        seek_page_int_eq_arity1(
            pbi,
            PageLayout {
                kind: PAGE_LEAF_INDEX,
                first: 8,
                count: 0,
                content: ci
            },
            false,
            0,
            &mut rid
        ),
        -1
    );
    assert_eq!(
        seek_page_int_eq_arity1(
            pbt,
            PageLayout {
                kind: PAGE_LEAF_INDEX,
                first: 8,
                count: 4,
                content: ct
            },
            false,
            0,
            &mut rid
        ),
        -1
    );
    // 3. Branchless seek_page_text_bin_4_7 preserves lower bound on duplicates for uniq_flag 0 and 1.
    let d0 = fd_w9_txt_rec(b"k00001", 1);
    let d1 = fd_w9_txt_rec(b"k00005", 2);
    let d2 = fd_w9_txt_rec(b"k00005", 3);
    let d3 = fd_w9_txt_rec(b"k00009", 4);
    let pg_dup = fd_w9_make_idx_leaf(&[&d0, &d1, &d2, &d3], 4096);
    let pbdup = &pg_dup;
    let cdup = load_u16_be(pbdup, 5) as u64;
    let k5 = *b"k00005";
    let t4_64 = ((load_u32_be(&k5, 0) as u64) << 32u64) | load_u32_be(&k5, 2) as u64;
    let r_dup = seek_page_text_bin_4_7(pbdup, 8, cdup, 4, 6, t4_64, 0);
    assert!((r_dup & 0xffff) == 1 && ((r_dup >> 16u64) & 0xffff) == 1 && (r_dup >> 32u64) == 0);
    let r_dup1 = seek_page_text_bin_4_7(pbdup, 8, cdup, 4, 6, t4_64, 1);
    assert_eq!(r_dup1, r_dup);
    Ok(())
}

#[test]
fn record_prefix_fast_matches_serialcursor_on_valid_records_clears_stale_output_and_preserves_errors()
-> TestResult {
    let mut types: Vec<u64> = vec![99, 88];
    let mut offs: Vec<u64> = vec![77, 66];
    let rec = *b"\x04\x00\x09\x11hi";
    assert_eq!(record_prefix_fast(&rec, 6, 3, &mut types, &mut offs), 4);
    assert!(types.len() == 3 && types[0] == 0 && types[1] == 9 && types[2] == 17);
    assert!(offs[0] == 4 && offs[1] == 4 && offs[2] == 4);
    // Partial need stops early and ignores trailing length mismatch.
    assert_eq!(record_prefix_fast(&rec, 6, 2, &mut types, &mut offs), 4);
    assert_eq!(types.len() as u64, 2);
    // Empty 0-field record (hb == 1, total == 1).
    assert_eq!(record_prefix_fast(b"\x01", 1, 4, &mut types, &mut offs), 1);
    assert_eq!(types.len() as u64, 0);
    // Bailouts clear pre-populated output and return 0.
    types.push(55);
    offs.push(44);
    assert!(record_prefix_fast(b"", 0, 1, &mut types, &mut offs) == 0 && types.is_empty());
    assert_eq!(record_prefix_fast(b"\x00", 1, 1, &mut types, &mut offs), 0);
    assert_eq!(record_prefix_fast(b"\x01", 2, 1, &mut types, &mut offs), 0);
    assert!(
        record_prefix_fast(b"\x04\x09\x0a\x00", 4, 3, &mut types, &mut offs) == 0
            && types.is_empty()
    );
    assert!(record_prefix_fast(&rec, 7, 3, &mut types, &mut offs) == 0 && types.is_empty());
    assert_eq!(
        record_prefix_fast(&rec, MAX_PAGE_SIZE + 1, 3, &mut types, &mut offs),
        0
    );
    // Exact error parity via record_prefix.
    assert!(
        (match 'try_72: {
            let _ = match record_prefix(b"\x02\x0a", 2, 1, &mut types, &mut offs) {
                Ok(v) => v,
                Err(e) => break 'try_72 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Unsupported),
        })
    );
    assert!(
        (match 'try_73: {
            let _ = match record_prefix(b"\x02\x09\x00", 3, 1, &mut types, &mut offs) {
                Ok(v) => v,
                Err(e) => break 'try_73 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    Ok(())
}

pub fn w10_sec_loc(
    db: &mut Database,
    code: &[u8],
    rid: i64,
) -> Result<(u32, u32, u32, u64), Error> {
    fresh_catalog(&mut db.session)?;
    let Some(cat) = &db.session.catalog else {
        return Err(Error::Corrupt);
    };
    let ti = fd_w9_find_table(db, "child")?;
    let sec = &cat.trees[cat.tables[ti as usize].secondaries[0].raw as usize];
    let rec = w10_txt_int_rec(code, rid, false);
    let (hit, node, ticket) =
        tr_find_record(&mut db.session.pager, sec, &rec, 2, &mut db.session.tree)?;
    if !hit || db.session.tree.path.is_empty() {
        return Err(Error::NotFound);
    }
    let st = db.session.tree.path[db.session.tree.path.len() - 1];
    let (_, data_opt) = tr_cell_view(&db.session.pager, ticket, st.page, node, st.child)?;
    let Some(d) = data_opt else {
        return Err(Error::Corrupt);
    };
    Ok((st.page.raw, st.child, node.count, d.off as u64))
}

pub fn w10_sec_adj(
    db: &mut Database,
    old_code: &[u8],
    new_code: &[u8],
    rid: i64,
) -> Result<(u32, u32, Option<u64>), Error> {
    fresh_catalog(&mut db.session)?;
    let Some(cat) = &db.session.catalog else {
        return Err(Error::Corrupt);
    };
    let ti = fd_w9_find_table(db, "child")?;
    let sec = &cat.trees[cat.tables[ti as usize].secondaries[0].raw as usize];
    let old_rec = w10_txt_int_rec(old_code, rid, false);
    let new_rec = w10_txt_int_rec(new_code, rid, false);
    let (uhit, unode, uticket) = fd_find_record_fast(
        &mut db.session.pager,
        sec,
        &new_rec,
        1,
        &mut db.session.tree,
    )?;
    if uhit || db.session.tree.path.is_empty() {
        return Ok((0, 0, None));
    }
    let st = db.session.tree.path[db.session.tree.path.len() - 1];
    let poff = fd_find_adj_index_cell(
        &db.session.pager,
        uticket,
        st.page,
        unode,
        st.child,
        &old_rec,
    );
    Ok((st.page.raw, st.child, poff))
}

pub fn w10_owned_eq(x: &OwnedVal, y: &OwnedVal) -> bool {
    match x {
        OwnedVal::Null => matches!(y, OwnedVal::Null),
        OwnedVal::Int(a) => match y {
            OwnedVal::Int(b) => *a == *b,
            _ => false,
        },
        OwnedVal::Real(a) => match y {
            OwnedVal::Real(b) => (*a).to_bits() == (*b).to_bits(),
            _ => false,
        },
        OwnedVal::Text(a) => match y {
            OwnedVal::Text(b) => mu_bytes(a, b),
            _ => false,
        },
        OwnedVal::Blob(a) => match y {
            OwnedVal::Blob(b) => mu_bytes(a, b),
            _ => false,
        },
    }
}

pub fn w10_rows_eq(a: &mut Database, b: &mut Database, sql: &str) -> Result<u64, Error> {
    let ra = a.query(sql)?;
    let rb = b.query(sql)?;
    let n = ra.rows.len() as u64;
    assert_eq!(n, rb.rows.len() as u64);
    for i in 0u64..n {
        let va = &ra.rows[i as usize].vals;
        let vb = &rb.rows[i as usize].vals;
        assert_eq!(va.len() as u64, vb.len() as u64);
        for j in 0u64..va.len() as u64 {
            assert!(w10_owned_eq(&va[j as usize], &vb[j as usize]));
        }
    }
    Ok(n)
}

pub fn w10_counters_eq(a: &Database, b: &Database) {
    assert_eq!(a.changes(), b.changes());
    assert_eq!(a.total_changes(), b.total_changes());
    assert_eq!(a.last_insert_rowid(), b.last_insert_rowid());
}

pub fn w10_try_pair(
    sa: &mut Statement,
    a: &mut Database,
    sb: &mut Statement,
    b: &mut Database,
    vals: &[OwnedVal],
) -> Result<u64, Error> {
    fd_bind_all(sa, vals)?;
    fd_bind_all(sb, vals)?;
    let m0 = a.session.pager.mutation.raw;
    assert!(fd_try(sa, a)?);
    let dm = a.session.pager.mutation.raw - m0;
    assert!(fd_step(sb, b)? == StepResult::Done);
    w10_counters_eq(a, b);
    Ok(dm)
}

pub fn w10_step_pair(
    sa: &mut Statement,
    a: &mut Database,
    sb: &mut Statement,
    b: &mut Database,
    vals: &[OwnedVal],
) -> Result<u64, Error> {
    fd_bind_all(sa, vals)?;
    fd_bind_all(sb, vals)?;
    let m0 = a.session.pager.mutation.raw;
    assert!(fd_step(sa, a)? == StepResult::Done);
    let dm = a.session.pager.mutation.raw - m0;
    assert!(fd_step(sb, b)? == StepResult::Done);
    w10_counters_eq(a, b);
    Ok(dm)
}

pub fn w10_reject_pair(
    sa: &mut Statement,
    a: &mut Database,
    sb: &mut Statement,
    b: &mut Database,
    vals: &[OwnedVal],
) -> Result<(), Error> {
    fd_bind_all(sa, vals)?;
    let m0 = a.session.pager.mutation;
    assert!(!fd_try(sa, a)?);
    assert!(a.session.pager.mutation == m0);
    fd_bind_all(sb, vals)?;
    let ra = fd_step(sa, a);
    let rb = fd_step(sb, b);
    assert!(fd_err_tag(ra) == 24 && fd_err_tag(rb) == 24);
    assert!(a.session.pager.err_ext == b.session.pager.err_ext && a.session.pager.err_ext != 0);
    w10_counters_eq(a, b);
    Ok(())
}

#[test]
fn fast_update_checked_in_place_and_fallback_unique_index_updates_preserve_parity() -> TestResult {
    {
        let _fs = MemRoot::new();

        let p_fast = "/w10_upd_fast";
        let p_slow = "/w10_upd_slow";
        {
            let a = Database::open_writer(p_fast, "")?;
            let mut a_scope = Scoped::new(a, Database::close);
            let a = &mut *a_scope;
            let b = Database::open_writer(p_slow, "")?;
            let mut b_scope = Scoped::new(b, Database::close);
            let b = &mut *b_scope;
            b.session.pager.fast_paths = false;
            let ddl = "PRAGMA page_size=512; PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; CREATE TABLE parent(id INTEGER PRIMARY KEY); CREATE TABLE child(id INTEGER PRIMARY KEY, pid INT REFERENCES parent(id), code TEXT UNIQUE, val INT CHECK(val>=0)); CREATE TABLE audit(id INTEGER PRIMARY KEY AUTOINCREMENT, cid INT, ov INT, nv INT); CREATE TRIGGER tr AFTER UPDATE ON child BEGIN INSERT INTO audit(cid,ov,nv) VALUES(OLD.id,OLD.val,NEW.val); END; INSERT INTO audit(cid,ov,nv) VALUES(0,0,0);";
            let _ = a.exec(ddl)?;
            let _ = b.exec(ddl)?;
            let _ = a.exec("BEGIN;")?;
            let _ = b.exec("BEGIN;")?;
            for i in 1..40i64 {
                let s = Str::from(format!("INSERT INTO parent VALUES({i});"));
                let _ = a.exec(&s)?;
                let _ = b.exec(&s)?;
            }
            for i in 1..60i64 {
                let tag = if i < 10 {
                    Str::from(format!("c00{i}"))
                } else {
                    Str::from(format!("c0{i}"))
                };
                let pid = (i % 39) + 1;
                let s = Str::from(format!(
                    "INSERT INTO child VALUES({i}, {pid}, '{tag}a', {i});"
                ));
                let _ = a.exec(&s)?;
                let _ = b.exec(&s)?;
            }
            let _ = a.exec("COMMIT;")?;
            let _ = b.exec("COMMIT;")?;
            let upd_add = "UPDATE child SET pid=?1, val=val+?2, code=?3 WHERE id=?4";
            let upd_set = "UPDATE child SET pid=?1, val=?2, code=?3 WHERE id=?4";
            assert_eq!(fd_kind(a, upd_add)?, 7);
            assert_eq!(fd_kind(b, upd_add)?, 0);
            assert_eq!(fd_kind(a, upd_set)?, 7);
            assert_eq!(fd_kind(b, upd_set)?, 0);
            let _ = a.exec("BEGIN IMMEDIATE;")?;
            let _ = b.exec("BEGIN IMMEDIATE;")?;
            let (p1, s1, n1, off1) = w10_sec_loc(a, b"c001a", 1)?;
            let (p59, s59, n59, off59) = w10_sec_loc(a, b"c059a", 59)?;
            assert_eq!(s1, 0);
            assert!(p59 != p1 && s59 + 1 == n59);
            let mut sa = a.prepare(upd_add)?;
            let r_outer: Result<(), Error> = 'try_74: {
                let mut sb = match b.prepare(upd_add) {
                    Ok(v) => v,
                    Err(e) => break 'try_74 Err(e),
                };
                let r_mid1: Result<(), Error> = 'try_75: {
                    let mut sa_set = match a.prepare(upd_set) {
                        Ok(v) => v,
                        Err(e) => break 'try_75 Err(e),
                    };
                    let r_mid2: Result<(), Error> = 'try_76: {
                        let mut sb_set = match b.prepare(upd_set) {
                            Ok(v) => v,
                            Err(e) => break 'try_76 Err(e),
                        };
                        let r_in: Result<(), Error> = 'try_77: {
                            // 1. Adjacent same-length (uslot - 1), first boundary slot: direct fast_update_checked.
                            let (ap1, as1, ao1) = match w10_sec_adj(a, b"c001a", b"c001b", 1) {
                                Ok(v) => v,
                                Err(e) => break 'try_77 Err(e),
                            };
                            assert!(ap1 == p1 && as1 == 1 && matches!(ao1, Some(o) if o == off1));
                            let dm_first = match w10_try_pair(
                                &mut sa,
                                a,
                                &mut sb,
                                b,
                                &[
                                    OwnedVal::Int(2),
                                    OwnedVal::Int(1),
                                    OwnedVal::Text(own_bytes(b"c001b")),
                                    OwnedVal::Int(1),
                                ],
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_77 Err(e),
                            };
                            assert!(
                                (match w10_sec_loc(a, b"c001b", 1) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_77 Err(e),
                                }) == (p1, 0, n1, off1)
                            );
                            assert!(dm_first > 0);
                            // 2. Adjacent same-length (uslot), first boundary slot, all 4 pages already private:
                            //    child(+2) + sec fd_replace_page(+2) + seq(+2) + audit(+2) = 8 ticks.
                            let (ap2, as2, ao2) = match w10_sec_adj(a, b"c001b", b"c0010", 1) {
                                Ok(v) => v,
                                Err(e) => break 'try_77 Err(e),
                            };
                            assert!(ap2 == p1 && as2 == 0 && matches!(ao2, Some(o) if o == off1));
                            let dm_adj_try = match w10_try_pair(
                                &mut sa,
                                a,
                                &mut sb,
                                b,
                                &[
                                    OwnedVal::Int(3),
                                    OwnedVal::Int(1),
                                    OwnedVal::Text(own_bytes(b"c0010")),
                                    OwnedVal::Int(1),
                                ],
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_77 Err(e),
                            };
                            assert!(
                                (match w10_sec_loc(a, b"c0010", 1) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_77 Err(e),
                                }) == (p1, 0, n1, off1)
                            );
                            assert_eq!(dm_adj_try, 8);
                            // 3. Adjacent same-length (uslot - 1) via prepared Statement.step (upd_set) on private pages.
                            let (p2, s2, n2, off2) = match w10_sec_loc(a, b"c002a", 2) {
                                Ok(v) => v,
                                Err(e) => break 'try_77 Err(e),
                            };
                            assert_eq!(p2, p1);
                            let (ap3, as3, ao3) = match w10_sec_adj(a, b"c002a", b"c002b", 2) {
                                Ok(v) => v,
                                Err(e) => break 'try_77 Err(e),
                            };
                            assert!(
                                ap3 == p1 && as3 == s2 + 1 && matches!(ao3, Some(o) if o == off2)
                            );
                            let dm_adj_step = match w10_step_pair(
                                &mut sa_set,
                                a,
                                &mut sb_set,
                                b,
                                &[
                                    OwnedVal::Int(2),
                                    OwnedVal::Int(3),
                                    OwnedVal::Text(own_bytes(b"c002b")),
                                    OwnedVal::Int(2),
                                ],
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_77 Err(e),
                            };
                            assert!(
                                (match w10_sec_loc(a, b"c002b", 2) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_77 Err(e),
                                }) == (p1, s2, n2, off2)
                            );
                            assert_eq!(dm_adj_step, 8);
                            // 4. Adjacent same-length (uslot - 1), last boundary slot on second leaf: direct fast_update_checked.
                            let (ap4, as4, ao4) = match w10_sec_adj(a, b"c059a", b"c059z", 59) {
                                Ok(v) => v,
                                Err(e) => break 'try_77 Err(e),
                            };
                            assert!(
                                ap4 == p59 && as4 == n59 && matches!(ao4, Some(o) if o == off59)
                            );
                            let _ = match w10_try_pair(
                                &mut sa,
                                a,
                                &mut sb,
                                b,
                                &[
                                    OwnedVal::Int(4),
                                    OwnedVal::Int(1),
                                    OwnedVal::Text(own_bytes(b"c059z")),
                                    OwnedVal::Int(59),
                                ],
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_77 Err(e),
                            };
                            assert!(
                                (match w10_sec_loc(a, b"c059z", 59) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_77 Err(e),
                                }) == (p59, s59, n59, off59)
                            );
                            // 5. Adjacent same-length (uslot), last boundary slot via Statement.step on private pages.
                            let (ap5, as5, ao5) = match w10_sec_adj(a, b"c059z", b"c0590", 59) {
                                Ok(v) => v,
                                Err(e) => break 'try_77 Err(e),
                            };
                            assert!(
                                ap5 == p59 && as5 == s59 && matches!(ao5, Some(o) if o == off59)
                            );
                            let dm_adj_last = match w10_step_pair(
                                &mut sa,
                                a,
                                &mut sb,
                                b,
                                &[
                                    OwnedVal::Int(4),
                                    OwnedVal::Int(1),
                                    OwnedVal::Text(own_bytes(b"c0590")),
                                    OwnedVal::Int(59),
                                ],
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_77 Err(e),
                            };
                            assert!(
                                (match w10_sec_loc(a, b"c0590", 59) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_77 Err(e),
                                }) == (p59, s59, n59, off59)
                            );
                            assert_eq!(dm_adj_last, 8);
                            // 6. Same-leaf non-adjacent same-length: !swapped_in_place (remove_exact + insert = +4 vs +2).
                            let (p3, s3, _, _) = match w10_sec_loc(a, b"c003a", 3) {
                                Ok(v) => v,
                                Err(e) => break 'try_77 Err(e),
                            };
                            assert_eq!(p3, p1);
                            let (ap6, _, ao6) = match w10_sec_adj(a, b"c003a", b"c005m", 3) {
                                Ok(v) => v,
                                Err(e) => break 'try_77 Err(e),
                            };
                            assert!(ap6 == p1 && matches!(ao6, None));
                            let dm_nonadj = match w10_try_pair(
                                &mut sa,
                                a,
                                &mut sb,
                                b,
                                &[
                                    OwnedVal::Int(6),
                                    OwnedVal::Int(2),
                                    OwnedVal::Text(own_bytes(b"c005m")),
                                    OwnedVal::Int(3),
                                ],
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_77 Err(e),
                            };
                            assert!(
                                dm_nonadj == 10
                                    && dm_adj_try < dm_nonadj
                                    && dm_adj_step < dm_nonadj
                                    && dm_adj_last < dm_nonadj
                            );
                            let (p3_after, s3_after, _, _) = match w10_sec_loc(a, b"c005m", 3) {
                                Ok(v) => v,
                                Err(e) => break 'try_77 Err(e),
                            };
                            assert!(p3_after == p1 && s3_after != s3);
                            // 7. Same-leaf non-adjacent reverse via Statement.step.
                            let _ = match w10_step_pair(
                                &mut sa,
                                a,
                                &mut sb,
                                b,
                                &[
                                    OwnedVal::Int(7),
                                    OwnedVal::Int(3),
                                    OwnedVal::Text(own_bytes(b"c002k")),
                                    OwnedVal::Int(6),
                                ],
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_77 Err(e),
                            };
                            // 8. Different-length update takes !swapped_in_place fallback.
                            let dm_difflen = match w10_try_pair(
                                &mut sa,
                                a,
                                &mut sb,
                                b,
                                &[
                                    OwnedVal::Int(8),
                                    OwnedVal::Int(1),
                                    OwnedVal::Text(own_bytes(b"c008longcode")),
                                    OwnedVal::Int(8),
                                ],
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_77 Err(e),
                            };
                            assert!(dm_difflen >= 10 && dm_adj_try < dm_difflen);
                            // 9-10. Text -> NULL (unique NULL term bails cleanly to ordinary DML) and NULL -> text.
                            match fd_bind_all(
                                &mut sa,
                                &[
                                    OwnedVal::Int(9),
                                    OwnedVal::Int(1),
                                    OwnedVal::Null,
                                    OwnedVal::Int(10),
                                ],
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_77 Err(e),
                            };
                            let m_null = a.session.pager.mutation;
                            assert!(
                                !(match fd_try(&mut sa, a) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_77 Err(e),
                                })
                            );
                            assert!(a.session.pager.mutation == m_null);
                            let _ = match w10_step_pair(
                                &mut sa,
                                a,
                                &mut sb,
                                b,
                                &[
                                    OwnedVal::Int(9),
                                    OwnedVal::Int(1),
                                    OwnedVal::Null,
                                    OwnedVal::Int(10),
                                ],
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_77 Err(e),
                            };
                            let _ = match w10_try_pair(
                                &mut sa,
                                a,
                                &mut sb,
                                b,
                                &[
                                    OwnedVal::Int(10),
                                    OwnedVal::Int(1),
                                    OwnedVal::Text(own_bytes(b"c010b")),
                                    OwnedVal::Int(10),
                                ],
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_77 Err(e),
                            };
                            // 11-12. Cross-leaf extreme high and low.
                            let (p12, _, _, _) = match w10_sec_loc(a, b"c012a", 12) {
                                Ok(v) => v,
                                Err(e) => break 'try_77 Err(e),
                            };
                            let _ = match w10_try_pair(
                                &mut sa,
                                a,
                                &mut sb,
                                b,
                                &[
                                    OwnedVal::Int(11),
                                    OwnedVal::Int(1),
                                    OwnedVal::Text(own_bytes(b"z999z")),
                                    OwnedVal::Int(12),
                                ],
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_77 Err(e),
                            };
                            let (pz, _, _, _) = match w10_sec_loc(a, b"z999z", 12) {
                                Ok(v) => v,
                                Err(e) => break 'try_77 Err(e),
                            };
                            assert!(pz != p12);
                            let (p50, _, _, _) = match w10_sec_loc(a, b"c050a", 50) {
                                Ok(v) => v,
                                Err(e) => break 'try_77 Err(e),
                            };
                            let _ = match w10_try_pair(
                                &mut sa,
                                a,
                                &mut sb,
                                b,
                                &[
                                    OwnedVal::Int(12),
                                    OwnedVal::Int(1),
                                    OwnedVal::Text(own_bytes(b"a000a")),
                                    OwnedVal::Int(50),
                                ],
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_77 Err(e),
                            };
                            let (pa, _, _, _) = match w10_sec_loc(a, b"a000a", 50) {
                                Ok(v) => v,
                                Err(e) => break 'try_77 Err(e),
                            };
                            assert!(pa != p50);
                            // 13-15. UNIQUE, CHECK, and FK rejections bail cleanly before any mutation, then match Constraint.
                            match w10_reject_pair(
                                &mut sa,
                                a,
                                &mut sb,
                                b,
                                &[
                                    OwnedVal::Int(5),
                                    OwnedVal::Int(1),
                                    OwnedVal::Text(own_bytes(b"c004a")),
                                    OwnedVal::Int(2),
                                ],
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_77 Err(e),
                            };
                            match w10_reject_pair(
                                &mut sa_set,
                                a,
                                &mut sb_set,
                                b,
                                &[
                                    OwnedVal::Int(5),
                                    OwnedVal::Int(-1),
                                    OwnedVal::Text(own_bytes(b"c002z")),
                                    OwnedVal::Int(2),
                                ],
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_77 Err(e),
                            };
                            match w10_reject_pair(
                                &mut sa_set,
                                a,
                                &mut sb_set,
                                b,
                                &[
                                    OwnedVal::Int(999),
                                    OwnedVal::Int(5),
                                    OwnedVal::Text(own_bytes(b"c002y")),
                                    OwnedVal::Int(2),
                                ],
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_77 Err(e),
                            }
                            Ok(())
                        };
                        match checked_finish(sb_set, b) {
                            Ok(v) => v,
                            Err(e) => break 'try_76 Err(e),
                        };
                        if let Err(e) = r_in {
                            break 'try_76 Err(e);
                        }
                        Ok(())
                    };
                    match checked_finish(sa_set, a) {
                        Ok(v) => v,
                        Err(e) => break 'try_75 Err(e),
                    };
                    if let Err(e) = r_mid2 {
                        break 'try_75 Err(e);
                    }
                    Ok(())
                };
                match checked_finish(sb, b) {
                    Ok(v) => v,
                    Err(e) => break 'try_74 Err(e),
                };
                if let Err(e) = r_mid1 {
                    break 'try_74 Err(e);
                }
                Ok(())
            };
            checked_finish(sa, a)?;
            if let Err(e) = r_outer {
                return Err(e.into());
            }
            let _ = a.exec("COMMIT;")?;
            let _ = b.exec("COMMIT;")?;
            w10_counters_eq(a, b);
            assert!(fd_ok(a)? && fd_ok(b)?);
            assert_eq!(
                w10_rows_eq(
                    a,
                    b,
                    "SELECT id, pid, code, val FROM child ORDER BY code, id"
                )?,
                59
            );
            assert_eq!(
                w10_rows_eq(a, b, "SELECT id, cid, ov, nv FROM audit ORDER BY id")?,
                13
            );
            assert!(fd_same(
                a,
                b,
                "SELECT seq || '' FROM sqlite_sequence WHERE name='audit'"
            )?);
        }
        let ra = Database::open(p_fast)?;
        let mut ra_scope = Scoped::new(ra, Database::close);
        let ra = &mut *ra_scope;
        let rb = Database::open(p_slow)?;
        let mut rb_scope = Scoped::new(rb, Database::close);
        let rb = &mut *rb_scope;
        let (nc_a, hc_a) = w10_query_digest(
            ra,
            "SELECT id, pid, code, val FROM child ORDER BY code, id",
            &[],
        )?;
        let (nc_b, hc_b) = w10_query_digest(
            rb,
            "SELECT id, pid, code, val FROM child ORDER BY code, id",
            &[],
        )?;
        assert!(nc_a == 59 && nc_a == nc_b && hc_a == hc_b);
        let (na_a, ha_a) =
            w10_query_digest(ra, "SELECT id, cid, ov, nv FROM audit ORDER BY id", &[])?;
        let (na_b, ha_b) =
            w10_query_digest(rb, "SELECT id, cid, ov, nv FROM audit ORDER BY id", &[])?;
        assert!(na_a == 13 && na_a == na_b && ha_a == ha_b);
        Ok(())
    }
}

pub fn w11_put_varint(out: &mut Vec<u8>, v: u64) {
    if v < 0x80 {
        out.push(v as u8);
    } else if v < 0x4000 {
        out.push((0x80 | (v >> 7u64)) as u8);
        out.push((v & 0x7f) as u8);
    } else if v < 0x20_0000 {
        out.push((0x80 | (v >> 14u64)) as u8);
        out.push((0x80 | ((v >> 7u64) & 0x7f)) as u8);
        out.push((v & 0x7f) as u8);
    } else {
        out.push((0x80 | (v >> 21u64)) as u8);
        out.push((0x80 | ((v >> 14u64) & 0x7f)) as u8);
        out.push((0x80 | ((v >> 7u64) & 0x7f)) as u8);
        out.push((v & 0x7f) as u8);
    }
}

pub fn w11_make_tbl_leaf(rowids: &[i64], usable: u64) -> (Vec<u8>, u64) {
    let mut pg = vec![0u8; usable as usize];
    let mut top = usable;
    let mut offs: Vec<u16> = Vec::new();
    for &rid in rowids.iter() {
        let mut cell: Vec<u8> = Vec::new();
        w11_put_varint(&mut cell, 4);
        w11_put_varint(&mut cell, rid as u64);
        cell.push(2);
        cell.push(17);
        cell.push(0x61);
        cell.push(0x62);
        top -= cell.len() as u64;
        for k in 0..cell.len() as u64 {
            pg[(top + k) as usize] = cell[k as usize];
        }
        offs.push(top as u16);
    }
    pg[0] = PAGE_LEAF_TABLE;
    let cnt = rowids.len() as u64;
    pg[3] = ((cnt >> 8u64) & 0xff) as u8;
    pg[4] = (cnt & 0xff) as u8;
    pg[5] = ((top >> 8u64) & 0xff) as u8;
    pg[6] = (top & 0xff) as u8;
    for i in 0..cnt {
        let o = offs[i as usize] as u64;
        pg[(8 + (i << 1u64)) as usize] = ((o >> 8u64) & 0xff) as u8;
        pg[(9 + (i << 1u64)) as usize] = (o & 0xff) as u8;
    }
    (pg, top)
}

pub fn w11_make_tbl_interior(keys: &[i64], usable: u64) -> (Vec<u8>, u64) {
    let mut pg = vec![0u8; usable as usize];
    let mut top = usable;
    let mut offs: Vec<u16> = Vec::new();
    for i in 0..keys.len() as u64 {
        let mut cell: Vec<u8> = Vec::new();
        let ch = (i + 2) as u32;
        cell.push(((ch >> 24u32) & 0xff) as u8);
        cell.push(((ch >> 16u32) & 0xff) as u8);
        cell.push(((ch >> 8u32) & 0xff) as u8);
        cell.push((ch & 0xff) as u8);
        w11_put_varint(&mut cell, keys[i as usize] as u64);
        top -= cell.len() as u64;
        for k in 0..cell.len() as u64 {
            pg[(top + k) as usize] = cell[k as usize];
        }
        offs.push(top as u16);
    }
    pg[0] = PAGE_INTERIOR_TABLE;
    let cnt = keys.len() as u64;
    pg[3] = ((cnt >> 8u64) & 0xff) as u8;
    pg[4] = (cnt & 0xff) as u8;
    pg[5] = ((top >> 8u64) & 0xff) as u8;
    pg[6] = (top & 0xff) as u8;
    pg[11] = (cnt + 2) as u8;
    for i in 0..cnt {
        let o = offs[i as usize] as u64;
        pg[(12 + (i << 1u64)) as usize] = ((o >> 8u64) & 0xff) as u8;
        pg[(13 + (i << 1u64)) as usize] = (o & 0xff) as u8;
    }
    (pg, top)
}

#[test]
fn fd_put_int_slice_and_fd_put_arg_slice_positive_and_negative_direct_call_bounds() -> TestResult {
    let mut buf = [0xaau8; 16];
    let fail_pos = 17u64;
    // Valid widths: 0, 1, 2, 3, 4, 6, 8.
    assert!(fd_put_int_slice(&mut buf, 0, 0x12, 0) == 0 && buf[0] == 0xaa);
    assert!(fd_put_int_slice(&mut buf, 0, 0x5a, 1) == 1 && buf[0] == 0x5a);
    assert!(fd_put_int_slice(&mut buf, 0, 0x1234, 2) == 2 && buf[0] == 0x12 && buf[1] == 0x34);
    assert!(fd_put_int_slice(&mut buf, 0, 0x123456, 3) == 3 && buf[0] == 0x12 && buf[2] == 0x56);
    assert!(fd_put_int_slice(&mut buf, 0, 0x01020304, 4) == 4 && buf[0] == 0x01 && buf[3] == 0x04);
    assert!(
        fd_put_int_slice(&mut buf, 0, 0x010203040506, 6) == 6 && buf[0] == 0x01 && buf[5] == 0x06
    );
    assert!(fd_put_int_slice(&mut buf, 0, -1, 8) == 8 && buf[0] == 0xff && buf[7] == 0xff);
    // Invalid widths return sentinel buf.len() + 1.
    for &bad_w in [5u64, 7u64, 9u64, 16u64, u64::MAX].iter() {
        assert_eq!(fd_put_int_slice(&mut buf, 0, 1, bad_w), fail_pos);
    }
    // Insufficient space / OOB at return sentinel buf.len() + 1.
    assert_eq!(fd_put_int_slice(&mut buf, 13, 1, 4), fail_pos);
    assert_eq!(fd_put_int_slice(&mut buf, 17, 1, 0), fail_pos);
    assert_eq!(fd_put_int_slice(&mut buf, u64::MAX, 1, 1), fail_pos);
    let vals: Vec<OwnedVal> = vec![
        OwnedVal::Int(42),
        OwnedVal::Text(own_bytes(b"abc")),
        OwnedVal::Real(1.5f64),
        OwnedVal::Blob(own_bytes(b"xy")),
    ];
    let defs: Vec<OwnedVal> = vec![OwnedVal::Int(9), OwnedVal::Text(own_bytes(b"hi"))];
    let flds: Vec<ValueField> = vec![
        ValueField::Literal(OwnedVal::Int(7)),
        ValueField::Literal(OwnedVal::Text(own_bytes(b"ok"))),
    ];
    let ownd: Vec<OwnedVal> = vec![OwnedVal::Int(-2), OwnedVal::Blob(own_bytes(b"z"))];
    let vv = &vals;
    let dv = &defs;
    let fv = &flds;
    let ov = &ownd;
    // Positive calls across variants.
    assert_eq!(
        fd_put_arg_slice(FastArg::Null, 0, dv, vv, fv, ov, &mut buf, 0),
        0
    );
    assert_eq!(
        fd_put_arg_slice(FastArg::Int(0), 8, dv, vv, fv, ov, &mut buf, 0),
        0
    );
    assert_eq!(
        fd_put_arg_slice(FastArg::Int(1), 9, dv, vv, fv, ov, &mut buf, 0),
        0
    );
    assert!(
        fd_put_arg_slice(FastArg::Slot(0), 1, dv, vv, fv, ov, &mut buf, 0) == 1 && buf[0] == 42
    );
    assert!(
        fd_put_arg_slice(FastArg::Slot(1), 19, dv, vv, fv, ov, &mut buf, 1) == 4
            && buf[1] == 97
            && buf[3] == 99
    );
    assert_eq!(
        fd_put_arg_slice(FastArg::Slot(2), 7, dv, vv, fv, ov, &mut buf, 0),
        8
    );
    assert!(
        fd_put_arg_slice(FastArg::Default(0), 1, dv, vv, fv, ov, &mut buf, 0) == 1 && buf[0] == 9
    );
    assert_eq!(
        fd_put_arg_slice(FastArg::Default(1), 17, dv, vv, fv, ov, &mut buf, 0),
        2
    );
    assert!(fd_put_arg_slice(FastArg::Lit(0), 1, dv, vv, fv, ov, &mut buf, 0) == 1 && buf[0] == 7);
    assert_eq!(
        fd_put_arg_slice(FastArg::Lit(1), 17, dv, vv, fv, ov, &mut buf, 0),
        2
    );
    assert!(
        fd_put_arg_slice(FastArg::Owned(0), 1, dv, vv, fv, ov, &mut buf, 0) == 1 && buf[0] == 0xfe
    );
    assert!(
        fd_put_arg_slice(FastArg::Owned(1), 14, dv, vv, fv, ov, &mut buf, 0) == 1 && buf[0] == 122
    );
    // Negative: OOB indices across all 4 slices and all 3 code families (text, real, int).
    assert_eq!(
        fd_put_arg_slice(FastArg::Slot(99), 19, dv, vv, fv, ov, &mut buf, 0),
        fail_pos
    );
    assert_eq!(
        fd_put_arg_slice(FastArg::Default(99), 17, dv, vv, fv, ov, &mut buf, 0),
        fail_pos
    );
    assert_eq!(
        fd_put_arg_slice(FastArg::Lit(99), 17, dv, vv, fv, ov, &mut buf, 0),
        fail_pos
    );
    assert_eq!(
        fd_put_arg_slice(FastArg::Owned(99), 14, dv, vv, fv, ov, &mut buf, 0),
        fail_pos
    );
    assert_eq!(
        fd_put_arg_slice(FastArg::Slot(99), 7, dv, vv, fv, ov, &mut buf, 0),
        fail_pos
    );
    assert_eq!(
        fd_put_arg_slice(FastArg::Default(99), 7, dv, vv, fv, ov, &mut buf, 0),
        fail_pos
    );
    assert_eq!(
        fd_put_arg_slice(FastArg::Lit(99), 7, dv, vv, fv, ov, &mut buf, 0),
        fail_pos
    );
    assert_eq!(
        fd_put_arg_slice(FastArg::Owned(99), 7, dv, vv, fv, ov, &mut buf, 0),
        fail_pos
    );
    assert_eq!(
        fd_put_arg_slice(FastArg::Slot(99), 1, dv, vv, fv, ov, &mut buf, 0),
        fail_pos
    );
    assert_eq!(
        fd_put_arg_slice(FastArg::Default(99), 1, dv, vv, fv, ov, &mut buf, 0),
        fail_pos
    );
    assert_eq!(
        fd_put_arg_slice(FastArg::Lit(99), 1, dv, vv, fv, ov, &mut buf, 0),
        fail_pos
    );
    assert_eq!(
        fd_put_arg_slice(FastArg::Owned(99), 1, dv, vv, fv, ov, &mut buf, 0),
        fail_pos
    );
    // Negative: code >= 12 length mismatch (short and long) & reserved codes 10/11 & OOB at/space.
    assert_eq!(
        fd_put_arg_slice(FastArg::Slot(1), 17, dv, vv, fv, ov, &mut buf, 0),
        fail_pos
    );
    assert_eq!(
        fd_put_arg_slice(FastArg::Slot(1), 21, dv, vv, fv, ov, &mut buf, 0),
        fail_pos
    );
    assert_eq!(
        fd_put_arg_slice(FastArg::Slot(1), 19, dv, vv, fv, ov, &mut buf, 14),
        fail_pos
    );
    assert_eq!(
        fd_put_arg_slice(FastArg::Int(1), 10, dv, vv, fv, ov, &mut buf, 0),
        fail_pos
    );
    assert_eq!(
        fd_put_arg_slice(FastArg::Int(1), 11, dv, vv, fv, ov, &mut buf, 0),
        fail_pos
    );
    assert_eq!(
        fd_put_arg_slice(FastArg::Slot(2), 7, dv, vv, fv, ov, &mut buf, 10),
        fail_pos
    );
    assert_eq!(
        fd_put_arg_slice(FastArg::Null, 0, dv, vv, fv, ov, &mut buf, 17),
        fail_pos
    );
    Ok(())
}

#[test]
fn table_leaf_cell_zero_length_corrupt_table_child_guards_divider_range_verify_seek_leaf_fast()
-> TestResult {
    // 1. table_leaf_cell: b0 == 0 MUST fail with Error.Corrupt for 1/2/3-byte rowids.
    let mut zpg = vec![0u8; 4096];
    zpg[100] = 0;
    zpg[101] = 1;
    let r1 = table_leaf_cell(&zpg, 100, 4096);
    assert!(matches!(r1, Err(Error::Corrupt)));
    zpg[200] = 0;
    zpg[201] = 0x81;
    zpg[202] = 0x05;
    assert!(matches!(
        table_leaf_cell(&zpg, 200, 4096),
        Err(Error::Corrupt)
    ));
    zpg[300] = 0;
    zpg[301] = 0x81;
    zpg[302] = 0x80;
    zpg[303] = 0x01;
    assert!(matches!(
        table_leaf_cell(&zpg, 300, 4096),
        Err(Error::Corrupt)
    ));
    // 2. table_child: h.first < 12 returns Corrupt (no wrap), and corrupt neighbor cell left_at < h.content returns Corrupt.
    let ikeys = [10i64, 500i64, 25_000i64, 5_000_000i64];
    let (pgi, topi) = w11_make_tbl_interior(&ikeys, 4096);
    let bad_first = SeekLayout {
        header: PageLayout {
            kind: PAGE_INTERIOR_TABLE,
            first: 8,
            count: 4,
            content: topi,
        },
        low: 10,
        high: 5_000_000,
    };
    let mut rng = RowRange {
        lo: i64::MIN,
        hi: i64::MAX,
    };
    assert!(matches!(
        table_child(&pgi, bad_first, 1000, &mut rng),
        Err(Error::Corrupt)
    ));
    // Valid interpolation hit & corrupt neighbor cell pointer (< content).
    let mut dkeys: Vec<i64> = Vec::new();
    for i in 1..21i64 {
        dkeys.push(i * 100);
    }
    let (pgd, topd) = w11_make_tbl_interior(&dkeys, 4096);
    let sld = SeekLayout {
        header: PageLayout {
            kind: PAGE_INTERIOR_TABLE,
            first: 12,
            count: 20,
            content: topd,
        },
        low: 100,
        high: 2000,
    };
    let mut rng_ok = RowRange {
        lo: i64::MIN,
        hi: i64::MAX,
    };
    let ch_ok = table_child(&pgd, sld, 1050, &mut rng_ok).ok();
    assert!(matches!(ch_ok, Some(12)));
    // Corrupt slot 9 (left neighbor of slot 10) to point below content (0x0010 < topd).
    let mut pg_bad = pgd.clone();
    pg_bad[12 + 18] = 0;
    pg_bad[12 + 19] = 16;
    let mut rng_b = RowRange {
        lo: i64::MIN,
        hi: i64::MAX,
    };
    assert!(matches!(
        table_child(&pg_bad, sld, 1050, &mut rng_b),
        Err(Error::Corrupt)
    ));
    // Corrupt slot 10 (at < content) as well.
    let mut pg_bad2 = pgd.clone();
    pg_bad2[12 + 20] = 0;
    pg_bad2[12 + 21] = 16;
    let mut rng_b2 = RowRange {
        lo: i64::MIN,
        hi: i64::MAX,
    };
    assert!(matches!(
        table_child(&pg_bad2, sld, 1050, &mut rng_b2),
        Err(Error::Corrupt)
    ));
    // 3. divider_range with 1B/2B/3B/4B keys and bounds.
    let hi = PageLayout {
        kind: PAGE_INTERIOR_TABLE,
        first: 12,
        count: 4,
        content: topi,
    };
    let mut rng1 = RowRange {
        lo: i64::MIN,
        hi: i64::MAX,
    };
    assert!(matches!(
        divider_range(hi, &pgi, 25_000, 0, 4, &mut rng1).ok(),
        Some(2)
    ));
    assert!(rng1.lo == 501 && rng1.hi == 25_000);
    let mut rng2 = RowRange {
        lo: i64::MIN,
        hi: i64::MAX,
    };
    assert!(matches!(
        divider_range(hi, &pgi, 9_000_000, 0, 4, &mut rng2).ok(),
        Some(4)
    ));
    assert_eq!(rng2.lo, 5_000_001);
    assert!(matches!(
        divider_range(hi, &pgi, 0, 3, 2, &mut rng2),
        Err(_)
    ));
    // 4. verify_seek_leaf_fast & table_leaf_cell across 1B/2B/3B varints and unsorted rejection.
    let mut r2: Vec<i64> = Vec::new();
    for i in 0..11i64 {
        r2.push(200 + i * 17);
    }
    let (pg2, top2) = w11_make_tbl_leaf(&r2, 4096);
    if let Some(s) = verify_seek_leaf_fast(&pg2, 4096, 8, 11, top2, top2) {
        assert!(s.low == 200 && s.high == 370 && s.header.count == 11);
    } else {
        assert!(false);
    }
    let o0 = load_u16_be(&pg2, 8) as u64;
    if let Some(c) = table_leaf_cell(&pg2, o0, 4096).ok() {
        assert!(c.rowid == 200 && c.total == 4 && c.local == 4);
    } else {
        assert!(false);
    }
    let mut r3: Vec<i64> = Vec::new();
    for i in 0..10i64 {
        r3.push(20_000 + i * 131);
    }
    let (pg3, top3) = w11_make_tbl_leaf(&r3, 4096);
    if let Some(s) = verify_seek_leaf_fast(&pg3, 4096, 8, 10, top3, top3) {
        assert!(s.low == 20_000 && s.high == 21_179);
    } else {
        assert!(false);
    }
    let (pgm, topm) = w11_make_tbl_leaf(&[5, 127, 128, 16_383, 16_384, 50_000], 4096);
    if let Some(s) = verify_seek_leaf_fast(&pgm, 4096, 8, 6, topm, topm) {
        assert!(s.low == 5 && s.high == 50_000);
    } else {
        assert!(false);
    }
    let (pg_uns, top_uns) = w11_make_tbl_leaf(&[300, 250], 4096);
    assert!(matches!(
        verify_seek_leaf_fast(&pg_uns, 4096, 8, 2, top_uns, top_uns),
        None
    ));
    Ok(())
}

#[test]
fn fast_update_checked_populates_rt2_gen_via_fd_try_and_tr_lc_sync_slow_clears_on_wraparound()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/w11_rt2_a", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/w11_rt2_b", "")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        a.session.pager.fast_paths = true;
        b.session.pager.fast_paths = false;
        let ddl = "PRAGMA page_size=512; PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; CREATE TABLE par(id INTEGER PRIMARY KEY); CREATE TABLE ch(id INTEGER PRIMARY KEY, pid INT REFERENCES par(id), code TEXT UNIQUE, val INT CHECK(val >= 0)); CREATE TABLE aud(id INTEGER PRIMARY KEY AUTOINCREMENT, cid INT, ov INT, nv INT); CREATE TRIGGER tr AFTER UPDATE ON ch BEGIN INSERT INTO aud(cid, ov, nv) VALUES(OLD.id, OLD.val, NEW.val); END; INSERT INTO aud(cid, ov, nv) VALUES(0, 0, 0);";
        let _ = a.exec(ddl)?;
        let _ = b.exec(ddl)?;
        // Populate 200 parent rows and 200 child rows on 512B pages so both par and ch have multi-page TableBranch roots.
        let _ = a.exec("BEGIN;")?;
        let _ = b.exec("BEGIN;")?;
        for i in 1..201i64 {
            let s = Str::from(format!("INSERT INTO par VALUES({i});"));
            let _ = a.exec(&s)?;
            let _ = b.exec(&s)?;
        }
        for i in 1..201i64 {
            let pid = ((i * 7) % 200) + 1;
            let tag = if i < 10 {
                Str::from(format!("c00{i}"))
            } else if i < 100 {
                Str::from(format!("c0{i}"))
            } else {
                Str::from(format!("c{i}"))
            };
            let s = Str::from(format!("INSERT INTO ch VALUES({i}, {pid}, '{tag}a', {i});"));
            let _ = a.exec(&s)?;
            let _ = b.exec(&s)?;
        }
        let _ = a.exec("COMMIT;")?;
        let _ = b.exec("COMMIT;")?;
        let upd_sql = "UPDATE ch SET pid=?1, val=?2, code=?3 WHERE id=?4";
        assert_eq!(fd_kind(a, upd_sql)?, 7);
        assert_eq!(fd_kind(b, upd_sql)?, 0);
        let _ = a.exec("BEGIN IMMEDIATE;")?;
        let _ = b.exec("BEGIN IMMEDIATE;")?;
        let mut ua = a.prepare(upd_sql)?;
        let result: Result<_, AnyError> = (|| {
            let mut ub = b.prepare(upd_sql)?;
            let result: Result<_, AnyError> = (|| {
                let mut saw_rt2 = false;
                for i in 1..50i64 {
                    let npid = ((i * 13) % 200) + 1;
                    let d1 = ((i / 10) + 48) as u8;
                    let d0 = ((i % 10) + 48) as u8;
                    let nc_arr = [99u8, 48u8, d1, d0, 98u8];
                    let _ = w10_try_pair(
                        &mut ua,
                        a,
                        &mut ub,
                        b,
                        &[
                            OwnedVal::Int(npid),
                            OwnedVal::Int(i * 10),
                            OwnedVal::Text(own_bytes(&nc_arr)),
                            OwnedVal::Int(i),
                        ],
                    )?;
                    if a.session.tree.rt2_gen != 0 {
                        saw_rt2 = true;
                    }
                }
                assert!(saw_rt2);
                assert!(
                    a.session.tree.lc_entries.len() as u64 == LC_SLOTS
                        && a.session.tree.lc_gen != 0
                );
                // Verify tr_lc_update clears rt2_gen when rt2_root matches and content differs.
                let live_slot = a.session.tree.rt_slot;
                let t_upd = tr_slot_ticket(&a.session.pager.pool, live_slot)?;
                let saved_gen = a.session.tree.lc_gen;
                a.session.tree.rt2_root = 77;
                a.session.tree.rt2_gen = saved_gen;
                a.session.tree.rt2_content = t_upd.content.raw ^ 1;
                {
                    let mutation = a.session.pager.mutation;
                    tr_lc_update(
                        &mut a.session.tree,
                        PageId { raw: 77 },
                        t_upd,
                        false,
                        0,
                        mutation,
                    )
                };
                assert_eq!(a.session.tree.rt2_gen, 0);
                // Verify tr_lc_drop clears rt2_gen when rt2_root matches.
                a.session.tree.rt2_root = 77;
                a.session.tree.rt2_gen = saved_gen;
                {
                    let mutation = a.session.pager.mutation;
                    tr_lc_drop(&mut a.session.tree, PageId { raw: 77 }, mutation)
                };
                assert_eq!(a.session.tree.rt2_gen, 0);
                // Verify tr_lc_sync_slow clears rt2_gen on u32::MAX wraparound.
                a.session.tree.lc_gen = u32::MAX;
                a.session.tree.rt2_gen = u32::MAX;
                tr_lc_sync_slow(&a.session.pager, &mut a.session.tree);
                assert!(
                    a.session.tree.lc_gen == 1
                        && a.session.tree.rt_gen == 0
                        && a.session.tree.rt2_gen == 0
                );
                let _ = a.exec("COMMIT;")?;
                let _ = b.exec("COMMIT;")?;
                Ok(())
            })();
            let _ = checked_finish(ub, b);
            result
        })();
        let _ = checked_finish(ua, a);
        result
    }
}

#[test]
fn ir_index_root_cache_int1_text1_asc_desc_nul_shared_prefix_and_invalidation() -> TestResult {
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/w12_ir_a", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/w12_ir_b", "")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        a.session.pager.fast_paths = true;
        b.session.pager.fast_paths = false;
        let ddl = "PRAGMA page_size=512; PRAGMA journal_mode=WAL; CREATE TABLE u(id INT UNIQUE, v INT, tag TEXT); CREATE TABLE wr_a(k TEXT PRIMARY KEY, v INT, pad TEXT) WITHOUT ROWID; CREATE TABLE wr_d(k TEXT PRIMARY KEY DESC, v INT, pad TEXT) WITHOUT ROWID;";
        let _ = a.exec(ddl)?;
        let _ = b.exec(ddl)?;
        let _ = a.exec("BEGIN IMMEDIATE;")?;
        let _ = b.exec("BEGIN IMMEDIATE;")?;
        let mut iu_a = a.prepare("INSERT INTO u(id,v,tag) VALUES(?1,?2,?3) ON CONFLICT(id) DO UPDATE SET v=v+excluded.v, tag=excluded.tag")?;
        let result: Result<_, AnyError> = (|| {
            let mut iu_b = b.prepare("INSERT INTO u(id,v,tag) VALUES(?1,?2,?3) ON CONFLICT(id) DO UPDATE SET v=v+excluded.v, tag=excluded.tag")?;
            let result: Result<_, AnyError> = (|| {
                // Insert enough rows on 512B pages to split the index root, then upsert hits (including interior hits) and misses.
                let mut saw_ir_int = false;
                for i in 1..260i64 {
                    let k = ((i * 37) % 180) + 1;
                    let tag = [116u8, (48 + (i % 10)) as u8, (97 + (i % 26)) as u8];
                    w10_step_pair(
                        &mut iu_a,
                        a,
                        &mut iu_b,
                        b,
                        &[
                            OwnedVal::Int(k),
                            OwnedVal::Int(i),
                            OwnedVal::Text(own_bytes(&tag)),
                        ],
                    )?;
                    if a.session.tree.ir_gen != 0 && a.session.tree.ir_kind == 1 {
                        saw_ir_int = true;
                    }
                }
                assert!(saw_ir_int);
                // Invalidation via tr_lc_update (different content), tr_lc_drop, and tr_lc_sync_slow wraparound.
                let rs = a.session.tree.ir_slot;
                let rr = a.session.tree.ir_root;
                let rt = tr_slot_ticket(&a.session.pager.pool, rs)?;
                let sg = a.session.tree.lc_gen;
                a.session.tree.ir_content = rt.content.raw ^ 1;
                {
                    let mutation = a.session.pager.mutation;
                    tr_lc_update(
                        &mut a.session.tree,
                        PageId { raw: rr },
                        rt,
                        false,
                        0,
                        mutation,
                    )
                };
                assert_eq!(a.session.tree.ir_gen, 0);
                a.session.tree.ir_gen = sg;
                {
                    let mutation = a.session.pager.mutation;
                    tr_lc_drop(&mut a.session.tree, PageId { raw: rr }, mutation)
                };
                assert_eq!(a.session.tree.ir_gen, 0);
                a.session.tree.lc_gen = u32::MAX;
                a.session.tree.ir_gen = u32::MAX;
                tr_lc_sync_slow(&a.session.pager, &mut a.session.tree);
                assert!(a.session.tree.lc_gen == 1 && a.session.tree.ir_gen == 0);
                // Verify tr_ir_prefix8 ordering with embedded NUL and >8-byte keys, plus WITHOUT ROWID ASC/DESC.
                assert_eq!(tr_ir_prefix8(b"a"), tr_ir_prefix8(&[97, 0]));
                assert_eq!(tr_ir_prefix8(b"abcdefgh1"), tr_ir_prefix8(b"abcdefgh2"));
                assert!(tr_ir_prefix8(b"abcdefgg") < tr_ir_prefix8(b"abcdefgh"));
                let mut wa_a = a.prepare("INSERT INTO wr_a(k,v,pad) VALUES(?1,?2,?3)")?;
                let result: Result<_, AnyError> = (|| {
                    let mut wa_b = b.prepare("INSERT INTO wr_a(k,v,pad) VALUES(?1,?2,?3)")?;
                    let result: Result<_, AnyError> = (|| {
                        let mut wd_a = a.prepare("INSERT INTO wr_d(k,v,pad) VALUES(?1,?2,?3)")?;
                        let result: Result<_, AnyError> = (|| {
                            let mut wd_b =
                                b.prepare("INSERT INTO wr_d(k,v,pad) VALUES(?1,?2,?3)")?;
                            let result: Result<_, AnyError> = (|| {
                                let mut saw_ir_txt = false;
                                for i in 1..200i64 {
                                    let v = ((i * 53) % 199) + 1;
                                    let key = [
                                        112u8,
                                        114u8,
                                        101u8,
                                        102u8,
                                        105u8,
                                        120u8,
                                        48u8,
                                        48u8,
                                        (48 + (v / 100)) as u8,
                                        (48 + ((v / 10) % 10)) as u8,
                                        (48 + (v % 10)) as u8,
                                    ];
                                    let pad = [120u8; 16];
                                    w10_step_pair(
                                        &mut wa_a,
                                        a,
                                        &mut wa_b,
                                        b,
                                        &[
                                            OwnedVal::Text(own_bytes(&key)),
                                            OwnedVal::Int(v),
                                            OwnedVal::Text(own_bytes(&pad)),
                                        ],
                                    )?;
                                    if a.session.tree.ir_gen != 0 && a.session.tree.ir_kind == 2 {
                                        saw_ir_txt = true;
                                    }
                                    w10_step_pair(
                                        &mut wd_a,
                                        a,
                                        &mut wd_b,
                                        b,
                                        &[
                                            OwnedVal::Text(own_bytes(&key)),
                                            OwnedVal::Int(v),
                                            OwnedVal::Text(own_bytes(&pad)),
                                        ],
                                    )?;
                                }
                                assert!(saw_ir_txt);
                                // Duplicate-prefix non-unique index must stay exact when separators tie.
                                let _ = a.exec("COMMIT;")?;
                                let _ = b.exec("COMMIT;")?;
                                assert!(fd_ok(a)? && fd_ok(b)?);
                                assert!(fd_same(
                                    a,
                                    b,
                                    "SELECT group_concat(s, '|') FROM (SELECT id || ':' || v || ':' || tag AS s FROM u ORDER BY id)"
                                )?);
                                assert!(fd_same(
                                    a,
                                    b,
                                    "SELECT group_concat(s, '|') FROM (SELECT k || ':' || v AS s FROM wr_a ORDER BY k)"
                                )?);
                                assert!(fd_same(
                                    a,
                                    b,
                                    "SELECT group_concat(s, '|') FROM (SELECT k || ':' || v AS s FROM wr_d ORDER BY k DESC)"
                                )?);
                                Ok(())
                            })();
                            let _ = checked_finish(wd_b, b);
                            result
                        })();
                        let _ = checked_finish(wd_a, a);
                        result
                    })();
                    let _ = checked_finish(wa_b, b);
                    result
                })();
                let _ = checked_finish(wa_a, a);
                result
            })();
            let _ = checked_finish(iu_b, b);
            result
        })();
        let _ = checked_finish(iu_a, a);
        result
    }
}

#[test]
fn fast_paths_and_boundary_guards() -> TestResult {
    // 1. seek_page_text_bin_4_7: 7-byte descending keys (flags=2, duplicates/miss/EOF), 4-byte end-of-page fallback, 5-byte mismatch, corrupt.
    let d0 = fd_w9_txt_rec(b"k00009z", 1);
    let d1 = fd_w9_txt_rec(b"k00005m", 2);
    let d2 = fd_w9_txt_rec(b"k00005m", 3);
    let d3 = fd_w9_txt_rec(b"k00001a", 4);
    let pg_desc = fd_w9_make_idx_leaf(&[&d0, &d1, &d2, &d3], 4096);
    let pbd = &pg_desc;
    let cd = load_u16_be(pbd, 5) as u64;
    let k5 = *b"k00005m";
    let t5 = ((load_u32_be(&k5, 0) as u64) << 32u64) | load_u32_be(&k5, 3) as u64;
    let rd = seek_page_text_bin_4_7(pbd, 8, cd, 4, 7, t5, 2);
    assert!((rd & 0xffff) == 1 && (rd >> 32u64) == 0);
    let k7 = *b"k00007m";
    let t7 = ((load_u32_be(&k7, 0) as u64) << 32u64) | load_u32_be(&k7, 3) as u64;
    let rdm = seek_page_text_bin_4_7(pbd, 8, cd, 4, 7, t7, 2);
    assert!((rdm & 0xffff) == 1 && (rdm >> 32u64) == 1);
    let k0 = *b"k00000a";
    let t0 = ((load_u32_be(&k0, 0) as u64) << 32u64) | load_u32_be(&k0, 3) as u64;
    let rde = seek_page_text_bin_4_7(pbd, 8, cd, 4, 7, t0, 2);
    assert!((rde & 0xffff) == 4 && (rde >> 32u64) == 2);
    // End-of-page fallback (voff + 8 > u) for tlen = 4, 5, 6, 7 (rid=0 uses serial 8, 0 trailing bytes) in ASC (0) and DESC (2).
    let eop_cases: &[(&[u8], &[u8], &[u8])] = &[
        (b"abcd", b"abcc", b"abce"),
        (b"abcde", b"abcdd", b"abcdf"),
        (b"abcdef", b"abcdee", b"abcdeg"),
        (b"abcdefg", b"abcdeff", b"abcdefh"),
    ];
    let e4 = fd_w9_txt_rec(b"abcd", 0);
    let pg_e4 = fd_w9_make_idx_leaf(&[&e4], 4096);
    let pbe4 = &pg_e4;
    let ce4 = load_u16_be(pbe4, 5) as u64;
    let ke4 = ((load_u32_be(b"abcd", 0) as u64) << 32u64) | load_u32_be(b"abcd", 0) as u64;
    for ci in 0..eop_cases.len() as u64 {
        let (ek, lt_k, gt_k) = eop_cases[ci as usize];
        let tl = ek.len() as u64;
        let rec = fd_w9_txt_rec(ek, 0);
        let pg_e = fd_w9_make_idx_leaf(&[&rec], 4096);
        let pbe = &pg_e;
        let ce = load_u16_be(pbe, 5) as u64;
        assert!(ce + 4 + 8 > 4096); // voff = ce + 4, so voff + 8 > u
        let ke = ((load_u32_be(ek, 0) as u64) << 32u64) | load_u32_be(ek, tl - 4) as u64;
        let kl = ((load_u32_be(lt_k, 0) as u64) << 32u64) | load_u32_be(lt_k, tl - 4) as u64;
        let kg = ((load_u32_be(gt_k, 0) as u64) << 32u64) | load_u32_be(gt_k, tl - 4) as u64;
        let ra_eq = seek_page_text_bin_4_7(pbe, 8, ce, 1, tl, ke, 0);
        assert!((ra_eq & 0xffff) == 0 && (ra_eq >> 32u64) == 0);
        let ra_lt = seek_page_text_bin_4_7(pbe, 8, ce, 1, tl, kl, 0);
        assert!((ra_lt & 0xffff) == 0 && (ra_lt >> 32u64) == 1);
        let ra_gt = seek_page_text_bin_4_7(pbe, 8, ce, 1, tl, kg, 0);
        assert!((ra_gt & 0xffff) == 1 && (ra_gt >> 32u64) == 2);
        let rd_eq = seek_page_text_bin_4_7(pbe, 8, ce, 1, tl, ke, 2);
        assert!((rd_eq & 0xffff) == 0 && (rd_eq >> 32u64) == 0);
        let rd_gt = seek_page_text_bin_4_7(pbe, 8, ce, 1, tl, kg, 2);
        assert!((rd_gt & 0xffff) == 0 && (rd_gt >> 32u64) == 1);
        let rd_lt = seek_page_text_bin_4_7(pbe, 8, ce, 1, tl, kl, 2);
        assert!((rd_lt & 0xffff) == 1 && (rd_lt >> 32u64) == 2);
        // Also cover kp_slot_text1 leaf 4..7-byte end-of-page fallback (voff + 8 > u).
        let (mut kl0, mut kh0, mut keq0) = (0u32, 1u32, 1u32);
        assert!(
            kp_slot_text1(
                pbe,
                2,
                0,
                8,
                ce,
                1,
                SlotKind::Leaf,
                1002,
                ek,
                0,
                &mut kl0,
                &mut kh0,
                &mut keq0
            ) && kl0 == 0
                && keq0 == 0
        );
        let (mut kl1, mut kh1, mut keq1) = (0u32, 1u32, 1u32);
        assert!(
            kp_slot_text1(
                pbe,
                2,
                0,
                8,
                ce,
                1,
                SlotKind::Leaf,
                1002,
                lt_k,
                0,
                &mut kl1,
                &mut kh1,
                &mut keq1
            ) && kl1 == 0
                && keq1 == 1
        );
        let (mut kl2, mut kh2, mut keq2) = (0u32, 1u32, 1u32);
        assert!(
            kp_slot_text1(
                pbe,
                2,
                0,
                8,
                ce,
                1,
                SlotKind::Leaf,
                1002,
                gt_k,
                0,
                &mut kl2,
                &mut kh2,
                &mut keq2
            ) && kl2 == 1
                && keq2 == 1
        );
    }
    // Mismatch serial type returns tag >= 5 (resume general loop).
    let k5s = ((load_u32_be(b"abcde", 0) as u64) << 32u64) | load_u32_be(b"abcde", 1) as u64;
    let rmis = seek_page_text_bin_4_7(pbe4, 8, ce4, 1, 5, k5s, 0);
    assert_eq!((rmis >> 32u64), 7);
    // Corrupt hlen=1 returns tag == 4.
    let mut pg_bad = pg_e4.clone();
    pg_bad[(ce4 + 1) as usize] = 1;
    assert_eq!(
        (seek_page_text_bin_4_7(&pg_bad, 8, ce4, 1, 4, ke4, 0) >> 32u64),
        4
    );
    // 2. index_page_layout: valid 2-block freeblock chain and corrupt chains (size < 4, overlap).
    let mut pg_fb = pg_desc.clone();
    pg_fb[5] = 0x04;
    pg_fb[6] = 0x00; // content = 1024
    pg_fb[1] = 0x04;
    pg_fb[2] = 0x10; // fb1 = 1040 -> next 2048, size 12
    pg_fb[1040] = 0x08;
    pg_fb[1041] = 0x00;
    pg_fb[1042] = 0;
    pg_fb[1043] = 12;
    pg_fb[2048] = 0;
    pg_fb[2049] = 0;
    pg_fb[2050] = 0;
    pg_fb[2051] = 4;
    let hl = index_page_layout(&pg_fb)?;
    assert!(hl.kind == PAGE_LEAF_INDEX && hl.count == 4 && hl.content == 1024);
    let mut pg_fb_bad = pg_fb.clone();
    pg_fb_bad[2051] = 3; // size < 4
    assert!(matches!(index_page_layout(&pg_fb_bad), Err(_)));
    let mut pg_fb_ov = pg_fb.clone();
    pg_fb_ov[1042] = 0x05; // size 1292 overlaps 2048
    assert!(matches!(index_page_layout(&pg_fb_ov), Err(_)));
    // 3. LocalFields.read fast path & corrupt trailing byte & reserved serial.
    let mut lf = LocalFields::empty();
    lf.read(b"\x03\x00\x13abc", 2)?;
    assert!(lf.count == 2 && lf.types[0] == 0 && lf.types[1] == 19 && lf.offs[1] == 3);
    lf.read(b"\x03\x00\x13abcd", 1)?; // need < fields does not verify trailing body length
    assert_eq!(lf.count, 1);
    assert!(matches!(lf.read(b"\x03\x00\x13abcd", 2), Err(_))); // trailing byte corrupt
    assert!(matches!(lf.read(b"\x02\x0a", 1), Err(_))); // reserved serial 10
    // 4. End-to-end: fast_agg_collect single-LIKE/NOT LIKE (1B & 2B serial, NULL, int, NUL) + mu_certify text + WITHOUT ROWID split.
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/w13_all", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE lt(id INTEGER PRIMARY KEY, s);")?;
        let _ = db.exec("INSERT INTO lt VALUES(1,'alpha'),(2,'xxNeedle42yy'),(3,NULL),(4,12345),(5,'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaNeedle42'),(6,'bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb'),(7,CAST(X'61004e6565646c653432' AS TEXT));")?;
        let r1 = db.query("SELECT COUNT(*) FROM lt WHERE s LIKE '%needle42%';")?;
        assert!(matches!(r1.rows[0].vals[0], OwnedVal::Int(2)));
        let r2 = db.query("SELECT COUNT(*) FROM lt WHERE s NOT LIKE '%needle42%';")?;
        assert!(matches!(r2.rows[0].vals[0], OwnedVal::Int(4)));
        // mu_certify_lockstep_fast across text length buckets (4..7, 8..16, >16) & multi-page splits (nb_take_run).
        let _ = db.exec("CREATE TABLE ut6(id INTEGER PRIMARY KEY, k TEXT UNIQUE, pad TEXT);")?;
        let _ = db.exec("CREATE TABLE ut10(id INTEGER PRIMARY KEY, k TEXT UNIQUE, pad TEXT);")?;
        let _ = db.exec("CREATE TABLE ut20(id INTEGER PRIMARY KEY, k TEXT UNIQUE, pad TEXT);")?;
        let _ = db.exec("CREATE TABLE wrw(k TEXT PRIMARY KEY, v INT, pad TEXT) WITHOUT ROWID;")?;
        let _ = db.exec("BEGIN;")?;
        for i in 1..220i64 {
            let d = if i < 10 {
                Str::from(format!("00{i}"))
            } else if i < 100 {
                Str::from(format!("0{i}"))
            } else {
                Str::from(format!("{i}"))
            };
            let _ = db.exec(&Str::from(format!(
                "INSERT INTO ut6 VALUES({i},'k6_{d}','xxxxxxxxxxxxxxxxxxxx');"
            )))?;
            let _ = db.exec(&Str::from(format!(
                "INSERT INTO ut10 VALUES({i},'k10_000{d}','xxxxxxxxxxxxxxxxxxxx');"
            )))?;
            let _ = db.exec(&Str::from(format!(
                "INSERT INTO ut20 VALUES({i},'k20_0000000000000{d}','xxxxxxxxxxxxxxxxxxxx');"
            )))?;
            let v = i * 3;
            let _ = db.exec(&Str::from(format!(
                "INSERT INTO wrw VALUES('k10_000{d}',{v},'yyyyyyyyyyyyyyyyyyyyyyyyyyyyyy');"
            )))?;
        }
        let _ = db.exec("COMMIT;")?;
        assert!(fd_w9_cert_fast(db, "ut6", 0)?);
        assert!(fd_w9_cert_fast(db, "ut10", 0)?);
        assert!(fd_w9_cert_fast(db, "ut20", 0)?);
        let rw = db.query("SELECT COUNT(*), SUM(v) FROM wrw;")?;
        assert!(
            matches!(rw.rows[0].vals[0], OwnedVal::Int(219))
                && matches!(rw.rows[0].vals[1], OwnedVal::Int(72270))
        );
        Ok(())
    }
}

#[test]
fn fast_update_checked_removes_compact_integral_real_secondary_index_entries_without_poisoning()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fd_creal", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, r REAL, v INT); CREATE UNIQUE INDEX ux ON t(r, v); INSERT INTO t VALUES(1, 1.0, 10),(2, 2.0, 20);")?;
        // Rewrite row 1's index record [1.0, 10, 1] to compact int [1 (serial 9), 10 (serial 1), 1 (serial 9)].
        fresh_catalog(&mut db.session)?;
        begin(&mut db.session.pager, Transaction::Auto)?;
        {
            let Some(cat) = &db.session.catalog else {
                return Err(Error::Corrupt.into());
            };
            let ix = &cat.trees[cat.tables[0].secondaries[0].raw as usize];
            let mut old_buf = Bytes::new();
            put_record(
                &[OwnedVal::Real(1.0), OwnedVal::Int(10), OwnedVal::Int(1)],
                0,
                &[],
                &mut old_buf,
            )?;
            let terms = ix.order.len() as u64 as u32;
            change_cell(
                &mut db.session.pager,
                ix,
                Change::Remove(Key::Record(&old_buf, terms)),
                &mut db.session.tree,
            )?;
            let raw = mt_hex("040901090a");
            change_cell(
                &mut db.session.pager,
                ix,
                Change::Add(Key::Record(&raw, terms), &raw),
                &mut db.session.tree,
            )?;
        }
        commit_session(&mut db.session)?;
        assert_eq!(fd_kind(db, "UPDATE t SET v = ?1 WHERE id = ?2")?, 7);
        let _ = db.exec("BEGIN IMMEDIATE;")?;
        fresh_catalog(&mut db.session)?;
        {
            let Some(cat) = &db.session.catalog else {
                return Err(Error::Corrupt.into());
            };
            let ix = &cat.trees[cat.tables[0].secondaries[0].raw as usize];
            mu_certify_index(
                &mut db.session.pager,
                cat,
                TableId { raw: 0 },
                ix,
                &mut db.session.facts,
                &mut db.session.tree,
            )?;
        }
        let mut st = db.prepare("UPDATE t SET v = ?1 WHERE id = ?2")?;
        let ran: Result<(), Error> = 'try_78: {
            match st.bind(1, &OwnedVal::Int(11)) {
                Ok(v) => v,
                Err(e) => break 'try_78 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_78 Err(e),
            };
            assert!(
                (match fd_try(&mut st, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_78 Err(e),
                })
            );
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = ran {
            return Err(e.into());
        }
        assert!(!matches!(db.session.pager.phase, Phase::Poisoned));
        let _ = db.exec("COMMIT;")?;
        assert!(fd_ok(db)?);
        let res = db.query("SELECT id, r, v FROM t WHERE id = 1;")?;
        assert!(res.rows.len() == 1 && matches!(res.rows[0].vals[2], OwnedVal::Int(11)));
        // Corrupt non-minimal int64 entry still fails Corrupt in remove_certified.
        fresh_catalog(&mut db.session)?;
        begin(&mut db.session.pager, Transaction::Auto)?;
        {
            let Some(cat) = &db.session.catalog else {
                return Err(Error::Corrupt.into());
            };
            let ix = &cat.trees[cat.tables[0].secondaries[0].raw as usize];
            let mut old_buf = Bytes::new();
            put_record(
                &[OwnedVal::Real(2.0), OwnedVal::Int(20), OwnedVal::Int(2)],
                0,
                &[],
                &mut old_buf,
            )?;
            let terms = ix.order.len() as u64 as u32;
            change_cell(
                &mut db.session.pager,
                ix,
                Change::Remove(Key::Record(&old_buf, terms)),
                &mut db.session.tree,
            )?;
            let bad = mt_hex("0406010100000000000000021402");
            change_cell(
                &mut db.session.pager,
                ix,
                Change::Add(Key::Record(&bad, terms), &bad),
                &mut db.session.tree,
            )?;
        }
        commit_session(&mut db.session)?;
        assert!(matches!(
            db.exec("UPDATE t SET v = 21 WHERE id = 2;"),
            Err(Error::Corrupt)
        ));
        Ok(())
    }
}

pub fn w15_wal_cksum_ref(data: &[u8], s1_in: u32, s2_in: u32, big_endian: bool) -> (u32, u32) {
    let mut s1 = s1_in;
    let mut s2 = s2_in;
    let n8 = (data.len() as u64).wrapping_sub((data.len() as u64 & 7));
    let mut i = 0u64;
    while i < n8 {
        let w0 = if big_endian {
            load_u32_be(data, i)
        } else {
            load_u32_le(data, i)
        };
        let w1 = if big_endian {
            load_u32_be(data, i.wrapping_add(4))
        } else {
            load_u32_le(data, i.wrapping_add(4))
        };
        s1 = s1.wrapping_add(w0).wrapping_add(s2);
        s2 = s2.wrapping_add(w1).wrapping_add(s1);
        i = i.wrapping_add(8);
    }
    (s1, s2)
}

#[test]
fn wal_cksum_u32x8_matches_scalar_chain_across_boundaries() -> TestResult {
    let mut buf = Vec::with_capacity(4120);
    let mut i = 0u64;
    while i < 4120 {
        buf.push(((i.wrapping_mul(131) ^ (i >> 3u64)).wrapping_add(17) & 0xff) as u8);
        i += 1;
    }
    let v = &buf;
    let lens = [
        0u64, 1u64, 7u64, 8u64, 504u64, 511u64, 512u64, 519u64, 520u64, 1024u64, 4096u64, 4120u64,
    ];
    let mut k = 0u64;
    while k < 12 {
        let n = lens[k as usize];
        let s = &v[..n as usize];
        let got_le = wal_cksum(s, 0x1234_5678, 0x9abc_def0, false);
        let ref_le = w15_wal_cksum_ref(s, 0x1234_5678, 0x9abc_def0, false);
        assert!(got_le.0 == ref_le.0 && got_le.1 == ref_le.1);
        let got_be = wal_cksum(s, 0xfedc_ba98, 0x7654_3210, true);
        let ref_be = w15_wal_cksum_ref(s, 0xfedc_ba98, 0x7654_3210, true);
        assert!(got_be.0 == ref_be.0 && got_be.1 == ref_be.1);
        k += 1;
    }
    assert_eq!(k, 12);
    Ok(())
}

#[test]
fn like_contains_ci_nul_overlapping_u8x32_and_u8x16_tails() -> TestResult {
    let needle = *b"needle42";
    let limits = [
        16u64, 17u64, 25u64, 31u64, 32u64, 33u64, 41u64, 63u64, 64u64, 65u64,
    ];
    let mut li = 0u64;
    while li < 10 {
        let lim = limits[li as usize];
        let total = lim + 7;
        let mut raw = vec![b'x'; total as usize];
        assert!(!like_contains_ci_nul(&raw, &needle, b'n', 0x20, b'2', 0));
        let last_pos = lim - 1;
        {
            let s = &mut raw;
            copy_bytes_exact(
                &mut s[last_pos as usize..(last_pos + 8) as usize],
                b"NeEdLe42",
            );
        }
        assert!(like_contains_ci_nul(&raw, &needle, b'n', 0x20, b'2', 0));
        // NUL before match blocks it (both early chunk and tail overlap)
        raw[(last_pos - 1) as usize] = 0;
        assert!(!like_contains_ci_nul(&raw, &needle, b'n', 0x20, b'2', 0));
        raw[(last_pos - 1) as usize] = b'x';
        raw[0] = 0;
        assert!(!like_contains_ci_nul(&raw, &needle, b'n', 0x20, b'2', 0));
        raw[0] = b'x';
        // Match before NUL still matches
        {
            let s = &mut raw;
            copy_bytes_exact(&mut s[2..10], b"NEEDLE42");
        }
        raw[10] = 0;
        assert!(like_contains_ci_nul(&raw, &needle, b'n', 0x20, b'2', 0));
        li += 1;
    }
    assert_eq!(li, 10);
    Ok(())
}

#[test]
fn verify_seek_leaf_fast_dense_3_byte_rowids_carry_gap_and_corrupt() -> TestResult {
    let mut page = vec![0; 4096];
    page[0] = PAGE_LEAF_TABLE;
    let count = 24u64;
    let mut top = 4096u64;
    let base_id = 16506u64;
    let mut i = 0u64;
    while i < count {
        let plen = 4 + ((i * 7) & 31);
        let id = base_id + i;
        let clen = 4 + plen;
        top -= clen;
        let pv = &mut page;
        store_u16_be(pv, 8 + (i << 1u64), top as u16);
        pv[top as usize] = plen as u8;
        pv[(top + 1) as usize] = (0x80 | ((id >> 14u64) & 0x7f)) as u8;
        pv[(top + 2) as usize] = (0x80 | ((id >> 7u64) & 0x7f)) as u8;
        pv[(top + 3) as usize] = (id & 0x7f) as u8;
        i += 1;
    }
    let pv = &mut page;
    store_u16_be(pv, 3, count as u16);
    store_u16_be(pv, 5, top as u16);
    let g = geometry(4096, 0)?;
    let ok = verify_seek_table_fast(&page, PageId { raw: 2 }, g);
    assert!(
        matches!(ok, Some(sl) if sl.low == base_id as i64 && sl.high == (base_id + count - 1) as i64)
    );
    // Corrupt duplicate rowid at cell 10 (inside dense run) -> rejected
    let mut bad_dup = page.clone();
    let o9 = load_u16_be(&bad_dup, 8 + 18) as u64;
    let o10 = load_u16_be(&bad_dup, 8 + 20) as u64;
    bad_dup[(o10 + 1) as usize] = bad_dup[(o9 + 1) as usize];
    bad_dup[(o10 + 2) as usize] = bad_dup[(o9 + 2) as usize];
    bad_dup[(o10 + 3) as usize] = bad_dup[(o9 + 3) as usize];
    assert!(matches!(
        verify_seek_table_fast(&bad_dup, PageId { raw: 2 }, g),
        None
    ));
    // Corrupt payload length byte at cell 12 -> rejected
    let mut bad_len = page.clone();
    let o12 = load_u16_be(&bad_len, 8 + 24) as u64;
    bad_len[o12 as usize] = bad_len[o12 as usize] + 1;
    assert!(matches!(
        verify_seek_table_fast(&bad_len, PageId { raw: 2 }, g),
        None
    ));
    Ok(())
}

#[test]
fn upsert_record_budget_resourcelimit_on_conflict_and_private_known_slot_barrier() -> TestResult {
    // Unit check on conservative budget helper around 64 MiB boundary (2 cols: NullAlias + Blob, hdr = 6 B).
    let mut codes = [0u64; 32];
    let slots: &[Field] = &[Field::NullAlias, Field::Column(ColumnId { raw: 1 })];
    codes[0] = 9;
    codes[1] = 12 + 2 * (MAX_BUFFERED_RECORD - 6);
    assert!(fd_slots_within_budget(slots, 2, codes, 6));
    codes[1] = 12 + 2 * (MAX_BUFFERED_RECORD - 5);
    assert!(!fd_slots_within_budget(slots, 2, codes, 6));
    codes[1] = 12 + 2 * MAX_BUFFERED_RECORD;
    assert!(!fd_slots_within_budget(slots, 2, codes, 6));
    codes[1] = 0x0f_ffff;
    assert!(fd_slots_within_budget(slots, 2, codes, 6));
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/w15-r2-uba", "/")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/w15-r2-ubb", "/")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        b.session.pager.fast_paths = false;
        let ddl = "CREATE TABLE ti(id INTEGER PRIMARY KEY, v BLOB); INSERT INTO ti VALUES(1, X'01'); CREATE TABLE tu(id INTEGER PRIMARY KEY, k INT UNIQUE, v BLOB); INSERT INTO tu(k, v) VALUES(10, X'01'); BEGIN IMMEDIATE;";
        let _ = a.exec(ddl)?;
        let _ = b.exec(ddl)?;
        let mut big: Vec<OwnedVal> = vec![
            OwnedVal::Int(1),
            OwnedVal::Blob(vec![0; MAX_BUFFERED_RECORD as usize]),
        ];
        let ipk_dn = "INSERT INTO ti VALUES(?1, ?2) ON CONFLICT(id) DO NOTHING";
        let ipk_du = "INSERT INTO ti VALUES(?1, ?2) ON CONFLICT(id) DO UPDATE SET v = 2";
        assert!(fd_kind(a, ipk_dn)? == 6 && fd_kind(a, ipk_du)? == 6);
        assert!(!fd_try_one(a, ipk_dn, &big)?);
        fd_expect_reslimit(a, b, ipk_dn, &big)?;
        assert!(!fd_try_one(a, ipk_du, &big)?);
        fd_expect_reslimit(a, b, ipk_du, &big)?;
        big[0] = OwnedVal::Int(10);
        let unq_dn = "INSERT INTO tu(k, v) VALUES(?1, ?2) ON CONFLICT(k) DO NOTHING";
        let unq_du = "INSERT INTO tu(k, v) VALUES(?1, ?2) ON CONFLICT(k) DO UPDATE SET v = 2";
        assert!(fd_kind(a, unq_dn)? == 6 && fd_kind(a, unq_du)? == 6);
        assert!(!fd_try_one(a, unq_dn, &big)?);
        fd_expect_reslimit(a, b, unq_dn, &big)?;
        assert!(!fd_try_one(a, unq_du, &big)?);
        fd_expect_reslimit(a, b, unq_du, &big)?;
        // Existing rows remained intact (DO UPDATE did not execute).
        assert!(
            matches!(&a.query("SELECT v FROM ti WHERE id=1")?.rows[0].vals[0], OwnedVal::Blob(bi) if bi.len() == 1 && bi[0] == 1)
        );
        assert!(
            matches!(&a.query("SELECT v FROM tu WHERE k=10")?.rows[0].vals[0], OwnedVal::Blob(bu) if bu.len() == 1 && bu[0] == 1)
        );
        // Non-vacuous write-barrier check on a live private frame + OOB commit_private_slot.
        let _ = a.exec("INSERT INTO ti VALUES(2, X'02')")?;
        let mut found: Option<(u64, Ticket)> = None;
        for i in 0..a.session.pager.pool.frames.len() as u64 {
            if let Some(fr) = a.session.pager.pool.frames[i as usize]
                && matches!(fr.tag.version, VersionKey::Private(_))
            {
                let tk = Ticket {
                    slot: FrameId { raw: i as u32 },
                    tag: fr.tag,
                    incarnation: fr.incarnation,
                    content: fr.content,
                };
                if private_known_slot(&a.session.pager, fr.tag.page, tk) == i as i64 {
                    found = Some((i, tk));
                    break;
                }
            }
        }
        let Some((sidx, live_tk)) = found else {
            assert!(false);
            return Ok(());
        };
        let oob = a.session.pager.pool.frames.len() as u64 + 1;
        assert!(matches!(
            commit_private_slot(&mut a.session.pager, oob, live_tk, Epoch { raw: 1 }),
            Err(Error::Corrupt)
        ));
        let saved_proof = a.session.pager.proof;
        a.session.pager.proof = Proof::Needed;
        assert_eq!(
            private_known_slot(&a.session.pager, live_tk.tag.page, live_tk),
            -1
        );
        let bad_lease = Epoch {
            raw: a.session.pager.lease.id.raw + 1,
        };
        a.session.pager.proof = Proof::Closed(bad_lease, a.session.pager.snap.id);
        assert_eq!(
            private_known_slot(&a.session.pager, live_tk.tag.page, live_tk),
            -1
        );
        let bad_snap = Epoch {
            raw: a.session.pager.snap.id.raw + 1,
        };
        a.session.pager.proof = Proof::Closed(a.session.pager.lease.id, bad_snap);
        assert_eq!(
            private_known_slot(&a.session.pager, live_tk.tag.page, live_tk),
            -1
        );
        a.session.pager.proof = saved_proof;
        let saved_geom = a.session.pager.pool.geometry;
        a.session.pager.pool.geometry = Geometry { size: 0, usable: 0 };
        assert_eq!(
            private_known_slot(&a.session.pager, live_tk.tag.page, live_tk),
            -1
        );
        a.session.pager.pool.geometry = saved_geom;
        assert_eq!(
            private_known_slot(&a.session.pager, live_tk.tag.page, live_tk),
            sidx as i64
        );
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
        Ok(())
    }
}

pub fn fd_step_i64_res(
    db: &mut Database,
    sql: &str,
    id: i64,
) -> Result<Result<StepResult, Error>, Error> {
    let mut st = db.prepare(sql)?;
    let r: Result<StepResult, Error> = 'try_79: {
        match st.bind(1, &OwnedVal::Int(id)) {
            Ok(v) => v,
            Err(e) => break 'try_79 Err(e),
        };
        Ok(match fd_step(&mut st, db) {
            Ok(v) => v,
            Err(e) => break 'try_79 Err(e),
        })
    };
    checked_finish(st, db)?;
    Ok(r)
}

#[test]
fn fast_update_plans_and_executes_text_blob_literals_with_parity() -> TestResult {
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/lit_a", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/lit_b", "")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        b.session.pager.fast_paths = false;
        let ddl = "CREATE TABLE wf(id INTEGER PRIMARY KEY, state TEXT NOT NULL, tag INT, raw BLOB); CREATE TABLE st(id INTEGER PRIMARY KEY, n INT) STRICT; CREATE TABLE ix(id INTEGER PRIMARY KEY, k TEXT UNIQUE); CREATE TABLE ck(id INTEGER PRIMARY KEY, val INT CHECK(val >= 0), state TEXT NOT NULL, raw BLOB); CREATE TABLE lg(id INTEGER PRIMARY KEY, v TEXT); CREATE TRIGGER tru AFTER UPDATE ON ck BEGIN INSERT INTO lg(v) VALUES(NEW.state); END;";
        let _ = a.exec(ddl)?;
        let _ = b.exec(ddl)?;
        for i in 1..6i64 {
            let _ = a.exec(&Str::from(format!(
                "INSERT INTO wf VALUES({i}, 'started', 1, X'aa')"
            )))?;
            let _ = b.exec(&Str::from(format!(
                "INSERT INTO wf VALUES({i}, 'started', 1, X'aa')"
            )))?;
            let _ = a.exec(&Str::from(format!("INSERT INTO st VALUES({i}, {i})")))?;
            let _ = b.exec(&Str::from(format!("INSERT INTO st VALUES({i}, {i})")))?;
            let _ = a.exec(&Str::from(format!("INSERT INTO ix VALUES({i}, 'k{i}')")))?;
            let _ = b.exec(&Str::from(format!("INSERT INTO ix VALUES({i}, 'k{i}')")))?;
            let _ = a.exec(&Str::from(format!(
                "INSERT INTO ck VALUES({i}, 1, 'started', X'aa')"
            )))?;
            let _ = b.exec(&Str::from(format!(
                "INSERT INTO ck VALUES({i}, 1, 'started', X'aa')"
            )))?;
        }
        // CHECK + AFTER UPDATE trigger plans as UpdateChecked (7) with literal text/blob.
        let _ = a.exec("BEGIN")?;
        let _ = b.exec("BEGIN")?;
        let u_chk = "UPDATE ck SET state = 'cancelled', raw = X'deadbeef' WHERE id = ?1";
        assert_eq!(fd_kind(a, u_chk)?, 7);
        assert!(fd_try_one(a, u_chk, &[OwnedVal::Int(1)])?);
        let _ = b.exec("UPDATE ck SET state = 'cancelled', raw = X'deadbeef' WHERE id = 1")?;
        assert!(fd_is(
            &fd_text(a, "SELECT state FROM ck WHERE id = 1")?,
            b"cancelled"
        ));
        assert_eq!(
            connection_int(a, "SELECT count(*) FROM lg WHERE v = 'cancelled'")?,
            1
        );
        assert!(fd_same(
            a,
            b,
            "SELECT state || ':' || hex(raw) FROM ck WHERE id = 1"
        )?);
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
        let _ = a.exec("BEGIN")?;
        let _ = b.exec("BEGIN")?;
        let q_done = "UPDATE wf SET state = 'done' WHERE id = ?1";
        let q_same = "UPDATE wf SET state = 'pending' WHERE id = ?1";
        let q_empty = "UPDATE wf SET state = '' WHERE id = ?1";
        let q_long = "UPDATE wf SET state = 'abcdefghijklmnopqrstuvwxyz0123456789_long_literal' WHERE id = ?1";
        let q_blob = "UPDATE wf SET raw = X'0102' WHERE id = ?1";
        let q_bempty = "UPDATE wf SET raw = X'' WHERE id = ?1";
        let q_bnul = "UPDATE wf SET raw = X'00ff00' WHERE id = ?1";
        let q_sw_b2t = "UPDATE wf SET raw = 'abcd' WHERE id = ?1";
        let q_sw_t2b = "UPDATE wf SET state = X'41424344' WHERE id = ?1";
        let q_num = "UPDATE wf SET tag = '42' WHERE id = ?1";
        let q_txt = "UPDATE wf SET tag = 'nope' WHERE id = ?1";
        let q_scan = "UPDATE wf SET state = 'bulk' WHERE id >= 4";
        assert_eq!(fd_kind(a, q_done)?, 2);
        assert_eq!(fd_kind(a, q_same)?, 2);
        assert_eq!(fd_kind(a, q_empty)?, 2);
        assert_eq!(fd_kind(a, q_long)?, 2);
        assert_eq!(fd_kind(a, q_blob)?, 2);
        assert_eq!(fd_kind(a, q_bempty)?, 2);
        assert_eq!(fd_kind(a, q_bnul)?, 2);
        assert_eq!(fd_kind(a, q_sw_b2t)?, 2);
        assert_eq!(fd_kind(a, q_sw_t2b)?, 2);
        assert_eq!(fd_kind(a, q_num)?, 2);
        assert_eq!(fd_kind(a, q_txt)?, 2);
        assert_eq!(fd_kind(a, q_scan)?, 4);
        // Text literal on rowid key must not plan as FastUpdate (2).
        assert!(fd_kind(a, "UPDATE wf SET state = 'x' WHERE id = '1'")? != 2);
        assert!(fd_try_one(a, q_done, &[OwnedVal::Int(2)])?);
        assert!(fd_try_one(a, q_same, &[OwnedVal::Int(3)])?);
        assert!(fd_try_one(a, q_empty, &[OwnedVal::Int(3)])?);
        assert!(fd_try_one(a, q_long, &[OwnedVal::Int(1)])?);
        assert!(fd_try_one(a, q_blob, &[OwnedVal::Int(2)])?);
        assert!(fd_try_one(a, q_bempty, &[OwnedVal::Int(3)])?);
        assert!(fd_try_one(a, q_bnul, &[OwnedVal::Int(1)])?);
        assert!(fd_try_one(
            a,
            "UPDATE wf SET raw = X'01020304' WHERE id = ?1",
            &[OwnedVal::Int(2)]
        )?);
        assert!(fd_try_one(a, q_sw_b2t, &[OwnedVal::Int(2)])?);
        assert!(fd_try_one(a, q_sw_t2b, &[OwnedVal::Int(2)])?);
        assert!(fd_try_one(a, q_num, &[OwnedVal::Int(2)])?);
        assert!(fd_try_one(a, q_txt, &[OwnedVal::Int(3)])?);
        let _ = b.exec("UPDATE wf SET state = 'done' WHERE id = 2; UPDATE wf SET state = 'pending' WHERE id = 3; UPDATE wf SET state = '' WHERE id = 3; UPDATE wf SET state = 'abcdefghijklmnopqrstuvwxyz0123456789_long_literal' WHERE id = 1; UPDATE wf SET raw = X'0102' WHERE id = 2; UPDATE wf SET raw = X'' WHERE id = 3; UPDATE wf SET raw = X'00ff00' WHERE id = 1; UPDATE wf SET raw = X'01020304' WHERE id = 2; UPDATE wf SET raw = 'abcd' WHERE id = 2; UPDATE wf SET state = X'41424344' WHERE id = 2; UPDATE wf SET tag = '42' WHERE id = 2; UPDATE wf SET tag = 'nope' WHERE id = 3")?;
        assert!(fd_s_try(a, q_scan, &[])?);
        let _ = b.exec(q_scan)?;
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(id || ':' || typeof(state) || ':' || hex(state) || ':' || typeof(tag) || ':' || tag || ':' || typeof(raw) || ':' || hex(raw), '|') FROM wf"
        )?);
        // STRICT table rejects mismatched text literal to ordinary DML with matching error and untouched row.
        let q_st_ok = "UPDATE st SET n = '77' WHERE id = ?1";
        let q_st_bad = "UPDATE st SET n = 'nope' WHERE id = ?1";
        assert!(fd_kind(a, q_st_ok)? == 2 && fd_kind(a, q_st_bad)? == 2);
        assert!(fd_try_one(a, q_st_ok, &[OwnedVal::Int(1)])?);
        let _ = b.exec("UPDATE st SET n = '77' WHERE id = 1")?;
        assert!(!fd_try_one(a, q_st_bad, &[OwnedVal::Int(1)])?);
        // Unique index literal update (UpdateChecked) before fallback error checks clear facts.
        let q_ix = "UPDATE ix SET k = 'uniq' WHERE id = ?1";
        assert_eq!(fd_kind(a, q_ix)?, 7);
        assert!(fd_try_one(a, q_ix, &[OwnedVal::Int(1)])?);
        let _ = b.exec("UPDATE ix SET k = 'uniq' WHERE id = 1")?;
        assert!(!fd_try_one(a, q_ix, &[OwnedVal::Int(2)])?);
        // Actual statement-execution fallback parity: run UNIQUE first while index coverage is exact.
        fd_pair_one(a, b, q_ix, &[OwnedVal::Int(2)])?;
        assert!(matches!(
            fd_step_i64_res(a, q_ix, 2)?,
            Err(Error::Constraint)
        ));
        assert!(matches!(
            fd_step_i64_res(b, q_ix, 2)?,
            Err(Error::Constraint)
        ));
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(id || ':' || k, '|') FROM ix"
        )?);
        fd_pair_one(a, b, q_st_bad, &[OwnedVal::Int(2)])?;
        assert!(matches!(
            fd_step_i64_res(a, q_st_bad, 2)?,
            Err(Error::Constraint)
        ));
        assert!(matches!(
            fd_step_i64_res(b, q_st_bad, 2)?,
            Err(Error::Constraint)
        ));
        assert!(fd_same(
            a,
            b,
            "SELECT group_concat(id || ':' || n, '|') FROM st"
        )?);
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
        // Foreign-key column text literal declines fast path and preserves FK enforcement parity.
        let fk_ddl = "PRAGMA foreign_keys = ON; CREATE TABLE fkp(k TEXT PRIMARY KEY); INSERT INTO fkp VALUES('ok'), ('alt'); CREATE TABLE fkc(id INTEGER PRIMARY KEY, k TEXT REFERENCES fkp(k)); INSERT INTO fkc VALUES(1, 'ok');";
        let _ = a.exec(fk_ddl)?;
        let _ = b.exec(fk_ddl)?;
        let _ = a.exec("BEGIN")?;
        let _ = b.exec("BEGIN")?;
        assert!(!fd_try_one(
            a,
            "UPDATE fkc SET k = 'alt' WHERE id = ?1",
            &[OwnedVal::Int(1)]
        )?);
        fd_pair_one(
            a,
            b,
            "UPDATE fkc SET k = 'alt' WHERE id = ?1",
            &[OwnedVal::Int(1)],
        )?;
        assert!(matches!(
            fd_step_i64_res(a, "UPDATE fkc SET k = 'missing' WHERE id = ?1", 1)?,
            Err(Error::Constraint)
        ));
        assert!(matches!(
            fd_step_i64_res(b, "UPDATE fkc SET k = 'missing' WHERE id = ?1", 1)?,
            Err(Error::Constraint)
        ));
        fd_pair_one(
            a,
            b,
            "UPDATE fkc SET k = 'missing' WHERE id = ?1",
            &[OwnedVal::Int(1)],
        )?;
        assert!(fd_same(a, b, "SELECT id || ':' || k FROM fkc")?);
        let _ = a.exec("COMMIT")?;
        let _ = b.exec("COMMIT")?;
        assert!(fd_ok(a)?);
        Ok(())
    }
}

#[test]
fn open_memory_autocommit_inserts_and_literal_updates_keep_pool_bounded_and_preserve_rollback_vacuum()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_memory(&[], Access::Exclusive)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE wf(id INTEGER PRIMARY KEY, state TEXT NOT NULL)")?;
        let mut ins = db.prepare("INSERT INTO wf(id, state) VALUES (?1, 'started')")?;
        let r1: Result<(), Error> = 'try_80: {
            for i in 1..2501i64 {
                match ins.bind(1, &OwnedVal::Int(i)) {
                    Ok(v) => v,
                    Err(e) => break 'try_80 Err(e),
                };
                assert!(
                    (match fd_step(&mut ins, db) {
                        Ok(v) => v,
                        Err(e) => break 'try_80 Err(e),
                    }) == StepResult::Done
                );
            }
            Ok(())
        };
        checked_finish(ins, db)?;
        if let Err(e) = r1 {
            return Err(e.into());
        }
        let mut upd = db.prepare("UPDATE wf SET state = 'cancelled' WHERE id = ?1")?;
        let r2: Result<(), Error> = 'try_81: {
            for i in 1..2501i64 {
                match upd.bind(1, &OwnedVal::Int(i)) {
                    Ok(v) => v,
                    Err(e) => break 'try_81 Err(e),
                };
                assert!(
                    (match fd_step(&mut upd, db) {
                        Ok(v) => v,
                        Err(e) => break 'try_81 Err(e),
                    }) == StepResult::Done
                );
            }
            Ok(())
        };
        checked_finish(upd, db)?;
        if let Err(e) = r2 {
            return Err(e.into());
        }
        let frames_after = db.session.pager.pool.frames.len() as u64;
        assert!(frames_after <= 128);
        let used = frames_after - db.session.pager.pool.free;
        assert!(used <= 64);
        assert_eq!(
            connection_int(db, "SELECT count(*) FROM wf WHERE state = 'cancelled'")?,
            2500
        );
        let _ = db.exec("BEGIN; UPDATE wf SET state = 'done' WHERE id <= 10; ROLLBACK")?;
        assert_eq!(
            connection_int(db, "SELECT count(*) FROM wf WHERE state = 'cancelled'")?,
            2500
        );
        let _ = db.exec("DELETE FROM wf WHERE id > 100; VACUUM")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM wf")?, 100);
        assert!(fd_ok(db)?);
        Ok(())
    }
}

#[test]
fn open_memory_keep_main_commit_retires_read_ahead_window_and_handles_savepoint_growth_and_sibling_reader()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_memory(&[], Access::Exclusive)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, v TEXT NOT NULL)")?;
        let a40 = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
        let b40 = "BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB";
        let old_v = Str::from(format!(
            "{a40}{a40}{a40}{a40}{a40}{a40}{a40}{a40}{a40}{a40}"
        ));
        let new_v = Str::from(format!(
            "{b40}{b40}{b40}{b40}{b40}{b40}{b40}{b40}{b40}{b40}"
        ));
        let _ = db.exec("BEGIN")?;
        let mut ins = db.prepare(&Str::from(format!(
            "INSERT INTO t(id, v) VALUES (?1, '{old_v}')"
        )))?;
        let ri: Result<(), Error> = 'try_82: {
            for i in 1..121i64 {
                match ins.bind(1, &OwnedVal::Int(i)) {
                    Ok(v) => v,
                    Err(e) => break 'try_82 Err(e),
                };
                assert!(
                    (match fd_step(&mut ins, db) {
                        Ok(v) => v,
                        Err(e) => break 'try_82 Err(e),
                    }) == StepResult::Done
                );
            }
            Ok(())
        };
        checked_finish(ins, db)?;
        if let Err(e) = ri {
            return Err(e.into());
        }
        let _ = db.exec("COMMIT")?;
        let pages = extent_pages(db.session.pager.snap.head);
        assert!(pages >= 10);
        let ep0 = db.session.pager.snap.main_epoch;
        // Drop all committed frames so a sequential scan populates p.io.proof_run.
        for pgno in 1..(pages + 1) {
            let _ = fdt_evict_main(&mut db.session.pager, pgno as u32)?;
        }
        db.session.pager.io.proof_run = None;
        let _ = db.exec("BEGIN IMMEDIATE")?;
        let _ = db.exec(&Str::from(format!(
            "UPDATE t SET v = '{old_v}' WHERE id = 1"
        )))?;
        // Preload page 1 and page 2 so seal's header write hits the pool instead of clearing proof_run via fill_single.
        let _ = fetch(
            &mut db.session.pager,
            PageId { raw: 1 },
            VisibilityAt::Committed,
            ReadHint::Seek,
        )?;
        let _ = fetch(
            &mut db.session.pager,
            PageId { raw: 2 },
            VisibilityAt::Committed,
            ReadHint::Seek,
        )?;
        let mut scan_buf = Bytes::new();
        let mut hit_win = false;
        for pgno in 3..(pages + 1) {
            let _ = page_into(&mut db.session.pager, pgno as u32, &mut scan_buf)?;
            if matches!(db.session.pager.io.proof_run, Some(_)) {
                hit_win = true;
            }
        }
        assert!(hit_win && matches!(db.session.pager.io.proof_run, Some(_)));
        // Update rows while p.io.proof_run stays live and confirm both page 1 and proof_run stay armed right before COMMIT.
        let mut upd = db.prepare(&Str::from(format!(
            "UPDATE t SET v = '{new_v}' WHERE id = ?1"
        )))?;
        let ru: Result<(), Error> = 'try_83: {
            for i in 20..121i64 {
                match upd.bind(1, &OwnedVal::Int(i)) {
                    Ok(v) => v,
                    Err(e) => break 'try_83 Err(e),
                };
                assert!(
                    (match fd_step(&mut upd, db) {
                        Ok(v) => v,
                        Err(e) => break 'try_83 Err(e),
                    }) == StepResult::Done
                );
            }
            Ok(())
        };
        checked_finish(upd, db)?;
        if let Err(e) = ru {
            return Err(e.into());
        }
        assert!(matches!(
            resident(
                &db.session.pager.pool,
                Tag {
                    page: PageId { raw: 1 },
                    version: VersionKey::Main(ep0)
                }
            ),
            Some(_)
        ));
        let Some(armed_run) = db.session.pager.io.proof_run else {
            return Err(Error::Corrupt.into());
        };
        let target_pg = armed_run.first.page.raw + armed_run.count - 1;
        assert!(target_pg >= 3 && (target_pg as u64) <= pages);
        assert!(matches!(
            window_span(
                &db.session.pager,
                armed_run,
                Tag {
                    page: PageId { raw: target_pg },
                    version: VersionKey::Main(ep0)
                }
            ),
            Some(_)
        ));
        let _ = db.exec("COMMIT")?;
        // keep_main kept main_epoch stable AND retired the stale read-ahead window.
        assert!(db.session.pager.snap.main_epoch == ep0);
        assert!(matches!(db.session.pager.io.proof_run, None));
        // Evict every cached frame and verify both raw page_into bytes and SQL see committed new bytes.
        for pgno in 1..(pages + 1) {
            let _ = fdt_evict_main(&mut db.session.pager, pgno as u32)?;
        }
        resize_pool(&mut db.session.pager, 4)?;
        resize_pool(&mut db.session.pager, 64)?;
        let got_len = page_into(&mut db.session.pager, target_pg, &mut scan_buf)?;
        assert!(got_len == scan_buf.len() as u64 && got_len > 0);
        let mut seen_b = 0u64;
        let mut seen_a_run = 0u64;
        let mut max_a_run = 0u64;
        for &byte in (&scan_buf).iter() {
            if byte == 66 {
                seen_b += 1;
                seen_a_run = 0;
            } else if byte == 65 {
                seen_a_run += 1;
                if seen_a_run > max_a_run {
                    max_a_run = seen_a_run;
                }
            } else {
                seen_a_run = 0;
            }
        }
        assert!(seen_b >= 400 && max_a_run < 400);
        assert_eq!(
            connection_int(
                db,
                &Str::from(format!("SELECT count(*) FROM t WHERE v = '{new_v}'"))
            )?,
            101
        );
        assert_eq!(
            connection_int(
                db,
                &Str::from(format!("SELECT count(*) FROM t WHERE v = '{old_v}'"))
            )?,
            19
        );
        // SAVEPOINT / ROLLBACK TO + growing extent keeps main_epoch stable and unchanged pages intact.
        let _ = db.exec(&Str::from(format!("BEGIN; SAVEPOINT s1; UPDATE t SET v = '{old_v}' WHERE id >= 20; ROLLBACK TO s1; RELEASE s1;")))?;
        let mut grow = db.prepare(&Str::from(format!(
            "INSERT INTO t(id, v) VALUES (?1, '{new_v}')"
        )))?;
        let rg: Result<(), Error> = 'try_84: {
            for i in 121..261i64 {
                match grow.bind(1, &OwnedVal::Int(i)) {
                    Ok(v) => v,
                    Err(e) => break 'try_84 Err(e),
                };
                assert!(
                    (match fd_step(&mut grow, db) {
                        Ok(v) => v,
                        Err(e) => break 'try_84 Err(e),
                    }) == StepResult::Done
                );
            }
            Ok(())
        };
        checked_finish(grow, db)?;
        if let Err(e) = rg {
            return Err(e.into());
        }
        let _ = db.exec("COMMIT")?;
        assert!(extent_pages(db.session.pager.snap.head) > pages);
        assert!(db.session.pager.snap.main_epoch == ep0);
        assert!(matches!(db.session.pager.io.proof_run, None));
        assert_eq!(
            connection_int(
                db,
                &Str::from(format!("SELECT count(*) FROM t WHERE v = '{new_v}'"))
            )?,
            241
        );
        assert_eq!(
            connection_int(
                db,
                &Str::from(format!("SELECT count(*) FROM t WHERE v = '{old_v}'"))
            )?,
            19
        );
        // Sibling active reader stepped across a keep_main autocommit finishes cleanly.
        let mut rdr = db.prepare("SELECT id FROM t ORDER BY id")?;
        let rr: Result<i64, Error> = 'try_85: {
            let mut seen = 0i64;
            assert!(
                (match rdr.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_85 Err(e),
                }) == StepResult::Row
            );
            seen += 1;
            let snap_before = db.session.pager.snap.id;
            let succ_before = db.session.pager.observed.successors;
            let _ = match db.exec(&Str::from(format!(
                "UPDATE t SET v = '{new_v}' WHERE id = 1"
            ))) {
                Ok(v) => v,
                Err(e) => break 'try_85 Err(e),
            };
            assert!(db.session.pager.snap.id != snap_before);
            assert_eq!(db.session.pager.observed.successors, succ_before + 1);
            assert!(db.session.pager.snap.main_epoch == ep0);
            loop {
                match match rdr.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_85 Err(e),
                } {
                    StepResult::Row => {
                        seen += 1;
                    }
                    StepResult::Done => break,
                }
            }
            Ok(seen)
        };
        checked_finish(rdr, db)?;
        let total_seen = rr?;
        assert_eq!(total_seen, 260);
        assert_eq!(
            connection_int(
                db,
                &Str::from(format!("SELECT count(*) FROM t WHERE v = '{new_v}'"))
            )?,
            242
        );
        assert!(fd_ok(db)?);
        Ok(())
    }
}

pub fn fdt_dirty_count(p: &Pager) -> u64 {
    let mut n = 0u64;
    for &slot in p.pool.frames.iter() {
        if let Some(f) = slot
            && f.memory_dirty
        {
            n += 1;
        }
    }
    n
}

pub fn fdt_any_proven_changed(p: &Pager) -> bool {
    for &v in p.work.nodes.iter() {
        if let Version::Live(node) = v
            && node.proven_changed
        {
            return true;
        }
    }
    false
}

pub fn fdt_evict_main(p: &mut Pager, pgno: u32) -> Result<bool, Error> {
    let tag = Tag {
        page: PageId { raw: pgno },
        version: VersionKey::Main(p.snap.main_epoch),
    };
    match resident(&p.pool, tag) {
        Some(tk) => {
            evict(p, tk.slot)?;
            Ok(true)
        }
        None => Ok(false),
    }
}

pub fn fdt_pragma_int(db: &mut Database, sql: &str) -> Result<i64, Error> {
    let mut st = db.prepare(sql)?;
    let got: Result<i64, Error> = 'try_86: {
        if !matches!(
            match st.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_86 Err(e),
            },
            StepResult::Row
        ) {
            break 'try_86 Err(Error::Corrupt);
        }
        Ok(
            match integer_cell(match st.column(0) {
                Ok(v) => v,
                Err(e) => break 'try_86 Err(e),
            }) {
                Ok(v) => v,
                Err(e) => break 'try_86 Err(e),
            },
        )
    };
    checked_finish(st, db)?;
    Ok(got?)
}

pub fn fdt_check_header_eq(page1: &[u8], h: Head) -> Result<(), Error> {
    let mut want = vec![0; DB_HEADER_LEN as usize];
    encode_head(h, &mut want)?;
    assert!(&page1[..DB_HEADER_LEN as usize] == &want);
    assert_eq!(be32(page1, 24)?, h.header.change_counter);
    assert_eq!(be32(page1, 28)?, h.header.page_count as u32);
    assert_eq!(be32(page1, 92)?, h.header.change_counter);
    Ok(())
}

#[test]
fn open_memory_preserves_leafcache_and_rt_keys_across_keep_main_commits_and_invalidates_on_rollback_ddl_vacuum()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_memory(&[], Access::Exclusive)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "PRAGMA page_size=512; CREATE TABLE t(id INTEGER PRIMARY KEY, v INT, pad TEXT)",
        )?;
        let _ = db.exec("BEGIN")?;
        let mut ins = db.prepare(
            "INSERT INTO t(id, v, pad) VALUES (?1, ?2, 'padding-payload-0123456789abcdef')",
        )?;
        let ri: Result<(), Error> = 'try_87: {
            for i in 1..201i64 {
                match ins.bind(1, &OwnedVal::Int(i)) {
                    Ok(v) => v,
                    Err(e) => break 'try_87 Err(e),
                };
                match ins.bind(2, &OwnedVal::Int(i * 10)) {
                    Ok(v) => v,
                    Err(e) => break 'try_87 Err(e),
                };
                assert!(
                    (match fd_step(&mut ins, db) {
                        Ok(v) => v,
                        Err(e) => break 'try_87 Err(e),
                    }) == StepResult::Done
                );
            }
            Ok(())
        };
        checked_finish(ins, db)?;
        if let Err(e) = ri {
            return Err(e.into());
        }
        let _ = db.exec("COMMIT")?;
        assert!(extent_pages(db.session.pager.snap.head) >= 10);
        let mut upd = db.prepare("UPDATE t SET v = ?1 WHERE id = ?2")?;
        let ru: Result<(), Error> = 'try_88: {
            // Prime LeafCache + rt_keys on first autocommit UPDATE.
            match upd.bind(1, &OwnedVal::Int(1001)) {
                Ok(v) => v,
                Err(e) => break 'try_88 Err(e),
            };
            match upd.bind(2, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_88 Err(e),
            };
            assert!(
                (match fd_step(&mut upd, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_88 Err(e),
                }) == StepResult::Done
            );
            let gen0 = db.session.tree.lc_gen;
            assert!(
                gen0 != 0 && db.session.tree.rt_gen == gen0 && !db.session.tree.rt_keys.is_empty()
            );
            assert_eq!(db.session.tree.lc_entries.len() as u64, LC_SLOTS);
            let ep0 = db.session.pager.snap.main_epoch;
            // Subsequent autocommit UPDATEs (same leaf and distant leaf) keep lc_gen and rt_keys alive.
            for &k in [2i64, 3, 50, 120, 199].iter() {
                match upd.bind(1, &OwnedVal::Int(k * 100)) {
                    Ok(v) => v,
                    Err(e) => break 'try_88 Err(e),
                };
                match upd.bind(2, &OwnedVal::Int(k)) {
                    Ok(v) => v,
                    Err(e) => break 'try_88 Err(e),
                };
                assert!(
                    (match fd_step(&mut upd, db) {
                        Ok(v) => v,
                        Err(e) => break 'try_88 Err(e),
                    }) == StepResult::Done
                );
                assert_eq!(db.session.tree.lc_gen, gen0);
                assert_eq!(db.session.tree.rt_gen, gen0);
                assert!(!db.session.tree.rt_keys.is_empty());
                assert!(db.session.pager.snap.main_epoch == ep0);
            }
            assert_eq!(
                match connection_int(db, "SELECT v FROM t WHERE id = 1") {
                    Ok(v) => v,
                    Err(e) => break 'try_88 Err(e),
                },
                1001
            );
            assert_eq!(
                match connection_int(db, "SELECT v FROM t WHERE id = 2") {
                    Ok(v) => v,
                    Err(e) => break 'try_88 Err(e),
                },
                200
            );
            assert_eq!(
                match connection_int(db, "SELECT v FROM t WHERE id = 199") {
                    Ok(v) => v,
                    Err(e) => break 'try_88 Err(e),
                },
                19900
            );
            // ROLLBACK invalidates LeafCache on the next UPDATE.
            let _ = match db.exec("BEGIN; UPDATE t SET v = -1 WHERE id = 1; ROLLBACK") {
                Ok(v) => v,
                Err(e) => break 'try_88 Err(e),
            };
            assert_eq!(
                match connection_int(db, "SELECT v FROM t WHERE id = 1") {
                    Ok(v) => v,
                    Err(e) => break 'try_88 Err(e),
                },
                1001
            );
            match upd.bind(1, &OwnedVal::Int(1002)) {
                Ok(v) => v,
                Err(e) => break 'try_88 Err(e),
            };
            match upd.bind(2, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_88 Err(e),
            };
            assert!(
                (match fd_step(&mut upd, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_88 Err(e),
                }) == StepResult::Done
            );
            let gen_rb = db.session.tree.lc_gen;
            assert!(gen_rb != gen0 && db.session.tree.rt_gen == gen_rb);
            // SAVEPOINT + ROLLBACK TO inside a committed tx does not carry a stale generation.
            let _ = match db.exec("BEGIN; UPDATE t SET v = 77 WHERE id = 10; SAVEPOINT s1") {
                Ok(v) => v,
                Err(e) => break 'try_88 Err(e),
            };
            match upd.bind(1, &OwnedVal::Int(-77)) {
                Ok(v) => v,
                Err(e) => break 'try_88 Err(e),
            };
            match upd.bind(2, &OwnedVal::Int(11)) {
                Ok(v) => v,
                Err(e) => break 'try_88 Err(e),
            };
            assert!(
                (match fd_step(&mut upd, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_88 Err(e),
                }) == StepResult::Done
            );
            let gen_sp = db.session.tree.lc_gen;
            let _ = match db.exec("ROLLBACK TO s1; RELEASE s1; COMMIT") {
                Ok(v) => v,
                Err(e) => break 'try_88 Err(e),
            };
            assert_eq!(
                match connection_int(db, "SELECT v FROM t WHERE id = 10") {
                    Ok(v) => v,
                    Err(e) => break 'try_88 Err(e),
                },
                77
            );
            assert_eq!(
                match connection_int(db, "SELECT v FROM t WHERE id = 11") {
                    Ok(v) => v,
                    Err(e) => break 'try_88 Err(e),
                },
                110
            );
            match upd.bind(1, &OwnedVal::Int(1003)) {
                Ok(v) => v,
                Err(e) => break 'try_88 Err(e),
            };
            match upd.bind(2, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_88 Err(e),
            };
            assert!(
                (match fd_step(&mut upd, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_88 Err(e),
                }) == StepResult::Done
            );
            let gen_after_sp = db.session.tree.lc_gen;
            assert!(gen_after_sp != gen_sp && gen_after_sp != gen_rb);
            // DDL invalidates LeafCache on the next UPDATE.
            let _ = match db.exec("CREATE TABLE u(x INT)") {
                Ok(v) => v,
                Err(e) => break 'try_88 Err(e),
            };
            match upd.bind(1, &OwnedVal::Int(1004)) {
                Ok(v) => v,
                Err(e) => break 'try_88 Err(e),
            };
            match upd.bind(2, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_88 Err(e),
            };
            assert!(
                (match fd_step(&mut upd, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_88 Err(e),
                }) == StepResult::Done
            );
            let gen_ddl = db.session.tree.lc_gen;
            assert!(gen_ddl != gen_after_sp);
            // VACUUM invalidates LeafCache on the next UPDATE.
            let _ = match db.exec("VACUUM MAIN") {
                Ok(v) => v,
                Err(e) => break 'try_88 Err(e),
            };
            match upd.bind(1, &OwnedVal::Int(1005)) {
                Ok(v) => v,
                Err(e) => break 'try_88 Err(e),
            };
            match upd.bind(2, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_88 Err(e),
            };
            assert!(
                (match fd_step(&mut upd, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_88 Err(e),
                }) == StepResult::Done
            );
            assert!(db.session.tree.lc_gen != gen_ddl);
            // Sibling active reader stepped across preserved-cache autocommit UPDATE stays accurate.
            let mut sel = match db.prepare("SELECT id FROM t ORDER BY id") {
                Ok(v) => v,
                Err(e) => break 'try_88 Err(e),
            };
            let rs: Result<i64, Error> = 'try_89: {
                assert!(
                    (match sel.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_89 Err(e),
                    }) == StepResult::Row
                );
                let mut seen = 1i64;
                match upd.bind(1, &OwnedVal::Int(1006)) {
                    Ok(v) => v,
                    Err(e) => break 'try_89 Err(e),
                };
                match upd.bind(2, &OwnedVal::Int(5)) {
                    Ok(v) => v,
                    Err(e) => break 'try_89 Err(e),
                };
                assert!(
                    (match fd_step(&mut upd, db) {
                        Ok(v) => v,
                        Err(e) => break 'try_89 Err(e),
                    }) == StepResult::Done
                );
                while (match sel.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_89 Err(e),
                }) == StepResult::Row
                {
                    seen += 1;
                }
                Ok(seen)
            };
            match checked_finish(sel, db) {
                Ok(v) => v,
                Err(e) => break 'try_88 Err(e),
            };
            assert_eq!(
                match rs {
                    Ok(v) => v,
                    Err(e) => break 'try_88 Err(e),
                },
                200
            );
            assert_eq!(
                match connection_int(db, "SELECT v FROM t WHERE id = 5") {
                    Ok(v) => v,
                    Err(e) => break 'try_88 Err(e),
                },
                1006
            );
            Ok(())
        };
        checked_finish(upd, db)?;
        if let Err(e) = ru {
            return Err(e.into());
        }
        assert!(fd_ok(db)?);
        Ok(())
    }
}

#[test]
fn proven_changed_skips_same_as_committed_only_for_single_level_first_differing_write_and_preserves_change_counter_parity()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let fast = Database::open_memory(&[], Access::Exclusive)?;
        let mut fast_scope = Scoped::new(fast, Database::close);
        let fast = &mut *fast_scope;
        let slow = Database::open_memory(&[], Access::Exclusive)?;
        let mut slow_scope = Scoped::new(slow, Database::close);
        let slow = &mut *slow_scope;
        slow.session.pager.fast_paths = false;
        let setup = "CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT NOT NULL, n INT NOT NULL); INSERT INTO t VALUES(1, 'aaaaa', 10), (2, 'hello', 0)";
        let _ = fast.exec(setup)?;
        let _ = slow.exec(setup)?;
        let cc0 = fast.session.pager.snap.head.header.change_counter;
        assert_eq!(cc0, slow.session.pager.snap.head.header.change_counter);
        // No-op UPDATE does not bump change_counter.
        let _ = fast.exec("UPDATE t SET x = x WHERE id = 1")?;
        let _ = slow.exec("UPDATE t SET x = x WHERE id = 1")?;
        assert_eq!(fast.session.pager.snap.head.header.change_counter, cc0);
        assert_eq!(slow.session.pager.snap.head.header.change_counter, cc0);
        let mut ux = fast.prepare("UPDATE t SET x = ?1 WHERE id = ?2")?;
        let run: Result<(), Error> = 'try_90: {
            let mut un = match fast.prepare("UPDATE t SET n = ?1 WHERE id = ?2") {
                Ok(v) => v,
                Err(e) => break 'try_90 Err(e),
            };
            let run_in: Result<(), Error> = 'try_91: {
                // Revert in same tx (same-length text) resets proven_changed and does not bump change_counter.
                let _ = match fast.exec("BEGIN") {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                match ux.bind(1, &OwnedVal::Text(own_bytes(b"bbbbb"))) {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                match ux.bind(2, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                assert!(
                    (match fd_step(&mut ux, fast) {
                        Ok(v) => v,
                        Err(e) => break 'try_91 Err(e),
                    }) == StepResult::Done
                );
                assert!(fdt_any_proven_changed(&fast.session.pager));
                match ux.bind(1, &OwnedVal::Text(own_bytes(b"aaaaa"))) {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                match ux.bind(2, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                assert!(
                    (match fd_step(&mut ux, fast) {
                        Ok(v) => v,
                        Err(e) => break 'try_91 Err(e),
                    }) == StepResult::Done
                );
                assert!(!fdt_any_proven_changed(&fast.session.pager));
                let _ = match fast.exec("COMMIT") {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                let _ = match slow.exec("BEGIN; UPDATE t SET x = 'bbbbb' WHERE id = 1; UPDATE t SET x = 'aaaaa' WHERE id = 1; COMMIT") { Ok(v) => v, Err(e) => break 'try_91 Err(e) };
                assert_eq!(fast.session.pager.snap.head.header.change_counter, cc0);
                assert_eq!(slow.session.pager.snap.head.header.change_counter, cc0);
                // Revert in same tx (int) does not bump change_counter.
                let _ = match fast.exec("BEGIN") {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                match un.bind(1, &OwnedVal::Int(99)) {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                match un.bind(2, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                assert!(
                    (match fd_step(&mut un, fast) {
                        Ok(v) => v,
                        Err(e) => break 'try_91 Err(e),
                    }) == StepResult::Done
                );
                assert!(fdt_any_proven_changed(&fast.session.pager));
                match un.bind(1, &OwnedVal::Int(10)) {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                match un.bind(2, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                assert!(
                    (match fd_step(&mut un, fast) {
                        Ok(v) => v,
                        Err(e) => break 'try_91 Err(e),
                    }) == StepResult::Done
                );
                assert!(!fdt_any_proven_changed(&fast.session.pager));
                let _ = match fast.exec("COMMIT") {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                let _ = match slow.exec("BEGIN; UPDATE t SET n = 99 WHERE id = 1; UPDATE t SET n = 10 WHERE id = 1; COMMIT") { Ok(v) => v, Err(e) => break 'try_91 Err(e) };
                assert_eq!(fast.session.pager.snap.head.header.change_counter, cc0);
                assert_eq!(slow.session.pager.snap.head.header.change_counter, cc0);
                // Revert across SAVEPOINT + RELEASE does not bump change_counter.
                let _ = match fast.exec("BEGIN") {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                match ux.bind(1, &OwnedVal::Text(own_bytes(b"ccccc"))) {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                match ux.bind(2, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                assert!(
                    (match fd_step(&mut ux, fast) {
                        Ok(v) => v,
                        Err(e) => break 'try_91 Err(e),
                    }) == StepResult::Done
                );
                assert!(fdt_any_proven_changed(&fast.session.pager));
                let _ = match fast.exec("SAVEPOINT s") {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                match ux.bind(1, &OwnedVal::Text(own_bytes(b"aaaaa"))) {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                match ux.bind(2, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                assert!(
                    (match fd_step(&mut ux, fast) {
                        Ok(v) => v,
                        Err(e) => break 'try_91 Err(e),
                    }) == StepResult::Done
                );
                let _ = match fast.exec("RELEASE s; COMMIT") {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                let _ = match slow.exec("BEGIN; UPDATE t SET x = 'ccccc' WHERE id = 1; SAVEPOINT s; UPDATE t SET x = 'aaaaa' WHERE id = 1; RELEASE s; COMMIT") { Ok(v) => v, Err(e) => break 'try_91 Err(e) };
                assert_eq!(fast.session.pager.snap.head.header.change_counter, cc0);
                assert_eq!(slow.session.pager.snap.head.header.change_counter, cc0);
                // First write inside SAVEPOINT (levels > 1) never sets proven_changed.
                let _ = match fast.exec("BEGIN; SAVEPOINT s") {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                match ux.bind(1, &OwnedVal::Text(own_bytes(b"ddddd"))) {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                match ux.bind(2, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                assert!(
                    (match fd_step(&mut ux, fast) {
                        Ok(v) => v,
                        Err(e) => break 'try_91 Err(e),
                    }) == StepResult::Done
                );
                assert!(!fdt_any_proven_changed(&fast.session.pager));
                let _ = match fast.exec("ROLLBACK") {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                // Real same-len UPDATE sets proven_changed and bumps change_counter.
                let _ = match fast.exec("BEGIN") {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                match ux.bind(1, &OwnedVal::Text(own_bytes(b"zzzzz"))) {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                match ux.bind(2, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                assert!(
                    (match fd_step(&mut ux, fast) {
                        Ok(v) => v,
                        Err(e) => break 'try_91 Err(e),
                    }) == StepResult::Done
                );
                assert!(fdt_any_proven_changed(&fast.session.pager));
                let _ = match fast.exec("COMMIT") {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                let _ = match slow.exec("UPDATE t SET x = 'zzzzz' WHERE id = 1") {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                assert_eq!(fast.session.pager.snap.head.header.change_counter, cc0 + 1);
                assert_eq!(slow.session.pager.snap.head.header.change_counter, cc0 + 1);
                // Resized UPDATE (different length -> tr_local_leaf_swap) sets proven_changed; second edit clears via commit_private_slot.
                let _ = match fast.exec("BEGIN") {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                match ux.bind(1, &OwnedVal::Text(own_bytes(b"longer-string-value"))) {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                match ux.bind(2, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                assert!(
                    (match fd_step(&mut ux, fast) {
                        Ok(v) => v,
                        Err(e) => break 'try_91 Err(e),
                    }) == StepResult::Done
                );
                assert!(fdt_any_proven_changed(&fast.session.pager));
                match ux.bind(1, &OwnedVal::Text(own_bytes(b"short"))) {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                match ux.bind(2, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                assert!(
                    (match fd_step(&mut ux, fast) {
                        Ok(v) => v,
                        Err(e) => break 'try_91 Err(e),
                    }) == StepResult::Done
                );
                assert!(!fdt_any_proven_changed(&fast.session.pager));
                let _ = match fast.exec("COMMIT") {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                let _ = match slow.exec("UPDATE t SET x = 'short' WHERE id = 1") {
                    Ok(v) => v,
                    Err(e) => break 'try_91 Err(e),
                };
                assert_eq!(fast.session.pager.snap.head.header.change_counter, cc0 + 2);
                assert_eq!(slow.session.pager.snap.head.header.change_counter, cc0 + 2);
                Ok(())
            };
            match checked_finish(un, fast) {
                Ok(v) => v,
                Err(e) => break 'try_90 Err(e),
            };
            if let Err(e) = run_in {
                break 'try_90 Err(e);
            }
            Ok(())
        };
        checked_finish(ux, fast)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        let _ = fast.exec("UPDATE t SET n = 1 WHERE id = 2")?;
        let _ = slow.exec("UPDATE t SET n = 1 WHERE id = 2")?;
        let _ = fast.exec("UPDATE t SET n = 100000 WHERE id = 2")?;
        let _ = slow.exec("UPDATE t SET n = 100000 WHERE id = 2")?;
        assert_eq!(
            fast.session.pager.snap.head.header.change_counter,
            slow.session.pager.snap.head.header.change_counter
        );
        assert!(fd_same(
            fast,
            slow,
            "SELECT id || ':' || x || ':' || n FROM t ORDER BY id"
        )?);
        // tr_edit_slow: first single-level .Append / .InsertGap / .Remove sets proven_changed;
        // a second edit in the same tx clears it, and SAVEPOINT (levels > 1) never sets it.
        let ti_setup = "CREATE TABLE ti(id INTEGER PRIMARY KEY, a INT NOT NULL); INSERT INTO ti VALUES(10, 1), (30, 3)";
        let _ = fast.exec(ti_setup)?;
        let _ = slow.exec(ti_setup)?;
        let cci = fast.session.pager.snap.head.header.change_counter;
        assert_eq!(cci, slow.session.pager.snap.head.header.change_counter);
        let mut ins = fast.prepare("INSERT INTO ti VALUES(?1, ?2)")?;
        let ins_run: Result<(), Error> = 'try_92: {
            let mut del = match fast.prepare("DELETE FROM ti WHERE id = ?1") {
                Ok(v) => v,
                Err(e) => break 'try_92 Err(e),
            };
            let del_run: Result<(), Error> = 'try_93: {
                // Right-edge .Append sets proven_changed; second append in same tx clears it.
                let _ = match fast.exec("BEGIN") {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                match ins.bind(1, &OwnedVal::Int(40)) {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                match ins.bind(2, &OwnedVal::Int(4)) {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                assert!(
                    (match fd_step(&mut ins, fast) {
                        Ok(v) => v,
                        Err(e) => break 'try_93 Err(e),
                    }) == StepResult::Done
                );
                assert!(fdt_any_proven_changed(&fast.session.pager));
                match ins.bind(1, &OwnedVal::Int(50)) {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                match ins.bind(2, &OwnedVal::Int(5)) {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                assert!(
                    (match fd_step(&mut ins, fast) {
                        Ok(v) => v,
                        Err(e) => break 'try_93 Err(e),
                    }) == StepResult::Done
                );
                assert!(!fdt_any_proven_changed(&fast.session.pager));
                let _ = match fast.exec("COMMIT") {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                let _ = match slow.exec(
                    "BEGIN; INSERT INTO ti VALUES(40, 4); INSERT INTO ti VALUES(50, 5); COMMIT",
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                assert_eq!(fast.session.pager.snap.head.header.change_counter, cci + 1);
                assert_eq!(slow.session.pager.snap.head.header.change_counter, cci + 1);
                // Single-edit right-edge .Append commits with proven_changed set.
                let _ = match fast.exec("BEGIN") {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                match ins.bind(1, &OwnedVal::Int(60)) {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                match ins.bind(2, &OwnedVal::Int(6)) {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                assert!(
                    (match fd_step(&mut ins, fast) {
                        Ok(v) => v,
                        Err(e) => break 'try_93 Err(e),
                    }) == StepResult::Done
                );
                assert!(fdt_any_proven_changed(&fast.session.pager));
                let _ = match fast.exec("COMMIT") {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                let _ = match slow.exec("INSERT INTO ti VALUES(60, 6)") {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                assert_eq!(fast.session.pager.snap.head.header.change_counter, cci + 2);
                assert_eq!(slow.session.pager.snap.head.header.change_counter, cci + 2);
                // Middle-key .InsertGap sets proven_changed.
                let _ = match fast.exec("BEGIN") {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                match ins.bind(1, &OwnedVal::Int(20)) {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                match ins.bind(2, &OwnedVal::Int(2)) {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                assert!(
                    (match fd_step(&mut ins, fast) {
                        Ok(v) => v,
                        Err(e) => break 'try_93 Err(e),
                    }) == StepResult::Done
                );
                assert!(fdt_any_proven_changed(&fast.session.pager));
                let _ = match fast.exec("COMMIT") {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                let _ = match slow.exec("INSERT INTO ti VALUES(20, 2)") {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                assert_eq!(fast.session.pager.snap.head.header.change_counter, cci + 3);
                assert_eq!(slow.session.pager.snap.head.header.change_counter, cci + 3);
                // .Append followed by .Remove on the same leaf clears proven_changed.
                let _ = match fast.exec("BEGIN") {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                match ins.bind(1, &OwnedVal::Int(70)) {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                match ins.bind(2, &OwnedVal::Int(7)) {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                assert!(
                    (match fd_step(&mut ins, fast) {
                        Ok(v) => v,
                        Err(e) => break 'try_93 Err(e),
                    }) == StepResult::Done
                );
                assert!(fdt_any_proven_changed(&fast.session.pager));
                match del.bind(1, &OwnedVal::Int(70)) {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                assert!(
                    (match fd_step(&mut del, fast) {
                        Ok(v) => v,
                        Err(e) => break 'try_93 Err(e),
                    }) == StepResult::Done
                );
                assert!(!fdt_any_proven_changed(&fast.session.pager));
                let _ = match fast.exec("COMMIT") {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                let _ = match slow.exec(
                    "BEGIN; INSERT INTO ti VALUES(70, 7); DELETE FROM ti WHERE id = 70; COMMIT",
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                assert_eq!(
                    fast.session.pager.snap.head.header.change_counter,
                    slow.session.pager.snap.head.header.change_counter
                );
                let cc_after = fast.session.pager.snap.head.header.change_counter;
                // Single-edit .Remove sets proven_changed and bumps change_counter.
                let _ = match fast.exec("BEGIN") {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                match del.bind(1, &OwnedVal::Int(60)) {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                assert!(
                    (match fd_step(&mut del, fast) {
                        Ok(v) => v,
                        Err(e) => break 'try_93 Err(e),
                    }) == StepResult::Done
                );
                assert!(fdt_any_proven_changed(&fast.session.pager));
                let _ = match fast.exec("COMMIT") {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                let _ = match slow.exec("DELETE FROM ti WHERE id = 60") {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                assert_eq!(
                    fast.session.pager.snap.head.header.change_counter,
                    cc_after + 1
                );
                assert_eq!(
                    slow.session.pager.snap.head.header.change_counter,
                    cc_after + 1
                );
                // First-write INSERT and DELETE inside SAVEPOINT (levels > 1) never set proven_changed.
                let _ = match fast.exec("BEGIN; SAVEPOINT s") {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                match ins.bind(1, &OwnedVal::Int(80)) {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                match ins.bind(2, &OwnedVal::Int(8)) {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                assert!(
                    (match fd_step(&mut ins, fast) {
                        Ok(v) => v,
                        Err(e) => break 'try_93 Err(e),
                    }) == StepResult::Done
                );
                assert!(!fdt_any_proven_changed(&fast.session.pager));
                let _ = match fast.exec("ROLLBACK") {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                let _ = match fast.exec("BEGIN; SAVEPOINT s") {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                match del.bind(1, &OwnedVal::Int(50)) {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                assert!(
                    (match fd_step(&mut del, fast) {
                        Ok(v) => v,
                        Err(e) => break 'try_93 Err(e),
                    }) == StepResult::Done
                );
                assert!(!fdt_any_proven_changed(&fast.session.pager));
                let _ = match fast.exec("ROLLBACK") {
                    Ok(v) => v,
                    Err(e) => break 'try_93 Err(e),
                };
                Ok(())
            };
            match checked_finish(del, fast) {
                Ok(v) => v,
                Err(e) => break 'try_92 Err(e),
            };
            if let Err(e) = del_run {
                break 'try_92 Err(e);
            }
            Ok(())
        };
        checked_finish(ins, fast)?;
        if let Err(e) = ins_run {
            return Err(e.into());
        }
        // IndexLeaf .InsertGap (WITHOUT ROWID primary B-tree) sets proven_changed and clears on second insert.
        let tw_setup = "CREATE TABLE tw(k INT PRIMARY KEY, v INT NOT NULL) WITHOUT ROWID; INSERT INTO tw VALUES(1, 10), (3, 30)";
        let _ = fast.exec(tw_setup)?;
        let _ = slow.exec(tw_setup)?;
        let ccw = fast.session.pager.snap.head.header.change_counter;
        let mut iw = fast.prepare("INSERT INTO tw VALUES(?1, ?2)")?;
        let iw_run: Result<(), Error> = 'try_94: {
            let _ = match fast.exec("BEGIN") {
                Ok(v) => v,
                Err(e) => break 'try_94 Err(e),
            };
            match iw.bind(1, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_94 Err(e),
            };
            match iw.bind(2, &OwnedVal::Int(20)) {
                Ok(v) => v,
                Err(e) => break 'try_94 Err(e),
            };
            assert!(
                (match fd_step(&mut iw, fast) {
                    Ok(v) => v,
                    Err(e) => break 'try_94 Err(e),
                }) == StepResult::Done
            );
            assert!(fdt_any_proven_changed(&fast.session.pager));
            let _ = match fast.exec("COMMIT") {
                Ok(v) => v,
                Err(e) => break 'try_94 Err(e),
            };
            let _ = match slow.exec("INSERT INTO tw VALUES(2, 20)") {
                Ok(v) => v,
                Err(e) => break 'try_94 Err(e),
            };
            assert_eq!(fast.session.pager.snap.head.header.change_counter, ccw + 1);
            assert_eq!(slow.session.pager.snap.head.header.change_counter, ccw + 1);
            let _ = match fast.exec("BEGIN") {
                Ok(v) => v,
                Err(e) => break 'try_94 Err(e),
            };
            match iw.bind(1, &OwnedVal::Int(4)) {
                Ok(v) => v,
                Err(e) => break 'try_94 Err(e),
            };
            match iw.bind(2, &OwnedVal::Int(40)) {
                Ok(v) => v,
                Err(e) => break 'try_94 Err(e),
            };
            assert!(
                (match fd_step(&mut iw, fast) {
                    Ok(v) => v,
                    Err(e) => break 'try_94 Err(e),
                }) == StepResult::Done
            );
            assert!(fdt_any_proven_changed(&fast.session.pager));
            match iw.bind(1, &OwnedVal::Int(5)) {
                Ok(v) => v,
                Err(e) => break 'try_94 Err(e),
            };
            match iw.bind(2, &OwnedVal::Int(50)) {
                Ok(v) => v,
                Err(e) => break 'try_94 Err(e),
            };
            assert!(
                (match fd_step(&mut iw, fast) {
                    Ok(v) => v,
                    Err(e) => break 'try_94 Err(e),
                }) == StepResult::Done
            );
            assert!(!fdt_any_proven_changed(&fast.session.pager));
            let _ = match fast.exec("COMMIT") {
                Ok(v) => v,
                Err(e) => break 'try_94 Err(e),
            };
            let _ = match slow
                .exec("BEGIN; INSERT INTO tw VALUES(4, 40); INSERT INTO tw VALUES(5, 50); COMMIT")
            {
                Ok(v) => v,
                Err(e) => break 'try_94 Err(e),
            };
            assert_eq!(fast.session.pager.snap.head.header.change_counter, ccw + 2);
            assert_eq!(slow.session.pager.snap.head.header.change_counter, ccw + 2);
            Ok(())
        };
        checked_finish(iw, fast)?;
        if let Err(e) = iw_run {
            return Err(e.into());
        }
        // Secondary-index autocommit INSERT preserves change_counter and index parity.
        let tix_setup = "CREATE TABLE tix(id INTEGER PRIMARY KEY, k INT NOT NULL); CREATE INDEX tix_k ON tix(k); INSERT INTO tix VALUES(1, 10), (3, 30)";
        let _ = fast.exec(tix_setup)?;
        let _ = slow.exec(tix_setup)?;
        let ccx = fast.session.pager.snap.head.header.change_counter;
        let mut ix = fast.prepare("INSERT INTO tix VALUES(?1, ?2)")?;
        let ix_run: Result<(), Error> = 'try_95: {
            match ix.bind(1, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_95 Err(e),
            };
            match ix.bind(2, &OwnedVal::Int(20)) {
                Ok(v) => v,
                Err(e) => break 'try_95 Err(e),
            };
            assert!(
                (match fd_step(&mut ix, fast) {
                    Ok(v) => v,
                    Err(e) => break 'try_95 Err(e),
                }) == StepResult::Done
            );
            let _ = match slow.exec("INSERT INTO tix VALUES(2, 20)") {
                Ok(v) => v,
                Err(e) => break 'try_95 Err(e),
            };
            assert_eq!(fast.session.pager.snap.head.header.change_counter, ccx + 1);
            assert_eq!(slow.session.pager.snap.head.header.change_counter, ccx + 1);
            Ok(())
        };
        checked_finish(ix, fast)?;
        if let Err(e) = ix_run {
            return Err(e.into());
        }
        assert!(fd_same(
            fast,
            slow,
            "SELECT group_concat(s, ',') FROM (SELECT id || ':' || a AS s FROM ti ORDER BY id)"
        )?);
        assert!(fd_same(
            fast,
            slow,
            "SELECT group_concat(s, ',') FROM (SELECT k || ':' || v AS s FROM tw ORDER BY k)"
        )?);
        assert!(fd_same(
            fast,
            slow,
            "SELECT group_concat(s, ',') FROM (SELECT id || ':' || k AS s FROM tix ORDER BY k)"
        )?);
        assert!(fd_ok(fast)? && fd_ok(slow)?);
        Ok(())
    }
}

/// Run one 4-column integer insert on a fresh statement, always consuming it.
pub fn fd_append_ints_row_res(
    db: &mut Database,
    sql: &str,
    id: i64,
    a: i64,
    b: i64,
    c: i64,
) -> Result<Result<StepResult, Error>, Error> {
    let mut st = db.prepare(sql)?;
    let r: Result<StepResult, Error> = 'try_96: {
        match st.bind(1, &OwnedVal::Int(id)) {
            Ok(v) => v,
            Err(e) => break 'try_96 Err(e),
        };
        match st.bind(2, &OwnedVal::Int(a)) {
            Ok(v) => v,
            Err(e) => break 'try_96 Err(e),
        };
        match st.bind(3, &OwnedVal::Int(b)) {
            Ok(v) => v,
            Err(e) => break 'try_96 Err(e),
        };
        match st.bind(4, &OwnedVal::Int(c)) {
            Ok(v) => v,
            Err(e) => break 'try_96 Err(e),
        };
        Ok(match fd_step(&mut st, db) {
            Ok(v) => v,
            Err(e) => break 'try_96 Err(e),
        })
    };
    checked_finish(st, db)?;
    Ok(r)
}

pub fn fd_append_ints_case(fast: &mut Database, slow: &mut Database) -> Result<(), Error> {
    let _ = fast.exec("PRAGMA bsqlite_fast_paths=1")?;
    let _ = slow.exec("PRAGMA bsqlite_fast_paths=0")?;
    let ddl = "PRAGMA page_size=512; CREATE TABLE t(id INTEGER PRIMARY KEY, a INT, b INT, c INT)";
    let _ = fast.exec(ddl)?;
    let _ = slow.exec(ddl)?;
    let _ = fast.exec("INSERT INTO t VALUES(10000, 0, 100, 200)")?;
    let _ = slow.exec("INSERT INTO t VALUES(10000, 0, 100, 200)")?;
    let mut fi = fast.prepare("INSERT INTO t VALUES(?1, ?2, ?3, ?4)")?;
    let r1: Result<(bool, bool, bool, bool, bool, bool, bool), Error> = 'try_97: {
        let mut si = match slow.prepare("INSERT INTO t VALUES(?1, ?2, ?3, ?4)") {
            Ok(v) => v,
            Err(e) => break 'try_97 Err(e),
        };
        let r2: Result<(bool, bool, bool, bool, bool, bool, bool), Error> = 'try_98: {
            let _ = match fast.exec("BEGIN") {
                Ok(v) => v,
                Err(e) => break 'try_98 Err(e),
            };
            let _ = match slow.exec("BEGIN") {
                Ok(v) => v,
                Err(e) => break 'try_98 Err(e),
            };
            for i in 0..600u64 {
                let k = ((i * 397 + 17) % 600) as i64 * 10 + 1;
                let a = i as i64;
                let b = a + 100;
                let c = a + 200;
                match fi.bind(1, &OwnedVal::Int(k)) {
                    Ok(v) => v,
                    Err(e) => break 'try_98 Err(e),
                };
                match fi.bind(2, &OwnedVal::Int(a)) {
                    Ok(v) => v,
                    Err(e) => break 'try_98 Err(e),
                };
                match fi.bind(3, &OwnedVal::Int(b)) {
                    Ok(v) => v,
                    Err(e) => break 'try_98 Err(e),
                };
                match fi.bind(4, &OwnedVal::Int(c)) {
                    Ok(v) => v,
                    Err(e) => break 'try_98 Err(e),
                };
                if (match fd_step(&mut fi, fast) {
                    Ok(v) => v,
                    Err(e) => break 'try_98 Err(e),
                }) != StepResult::Done
                {
                    break 'try_98 Err(Error::Corrupt);
                }
                match si.bind(1, &OwnedVal::Int(k)) {
                    Ok(v) => v,
                    Err(e) => break 'try_98 Err(e),
                };
                match si.bind(2, &OwnedVal::Int(a)) {
                    Ok(v) => v,
                    Err(e) => break 'try_98 Err(e),
                };
                match si.bind(3, &OwnedVal::Int(b)) {
                    Ok(v) => v,
                    Err(e) => break 'try_98 Err(e),
                };
                match si.bind(4, &OwnedVal::Int(c)) {
                    Ok(v) => v,
                    Err(e) => break 'try_98 Err(e),
                };
                if (match fd_step(&mut si, slow) {
                    Ok(v) => v,
                    Err(e) => break 'try_98 Err(e),
                }) != StepResult::Done
                {
                    break 'try_98 Err(Error::Corrupt);
                }
                if i > 0 && i % 50 == 0 {
                    let aid = 10000 + a;
                    match fi.bind(1, &OwnedVal::Int(aid)) {
                        Ok(v) => v,
                        Err(e) => break 'try_98 Err(e),
                    };
                    match fi.bind(2, &OwnedVal::Int(a)) {
                        Ok(v) => v,
                        Err(e) => break 'try_98 Err(e),
                    };
                    match fi.bind(3, &OwnedVal::Int(b)) {
                        Ok(v) => v,
                        Err(e) => break 'try_98 Err(e),
                    };
                    match fi.bind(4, &OwnedVal::Int(c)) {
                        Ok(v) => v,
                        Err(e) => break 'try_98 Err(e),
                    };
                    if (match fd_step(&mut fi, fast) {
                        Ok(v) => v,
                        Err(e) => break 'try_98 Err(e),
                    }) != StepResult::Done
                    {
                        break 'try_98 Err(Error::Corrupt);
                    }
                    match si.bind(1, &OwnedVal::Int(aid)) {
                        Ok(v) => v,
                        Err(e) => break 'try_98 Err(e),
                    };
                    match si.bind(2, &OwnedVal::Int(a)) {
                        Ok(v) => v,
                        Err(e) => break 'try_98 Err(e),
                    };
                    match si.bind(3, &OwnedVal::Int(b)) {
                        Ok(v) => v,
                        Err(e) => break 'try_98 Err(e),
                    };
                    match si.bind(4, &OwnedVal::Int(c)) {
                        Ok(v) => v,
                        Err(e) => break 'try_98 Err(e),
                    };
                    if (match fd_step(&mut si, slow) {
                        Ok(v) => v,
                        Err(e) => break 'try_98 Err(e),
                    }) != StepResult::Done
                    {
                        break 'try_98 Err(Error::Corrupt);
                    }
                }
            }
            // Existing rowid on the in-tree path is a Constraint with unchanged counters.
            let dup_id = ((17u64 % 600) as i64 * 10) + 1;
            let last_f = fast.last_insert_rowid();
            let total_f = fast.total_changes();
            let last_s = slow.last_insert_rowid();
            let total_s = slow.total_changes();
            let dup_f = match fd_append_ints_row_res(
                fast,
                "INSERT INTO t VALUES(?1, ?2, ?3, ?4)",
                dup_id,
                900,
                901,
                902,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_98 Err(e),
            };
            let dup_f_ok = matches!(dup_f, Err(Error::Constraint));
            let dup_s = match fd_append_ints_row_res(
                slow,
                "INSERT INTO t VALUES(?1, ?2, ?3, ?4)",
                dup_id,
                900,
                901,
                902,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_98 Err(e),
            };
            let dup_s_ok = matches!(dup_s, Err(Error::Constraint));
            let dup_parity_ok = fast.changes() == slow.changes()
                && fast.session.pager.err_ext == slow.session.pager.err_ext;
            let counters_f_ok =
                fast.last_insert_rowid() == last_f && fast.total_changes() == total_f;
            let counters_s_ok =
                slow.last_insert_rowid() == last_s && slow.total_changes() == total_s;
            // One more new in-tree rowid, then ensure the cache is synced to the current mutation.
            match fi.bind(1, &OwnedVal::Int(7)) {
                Ok(v) => v,
                Err(e) => break 'try_98 Err(e),
            };
            match fi.bind(2, &OwnedVal::Int(7)) {
                Ok(v) => v,
                Err(e) => break 'try_98 Err(e),
            };
            match fi.bind(3, &OwnedVal::Int(107)) {
                Ok(v) => v,
                Err(e) => break 'try_98 Err(e),
            };
            match fi.bind(4, &OwnedVal::Int(207)) {
                Ok(v) => v,
                Err(e) => break 'try_98 Err(e),
            };
            if (match fd_step(&mut fi, fast) {
                Ok(v) => v,
                Err(e) => break 'try_98 Err(e),
            }) != StepResult::Done
            {
                break 'try_98 Err(Error::Corrupt);
            }
            match si.bind(1, &OwnedVal::Int(7)) {
                Ok(v) => v,
                Err(e) => break 'try_98 Err(e),
            };
            match si.bind(2, &OwnedVal::Int(7)) {
                Ok(v) => v,
                Err(e) => break 'try_98 Err(e),
            };
            match si.bind(3, &OwnedVal::Int(107)) {
                Ok(v) => v,
                Err(e) => break 'try_98 Err(e),
            };
            match si.bind(4, &OwnedVal::Int(207)) {
                Ok(v) => v,
                Err(e) => break 'try_98 Err(e),
            };
            if (match fd_step(&mut si, slow) {
                Ok(v) => v,
                Err(e) => break 'try_98 Err(e),
            }) != StepResult::Done
            {
                break 'try_98 Err(Error::Corrupt);
            }
            let mut extra = 0u64;
            while fast.session.tree.lc_mutation != fast.session.pager.mutation && extra < 64 {
                extra += 1;
                let nid = 2 + (extra * 2) as i64;
                match fi.bind(1, &OwnedVal::Int(nid)) {
                    Ok(v) => v,
                    Err(e) => break 'try_98 Err(e),
                };
                match fi.bind(2, &OwnedVal::Int(nid)) {
                    Ok(v) => v,
                    Err(e) => break 'try_98 Err(e),
                };
                match fi.bind(3, &OwnedVal::Int(nid + 100)) {
                    Ok(v) => v,
                    Err(e) => break 'try_98 Err(e),
                };
                match fi.bind(4, &OwnedVal::Int(nid + 200)) {
                    Ok(v) => v,
                    Err(e) => break 'try_98 Err(e),
                };
                if (match fd_step(&mut fi, fast) {
                    Ok(v) => v,
                    Err(e) => break 'try_98 Err(e),
                }) != StepResult::Done
                {
                    break 'try_98 Err(Error::Corrupt);
                }
                match si.bind(1, &OwnedVal::Int(nid)) {
                    Ok(v) => v,
                    Err(e) => break 'try_98 Err(e),
                };
                match si.bind(2, &OwnedVal::Int(nid)) {
                    Ok(v) => v,
                    Err(e) => break 'try_98 Err(e),
                };
                match si.bind(3, &OwnedVal::Int(nid + 100)) {
                    Ok(v) => v,
                    Err(e) => break 'try_98 Err(e),
                };
                match si.bind(4, &OwnedVal::Int(nid + 200)) {
                    Ok(v) => v,
                    Err(e) => break 'try_98 Err(e),
                };
                if (match fd_step(&mut si, slow) {
                    Ok(v) => v,
                    Err(e) => break 'try_98 Err(e),
                }) != StepResult::Done
                {
                    break 'try_98 Err(Error::Corrupt);
                }
            }
            let tree_ok = fast.session.tree.rt_gen != 0 && !fast.session.tree.rt_keys.is_empty();
            let sync_ok = fast.session.tree.lc_mutation == fast.session.pager.mutation;
            Ok((
                dup_f_ok,
                dup_s_ok,
                dup_parity_ok,
                counters_f_ok,
                counters_s_ok,
                tree_ok,
                sync_ok,
            ))
        };
        match checked_finish(si, slow) {
            Ok(v) => v,
            Err(e) => break 'try_97 Err(e),
        };
        Ok(match r2 {
            Ok(v) => v,
            Err(e) => break 'try_97 Err(e),
        })
    };
    let fin_f = checked_finish(fi, fast);
    let (dup_f_ok, dup_s_ok, dup_parity_ok, counters_f_ok, counters_s_ok, tree_ok, sync_ok) =
        match r1 {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
    if let Err(e) = fin_f {
        return Err(e);
    }
    assert!(dup_f_ok);
    assert!(dup_s_ok);
    assert!(dup_parity_ok);
    assert!(counters_f_ok);
    assert!(counters_s_ok);
    assert!(tree_ok);
    assert!(sync_ok);
    let mut_before = fast.session.pager.mutation;
    let mut fig = fast.prepare("INSERT OR IGNORE INTO t VALUES(?1, ?2, ?3, ?4)")?;
    let r3: Result<(bool, i64, i64, bool), Error> = 'try_99: {
        let mut sig = match slow.prepare("INSERT OR IGNORE INTO t VALUES(?1, ?2, ?3, ?4)") {
            Ok(v) => v,
            Err(e) => break 'try_99 Err(e),
        };
        let r4: Result<(bool, i64, i64, bool), Error> = 'try_100: {
            // INSERT OR IGNORE resolves the same rowid with changes() == 0 and leaves the row intact.
            let dup_id = ((17u64 % 600) as i64 * 10) + 1;
            match fig.bind(1, &OwnedVal::Int(dup_id)) {
                Ok(v) => v,
                Err(e) => break 'try_100 Err(e),
            };
            match fig.bind(2, &OwnedVal::Int(900)) {
                Ok(v) => v,
                Err(e) => break 'try_100 Err(e),
            };
            match fig.bind(3, &OwnedVal::Int(901)) {
                Ok(v) => v,
                Err(e) => break 'try_100 Err(e),
            };
            match fig.bind(4, &OwnedVal::Int(902)) {
                Ok(v) => v,
                Err(e) => break 'try_100 Err(e),
            };
            if (match fd_step(&mut fig, fast) {
                Ok(v) => v,
                Err(e) => break 'try_100 Err(e),
            }) != StepResult::Done
            {
                break 'try_100 Err(Error::Corrupt);
            }
            match sig.bind(1, &OwnedVal::Int(dup_id)) {
                Ok(v) => v,
                Err(e) => break 'try_100 Err(e),
            };
            match sig.bind(2, &OwnedVal::Int(900)) {
                Ok(v) => v,
                Err(e) => break 'try_100 Err(e),
            };
            match sig.bind(3, &OwnedVal::Int(901)) {
                Ok(v) => v,
                Err(e) => break 'try_100 Err(e),
            };
            match sig.bind(4, &OwnedVal::Int(902)) {
                Ok(v) => v,
                Err(e) => break 'try_100 Err(e),
            };
            if (match fd_step(&mut sig, slow) {
                Ok(v) => v,
                Err(e) => break 'try_100 Err(e),
            }) != StepResult::Done
            {
                break 'try_100 Err(Error::Corrupt);
            }
            let changes_ok = fast.changes() == 0 && slow.changes() == 0;
            let fig_state_ok = fast.session.pager.mutation == mut_before
                && fast.session.pager.err_ext == 0
                && fast.session.tree.rt_gen != 0
                && fast.session.tree.rt_gen == fast.session.tree.lc_gen
                && fast.session.tree.lc_mutation == fast.session.pager.mutation;
            let fast_val = match connection_int(
                fast,
                &Str::from(format!(
                    "SELECT a * 1000000 + b * 1000 + c FROM t WHERE id = {dup_id}"
                )),
            ) {
                Ok(v) => v,
                Err(e) => break 'try_100 Err(e),
            };
            let slow_val = match connection_int(
                slow,
                &Str::from(format!(
                    "SELECT a * 1000000 + b * 1000 + c FROM t WHERE id = {dup_id}"
                )),
            ) {
                Ok(v) => v,
                Err(e) => break 'try_100 Err(e),
            };
            let _ = match fast.exec("COMMIT") {
                Ok(v) => v,
                Err(e) => break 'try_100 Err(e),
            };
            let _ = match slow.exec("COMMIT") {
                Ok(v) => v,
                Err(e) => break 'try_100 Err(e),
            };
            Ok((changes_ok, fast_val, slow_val, fig_state_ok))
        };
        match checked_finish(sig, slow) {
            Ok(v) => v,
            Err(e) => break 'try_99 Err(e),
        };
        Ok(match r4 {
            Ok(v) => v,
            Err(e) => break 'try_99 Err(e),
        })
    };
    let fin_fig = checked_finish(fig, fast);
    let (changes_ok, fast_val, slow_val, fig_state_ok) = match r3 {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    if let Err(e) = fin_fig {
        return Err(e);
    }
    assert!(changes_ok);
    assert_eq!(fast_val, 100200);
    assert_eq!(slow_val, 100200);
    assert!(fig_state_ok);
    // Fresh transaction for INSERT OR IGNORE: in-tree conflict on an existing
    // rowid and append of a fresh rowid match ordinary DML and preserve caches.
    let mut fig2 = fast.prepare("INSERT OR IGNORE INTO t VALUES(?1, ?2, ?3, ?4)")?;
    let r5: Result<(bool, bool, bool, bool, bool, bool), Error> = 'try_101: {
        let mut sig2 = match slow.prepare("INSERT OR IGNORE INTO t VALUES(?1, ?2, ?3, ?4)") {
            Ok(v) => v,
            Err(e) => break 'try_101 Err(e),
        };
        let r6: Result<(bool, bool, bool, bool, bool, bool), Error> = 'try_102: {
            let _ = match fast.exec("BEGIN IMMEDIATE") {
                Ok(v) => v,
                Err(e) => break 'try_102 Err(e),
            };
            let _ = match slow.exec("BEGIN IMMEDIATE") {
                Ok(v) => v,
                Err(e) => break 'try_102 Err(e),
            };
            let mut_before2 = fast.session.pager.mutation;
            let dup_id = ((17u64 % 600) as i64 * 10) + 1;
            match fig2.bind(1, &OwnedVal::Int(dup_id)) {
                Ok(v) => v,
                Err(e) => break 'try_102 Err(e),
            };
            match fig2.bind(2, &OwnedVal::Int(900)) {
                Ok(v) => v,
                Err(e) => break 'try_102 Err(e),
            };
            match fig2.bind(3, &OwnedVal::Int(901)) {
                Ok(v) => v,
                Err(e) => break 'try_102 Err(e),
            };
            match fig2.bind(4, &OwnedVal::Int(902)) {
                Ok(v) => v,
                Err(e) => break 'try_102 Err(e),
            };
            if (match fd_step(&mut fig2, fast) {
                Ok(v) => v,
                Err(e) => break 'try_102 Err(e),
            }) != StepResult::Done
            {
                break 'try_102 Err(Error::Corrupt);
            }
            match sig2.bind(1, &OwnedVal::Int(dup_id)) {
                Ok(v) => v,
                Err(e) => break 'try_102 Err(e),
            };
            match sig2.bind(2, &OwnedVal::Int(900)) {
                Ok(v) => v,
                Err(e) => break 'try_102 Err(e),
            };
            match sig2.bind(3, &OwnedVal::Int(901)) {
                Ok(v) => v,
                Err(e) => break 'try_102 Err(e),
            };
            match sig2.bind(4, &OwnedVal::Int(902)) {
                Ok(v) => v,
                Err(e) => break 'try_102 Err(e),
            };
            if (match fd_step(&mut sig2, slow) {
                Ok(v) => v,
                Err(e) => break 'try_102 Err(e),
            }) != StepResult::Done
            {
                break 'try_102 Err(Error::Corrupt);
            }
            let ignored_ok = fast.changes() == 0
                && slow.changes() == 0
                && fast.total_changes() == slow.total_changes()
                && fast.last_insert_rowid() == slow.last_insert_rowid();
            let mut edge_live = false;
            if let Some(m) = fast.session.insert.mark {
                if let Some(cat) = &fast.session.catalog {
                    edge_live = matches!(fast_edge(&fast.session, m.table, cat.epoch), Some(_));
                }
            }
            let caches_ok = fast.session.tree.rt_gen != 0
                && matches!(fast.session.insert.mark, Some(_))
                && edge_live;
            let ignore_state_ok = fast.session.pager.mutation == mut_before2
                && fast.session.pager.err_ext == 0
                && fast.session.tree.rt_gen == fast.session.tree.lc_gen
                && fast.session.tree.lc_mutation == fast.session.pager.mutation;
            match fig2.bind(1, &OwnedVal::Int(20001)) {
                Ok(v) => v,
                Err(e) => break 'try_102 Err(e),
            };
            match fig2.bind(2, &OwnedVal::Int(42)) {
                Ok(v) => v,
                Err(e) => break 'try_102 Err(e),
            };
            match fig2.bind(3, &OwnedVal::Int(143)) {
                Ok(v) => v,
                Err(e) => break 'try_102 Err(e),
            };
            match fig2.bind(4, &OwnedVal::Int(243)) {
                Ok(v) => v,
                Err(e) => break 'try_102 Err(e),
            };
            if (match fd_step(&mut fig2, fast) {
                Ok(v) => v,
                Err(e) => break 'try_102 Err(e),
            }) != StepResult::Done
            {
                break 'try_102 Err(Error::Corrupt);
            }
            match sig2.bind(1, &OwnedVal::Int(20001)) {
                Ok(v) => v,
                Err(e) => break 'try_102 Err(e),
            };
            match sig2.bind(2, &OwnedVal::Int(42)) {
                Ok(v) => v,
                Err(e) => break 'try_102 Err(e),
            };
            match sig2.bind(3, &OwnedVal::Int(143)) {
                Ok(v) => v,
                Err(e) => break 'try_102 Err(e),
            };
            match sig2.bind(4, &OwnedVal::Int(243)) {
                Ok(v) => v,
                Err(e) => break 'try_102 Err(e),
            };
            if (match fd_step(&mut sig2, slow) {
                Ok(v) => v,
                Err(e) => break 'try_102 Err(e),
            }) != StepResult::Done
            {
                break 'try_102 Err(Error::Corrupt);
            }
            let fresh_changes_ok = fast.changes() == 1 && slow.changes() == 1;
            let fresh_total_ok = fast.total_changes() == slow.total_changes();
            let fresh_rowid_ok =
                fast.last_insert_rowid() == 20001 && slow.last_insert_rowid() == 20001;
            let _ = match fast.exec("COMMIT") {
                Ok(v) => v,
                Err(e) => break 'try_102 Err(e),
            };
            let _ = match slow.exec("COMMIT") {
                Ok(v) => v,
                Err(e) => break 'try_102 Err(e),
            };
            Ok((
                ignored_ok,
                caches_ok,
                ignore_state_ok,
                fresh_changes_ok,
                fresh_total_ok,
                fresh_rowid_ok,
            ))
        };
        match checked_finish(sig2, slow) {
            Ok(v) => v,
            Err(e) => break 'try_101 Err(e),
        };
        Ok(match r6 {
            Ok(v) => v,
            Err(e) => break 'try_101 Err(e),
        })
    };
    let fin_fig2 = checked_finish(fig2, fast);
    let (ignored_ok, caches_ok, ignore_state_ok, fresh_changes_ok, fresh_total_ok, fresh_rowid_ok) =
        match r5 {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
    if let Err(e) = fin_fig2 {
        return Err(e);
    }
    assert!(ignored_ok);
    assert!(caches_ok);
    assert!(ignore_state_ok);
    assert!(fresh_changes_ok);
    assert!(fresh_total_ok);
    assert!(fresh_rowid_ok);
    assert!(fd_same(
        fast,
        slow,
        "SELECT id || ':' || a || ':' || b || ':' || c FROM t ORDER BY id"
    )?);
    assert!(fd_same(
        fast,
        slow,
        "SELECT group_concat(id || ':' || a || ':' || b || ':' || c, '|') FROM (SELECT id, a, b, c FROM t ORDER BY id)"
    )?);
    assert!(fd_ok(fast)?);
    assert!(fd_ok(slow)?);
    assert_eq!(fast.last_insert_rowid(), slow.last_insert_rowid());
    assert_eq!(fast.total_changes(), slow.total_changes());
    Ok(())
}

#[test]
fn fast_append_ints_handles_out_of_order_inserts_with_root_cache_splits_and_conflicts() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let fast = Database::open_memory(&[], Access::Exclusive)?;
        let mut fast_scope = Scoped::new(fast, Database::close);
        let fast = &mut *fast_scope;
        let slow = Database::open_memory(&[], Access::Exclusive)?;
        let mut slow_scope = Scoped::new(slow, Database::close);
        let slow = &mut *slow_scope;
        fd_append_ints_case(fast, slow)?;
    }
    {
        let tmp = TempDir::with_prefix("fd-append-ints")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let fast = Database::open_writer(&Str::from(format!("{dir}/fast.db")), dir)?;
        let mut fast_scope = Scoped::new(fast, Database::close);
        let fast = &mut *fast_scope;
        let slow = Database::open_writer(&Str::from(format!("{dir}/slow.db")), dir)?;
        let mut slow_scope = Scoped::new(slow, Database::close);
        let slow = &mut *slow_scope;
        let _ = fast.exec("PRAGMA page_size=512; PRAGMA journal_mode=WAL")?;
        let _ = slow.exec("PRAGMA page_size=512; PRAGMA journal_mode=WAL")?;
        fd_append_ints_case(fast, slow)?;
        Ok(())
    }
}

#[test]
fn fast_append_ints_and_fast_insert_inside_insert_or_ignore_parity_and_raw_tuple_budget()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let fast = Database::open_writer("/fd_ign_fast", "")?;
        let mut fast_scope = Scoped::new(fast, Database::close);
        let fast = &mut *fast_scope;
        let slow = Database::open_writer("/fd_ign_slow", "")?;
        let mut slow_scope = Scoped::new(slow, Database::close);
        let slow = &mut *slow_scope;
        let _ = fast.exec("PRAGMA bsqlite_fast_paths=1")?;
        let _ = slow.exec("PRAGMA bsqlite_fast_paths=0")?;
        let ddl = "CREATE TABLE mix(id INTEGER PRIMARY KEY, label TEXT, n INT); INSERT INTO mix VALUES(1, 'keep', 10), (10, 'edge', 20); CREATE TABLE st(id INTEGER PRIMARY KEY, v INT) STRICT; INSERT INTO st VALUES(1, 5), (10, 6); CREATE TABLE big(id INTEGER PRIMARY KEY, a INT, b INT); INSERT INTO big VALUES(1, 0, 0); CREATE TABLE t2(id INTEGER PRIMARY KEY, v INT); INSERT INTO t2 VALUES(1, 10), (10, 20); CREATE TABLE wst(k TEXT PRIMARY KEY, v INT) WITHOUT ROWID, STRICT; INSERT INTO wst VALUES('a', 1); CREATE TABLE ust(id INTEGER PRIMARY KEY, k TEXT UNIQUE, v INT) STRICT; INSERT INTO ust VALUES(1, 'a', 10); CREATE TABLE cst(id INTEGER PRIMARY KEY, v INT CHECK(v > 0)) STRICT; INSERT INTO cst VALUES(1, 5), (10, 6); CREATE TABLE gst(id INTEGER PRIMARY KEY, v INT, g INT GENERATED ALWAYS AS (v + 1) STORED) STRICT; INSERT INTO gst(id, v) VALUES(1, 5); CREATE TABLE gvst(id INTEGER PRIMARY KEY, v INT, g INT GENERATED ALWAYS AS (v + 1) VIRTUAL) STRICT; INSERT INTO gvst(id, v) VALUES(1, 5); CREATE TABLE nst(id INTEGER PRIMARY KEY, v INT NOT NULL, x INT) STRICT; INSERT INTO nst VALUES(1, 5, 1); CREATE TABLE hr(v INT) STRICT; INSERT INTO hr(rowid, v) VALUES(1, 5)";
        let _ = fast.exec(ddl)?;
        let _ = slow.exec(ddl)?;
        // (a) Non-all-int INSERT OR IGNORE on an existing rowid below the right edge
        // restores the lazily dropped edge mark without touching mutation or counters.
        assert_eq!(
            fd_kind(fast, "INSERT OR IGNORE INTO mix VALUES(?1, ?2, ?3)")?,
            1
        );
        let _ = fast.exec("BEGIN IMMEDIATE")?;
        let _ = slow.exec("BEGIN IMMEDIATE")?;
        let mut_before = fast.session.pager.mutation;
        fast.session.insert.mark = None;
        let mut ga = fast.prepare("INSERT OR IGNORE INTO mix VALUES(?1, ?2, ?3)")?;
        let ra: Result<(bool, bool, bool, bool, bool), Error> = 'try_103: {
            let mut gb = match slow.prepare("INSERT OR IGNORE INTO mix VALUES(?1, ?2, ?3)") {
                Ok(v) => v,
                Err(e) => break 'try_103 Err(e),
            };
            let rb: Result<(bool, bool, bool, bool, bool), Error> = 'try_104: {
                match fd_bind_all(
                    &mut ga,
                    &[
                        OwnedVal::Int(1),
                        OwnedVal::Text(fd_bytes("drop")),
                        OwnedVal::Int(99),
                    ],
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_104 Err(e),
                };
                match fd_bind_all(
                    &mut gb,
                    &[
                        OwnedVal::Int(1),
                        OwnedVal::Text(fd_bytes("drop")),
                        OwnedVal::Int(99),
                    ],
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_104 Err(e),
                };
                let sa = ga.step(fast);
                let ea = fast.session.pager.err_ext;
                let xa = ga.reset(fast);
                let sb = gb.step(slow);
                let eb = slow.session.pager.err_ext;
                let xb = gb.reset(slow);
                let done_ok = matches!(sa, Ok(StepResult::Done))
                    && matches!(sb, Ok(StepResult::Done))
                    && matches!(xa, Ok(_))
                    && matches!(xb, Ok(_));
                let mut edge_live = false;
                if let Some(m) = fast.session.insert.mark {
                    if let Some(cat) = &fast.session.catalog {
                        edge_live = matches!(fast_edge(&fast.session, m.table, cat.epoch), Some(_));
                    }
                }
                let mark_ok = fast.session.pager.mutation == mut_before
                    && edge_live
                    && ea == 0
                    && eb == 0
                    && fast.session.pager.err_ext == 0;
                let counts_ok = fast.changes() == 0
                    && slow.changes() == 0
                    && fast.total_changes() == slow.total_changes()
                    && fast.last_insert_rowid() == slow.last_insert_rowid();
                let val_f = match connection_int(fast, "SELECT n FROM mix WHERE id = 1") {
                    Ok(v) => v,
                    Err(e) => break 'try_104 Err(e),
                };
                let val_s = match connection_int(slow, "SELECT n FROM mix WHERE id = 1") {
                    Ok(v) => v,
                    Err(e) => break 'try_104 Err(e),
                };
                let scratch_ok = fd_scratch_clear(fast) && fd_scratch_clear(slow);
                Ok((
                    done_ok,
                    mark_ok,
                    counts_ok,
                    val_f == 10 && val_s == 10,
                    scratch_ok,
                ))
            };
            match checked_finish(gb, slow) {
                Ok(v) => v,
                Err(e) => break 'try_103 Err(e),
            };
            Ok(match rb {
                Ok(v) => v,
                Err(e) => break 'try_103 Err(e),
            })
        };
        let fin_a = checked_finish(ga, fast);
        let (done_a, mark_ok, counts_ok, val_ok, scratch_ok) = match ra {
            Ok(v) => v,
            Err(e) => return Err(e.into()),
        };
        if let Err(e) = fin_a {
            return Err(e.into());
        }
        assert!(done_a && mark_ok && counts_ok && val_ok && scratch_ok);
        assert!(fd_is(
            &fd_text(fast, "SELECT label FROM mix WHERE id = 1")?,
            b"keep"
        ));
        assert!(fd_is(
            &fd_text(slow, "SELECT label FROM mix WHERE id = 1")?,
            b"keep"
        ));
        assert!(fd_same(
            fast,
            slow,
            "SELECT label || ':' || n FROM mix WHERE id = 1"
        )?);
        let _ = fast.exec("COMMIT")?;
        let _ = slow.exec("COMMIT")?;
        // (b) On a STRICT rowid table without CHECK or generated columns, SQLite defers
        // STRICT TypeCheck past the rowid probe (after NOT NULL); fast and slow must match.
        assert_eq!(
            fd_kind(fast, "INSERT OR IGNORE INTO st VALUES(1, 'not-an-int')")?,
            1
        );
        let _ = fast.exec("BEGIN IMMEDIATE")?;
        let _ = slow.exec("BEGIN IMMEDIATE")?;
        let mut gsa = fast.prepare("INSERT OR IGNORE INTO st VALUES(1, 'not-an-int')")?;
        let rsa: Result<(bool, bool, bool, bool), Error> = 'try_105: {
            let mut gsb = match slow.prepare("INSERT OR IGNORE INTO st VALUES(1, 'not-an-int')") {
                Ok(v) => v,
                Err(e) => break 'try_105 Err(e),
            };
            let (done_ok, reset_ok, err_ok, counts_ok) = {
                let tf = fast.total_changes();
                let ts = slow.total_changes();
                let lf = fast.last_insert_rowid();
                let ls = slow.last_insert_rowid();
                let sa = gsa.step(fast);
                let ea = fast.session.pager.err_ext;
                let xa = gsa.reset(fast);
                let sb = gsb.step(slow);
                let eb = slow.session.pager.err_ext;
                let xb = gsb.reset(slow);
                // SQLite 3.54.0 ignores duplicate rowid 1 before STRICT TypeCheck.
                let done_ok =
                    matches!(sa, Ok(StepResult::Done)) && matches!(sb, Ok(StepResult::Done));
                let reset_ok = matches!(xa, Ok(_)) && matches!(xb, Ok(_));
                let err_ok = ea == 0 && eb == 0;
                let counts_ok = fast.changes() == 0
                    && slow.changes() == 0
                    && fast.total_changes() == tf
                    && slow.total_changes() == ts
                    && fast.total_changes() == slow.total_changes()
                    && fast.last_insert_rowid() == lf
                    && slow.last_insert_rowid() == ls
                    && fast.last_insert_rowid() == slow.last_insert_rowid();
                (done_ok, reset_ok, err_ok, counts_ok)
            };
            match checked_finish(gsb, slow) {
                Ok(v) => v,
                Err(e) => break 'try_105 Err(e),
            };
            Ok((done_ok, reset_ok, err_ok, counts_ok))
        };
        let fin_sa = checked_finish(gsa, fast);
        let (done_b, reset_ok, err_ok, strict_counts_ok) = match rsa {
            Ok(v) => v,
            Err(e) => return Err(e.into()),
        };
        if let Err(e) = fin_sa {
            return Err(e.into());
        }
        assert!(done_b && reset_ok && err_ok && strict_counts_ok);
        assert_eq!(connection_int(fast, "SELECT v FROM st WHERE id = 1")?, 5);
        assert_eq!(connection_int(slow, "SELECT v FROM st WHERE id = 1")?, 5);
        assert_eq!(connection_int(fast, "SELECT count(*) FROM st")?, 2);
        assert_eq!(connection_int(slow, "SELECT count(*) FROM st")?, 2);
        assert!(fd_same(
            fast,
            slow,
            "SELECT group_concat(id || ':' || v, '|') FROM (SELECT id, v FROM st ORDER BY id)"
        )?);
        let fresh_f = fast.exec_params("INSERT OR IGNORE INTO st VALUES(99, 'not-an-int')", &[]);
        let fresh_fe = fast.session.pager.err_ext;
        let fresh_s = slow.exec_params("INSERT OR IGNORE INTO st VALUES(99, 'not-an-int')", &[]);
        let fresh_se = slow.session.pager.err_ext;
        assert!(
            matches!(fresh_f, Err(Error::Constraint)) && matches!(fresh_s, Err(Error::Constraint))
        );
        assert!(fresh_fe == EXT_CONSTRAINT_DATATYPE && fresh_se == EXT_CONSTRAINT_DATATYPE);
        assert!(fast.changes() == 0 && slow.changes() == 0);
        assert_eq!(connection_int(fast, "SELECT count(*) FROM st")?, 2);
        assert_eq!(connection_int(slow, "SELECT count(*) FROM st")?, 2);
        // UPDATE OR IGNORE checks duplicate rowid before STRICT and leaves rows intact.
        let upd_f = fast.exec_params(
            "UPDATE OR IGNORE st SET id = 1, v = 'not-an-int' WHERE id = 10",
            &[],
        );
        let upd_fe = fast.session.pager.err_ext;
        let upd_s = slow.exec_params(
            "UPDATE OR IGNORE st SET id = 1, v = 'not-an-int' WHERE id = 10",
            &[],
        );
        let upd_se = slow.session.pager.err_ext;
        assert!(upd_fe == 0 && upd_se == 0);
        assert!(matches!(upd_f, Ok(_)) && matches!(upd_s, Ok(_)));
        assert!(fast.changes() == 0 && slow.changes() == 0);
        assert_eq!(connection_int(fast, "SELECT v FROM st WHERE id = 10")?, 6);
        assert_eq!(connection_int(slow, "SELECT v FROM st WHERE id = 10")?, 6);
        assert_eq!(connection_int(fast, "SELECT v FROM st WHERE id = 1")?, 5);
        assert_eq!(connection_int(slow, "SELECT v FROM st WHERE id = 1")?, 5);
        // OR REPLACE still runs mu_accepts first.
        let rep_f = fast.exec_params("INSERT OR REPLACE INTO st VALUES(1, 'not-an-int')", &[]);
        let rep_fe = fast.session.pager.err_ext;
        let rep_s = slow.exec_params("INSERT OR REPLACE INTO st VALUES(1, 'not-an-int')", &[]);
        let rep_se = slow.session.pager.err_ext;
        assert!(matches!(rep_f, Err(Error::Constraint)) && matches!(rep_s, Err(Error::Constraint)));
        assert!(rep_fe == EXT_CONSTRAINT_DATATYPE && rep_se == EXT_CONSTRAINT_DATATYPE);
        assert_eq!(connection_int(fast, "SELECT v FROM st WHERE id = 1")?, 5);
        assert_eq!(connection_int(slow, "SELECT v FROM st WHERE id = 1")?, 5);
        // WITHOUT ROWID duplicate PK and STRICT secondary UNIQUE with fresh rowid still type-check first.
        let wr_f = fast.exec_params("INSERT OR IGNORE INTO wst VALUES('a', 'not-an-int')", &[]);
        let wr_fe = fast.session.pager.err_ext;
        let wr_s = slow.exec_params("INSERT OR IGNORE INTO wst VALUES('a', 'not-an-int')", &[]);
        let wr_se = slow.session.pager.err_ext;
        assert!(matches!(wr_f, Err(Error::Constraint)) && matches!(wr_s, Err(Error::Constraint)));
        assert!(wr_fe == EXT_CONSTRAINT_DATATYPE && wr_se == EXT_CONSTRAINT_DATATYPE);
        let uq_f = fast.exec_params(
            "INSERT OR IGNORE INTO ust VALUES(99, 'a', 'not-an-int')",
            &[],
        );
        let uq_fe = fast.session.pager.err_ext;
        let uq_s = slow.exec_params(
            "INSERT OR IGNORE INTO ust VALUES(99, 'a', 'not-an-int')",
            &[],
        );
        let uq_se = slow.session.pager.err_ext;
        assert!(matches!(uq_f, Err(Error::Constraint)) && matches!(uq_s, Err(Error::Constraint)));
        assert!(uq_fe == EXT_CONSTRAINT_DATATYPE && uq_se == EXT_CONSTRAINT_DATATYPE);
        // Self-update still runs STRICT after the rowid probe accepts the same rowid.
        let self_u_f = fast.exec_params(
            "UPDATE OR IGNORE st SET id = 10, v = 'not-an-int' WHERE id = 10",
            &[],
        );
        let self_u_fe = fast.session.pager.err_ext;
        let self_u_s = slow.exec_params(
            "UPDATE OR IGNORE st SET id = 10, v = 'not-an-int' WHERE id = 10",
            &[],
        );
        let self_u_se = slow.session.pager.err_ext;
        assert!(
            matches!(self_u_f, Err(Error::Constraint))
                && matches!(self_u_s, Err(Error::Constraint))
        );
        assert!(self_u_fe == EXT_CONSTRAINT_DATATYPE && self_u_se == EXT_CONSTRAINT_DATATYPE);
        assert!(fast.changes() == 0 && slow.changes() == 0);
        // STRICT + CHECK stays eager: the prefix row rolls back and errors report DATATYPE/CHECK.
        let cst_i_f = fast.exec_params(
            "INSERT OR IGNORE INTO cst VALUES(2, 4), (1, 'not-an-int')",
            &[],
        );
        let cst_i_fe = fast.session.pager.err_ext;
        let cst_i_s = slow.exec_params(
            "INSERT OR IGNORE INTO cst VALUES(2, 4), (1, 'not-an-int')",
            &[],
        );
        let cst_i_se = slow.session.pager.err_ext;
        assert!(
            matches!(cst_i_f, Err(Error::Constraint)) && matches!(cst_i_s, Err(Error::Constraint))
        );
        assert!(cst_i_fe == EXT_CONSTRAINT_DATATYPE && cst_i_se == EXT_CONSTRAINT_DATATYPE);
        assert_eq!(connection_int(fast, "SELECT count(*) FROM cst")?, 2);
        assert_eq!(connection_int(slow, "SELECT count(*) FROM cst")?, 2);
        let cst_u_f = fast.exec_params(
            "UPDATE OR IGNORE cst SET id = 1, v = 'not-an-int' WHERE id = 10",
            &[],
        );
        let cst_u_fe = fast.session.pager.err_ext;
        let cst_u_s = slow.exec_params(
            "UPDATE OR IGNORE cst SET id = 1, v = 'not-an-int' WHERE id = 10",
            &[],
        );
        let cst_u_se = slow.session.pager.err_ext;
        assert!(
            matches!(cst_u_f, Err(Error::Constraint)) && matches!(cst_u_s, Err(Error::Constraint))
        );
        assert!(cst_u_fe == EXT_CONSTRAINT_DATATYPE && cst_u_se == EXT_CONSTRAINT_DATATYPE);
        let cst_c_f = fast.exec_params("INSERT OR FAIL INTO cst VALUES(1, -1)", &[]);
        let cst_c_fe = fast.session.pager.err_ext;
        let cst_c_s = slow.exec_params("INSERT OR FAIL INTO cst VALUES(1, -1)", &[]);
        let cst_c_se = slow.session.pager.err_ext;
        assert!(
            matches!(cst_c_f, Err(Error::Constraint)) && matches!(cst_c_s, Err(Error::Constraint))
        );
        assert!(cst_c_fe == EXT_CONSTRAINT_CHECK && cst_c_se == EXT_CONSTRAINT_CHECK);
        // STRICT + STORED/VIRTUAL generated columns stay eager too.
        let gst_i_f = fast.exec_params(
            "INSERT OR IGNORE INTO gst(id, v) VALUES(1, 'not-an-int')",
            &[],
        );
        let gst_i_fe = fast.session.pager.err_ext;
        let gst_i_s = slow.exec_params(
            "INSERT OR IGNORE INTO gst(id, v) VALUES(1, 'not-an-int')",
            &[],
        );
        let gst_i_se = slow.session.pager.err_ext;
        assert!(
            matches!(gst_i_f, Err(Error::Constraint)) && matches!(gst_i_s, Err(Error::Constraint))
        );
        assert!(gst_i_fe == EXT_CONSTRAINT_DATATYPE && gst_i_se == EXT_CONSTRAINT_DATATYPE);
        let gvst_i_f = fast.exec_params(
            "INSERT OR IGNORE INTO gvst(id, v) VALUES(1, 'not-an-int')",
            &[],
        );
        let gvst_i_fe = fast.session.pager.err_ext;
        let gvst_i_s = slow.exec_params(
            "INSERT OR IGNORE INTO gvst(id, v) VALUES(1, 'not-an-int')",
            &[],
        );
        let gvst_i_se = slow.session.pager.err_ext;
        assert!(
            matches!(gvst_i_f, Err(Error::Constraint))
                && matches!(gvst_i_s, Err(Error::Constraint))
        );
        assert!(gvst_i_fe == EXT_CONSTRAINT_DATATYPE && gvst_i_se == EXT_CONSTRAINT_DATATYPE);
        // NOT NULL runs before the deferred STRICT check on a duplicate rowid.
        let nst_i_f = fast.exec_params(
            "INSERT OR IGNORE INTO nst VALUES(1, NULL, 'not-an-int')",
            &[],
        );
        let nst_i_fe = fast.session.pager.err_ext;
        let nst_i_s = slow.exec_params(
            "INSERT OR IGNORE INTO nst VALUES(1, NULL, 'not-an-int')",
            &[],
        );
        let nst_i_se = slow.session.pager.err_ext;
        assert!(matches!(nst_i_f, Ok(_)) && matches!(nst_i_s, Ok(_)));
        assert!(nst_i_fe == 0 && nst_i_se == 0);
        let nst_n_f =
            fast.exec_params("INSERT OR FAIL INTO nst VALUES(1, NULL, 'not-an-int')", &[]);
        let nst_n_fe = fast.session.pager.err_ext;
        let nst_n_s =
            slow.exec_params("INSERT OR FAIL INTO nst VALUES(1, NULL, 'not-an-int')", &[]);
        let nst_n_se = slow.session.pager.err_ext;
        assert!(
            matches!(nst_n_f, Err(Error::Constraint)) && matches!(nst_n_s, Err(Error::Constraint))
        );
        assert!(nst_n_fe == EXT_CONSTRAINT_NOTNULL && nst_n_se == EXT_CONSTRAINT_NOTNULL);
        // OR ABORT / OR FAIL on a plain STRICT duplicate rowid stop at the primary key.
        let abort_i_f = fast.exec_params("INSERT OR ABORT INTO st VALUES(1, 'not-an-int')", &[]);
        let abort_i_fe = fast.session.pager.err_ext;
        let abort_i_s = slow.exec_params("INSERT OR ABORT INTO st VALUES(1, 'not-an-int')", &[]);
        let abort_i_se = slow.session.pager.err_ext;
        assert!(
            matches!(abort_i_f, Err(Error::Constraint))
                && matches!(abort_i_s, Err(Error::Constraint))
        );
        assert!(abort_i_fe == EXT_CONSTRAINT_PRIMARYKEY && abort_i_se == EXT_CONSTRAINT_PRIMARYKEY);
        let fail_i_f = fast.exec_params("INSERT OR FAIL INTO st VALUES(1, 'not-an-int')", &[]);
        let fail_i_fe = fast.session.pager.err_ext;
        let fail_i_s = slow.exec_params("INSERT OR FAIL INTO st VALUES(1, 'not-an-int')", &[]);
        let fail_i_se = slow.session.pager.err_ext;
        assert!(
            matches!(fail_i_f, Err(Error::Constraint))
                && matches!(fail_i_s, Err(Error::Constraint))
        );
        assert!(fail_i_fe == EXT_CONSTRAINT_PRIMARYKEY && fail_i_se == EXT_CONSTRAINT_PRIMARYKEY);
        // A hidden rowid table reports ROWID conflicts and defers STRICT on OR IGNORE.
        let hr_i_f = fast.exec_params(
            "INSERT OR IGNORE INTO hr(rowid, v) VALUES(1, 'not-an-int')",
            &[],
        );
        let hr_i_fe = fast.session.pager.err_ext;
        let hr_i_s = slow.exec_params(
            "INSERT OR IGNORE INTO hr(rowid, v) VALUES(1, 'not-an-int')",
            &[],
        );
        let hr_i_se = slow.session.pager.err_ext;
        assert!(matches!(hr_i_f, Ok(_)) && matches!(hr_i_s, Ok(_)));
        assert!(hr_i_fe == 0 && hr_i_se == 0);
        let hr_fail_f = fast.exec_params(
            "INSERT OR FAIL INTO hr(rowid, v) VALUES(1, 'not-an-int')",
            &[],
        );
        let hr_fail_fe = fast.session.pager.err_ext;
        let hr_fail_s = slow.exec_params(
            "INSERT OR FAIL INTO hr(rowid, v) VALUES(1, 'not-an-int')",
            &[],
        );
        let hr_fail_se = slow.session.pager.err_ext;
        assert!(
            matches!(hr_fail_f, Err(Error::Constraint))
                && matches!(hr_fail_s, Err(Error::Constraint))
        );
        assert!(hr_fail_fe == EXT_CONSTRAINT_ROWID && hr_fail_se == EXT_CONSTRAINT_ROWID);
        let _ = fast.exec("ROLLBACK")?;
        let _ = slow.exec("ROLLBACK")?;
        // Three OR ROLLBACK transaction-state checks from autocommit.
        assert!(!fast.is_in_transaction() && !slow.is_in_transaction());
        let _ = fast.exec("BEGIN IMMEDIATE")?;
        let _ = slow.exec("BEGIN IMMEDIATE")?;
        assert!(fast.is_in_transaction() && slow.is_in_transaction());
        let orb_c_f = fast.exec_params("INSERT OR ROLLBACK INTO cst VALUES(1, 'not-an-int')", &[]);
        let orb_c_fe = fast.session.pager.err_ext;
        let orb_c_s = slow.exec_params("INSERT OR ROLLBACK INTO cst VALUES(1, 'not-an-int')", &[]);
        let orb_c_se = slow.session.pager.err_ext;
        assert!(
            matches!(orb_c_f, Err(Error::Constraint)) && matches!(orb_c_s, Err(Error::Constraint))
        );
        assert!(orb_c_fe == EXT_CONSTRAINT_DATATYPE && orb_c_se == EXT_CONSTRAINT_DATATYPE);
        assert!(fast.is_in_transaction() && slow.is_in_transaction());
        let _ = fast.exec("ROLLBACK")?;
        let _ = slow.exec("ROLLBACK")?;
        assert!(!fast.is_in_transaction() && !slow.is_in_transaction());
        let _ = fast.exec("BEGIN IMMEDIATE")?;
        let _ = slow.exec("BEGIN IMMEDIATE")?;
        assert!(fast.is_in_transaction() && slow.is_in_transaction());
        let orb_n_f = fast.exec_params(
            "INSERT OR ROLLBACK INTO nst VALUES(1, NULL, 'not-an-int')",
            &[],
        );
        let orb_n_fe = fast.session.pager.err_ext;
        let orb_n_s = slow.exec_params(
            "INSERT OR ROLLBACK INTO nst VALUES(1, NULL, 'not-an-int')",
            &[],
        );
        let orb_n_se = slow.session.pager.err_ext;
        assert!(
            matches!(orb_n_f, Err(Error::Constraint)) && matches!(orb_n_s, Err(Error::Constraint))
        );
        assert!(orb_n_fe == EXT_CONSTRAINT_NOTNULL && orb_n_se == EXT_CONSTRAINT_NOTNULL);
        assert!(!fast.is_in_transaction() && !slow.is_in_transaction());
        let _ = fast.exec("BEGIN IMMEDIATE")?;
        let _ = slow.exec("BEGIN IMMEDIATE")?;
        assert!(fast.is_in_transaction() && slow.is_in_transaction());
        let orb_s_f = fast.exec_params("INSERT OR ROLLBACK INTO st VALUES(1, 'not-an-int')", &[]);
        let orb_s_fe = fast.session.pager.err_ext;
        let orb_s_s = slow.exec_params("INSERT OR ROLLBACK INTO st VALUES(1, 'not-an-int')", &[]);
        let orb_s_se = slow.session.pager.err_ext;
        assert!(
            matches!(orb_s_f, Err(Error::Constraint)) && matches!(orb_s_s, Err(Error::Constraint))
        );
        assert!(orb_s_fe == EXT_CONSTRAINT_PRIMARYKEY && orb_s_se == EXT_CONSTRAINT_PRIMARYKEY);
        assert!(!fast.is_in_transaction() && !slow.is_in_transaction());
        // (b2) Fresh-rowid OR ROLLBACK, multi-row OR FAIL, and trigger parity on st.
        assert_eq!(connection_int(fast, "SELECT count(*) FROM st")?, 2);
        assert_eq!(connection_int(slow, "SELECT count(*) FROM st")?, 2);
        assert_eq!(connection_int(fast, "SELECT v FROM st WHERE id = 1")?, 5);
        assert_eq!(connection_int(fast, "SELECT v FROM st WHERE id = 10")?, 6);
        let _ = fast.exec("BEGIN IMMEDIATE")?;
        let _ = slow.exec("BEGIN IMMEDIATE")?;
        assert!(fast.is_in_transaction() && slow.is_in_transaction());
        let orb_fresh_f =
            fast.exec_params("INSERT OR ROLLBACK INTO st VALUES(2, 'not-an-int')", &[]);
        let orb_fresh_fe = fast.session.pager.err_ext;
        let orb_fresh_s =
            slow.exec_params("INSERT OR ROLLBACK INTO st VALUES(2, 'not-an-int')", &[]);
        let orb_fresh_se = slow.session.pager.err_ext;
        assert!(
            matches!(orb_fresh_f, Err(Error::Constraint))
                && matches!(orb_fresh_s, Err(Error::Constraint))
        );
        assert!(orb_fresh_fe == EXT_CONSTRAINT_DATATYPE && orb_fresh_se == EXT_CONSTRAINT_DATATYPE);
        assert!(fast.is_in_transaction() && slow.is_in_transaction());
        let _ = fast.exec("ROLLBACK")?;
        let _ = slow.exec("ROLLBACK")?;
        assert!(!fast.is_in_transaction() && !slow.is_in_transaction());
        let _ = fast.exec("BEGIN IMMEDIATE")?;
        let _ = slow.exec("BEGIN IMMEDIATE")?;
        let fail_pk_f = fast.exec_params(
            "INSERT OR FAIL INTO st VALUES(2, 4), (1, 'not-an-int')",
            &[],
        );
        let fail_pk_fe = fast.session.pager.err_ext;
        let fail_pk_s = slow.exec_params(
            "INSERT OR FAIL INTO st VALUES(2, 4), (1, 'not-an-int')",
            &[],
        );
        let fail_pk_se = slow.session.pager.err_ext;
        assert!(
            matches!(fail_pk_f, Err(Error::Constraint))
                && matches!(fail_pk_s, Err(Error::Constraint))
        );
        assert!(fail_pk_fe == EXT_CONSTRAINT_PRIMARYKEY && fail_pk_se == EXT_CONSTRAINT_PRIMARYKEY);
        assert!(fast.is_in_transaction() && slow.is_in_transaction());
        assert_eq!(connection_int(fast, "SELECT v FROM st WHERE id = 2")?, 4);
        assert_eq!(connection_int(slow, "SELECT v FROM st WHERE id = 2")?, 4);
        assert_eq!(connection_int(fast, "SELECT count(*) FROM st")?, 3);
        assert_eq!(connection_int(slow, "SELECT count(*) FROM st")?, 3);
        let _ = fast.exec("ROLLBACK")?;
        let _ = slow.exec("ROLLBACK")?;
        let _ = fast.exec("BEGIN IMMEDIATE")?;
        let _ = slow.exec("BEGIN IMMEDIATE")?;
        let fail_dt_f = fast.exec_params(
            "INSERT OR FAIL INTO st VALUES(2, 4), (3, 'not-an-int')",
            &[],
        );
        let fail_dt_fe = fast.session.pager.err_ext;
        let fail_dt_s = slow.exec_params(
            "INSERT OR FAIL INTO st VALUES(2, 4), (3, 'not-an-int')",
            &[],
        );
        let fail_dt_se = slow.session.pager.err_ext;
        assert!(
            matches!(fail_dt_f, Err(Error::Constraint))
                && matches!(fail_dt_s, Err(Error::Constraint))
        );
        assert!(fail_dt_fe == EXT_CONSTRAINT_DATATYPE && fail_dt_se == EXT_CONSTRAINT_DATATYPE);
        assert!(fast.is_in_transaction() && slow.is_in_transaction());
        assert_eq!(connection_int(fast, "SELECT count(*) FROM st")?, 2);
        assert_eq!(connection_int(slow, "SELECT count(*) FROM st")?, 2);
        let _ = fast.exec("ROLLBACK")?;
        let _ = slow.exec("ROLLBACK")?;
        let bi_ddl = "CREATE TABLE st_bi(id INTEGER PRIMARY KEY, v INT) STRICT; INSERT INTO st_bi VALUES(1, 5); CREATE TRIGGER st_bi_tr BEFORE INSERT ON st_bi BEGIN SELECT 1; END";
        let _ = fast.exec(bi_ddl)?;
        let _ = slow.exec(bi_ddl)?;
        let bi_f = fast.exec_params("INSERT OR IGNORE INTO st_bi VALUES(1, 'not-an-int')", &[]);
        let bi_fe = fast.session.pager.err_ext;
        let bi_s = slow.exec_params("INSERT OR IGNORE INTO st_bi VALUES(1, 'not-an-int')", &[]);
        let bi_se = slow.session.pager.err_ext;
        assert!(matches!(bi_f, Err(Error::Constraint)) && matches!(bi_s, Err(Error::Constraint)));
        assert!(bi_fe == EXT_CONSTRAINT_DATATYPE && bi_se == EXT_CONSTRAINT_DATATYPE);
        let biw_ddl = "CREATE TABLE st_biw(id INTEGER PRIMARY KEY, v INT) STRICT; INSERT INTO st_biw VALUES(1, 5); CREATE TRIGGER st_biw_tr BEFORE INSERT ON st_biw WHEN NEW.id = 999 BEGIN SELECT 1; END";
        let _ = fast.exec(biw_ddl)?;
        let _ = slow.exec(biw_ddl)?;
        let biw_f = fast.exec_params("INSERT OR IGNORE INTO st_biw VALUES(1, 'not-an-int')", &[]);
        let biw_fe = fast.session.pager.err_ext;
        let biw_s = slow.exec_params("INSERT OR IGNORE INTO st_biw VALUES(1, 'not-an-int')", &[]);
        let biw_se = slow.session.pager.err_ext;
        assert!(matches!(biw_f, Err(Error::Constraint)) && matches!(biw_s, Err(Error::Constraint)));
        assert!(biw_fe == EXT_CONSTRAINT_DATATYPE && biw_se == EXT_CONSTRAINT_DATATYPE);
        let ai_ddl = "CREATE TABLE st_ai(id INTEGER PRIMARY KEY, v INT) STRICT; CREATE TABLE st_ai_log(n INT); INSERT INTO st_ai VALUES(1, 5); CREATE TRIGGER st_ai_tr AFTER INSERT ON st_ai BEGIN INSERT INTO st_ai_log VALUES(1); END";
        let _ = fast.exec(ai_ddl)?;
        let _ = slow.exec(ai_ddl)?;
        let ai_f = fast.exec_params("INSERT OR IGNORE INTO st_ai VALUES(1, 'not-an-int')", &[]);
        let ai_fe = fast.session.pager.err_ext;
        let ai_s = slow.exec_params("INSERT OR IGNORE INTO st_ai VALUES(1, 'not-an-int')", &[]);
        let ai_se = slow.session.pager.err_ext;
        assert!(matches!(ai_f, Ok(_)) && matches!(ai_s, Ok(_)));
        assert!(ai_fe == 0 && ai_se == 0);
        assert_eq!(connection_int(fast, "SELECT count(*) FROM st_ai_log")?, 0);
        assert_eq!(connection_int(slow, "SELECT count(*) FROM st_ai_log")?, 0);
        assert_eq!(connection_int(fast, "SELECT v FROM st_ai WHERE id = 1")?, 5);
        assert_eq!(connection_int(slow, "SELECT v FROM st_ai WHERE id = 1")?, 5);
        let ai_ab_f = fast.exec_params("INSERT OR ABORT INTO st_ai VALUES(1, 'not-an-int')", &[]);
        let ai_ab_fe = fast.session.pager.err_ext;
        let ai_ab_s = slow.exec_params("INSERT OR ABORT INTO st_ai VALUES(1, 'not-an-int')", &[]);
        let ai_ab_se = slow.session.pager.err_ext;
        assert!(
            matches!(ai_ab_f, Err(Error::Constraint)) && matches!(ai_ab_s, Err(Error::Constraint))
        );
        assert!(ai_ab_fe == EXT_CONSTRAINT_PRIMARYKEY && ai_ab_se == EXT_CONSTRAINT_PRIMARYKEY);
        assert_eq!(connection_int(fast, "SELECT count(*) FROM st_ai_log")?, 0);
        assert_eq!(connection_int(slow, "SELECT count(*) FROM st_ai_log")?, 0);
        // (c) Two references to one 34 MB binding exceed the cumulative 64 MiB raw
        // tuple budget, failing ResourceLimit with nothing written on both paths.
        assert_eq!(
            fd_kind(fast, "INSERT OR IGNORE INTO big VALUES(1, ?1, ?1)")?,
            1
        );
        let _ = fast.exec("BEGIN IMMEDIATE")?;
        let _ = slow.exec("BEGIN IMMEDIATE")?;
        let mut_before_c = fast.session.pager.mutation;
        let slow_before_c = slow.session.pager.mutation;
        let mut pad = vec![b' '; 34_000_000];
        pad[0] = 49;
        fd_expect_reslimit(
            fast,
            slow,
            "INSERT OR IGNORE INTO big VALUES(1, ?1, ?1)",
            &[OwnedVal::Text(pad)],
        )?;
        assert_eq!(
            fast.session.pager.mutation.raw - mut_before_c.raw,
            slow.session.pager.mutation.raw - slow_before_c.raw
        );
        assert!(
            matches!(fast.session.pager.phase, Phase::Editing)
                && matches!(slow.session.pager.phase, Phase::Editing)
        );
        assert!(
            fast.session.pager.edits.levels.len() == 1
                && slow.session.pager.edits.levels.len() == 1
        );
        assert!(fast.changes() == 0 && slow.changes() == 0);
        assert_eq!(
            connection_int(fast, "SELECT a * 10 + b FROM big WHERE id = 1")?,
            0
        );
        assert_eq!(
            connection_int(slow, "SELECT a * 10 + b FROM big WHERE id = 1")?,
            0
        );
        assert_eq!(connection_int(fast, "SELECT count(*) FROM big")?, 1);
        assert_eq!(connection_int(slow, "SELECT count(*) FROM big")?, 1);
        let _ = fast.exec("ROLLBACK")?;
        let _ = slow.exec("ROLLBACK")?;
        // (d) Autocommit fast_auto INSERT OR IGNORE resolves an existing rowid with
        // changes() == 0 and the same counters and row contents as ordinary DML.
        assert_eq!(fd_kind(fast, "INSERT OR IGNORE INTO t2 VALUES(?1, ?2)")?, 1);
        assert!(fast.session.pager.fast_paths && !slow.session.pager.fast_paths);
        let _ = fast.exec("INSERT INTO t2 VALUES(99, 99)")?;
        let _ = slow.exec("INSERT INTO t2 VALUES(99, 99)")?;
        assert!(fast.changes() == 1 && slow.changes() == 1);
        let mut fa = fast.prepare("INSERT OR IGNORE INTO t2 VALUES(?1, ?2)")?;
        let rd: Result<(bool, bool, bool, bool), Error> = 'try_106: {
            let mut fb = match slow.prepare("INSERT OR IGNORE INTO t2 VALUES(?1, ?2)") {
                Ok(v) => v,
                Err(e) => break 'try_106 Err(e),
            };
            let rb: Result<(bool, bool, bool, bool), Error> = 'try_107: {
                let tf = fast.total_changes();
                let ts = slow.total_changes();
                let lf = fast.last_insert_rowid();
                let ls = slow.last_insert_rowid();
                match fd_bind_all(&mut fa, &[OwnedVal::Int(1), OwnedVal::Int(99)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_107 Err(e),
                };
                match fd_bind_all(&mut fb, &[OwnedVal::Int(1), OwnedVal::Int(99)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_107 Err(e),
                };
                let sa = fa.step(fast);
                let ea = fast.session.pager.err_ext;
                let xa = fa.reset(fast);
                let sb = fb.step(slow);
                let eb = slow.session.pager.err_ext;
                let xb = fb.reset(slow);
                let done_ok = matches!(sa, Ok(StepResult::Done))
                    && matches!(sb, Ok(StepResult::Done))
                    && matches!(xa, Ok(_))
                    && matches!(xb, Ok(_));
                let parity_ok = ea == 0
                    && eb == 0
                    && fast.changes() == 0
                    && slow.changes() == 0
                    && fast.total_changes() == tf
                    && slow.total_changes() == ts
                    && fast.total_changes() == slow.total_changes()
                    && fast.last_insert_rowid() == lf
                    && slow.last_insert_rowid() == ls
                    && fast.last_insert_rowid() == slow.last_insert_rowid();
                let val_f = match connection_int(fast, "SELECT v FROM t2 WHERE id = 1") {
                    Ok(v) => v,
                    Err(e) => break 'try_107 Err(e),
                };
                let val_s = match connection_int(slow, "SELECT v FROM t2 WHERE id = 1") {
                    Ok(v) => v,
                    Err(e) => break 'try_107 Err(e),
                };
                let same_ok = match fd_same(
                    fast,
                    slow,
                    "SELECT group_concat(id || ':' || v, '|') FROM (SELECT id, v FROM t2 ORDER BY id)",
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_107 Err(e),
                };
                Ok((done_ok, parity_ok, val_f == 10 && val_s == 10, same_ok))
            };
            match checked_finish(fb, slow) {
                Ok(v) => v,
                Err(e) => break 'try_106 Err(e),
            };
            Ok(match rb {
                Ok(v) => v,
                Err(e) => break 'try_106 Err(e),
            })
        };
        let fin_d = checked_finish(fa, fast);
        let (done_d, parity_d, val_d, same_d) = match rd {
            Ok(v) => v,
            Err(e) => return Err(e.into()),
        };
        if let Err(e) = fin_d {
            return Err(e.into());
        }
        assert!(done_d && parity_d && val_d && same_d);
        assert!(fd_ok(fast)?);
        assert!(fd_ok(slow)?);
        Ok(())
    }
}

#[test]
fn fast_append_ints_shape_edge_cases_fa_put_int_buf_tail_slab_append_leaf_sized_bounds_and_wal_restamp()
-> TestResult {
    // 1. fa_put_int_buf: at <= 88 trailing-zero contract, at > 88 byte loop, and invalid widths.
    let mut buf = [0xaau8; 96];
    assert_eq!(fa_put_int_buf(&mut buf, 0, 0x1234, 2), 2);
    assert_eq!(page_int_inline(&buf[..96], 0, 2, 2), 0x1234);
    for k in 2u64..8 {
        assert_eq!(buf[k as usize], 0);
    }
    assert_eq!(buf[8], 0xaa);
    assert_eq!(fa_put_int_buf(&mut buf, 88, i64::MIN, 8), 96);
    assert_eq!(page_int_inline(&buf[..96], 88, 6, 8), i64::MIN);
    let mut tail = [0x55u8; 96];
    assert_eq!(fa_put_int_buf(&mut tail, 89, 0x0102_0304_0506, 6), 95);
    assert_eq!(page_int_inline(&tail[..96], 89, 5, 6), 0x0102_0304_0506);
    assert_eq!(tail[95], 0x55);
    assert_eq!(fa_put_int_buf(&mut tail, 90, -0x0102_0304_0506, 6), 96);
    assert_eq!(page_int_inline(&tail[..96], 90, 5, 6), -0x0102_0304_0506);
    assert_eq!(fa_put_int_buf(&mut tail, 92, i32::MIN as i64, 4), 96);
    assert_eq!(page_int_inline(&tail[..96], 92, 4, 4), i32::MIN as i64);
    assert_eq!(fa_put_int_buf(&mut tail, 93, -500_000, 3), 96);
    assert_eq!(page_int_inline(&tail[..96], 93, 3, 3), -500_000);
    assert_eq!(fa_put_int_buf(&mut tail, 94, -1234, 2), 96);
    assert_eq!(page_int_inline(&tail[..96], 94, 2, 2), -1234);
    assert_eq!(fa_put_int_buf(&mut tail, 95, -7, 1), 96);
    assert_eq!(page_int_inline(&tail[..96], 95, 1, 1), -7);
    assert_eq!(fa_put_int_buf(&mut tail, 0, 1, 0), 0);
    assert_eq!(fa_put_int_buf(&mut tail, 0, 1, 9), 0);
    assert_eq!(fa_put_int_buf(&mut tail, 91, 1, 6), 91);
    assert_eq!(fa_put_int_buf(&mut tail, 89, 1, 8), 89);
    // 2. slab_append_leaf_sized rejects nbyte < 4 and cell_len > nbyte without mutating the slab.
    let zeros = [0u8; 512];
    let mut slab = Bytes::new();
    slab.extend_from_slice(&zeros[..512]);
    let payload = *b"\x02\x08";
    assert!(matches!(
        slab_append_leaf_sized(&mut slab, 0, 0, 512, 508, 8, 1, 1, &payload, 3, 3),
        Err(Error::Corrupt)
    ));
    assert!(&slab == &zeros[..512]);
    assert!(matches!(
        slab_append_leaf_sized(&mut slab, 0, 0, 512, 508, 8, 1, 1, &payload, 5, 4),
        Err(Error::Corrupt)
    ));
    assert!(&slab == &zeros[..512]);
    slab_append_leaf_sized(&mut slab, 0, 0, 512, 508, 8, 1, 1, &payload, 4, 4)?;
    assert_eq!(load_u16_be(&slab, 3), 1);
    assert_eq!(load_u16_be(&slab, 5), 508);
    assert_eq!(load_u16_be(&slab, 8), 508);
    // 3. fast_int_slot_masks and FastInsert.IntShape builder edge cases.
    assert!(fast_int_slot_masks(&[], 2) == Some((0, 0)));
    let mixed: [Field; 3] = [
        Field::NullAlias,
        Field::Column(ColumnId { raw: 1 }),
        Field::Rowid,
    ];
    assert!(fast_int_slot_masks(&mixed[..3], 3) == Some((1, 4)));
    assert!(matches!(fast_int_slot_masks(&mixed[..3], 2), None));
    let swapped: [Field; 2] = [
        Field::Column(ColumnId { raw: 1 }),
        Field::Column(ColumnId { raw: 0 }),
    ];
    assert!(matches!(fast_int_slot_masks(&swapped[..2], 2), None));
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fi_shape", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA journal_mode=WAL; CREATE TABLE ta(id INTEGER PRIMARY KEY, v INT); CREATE TABLE tp(a INT, b INT); CREATE TABLE tt(a INT, b TEXT); CREATE TABLE tr(a INT, b REAL); CREATE TABLE ts(a INT, b INT) STRICT; CREATE TABLE t9(c1 INT, c2 INT, c3 INT, c4 INT, c5 INT, c6 INT, c7 INT, c8 INT, c9 INT);")?;
        fresh_catalog(&mut db.session)?;
        let Some(cat) = &db.session.catalog else {
            return Err(Error::Corrupt.into());
        };
        let Some(ta_i) = cat.schema.table_index("ta") else {
            return Err(Error::NotFound.into());
        };
        let Some(tp_i) = cat.schema.table_index("tp") else {
            return Err(Error::NotFound.into());
        };
        let ta_id = TableId { raw: ta_i as u32 };
        let tp_id = TableId { raw: tp_i as u32 };
        // Alias table: valid [.Rowid, .Column(1)], rejected duplicate targets and alias without .Rowid.
        let ok_ins = InsertProgram {
            target: ChangeTarget::Table(ta_id),
            policy: None,
            targets: vec![Target::Rowid, Target::Column(ColumnId { raw: 1 })],
            input: InsertSource::Values,
            returning: None,
            tuples: ValueList {
                fields: vec![
                    ValueField::Slot(ParamId { raw: 0 }),
                    ValueField::Slot(ParamId { raw: 1 }),
                ],
                expressions: Vec::new(),
            },
            upsert: None,
            suffix_bytes: 0,
        };
        let Some(ok_shape) = fast_insert_int_shape(cat, ta_id, &ok_ins) else {
            return Err(Error::Corrupt.into());
        };
        assert!(
            ok_shape.ncols == 2
                && ok_shape.alias_col == Some(0)
                && ok_shape.null_alias_mask == 1
                && ok_shape.rowid_mask == 0
        );
        assert!(ok_shape.primary == cat.tables[ta_i as usize].primary);
        let no_rowid_ins = InsertProgram {
            target: ChangeTarget::Table(ta_id),
            policy: None,
            targets: vec![
                Target::Column(ColumnId { raw: 0 }),
                Target::Column(ColumnId { raw: 1 }),
            ],
            input: InsertSource::Values,
            returning: None,
            tuples: ValueList {
                fields: vec![
                    ValueField::Slot(ParamId { raw: 0 }),
                    ValueField::Slot(ParamId { raw: 1 }),
                ],
                expressions: Vec::new(),
            },
            upsert: None,
            suffix_bytes: 0,
        };
        assert!(matches!(
            fast_insert_int_shape(cat, ta_id, &no_rowid_ins),
            None
        ));
        let dup_ins = InsertProgram {
            target: ChangeTarget::Table(tp_id),
            policy: None,
            targets: vec![
                Target::Column(ColumnId { raw: 0 }),
                Target::Column(ColumnId { raw: 0 }),
            ],
            input: InsertSource::Values,
            returning: None,
            tuples: ValueList {
                fields: vec![
                    ValueField::Slot(ParamId { raw: 0 }),
                    ValueField::Slot(ParamId { raw: 1 }),
                ],
                expressions: Vec::new(),
            },
            upsert: None,
            suffix_bytes: 0,
        };
        assert!(matches!(fast_insert_int_shape(cat, tp_id, &dup_ins), None));
        let bad_rowid_ins = InsertProgram {
            target: ChangeTarget::Table(tp_id),
            policy: None,
            targets: vec![Target::Rowid, Target::Column(ColumnId { raw: 1 })],
            input: InsertSource::Values,
            returning: None,
            tuples: ValueList {
                fields: vec![
                    ValueField::Slot(ParamId { raw: 0 }),
                    ValueField::Slot(ParamId { raw: 1 }),
                ],
                expressions: Vec::new(),
            },
            upsert: None,
            suffix_bytes: 0,
        };
        assert!(matches!(
            fast_insert_int_shape(cat, tp_id, &bad_rowid_ins),
            None
        ));
        // Slot >= 256, literal, TEXT, REAL, STRICT, and 9-column plans leave int_shape as .None.
        let mut st_hi = db.prepare("INSERT INTO tp VALUES(?1, ?257)")?;
        let hi_run = 'try_108: {
            let Some(FastDml::Insert(fi)) = &st_hi.plan.fast else {
                break 'try_108 Err(Error::Corrupt);
            };
            assert!(matches!(fi.int_shape, None));
            match st_hi.bind(1, &OwnedVal::Int(11)) {
                Ok(v) => v,
                Err(e) => break 'try_108 Err(e),
            };
            match st_hi.bind(257, &OwnedVal::Int(22)) {
                Ok(v) => v,
                Err(e) => break 'try_108 Err(e),
            };
            assert!(
                (match st_hi.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_108 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(st_hi, db)?;
        if let Err(e) = hi_run {
            return Err(e.into());
        }
        assert_eq!(connection_int(db, "SELECT b FROM tp WHERE a = 11")?, 22);
        let no_shape_sql = [
            "INSERT INTO tp VALUES(?1, 7)",
            "INSERT INTO tt VALUES(?1, ?2)",
            "INSERT INTO tr VALUES(?1, ?2)",
            "INSERT INTO ts VALUES(?1, ?2)",
            "INSERT INTO t9 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        ];
        for &sql in no_shape_sql.iter() {
            let st = db.prepare(sql)?;
            let is_none =
                matches!(&st.plan.fast, Some(FastDml::Insert(fi)) if matches!(fi.int_shape, None));
            checked_finish(st, db)?;
            assert!(is_none);
        }
        // 4. WAL publication advances schema_epoch and ss_restamp updates the catalog
        // to match while keeping Statement.plan.stamp valid; subsequent DDL bumps the
        // stamp, rebinds the statement, and populates the new index.
        let mut st_wal = db.prepare("INSERT INTO ta VALUES(?1, ?2)")?;
        let wal_run = 'try_109: {
            let Some(FastDml::Insert(fi)) = &st_wal.plan.fast else {
                break 'try_109 Err(Error::Corrupt);
            };
            assert!(matches!(fi.int_shape, Some(_)));
            let stamp0 = st_wal.plan.stamp;
            let epoch0 = db.session.pager.schema_epoch;
            for id in 1..6i64 {
                match st_wal.bind(1, &OwnedVal::Int(id)) {
                    Ok(v) => v,
                    Err(e) => break 'try_109 Err(e),
                };
                match st_wal.bind(2, &OwnedVal::Int(id * 10)) {
                    Ok(v) => v,
                    Err(e) => break 'try_109 Err(e),
                };
                assert!(
                    (match st_wal.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_109 Err(e),
                    }) == StepResult::Done
                );
                assert!(catalog_current(&db.session));
                match st_wal.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_109 Err(e),
                };
            }
            assert!(db.session.pager.schema_epoch.raw != epoch0.raw);
            assert!(st_wal.plan.stamp == stamp0);
            assert!(matches!(db.session.insert.mark, Some(_)));
            let _ = match db.exec("CREATE INDEX ta_v ON ta(v)") {
                Ok(v) => v,
                Err(e) => break 'try_109 Err(e),
            };
            match st_wal.bind(1, &OwnedVal::Int(6)) {
                Ok(v) => v,
                Err(e) => break 'try_109 Err(e),
            };
            match st_wal.bind(2, &OwnedVal::Int(60)) {
                Ok(v) => v,
                Err(e) => break 'try_109 Err(e),
            };
            assert!(
                (match st_wal.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_109 Err(e),
                }) == StepResult::Done
            );
            assert!(st_wal.plan.stamp != stamp0);
            Ok(())
        };
        checked_finish(st_wal, db)?;
        if let Err(e) = wal_run {
            return Err(e.into());
        }
        assert_eq!(connection_int(db, "SELECT count(*) FROM ta")?, 6);
        assert_eq!(
            connection_int(db, "SELECT id FROM ta INDEXED BY ta_v WHERE v = 60")?,
            6
        );
        assert!(fd_ok(db)?);
        Ok(())
    }
}
