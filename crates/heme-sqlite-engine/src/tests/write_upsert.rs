use super::*;

#[test]
fn upsert_arbitrates_every_values_row_preserves_stored_spelling_and_freezes_select_input()
-> TestResult {
    let tmp = TempDir::with_prefix("upsert")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let seed = "CREATE TABLE u(i INTEGER PRIMARY KEY,k TEXT COLLATE NOCASE UNIQUE,v INT CHECK(v>=0));INSERT INTO u VALUES(1,'a',3),(2,'b',7)";
    let edits = "INSERT INTO u AS dst VALUES(3,'A',5),(4,'c',6),(5,'b',0) ON CONFLICT(k) DO UPDATE SET v=dst.v+excluded.v WHERE excluded.v>0 RETURNING i,k,v;INSERT INTO u VALUES(9,'A',8),(2,'d',9) ON CONFLICT(i) DO UPDATE SET v=excluded.v ON CONFLICT DO NOTHING;INSERT INTO u SELECT 10,'C',2 WHERE true ON CONFLICT(k) DO UPDATE SET v=excluded.v+v";
    assert_eq!(
        &*mt_run(
            dir,
            &Str::from(format!("{seed};{edits};SELECT i,k,v FROM u ORDER BY i"))
        )?,
        "1\ta\t8\n4\tc\t6\n1\ta\t8\n2\tb\t9\n4\tc\t8\n"
    );
    let select = "INSERT INTO u SELECT i+20,k,i FROM u WHERE true ORDER BY i ON CONFLICT(k) DO UPDATE SET i=excluded.i,v=v+excluded.v RETURNING i,v";
    assert_eq!(&*mt_run(dir, select)?, "21\t9\n22\t11\n24\t12\n");
    let cache = "INSERT INTO u VALUES(23,'A',2) ON CONFLICT(k) DO NOTHING RETURNING v;INSERT INTO u VALUES(25,'A',5) ON CONFLICT(k) DO UPDATE SET v=v+excluded.v RETURNING v;INSERT INTO u VALUES(25,'A',1),(26,'A',2) ON CONFLICT(k) DO UPDATE SET v=v+excluded.v RETURNING v";
    assert_eq!(&*mt_run(dir, cache)?, "14\n15\n17\n");
    Ok(())
}

#[test]
fn upsert_arm_order_chooses_the_actual_conflicting_tree_not_the_first_primary_hit() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE u(id INTEGER PRIMARY KEY,k TEXT UNIQUE);INSERT INTO u VALUES(1,'a'),(2,'b')")?;
        let a = "ON CONFLICT(k) DO UPDATE SET k='d'";
        let b = "ON CONFLICT(id) DO UPDATE SET k='c'";
        let prefix = "INSERT INTO u VALUES(1,'b')";
        let _ = db.exec(&Str::from(format!("BEGIN;{prefix} {a} {b}")))?;
        assert_eq!(connection_int(db, "SELECT id FROM u WHERE k='d'")?, 2);
        assert_eq!(connection_int(db, "SELECT id FROM u WHERE k='a'")?, 1);
        let _ = db.exec(&Str::from(format!("ROLLBACK;{prefix} {b} {a}")))?;
        assert_eq!(connection_int(db, "SELECT id FROM u WHERE k='c'")?, 1);
        assert_eq!(connection_int(db, "SELECT id FROM u WHERE k='b'")?, 2);
        let _ =
            db.exec("INSERT OR REPLACE INTO u VALUES(1,'b') ON CONFLICT(k) DO UPDATE SET id=10")?;
        assert_eq!(connection_int(db, "SELECT sum(id) FROM u")?, 11);
        Ok(())
    }
}

#[test]
fn upsert_prepared_scoped_slots_rebind_independently_of_values_and_returning() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE u(i INTEGER PRIMARY KEY,k TEXT UNIQUE,v INT DEFAULT '41',tag);INSERT INTO u(i,k) VALUES(1,'a')")?;
        let mut st = db.prepare("INSERT INTO u AS dst(i,k) VALUES(?2,'a') ON CONFLICT(k) DO UPDATE SET v=excluded.v+?,tag=? WHERE ? AND dst.i=1 RETURNING i,v,tag,?1,?")?;
        let run = 'try_1: {
            assert_eq!(st.parameter_count(), 6);
            match st.bind(1, &OwnedVal::Blob(vec![1, 0, 1])) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(5)) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match st.bind(3, &OwnedVal::Text(vec![49])) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match st.bind(4, &OwnedVal::Text(vec![65, 0, 66])) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match st.bind(5, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match st.bind(6, &OwnedVal::Int(42)) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }) == 1
            );
            assert!(
                (match test_integer(&st, 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == 42
                    && (match test_integer(&st, 4) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }) == 42
            );
            assert!(
                text_is(
                    match st.column(2) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    },
                    b"A\0B"
                ) && blob_is(
                    match st.column(3) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    },
                    &[1, 0, 1]
                )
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
            match st.bind(3, &OwnedVal::Int(10)) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match st.bind(4, &OwnedVal::Blob(Vec::new())) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match st.bind(5, &OwnedVal::Int(0)) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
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
            match st.bind(5, &OwnedVal::Null) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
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
            match st.bind(5, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }) == 51
                    && blob_is(
                        match st.column(2) {
                            Ok(v) => v,
                            Err(e) => break 'try_1 Err(e),
                        },
                        b""
                    )
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match st.clear_bindings() {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match st.bind(5, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == StepResult::Row
                    && null_cell(match st.column(1) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    })
                    && null_cell(match st.column(2) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    })
            );
            assert_eq!(db.session.pager.observed.compiles, 1);
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        assert_eq!(
            connection_int(db, "SELECT count(*) FROM u WHERE tag IS NULL")?,
            1
        );
        Ok(())
    }
}

#[test]
fn upsert_do_update_abort_discards_earlier_edits_and_returning_but_not_the_outer_transaction()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE u(i INTEGER PRIMARY KEY,k TEXT UNIQUE,v INT NOT NULL CHECK(v>0));INSERT INTO u VALUES(1,'a',1),(2,'b',2);BEGIN;INSERT INTO u VALUES(3,'p',3)")?;
        let mut st = db.prepare("INSERT OR IGNORE INTO u VALUES(4,'d',4),(5,'a',5) ON CONFLICT(k) DO UPDATE SET k=?1 RETURNING i")?;
        let run = 'try_2: {
            match st.bind(1, &OwnedVal::Text(vec![98])) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            assert!(matches!(st.step(db), Err(Error::Constraint)));
            assert!(matches!(st.reset(db), Err(Error::Constraint)));
            assert_eq!(
                match connection_int(db, "SELECT sum(i) FROM u") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                },
                6
            );
            match st.bind(1, &OwnedVal::Text(vec![99])) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == 4
            );
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == 1
            );
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        for &bad in ["NULL", "-1"].iter() {
            assert!(matches!(
                db.exec(&Str::from(format!(
                    "INSERT INTO u VALUES(2,'b',{bad}) ON CONFLICT DO NOTHING"
                ))),
                Err(Error::Constraint)
            ));
        }
        let _ = db.exec("COMMIT")?;
        assert_eq!(connection_int(db, "SELECT sum(i) FROM u")?, 10);
        assert_eq!(connection_int(db, "SELECT i FROM u WHERE k='c'")?, 1);
        Ok(())
    }
}

#[test]
fn upsert_matches_composite_key_identities_collations_nulls_and_without_rowid_locators()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE u(k TEXT COLLATE NOCASE,b INT,v INT UNIQUE,PRIMARY KEY(k DESC,b)) WITHOUT ROWID;INSERT INTO u VALUES('a',1,8),('b',1,NULL)")?;
        let _ = db.exec("INSERT INTO u VALUES('A',1,5),('c',2,NULL) ON CONFLICT(b,k COLLATE NOCASE) DO UPDATE SET v=excluded.v+v")?;
        assert_eq!(connection_int(db, "SELECT v FROM u WHERE k='a'")?, 13);
        assert_eq!(
            connection_int(db, "SELECT count(*) FROM u WHERE v IS NULL")?,
            2
        );
        assert!(
            statement_run(
                db,
                "INSERT INTO u VALUES('d',3,13) ON CONFLICT(v) DO UPDATE SET k=excluded.k,b=excluded.b,v=b"
            )? == StepResult::Done
        );
        assert_eq!(
            connection_int(db, "SELECT b FROM u WHERE k='d' AND v=1")?,
            3
        );
        assert!(matches!(
            prepare_error(
                db,
                "INSERT INTO u VALUES('a',1,1) ON CONFLICT(k COLLATE BINARY,b) DO NOTHING"
            ),
            Some(_)
        ));
        assert!(matches!(
            prepare_error(
                db,
                "INSERT INTO u VALUES('a',1,1) ON CONFLICT(rowid) DO NOTHING"
            ),
            Some(_)
        ));
        Ok(())
    }
}

#[test]
fn upsert_rejects_unmatched_targets_ambiguous_select_and_escaped_registers_at_prepare() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE u(id INTEGER PRIMARY KEY,k TEXT UNIQUE,v INT)")?;
        for &tail in [
            "(bad) DO NOTHING",
            "(v) DO NOTHING",
            "(k,k) DO NOTHING",
            "(id COLLATE binary) DO NOTHING",
            "DO NOTHING ON CONFLICT(k) DO NOTHING",
            "(k) WHERE missing DO NOTHING",
            "DO UPDATE SET v=other.v",
            "(k) DO UPDATE SET v=u.v",
            "(k) DO UPDATE SET v=excluded.bad",
            "DO NOTHING RETURNING excluded.v",
        ]
        .iter()
        {
            assert!(matches!(
                prepare_error(
                    db,
                    &Str::from(format!(
                        "INSERT INTO u AS dst VALUES(1,'x',1) ON CONFLICT {tail}"
                    ))
                ),
                Some(_)
            ));
        }
        assert!(matches!(
            prepare_error(
                db,
                "INSERT INTO u SELECT * FROM u ON CONFLICT(k) DO NOTHING"
            ),
            Some(_)
        ));
        assert!(
            statement_run(
                db,
                "INSERT INTO u SELECT * FROM u WHERE true ON CONFLICT(k) DO NOTHING"
            )? == StepResult::Done
        );
        assert!(
            statement_run(
                db,
                "INSERT INTO u VALUES(1,'x',1) ON CONFLICT(rowid) DO NOTHING"
            )? == StepResult::Done
        );
        Ok(())
    }
}

#[test]
fn upsert_neither_updates_nor_ignores_an_unproved_missing_or_misdirected_unique_entry() -> TestResult
{
    for &mode in ["NOTHING", "UPDATE SET id=3"].iter() {
        for &missing in [false, true].iter() {
            let tmp = TempDir::with_prefix("upsert-proof")?;
            let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
            let tmp = &mut *tmp_scope;
            let dir = tmp.path();
            assert_eq!(
                &*mt_run(
                    dir,
                    "CREATE TABLE t(id INTEGER PRIMARY KEY,k INT UNIQUE);INSERT INTO t VALUES(1,10),(2,20)"
                )?,
                ""
            );
            if missing {
                mt_break(dir, 10, 1, None)?;
            } else {
                mt_break(dir, 10, 1, Some((10, 2)))?;
            }
            assert!(matches!(
                mt_fails(
                    dir,
                    &Str::from(format!(
                        "INSERT INTO t VALUES(4,10) ON CONFLICT(k) DO {mode} RETURNING id"
                    ))
                )?,
                Error::Corrupt
            ));
            assert_eq!(ss_t_out(dir)?, 0);
            assert_eq!(
                &*mt_run(dir, "SELECT id,k FROM t ORDER BY id")?,
                "1\t10\n2\t20\n"
            );
        }
    }
    Ok(())
}

pub fn real_bits_is(value: &OwnedVal, expected: f64) -> bool {
    match value {
        OwnedVal::Real(f) => (*f).to_bits() == expected.to_bits(),
        _ => false,
    }
}

#[test]
fn upsert_rowid_fast_path_covers_literals_params_affinity_overflow_null_nan_0_0_text_and_blob()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "CREATE TABLE u(id INTEGER PRIMARY KEY, n INT DEFAULT 0, r REAL, s TEXT, b BLOB, opt)",
        )?;
        // Single-row no-conflict insert and default column.
        let _ = db.exec("INSERT INTO u(id, n, r, s, b) VALUES(1, 10, 2, 'hi', X'0102') ON CONFLICT(id) DO UPDATE SET n = n + 1")?;
        assert_eq!(connection_int(db, "SELECT n FROM u WHERE id = 1")?, 10);
        // Excluded column, target arithmetic, literal, text, blob copy.
        let _ = db.exec("INSERT INTO u(id, n, r, s, b) VALUES(1, 5, 3, 'bye', X'AABB') ON CONFLICT(id) DO UPDATE SET n = n + excluded.n, r = r + 1, s = excluded.s, b = excluded.b")?;
        let q1 = db.query("SELECT n, r, s, b, typeof(r) FROM u WHERE id = 1")?;
        assert!(matches!(q1.rows[0].vals[0], OwnedVal::Int(15)));
        assert!(real_bits_is(&q1.rows[0].vals[1], 3.0));
        assert!(text_is(&q1.rows[0].vals[2], b"bye"));
        assert!(blob_is(&q1.rows[0].vals[3], &[0xAA, 0xBB]));
        assert!(text_is(&q1.rows[0].vals[4], b"real"));
        // Literal assignment and NULL propagation.
        let _ = db.exec("INSERT INTO u(id, n) VALUES(1, NULL) ON CONFLICT(id) DO UPDATE SET n = n + excluded.n, s = 'lit'")?;
        let q2 = db.query("SELECT n, s FROM u WHERE id = 1")?;
        assert!(null_cell(&q2.rows[0].vals[0]));
        assert!(text_is(&q2.rows[0].vals[1], b"lit"));
        // i64::MAX + 1 overflows to REAL matching SQLite.
        let _ = db.exec("INSERT INTO u(id, n) VALUES(2, 9223372036854775807) ON CONFLICT(id) DO UPDATE SET n = n + 1")?;
        let _ =
            db.exec("INSERT INTO u(id, n) VALUES(2, 0) ON CONFLICT(id) DO UPDATE SET n = n + 1")?;
        let q3 = db.query("SELECT n, typeof(n) FROM u WHERE id = 2")?;
        assert!(real_bits_is(&q3.rows[0].vals[0], 9223372036854775808.0));
        assert!(text_is(&q3.rows[0].vals[1], b"real"));
        // Bound parameters including NaN -> NULL and -0.0 sign preservation.
        let mut st = db.prepare("INSERT INTO u(id, opt, r) VALUES(?1, 1, 1.0) ON CONFLICT(id) DO UPDATE SET opt = ?2, r = ?3")?;
        let run = 'try_3: {
            match st.bind(1, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            match st.bind(2, &OwnedVal::Real(0.0 / 0.0)) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            match st.bind(3, &OwnedVal::Real(-0.0)) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            match st.bind(1, &OwnedVal::Int(3)) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(99)) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            match st.bind(3, &OwnedVal::Real(1.5)) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        let q4 = db.query("SELECT opt, r FROM u WHERE id = 2")?;
        assert!(null_cell(&q4.rows[0].vals[0]));
        if let OwnedVal::Real(negz) = &q4.rows[0].vals[1] {
            assert_eq!((*negz).to_bits(), (-0.0f64).to_bits());
        } else {
            assert!(false);
        }
        assert_eq!(connection_int(db, "SELECT opt FROM u WHERE id = 3")?, 1);
        // DO NOTHING leaves row untouched.
        let _ =
            db.exec("INSERT INTO u(id, n, s) VALUES(1, 777, 'nope') ON CONFLICT(id) DO NOTHING")?;
        let q5 = db.query("SELECT n, s FROM u WHERE id = 1")?;
        assert!(null_cell(&q5.rows[0].vals[0]));
        assert!(text_is(&q5.rows[0].vals[1], b"lit"));
        Ok(())
    }
}

#[test]
fn upsert_simultaneous_assignments_rowid_alias_update_where_predicate_and_generated_columns()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE u(id INTEGER PRIMARY KEY, a INT, b INT, g INT GENERATED ALWAYS AS (a * 10 + b) STORED, v INT GENERATED ALWAYS AS (a - b) VIRTUAL)")?;
        let _ = db.exec("INSERT INTO u(id, a, b) VALUES(1, 2, 7),(2, 4, 9)")?;
        // Simultaneous swap.
        let _ = db.exec("INSERT INTO u(id, a, b) VALUES(1, 100, 200) ON CONFLICT(id) DO UPDATE SET a = b, b = a")?;
        let q1 = db.query("SELECT a, b, g, v FROM u WHERE id = 1")?;
        assert!(matches!(q1.rows[0].vals[0], OwnedVal::Int(7)));
        assert!(matches!(q1.rows[0].vals[1], OwnedVal::Int(2)));
        assert!(matches!(q1.rows[0].vals[2], OwnedVal::Int(72)));
        assert!(matches!(q1.rows[0].vals[3], OwnedVal::Int(5)));
        // Simultaneous excluded + old target.
        let _ = db.exec("INSERT INTO u(id, a, b) VALUES(1, 5, 0) ON CONFLICT(id) DO UPDATE SET a = excluded.a, b = a")?;
        let q2 = db.query("SELECT a, b, g, v FROM u WHERE id = 1")?;
        assert!(matches!(q2.rows[0].vals[0], OwnedVal::Int(5)));
        assert!(matches!(q2.rows[0].vals[1], OwnedVal::Int(7)));
        assert!(matches!(q2.rows[0].vals[2], OwnedVal::Int(57)));
        assert!(matches!(q2.rows[0].vals[3], OwnedVal::Int(-2)));
        // WHERE predicate true and false (including modulo and comparisons).
        let _ = db.exec("INSERT INTO u(id, a, b) VALUES(1, 9, 1) ON CONFLICT(id) DO UPDATE SET a = excluded.a WHERE a % 2 = 0")?;
        assert_eq!(connection_int(db, "SELECT a FROM u WHERE id = 1")?, 5);
        let _ = db.exec("INSERT INTO u(id, a, b) VALUES(2, 6, 1) ON CONFLICT(id) DO UPDATE SET a = excluded.a WHERE a % 2 = 0")?;
        let q3 = db.query("SELECT a, g FROM u WHERE id = 2")?;
        assert!(matches!(q3.rows[0].vals[0], OwnedVal::Int(6)));
        assert!(matches!(q3.rows[0].vals[1], OwnedVal::Int(69)));
        // Rowid-alias update moves the row and keeps generated columns accurate.
        let _ = db.exec("INSERT INTO u(id, a, b) VALUES(1, 0, 0) ON CONFLICT(id) DO UPDATE SET id = id + 10, b = b + 1")?;
        assert_eq!(
            connection_int(db, "SELECT count(*) FROM u WHERE id = 1")?,
            0
        );
        let q4 = db.query("SELECT a, b, g, v FROM u WHERE id = 11")?;
        assert!(matches!(q4.rows[0].vals[0], OwnedVal::Int(5)));
        assert!(matches!(q4.rows[0].vals[1], OwnedVal::Int(8)));
        assert!(matches!(q4.rows[0].vals[2], OwnedVal::Int(58)));
        assert!(matches!(q4.rows[0].vals[3], OwnedVal::Int(-3)));
        Ok(())
    }
}

#[test]
fn upsert_multi_unique_primary_vs_secondary_selection_without_rowid_and_large_payload_fallback()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE u(id INTEGER PRIMARY KEY, k TEXT UNIQUE, v INT NOT NULL CHECK(v >= 0), pad TEXT)")?;
        let _ = db.exec("INSERT INTO u VALUES(1, 'a', 10, 'p1'),(2, 'b', 20, 'p2')")?;
        // Secondary UNIQUE conflict with non-indexed column update (dependent_indexes empty).
        let _ = db.exec(
            "INSERT INTO u VALUES(99, 'a', 5, 'x') ON CONFLICT(k) DO UPDATE SET v = v + excluded.v",
        )?;
        assert_eq!(connection_int(db, "SELECT id FROM u WHERE k = 'a'")?, 1);
        assert_eq!(connection_int(db, "SELECT v FROM u WHERE k = 'a'")?, 15);
        // Primary conflict when secondary misses (saved_payload avoids re-seek).
        let _ = db.exec(
            "INSERT INTO u VALUES(1, 'z', 3, 'x') ON CONFLICT(id) DO UPDATE SET v = v + excluded.v",
        )?;
        let q1 = db.query("SELECT k, v, pad FROM u WHERE id = 1")?;
        assert!(text_is(&q1.rows[0].vals[0], b"a"));
        assert!(matches!(q1.rows[0].vals[1], OwnedVal::Int(18)));
        assert!(text_is(&q1.rows[0].vals[2], b"p1"));
        // Multi-unique: both primary (id=1) and secondary (k='b', row 2) conflict; primary arm wins and reads row 1 (not stale row 2).
        let _ = db.exec("INSERT INTO u VALUES(1, 'b', 4, 'x') ON CONFLICT(id) DO UPDATE SET v = v + excluded.v ON CONFLICT(k) DO NOTHING")?;
        assert_eq!(connection_int(db, "SELECT v FROM u WHERE id = 1")?, 22);
        assert_eq!(connection_int(db, "SELECT v FROM u WHERE id = 2")?, 20);
        // Multi-unique: secondary arm listed first wins and reads row 2 (not row 1).
        let _ = db.exec("INSERT INTO u VALUES(1, 'b', 6, 'x') ON CONFLICT(k) DO UPDATE SET v = v + excluded.v ON CONFLICT(id) DO NOTHING")?;
        assert_eq!(connection_int(db, "SELECT v FROM u WHERE id = 1")?, 22);
        assert_eq!(connection_int(db, "SELECT v FROM u WHERE id = 2")?, 26);
        // Multi-unique: catch-all picks first hit in unique_order (primary row 1).
        let _ =
            db.exec("INSERT INTO u VALUES(1, 'b', 1, 'x') ON CONFLICT DO UPDATE SET v = v + 100")?;
        assert_eq!(connection_int(db, "SELECT v FROM u WHERE id = 1")?, 122);
        assert_eq!(connection_int(db, "SELECT v FROM u WHERE id = 2")?, 26);
        // Secondary UNIQUE conflict raised by DO UPDATE fails ABORT.
        assert!(matches!(
            db.exec("INSERT INTO u VALUES(1, 'c', 1, 'x') ON CONFLICT(id) DO UPDATE SET k = 'b'"),
            Err(Error::Constraint)
        ));
        assert_eq!(connection_int(db, "SELECT v FROM u WHERE id = 1")?, 122);
        // CHECK constraint on updated row fails ABORT even when dependent_indexes is empty.
        assert!(matches!(
            db.exec("INSERT INTO u VALUES(1, 'c', 1, 'x') ON CONFLICT(id) DO UPDATE SET v = -5"),
            Err(Error::Constraint)
        ));
        assert_eq!(connection_int(db, "SELECT v FROM u WHERE id = 1")?, 122);
        // Row payload larger than 4096 bytes exercises mu_load fallback on multi-unique primary hit.
        let big = vec![65; 5000];
        let mut st = db.prepare(
            "INSERT INTO u VALUES(?1, ?2, ?3, ?4) ON CONFLICT(id) DO UPDATE SET v = v + excluded.v",
        )?;
        let run = 'try_4: {
            match st.bind(1, &OwnedVal::Int(10)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(2, &OwnedVal::Text(vec![109])) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(3, &OwnedVal::Int(5)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(4, &OwnedVal::Text(big.clone())) {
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
            match st.bind(1, &OwnedVal::Int(10)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(2, &OwnedVal::Text(vec![110])) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(3, &OwnedVal::Int(7)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(4, &OwnedVal::Text(vec![120])) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            assert!(
                (match st.step(db) {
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
        let qbig = db.query("SELECT v, length(pad) FROM u WHERE id = 10")?;
        assert!(matches!(qbig.rows[0].vals[0], OwnedVal::Int(12)));
        assert!(matches!(qbig.rows[0].vals[1], OwnedVal::Int(5000)));
        // WITHOUT ROWID single-PK upsert (insert, update, DO NOTHING).
        let _ = db.exec("CREATE TABLE w(k TEXT PRIMARY KEY, v INT) WITHOUT ROWID")?;
        let _ = db.exec("INSERT INTO w VALUES('k1', 1) ON CONFLICT(k) DO UPDATE SET v = v + 1")?;
        let _ = db.exec(
            "INSERT INTO w VALUES('k1', 9) ON CONFLICT(k) DO UPDATE SET v = v + excluded.v",
        )?;
        let _ = db.exec("INSERT INTO w VALUES('k1', 99) ON CONFLICT(k) DO NOTHING")?;
        assert_eq!(connection_int(db, "SELECT v FROM w WHERE k = 'k1'")?, 10);
        // Slow-path fallback (function call) plus ALTER TABLE ADD COLUMN default on short row.
        let _ = db.exec("CREATE TABLE a(id INTEGER PRIMARY KEY, s TEXT)")?;
        let _ = db.exec("INSERT INTO a VALUES(1, 'hello')")?;
        let _ = db.exec("ALTER TABLE a ADD COLUMN d INT DEFAULT 40")?;
        let _ = db.exec("INSERT INTO a(id, s) VALUES(1, 'world') ON CONFLICT(id) DO UPDATE SET d = d + 2, s = upper(excluded.s)")?;
        let qa = db.query("SELECT s, d FROM a WHERE id = 1")?;
        assert!(text_is(&qa.rows[0].vals[0], b"WORLD"));
        assert!(matches!(qa.rows[0].vals[1], OwnedVal::Int(42)));
        Ok(())
    }
}

#[test]
fn upsert_row_bytes_counts_slot_overhead_and_payload_sizes() -> TestResult {
    let empty = WriteRow {
        id: 0,
        vals: Vec::new(),
    };
    assert_eq!(upsert_row_bytes(&empty), 0);
    let small = WriteRow {
        id: 7,
        vals: vec![
            OwnedVal::Null,
            OwnedVal::Int(1),
            OwnedVal::Real(1.5),
            OwnedVal::Text(vec![97, 98, 99]),
            OwnedVal::Blob(vec![1, 2]),
        ],
    };
    assert_eq!(upsert_row_bytes(&small), 5 * 32 + 5);
    let exact = WriteRow {
        id: 1,
        vals: vec![OwnedVal::Blob(vec![0; 4064])],
    };
    assert_eq!(upsert_row_bytes(&exact), UPSERT_ROW_CACHE_CAP);
    let over = WriteRow {
        id: 1,
        vals: vec![OwnedVal::Blob(vec![0; 4065])],
    };
    assert_eq!(upsert_row_bytes(&over), UPSERT_ROW_CACHE_CAP + 1);
    let big = WriteRow {
        id: 1,
        vals: vec![OwnedVal::Int(1), OwnedVal::Blob(vec![0; 16384])],
    };
    assert_eq!(upsert_row_bytes(&big), 2 * 32 + 16384);
    Ok(())
}

#[test]
fn upsert_multi_unique_bounded_winner_cache_handles_arm_order_ties_do_nothing_and_large_blobs()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, u1 INT UNIQUE, u2 INT UNIQUE, u3 INT UNIQUE, v INT, pad BLOB)")?;
        let _ = db.exec("INSERT INTO t VALUES(1, 10, 20, 30, 100, zeroblob(16384)),(2, 11, 21, 31, 200, zeroblob(16384)),(3, 12, 22, 32, 300, X'0102'),(4, 13, 23, 33, 400, X'0304')")?;
        // DO NOTHING drops all decoded rows across 3 UNIQUE indexes and when beating an UPDATE arm.
        let _ = db.exec("INSERT INTO t VALUES(99, 10, 20, 30, 999, X'') ON CONFLICT DO NOTHING")?;
        let _ = db.exec("INSERT INTO t VALUES(99, 10, 21, 32, 999, X'') ON CONFLICT(u1) DO NOTHING ON CONFLICT(u2) DO UPDATE SET v = 999")?;
        let _ = db.exec("INSERT INTO t VALUES(99, 12, 23, 999, 999, X'') ON CONFLICT(u1) DO NOTHING ON CONFLICT(u2) DO UPDATE SET v = 999")?;
        let _ = db.exec("INSERT INTO t VALUES(3, 999, 23, 999, 999, X'') ON CONFLICT(id) DO NOTHING ON CONFLICT(u2) DO UPDATE SET v = 999")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 4);
        assert_eq!(connection_int(db, "SELECT sum(v) FROM t")?, 1000);
        // Small rows (<= 4096 B): unique_order probes u2 before u1; lowest matching arm wins.
        let _ = db.exec("INSERT INTO t VALUES(99, 12, 23, 999, 1, X'') ON CONFLICT(u1) DO UPDATE SET v = v + excluded.v ON CONFLICT(u2) DO UPDATE SET v = v + 1000")?;
        assert_eq!(connection_int(db, "SELECT v FROM t WHERE id = 3")?, 301);
        assert_eq!(connection_int(db, "SELECT v FROM t WHERE id = 4")?, 400);
        let _ = db.exec("INSERT INTO t VALUES(99, 12, 23, 999, 2, X'') ON CONFLICT(u2) DO UPDATE SET v = v + excluded.v ON CONFLICT(u1) DO UPDATE SET v = v + 1000")?;
        assert_eq!(connection_int(db, "SELECT v FROM t WHERE id = 3")?, 301);
        assert_eq!(connection_int(db, "SELECT v FROM t WHERE id = 4")?, 402);
        // Large rows (> 4096 B): skip cache and fall back to mu_load for the winning arm.
        let _ = db.exec("INSERT INTO t VALUES(99, 10, 21, 999, 5, X'') ON CONFLICT(u1) DO UPDATE SET v = v + excluded.v ON CONFLICT(u2) DO UPDATE SET v = v + 1000")?;
        assert_eq!(connection_int(db, "SELECT v FROM t WHERE id = 1")?, 105);
        assert_eq!(connection_int(db, "SELECT v FROM t WHERE id = 2")?, 200);
        let _ = db.exec("INSERT INTO t VALUES(99, 10, 21, 999, 7, X'') ON CONFLICT(u2) DO UPDATE SET v = v + excluded.v ON CONFLICT(u1) DO UPDATE SET v = v + 1000")?;
        assert_eq!(connection_int(db, "SELECT v FROM t WHERE id = 1")?, 105);
        assert_eq!(connection_int(db, "SELECT v FROM t WHERE id = 2")?, 207);
        // Large winner (u1) beats earlier cached small secondary (u2) and saved small primary (id).
        let _ = db.exec("INSERT INTO t VALUES(99, 10, 22, 999, 3, X'') ON CONFLICT(u1) DO UPDATE SET v = v + excluded.v ON CONFLICT(u2) DO UPDATE SET v = v + 1000")?;
        assert_eq!(connection_int(db, "SELECT v FROM t WHERE id = 1")?, 108);
        assert_eq!(connection_int(db, "SELECT v FROM t WHERE id = 3")?, 301);
        let _ = db.exec("INSERT INTO t VALUES(3, 10, 999, 999, 4, X'') ON CONFLICT(u1) DO UPDATE SET v = v + excluded.v ON CONFLICT(id) DO UPDATE SET v = v + 1000")?;
        assert_eq!(connection_int(db, "SELECT v FROM t WHERE id = 1")?, 112);
        assert_eq!(connection_int(db, "SELECT v FROM t WHERE id = 3")?, 301);
        // Catch-all keeps first hit in unique_order (u2 before u1) even when u2 is large and u1 is small.
        let _ = db.exec("INSERT INTO t VALUES(99, 12, 21, 999, 10, X'') ON CONFLICT DO UPDATE SET v = v + excluded.v")?;
        assert_eq!(connection_int(db, "SELECT v FROM t WHERE id = 2")?, 217);
        assert_eq!(connection_int(db, "SELECT v FROM t WHERE id = 3")?, 301);
        let _ = db.exec("INSERT INTO t VALUES(99, 12, 23, 999, 11, X'') ON CONFLICT DO UPDATE SET v = v + excluded.v")?;
        assert_eq!(connection_int(db, "SELECT v FROM t WHERE id = 4")?, 413);
        assert_eq!(connection_int(db, "SELECT v FROM t WHERE id = 3")?, 301);
        let _ = db.exec("INSERT INTO t VALUES(99, 10, 21, 999, 13, X'') ON CONFLICT DO UPDATE SET v = v + excluded.v")?;
        assert_eq!(connection_int(db, "SELECT v FROM t WHERE id = 2")?, 230);
        assert_eq!(connection_int(db, "SELECT v FROM t WHERE id = 1")?, 112);
        assert_eq!(
            connection_int(db, "SELECT length(pad) FROM t WHERE id = 1")?,
            16384
        );
        assert_eq!(
            connection_int(db, "SELECT length(pad) FROM t WHERE id = 2")?,
            16384
        );
        assert_eq!(
            connection_int(db, "SELECT length(pad) FROM t WHERE id = 3")?,
            2
        );
        assert_eq!(
            connection_int(db, "SELECT length(pad) FROM t WHERE id = 4")?,
            2
        );
        // WITHOUT ROWID multi-unique with large and small rows.
        let _ = db.exec("CREATE TABLE w(k TEXT COLLATE NOCASE PRIMARY KEY, u1 INT UNIQUE, u2 INT UNIQUE, v INT, pad BLOB) WITHOUT ROWID")?;
        let _ =
            db.exec("INSERT INTO w VALUES('a', 1, 10, 5, zeroblob(16384)),('b', 2, 20, 6, X'AA')")?;
        let _ = db.exec("INSERT INTO w VALUES('A', 99, 20, 99, X'') ON CONFLICT DO NOTHING")?;
        assert_eq!(connection_int(db, "SELECT v FROM w WHERE k = 'a'")?, 5);
        assert_eq!(connection_int(db, "SELECT v FROM w WHERE k = 'b'")?, 6);
        let _ = db.exec("INSERT INTO w VALUES('z', 1, 20, 1, X'') ON CONFLICT(u1) DO UPDATE SET v = v + excluded.v ON CONFLICT(u2) DO UPDATE SET v = v + 100")?;
        assert_eq!(connection_int(db, "SELECT v FROM w WHERE k = 'a'")?, 6);
        assert_eq!(connection_int(db, "SELECT v FROM w WHERE k = 'b'")?, 6);
        let _ = db.exec("INSERT INTO w VALUES('A', 99, 20, 2, X'') ON CONFLICT(k) DO UPDATE SET v = v + excluded.v ON CONFLICT(u2) DO UPDATE SET v = v + 100")?;
        assert_eq!(connection_int(db, "SELECT v FROM w WHERE k = 'a'")?, 8);
        assert_eq!(connection_int(db, "SELECT v FROM w WHERE k = 'b'")?, 6);
        let _ = db.exec("INSERT INTO w VALUES('B', 1, 99, 3, X'') ON CONFLICT(k) DO UPDATE SET v = v + excluded.v ON CONFLICT(u1) DO UPDATE SET v = v + 100")?;
        assert_eq!(connection_int(db, "SELECT v FROM w WHERE k = 'b'")?, 9);
        assert_eq!(connection_int(db, "SELECT v FROM w WHERE k = 'a'")?, 8);
        assert_eq!(
            connection_int(db, "SELECT length(pad) FROM w WHERE k = 'a'")?,
            16384
        );
        assert_eq!(
            connection_int(db, "SELECT length(pad) FROM w WHERE k = 'b'")?,
            1
        );
        Ok(())
    }
}

#[test]
fn upsert_single_descent_deferred_rowid_overflow_resize_triggers_autoinc_and_counters_match_fast_paths_0_1()
-> TestResult {
    let mut snap1 = Str::new();
    let mut snap0 = Str::new();
    for &fp in [1i64, 0i64].iter() {
        let tmp = TempDir::with_prefix("w9-ups-sd")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        {
            let db = Database::open_writer(&Str::from(format!("{dir}/db")), dir)?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec(&Str::from(format!("PRAGMA page_size=512; PRAGMA cache_size=4; PRAGMA journal_mode=WAL; PRAGMA bsqlite_fast_paths={fp};")))?;
            // 1. INT PK (implicit rowid, deferred mu_next_id): all insert, 50/50 update/insert, DO NOTHING, RETURNING rowid, counters.
            let _ = db.exec("CREATE TABLE u(k INT PRIMARY KEY, v INT, tag TEXT)")?;
            let _ = db.exec("BEGIN")?;
            let mut st = db.prepare("INSERT INTO u(k, v, tag) VALUES(?1, ?2, ?3) ON CONFLICT(k) DO UPDATE SET v = v + excluded.v, tag = excluded.tag")?;
            let r1 = 'try_5: {
                // 100% insert (0..120 shuffled, causing leaf/interior splits on 512B pages).
                for s in 0i64..120 {
                    let k = (s * 43 + 7) % 120;
                    match st.bind(1, &OwnedVal::Int(k)) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    match st.bind(2, &OwnedVal::Int(1)) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    match st.bind(3, &OwnedVal::Text(vec![97, 98, 99, 100])) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    assert!(
                        (match st.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        }) == StepResult::Done
                    );
                    match st.reset(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                }
                // 50/50 interleaved conflict/insert (60..180) with same-size, shrinking, growing tags.
                for s in 0i64..120 {
                    let k = 60 + ((s * 37 + 5) % 120);
                    let mut tb = Bytes::new();
                    let tlen = if s % 3 == 0 {
                        4u64
                    } else if s % 3 == 1 {
                        1
                    } else {
                        64
                    };
                    for _ in 0u64..tlen {
                        tb.push(b'x');
                    }
                    match st.bind(1, &OwnedVal::Int(k)) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    match st.bind(2, &OwnedVal::Int(10)) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    match st.bind(3, &OwnedVal::Text(tb)) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    assert!(
                        (match st.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        }) == StepResult::Done
                    );
                    match st.reset(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                }
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = r1 {
                return Err(e.into());
            }
            let _ = db.exec("COMMIT")?;
            assert_eq!(connection_int(db, "SELECT count(*) FROM u")?, 180);
            assert_eq!(connection_int(db, "SELECT sum(v) FROM u")?, 1320);
            // Verify last_insert_rowid() and changes() on insert vs DO UPDATE vs DO NOTHING vs false WHERE.
            let _ = db.exec("CREATE TABLE c(k INT PRIMARY KEY, v INT)")?;
            let _ = db.exec("INSERT INTO c VALUES(1, 10)")?;
            let last1 = Database::last_insert_rowid(db);
            assert!(last1 == 1 && Database::changes(db) == 1);
            let _ =
                db.exec("INSERT INTO c VALUES(1, 20) ON CONFLICT(k) DO UPDATE SET v = excluded.v")?;
            assert!(Database::last_insert_rowid(db) == last1 && Database::changes(db) == 1);
            let _ = db.exec("INSERT INTO c VALUES(1, 30) ON CONFLICT(k) DO NOTHING")?;
            assert!(Database::last_insert_rowid(db) == last1 && Database::changes(db) == 0);
            let _ = db.exec("INSERT INTO c VALUES(1, 40) ON CONFLICT(k) DO UPDATE SET v = excluded.v WHERE excluded.v < 0")?;
            assert!(Database::last_insert_rowid(db) == last1 && Database::changes(db) == 0);
            assert_eq!(connection_int(db, "SELECT v FROM c WHERE k = 1")?, 20);
            let _ =
                db.exec("INSERT INTO c VALUES(2, 50) ON CONFLICT(k) DO UPDATE SET v = excluded.v")?;
            assert!(Database::last_insert_rowid(db) == 2 && Database::changes(db) == 1);
            // Multi-row INSERT where row 2 conflicts with row 1.
            let _ = db.exec("INSERT INTO c VALUES(3, 1),(3, 4),(3, 5) ON CONFLICT(k) DO UPDATE SET v = v + excluded.v")?;
            assert_eq!(connection_int(db, "SELECT v FROM c WHERE k = 3")?, 10);
            assert_eq!(Database::changes(db), 3);
            // excluded.rowid in SET and WHERE must preserve assigned rowid (disables deferral).
            let _ = db.exec("CREATE TABLE er(k INT PRIMARY KEY, v INT)")?;
            let _ = db.exec("INSERT INTO er VALUES(1, 10)")?;
            let _ = db.exec(
                "INSERT INTO er VALUES(1, 20) ON CONFLICT(k) DO UPDATE SET v = excluded.rowid",
            )?;
            assert_eq!(connection_int(db, "SELECT v FROM er WHERE k = 1")?, 2);
            let _ = db.exec("INSERT INTO er VALUES(1, 99) ON CONFLICT(k) DO UPDATE SET v = 77 WHERE excluded.rowid = 2")?;
            assert_eq!(connection_int(db, "SELECT v FROM er WHERE k = 1")?, 77);
            // Explicit rowid on INT PK (automatic=false) and RETURNING rowid on deferred insert.
            let _ = db.exec("INSERT INTO er(rowid, k, v) VALUES(50, 2, 10)")?;
            let _ = db.exec(
                "INSERT INTO er(k, v) VALUES(3, 11) ON CONFLICT(k) DO NOTHING RETURNING rowid, k",
            )?;
            assert_eq!(connection_int(db, "SELECT rowid FROM er WHERE k = 3")?, 51);
            // Updating the conflict column itself must enforce uniqueness.
            assert!(matches!(
                db.exec("INSERT INTO er VALUES(2, 5) ON CONFLICT(k) DO UPDATE SET k = k + 1"),
                Err(Error::Constraint)
            ));
            let _ = db.exec("INSERT INTO er VALUES(2, 5) ON CONFLICT(k) DO UPDATE SET k = k + 10, v = excluded.v")?;
            assert_eq!(connection_int(db, "SELECT v FROM er WHERE k = 12")?, 5);
            // 2. INTEGER PRIMARY KEY: insert, update (same-size, shrink, grow, overflow, shrink out), change rowid.
            let _ = db.exec("CREATE TABLE ipk(id INTEGER PRIMARY KEY, v INT, pad TEXT)")?;
            let _ = db.exec("INSERT INTO ipk VALUES(1, 1, 'abcd'),(2, 2, 'wxyz')")?;
            let _ = db.exec("INSERT INTO ipk VALUES(1, 9, 'efgh') ON CONFLICT(id) DO UPDATE SET v = excluded.v, pad = excluded.pad")?;
            let _ = db.exec("INSERT INTO ipk VALUES(1, 8, 'z') ON CONFLICT(id) DO UPDATE SET v = excluded.v, pad = excluded.pad")?;
            let _ = db.exec("INSERT INTO ipk VALUES(1, 7, hex(zeroblob(1500))) ON CONFLICT(id) DO UPDATE SET v = excluded.v, pad = excluded.pad")?;
            assert_eq!(
                connection_int(db, "SELECT length(pad) FROM ipk WHERE id = 1")?,
                3000
            );
            let _ = db.exec("INSERT INTO ipk VALUES(1, 6, 'tiny') ON CONFLICT(id) DO UPDATE SET v = excluded.v, pad = excluded.pad")?;
            assert_eq!(
                connection_int(db, "SELECT length(pad) FROM ipk WHERE id = 1")?,
                4
            );
            let _ = db.exec("INSERT INTO ipk VALUES(2, 20, 'moved') ON CONFLICT(id) DO UPDATE SET id = id + 1000, v = excluded.v")?;
            assert_eq!(connection_int(db, "SELECT v FROM ipk WHERE id = 1002")?, 20);
            assert_eq!(
                connection_int(db, "SELECT count(*) FROM ipk WHERE id = 2")?,
                0
            );
            // 3. WITHOUT ROWID upsert: insert + update across many splits (hitting both leaf and branch cells).
            let _ =
                db.exec("CREATE TABLE wu(k TEXT PRIMARY KEY, v INT, pad TEXT) WITHOUT ROWID")?;
            let _ = db.exec("BEGIN")?;
            let mut sw = db.prepare("INSERT INTO wu VALUES(?1, ?2, ?3) ON CONFLICT(k) DO UPDATE SET v = v + excluded.v, pad = excluded.pad")?;
            let rw = 'try_6: {
                for s in 0i64..160 {
                    let k = (s * 29 + 3) % 100;
                    let mut kb = Bytes::new();
                    kb.extend_from_slice("wk_".as_bytes());
                    if k < 10 {
                        kb.push(b'0');
                    }
                    push_i64_text(&mut kb, k);
                    let mut pb = Bytes::new();
                    let plen = if s < 100 { 40u64 } else { 80 };
                    for _ in 0u64..plen {
                        pb.push(b'w');
                    }
                    match sw.bind(1, &OwnedVal::Text(kb)) {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    };
                    match sw.bind(2, &OwnedVal::Int(1)) {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    };
                    match sw.bind(3, &OwnedVal::Text(pb)) {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    };
                    assert!(
                        (match sw.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        }) == StepResult::Done
                    );
                    match sw.reset(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    };
                }
                Ok(())
            };
            checked_finish(sw, db)?;
            if let Err(e) = rw {
                return Err(e.into());
            }
            let _ = db.exec("COMMIT")?;
            assert_eq!(connection_int(db, "SELECT count(*) FROM wu")?, 100);
            assert_eq!(connection_int(db, "SELECT sum(v) FROM wu")?, 160);
            // 4. Composite UNIQUE + multiple secondary unique indexes + chained ON CONFLICT + DO UPDATE conflicting on 2nd unique.
            let _ = db.exec("CREATE TABLE mu(a INT, b INT, c INT UNIQUE, v INT, UNIQUE(a, b))")?;
            let _ = db.exec("INSERT INTO mu VALUES(1, 2, 10, 1),(3, 4, 20, 2)")?;
            let _ = db.exec("INSERT INTO mu VALUES(9, 9, 20, 5) ON CONFLICT(a, b) DO UPDATE SET v = v + 100 ON CONFLICT(c) DO UPDATE SET v = v + excluded.v")?;
            assert_eq!(connection_int(db, "SELECT v FROM mu WHERE c = 20")?, 7);
            assert!(matches!(
                db.exec(
                    "INSERT INTO mu VALUES(1, 2, 99, 1) ON CONFLICT(a, b) DO UPDATE SET c = 20"
                ),
                Err(Error::Constraint)
            ));
            // 5. AUTOINCREMENT advances sqlite_sequence even on conflict hit (matching SQLite 3.45.1).
            let _ = db.exec(
                "CREATE TABLE ai(id INTEGER PRIMARY KEY AUTOINCREMENT, k INT UNIQUE, v INT)",
            )?;
            let _ = db.exec("INSERT INTO ai(k, v) VALUES(1, 10)")?;
            assert_eq!(
                connection_int(db, "SELECT seq FROM sqlite_sequence WHERE name = 'ai'")?,
                1
            );
            let _ = db.exec(
                "INSERT INTO ai(k, v) VALUES(1, 20) ON CONFLICT(k) DO UPDATE SET v = excluded.v",
            )?;
            assert_eq!(
                connection_int(db, "SELECT seq FROM sqlite_sequence WHERE name = 'ai'")?,
                2
            );
            assert_eq!(connection_int(db, "SELECT v FROM ai WHERE k = 1")?, 20);
            assert_eq!(Database::last_insert_rowid(db), 1);
            // 6. Triggers mutating the same table during UPSERT + SAVEPOINT rollback mid-batch.
            let _ = db.exec("CREATE TABLE ut(k INT PRIMARY KEY, v INT)")?;
            let _ = db.exec("CREATE TRIGGER ut_bi BEFORE INSERT ON ut WHEN NEW.k = 10 BEGIN INSERT OR IGNORE INTO ut VALUES(100, 1); END")?;
            let _ = db.exec("CREATE TRIGGER ut_bu BEFORE UPDATE ON ut WHEN NEW.k = 10 BEGIN INSERT OR REPLACE INTO ut VALUES(101, NEW.v); END")?;
            let _ = db.exec("CREATE TRIGGER ut_au AFTER UPDATE ON ut WHEN NEW.k = 10 BEGIN INSERT OR REPLACE INTO ut VALUES(102, OLD.v); END")?;
            let _ = db.exec("INSERT INTO ut VALUES(10, 5)")?;
            let _ = db.exec("SAVEPOINT sp_u")?;
            let _ = db.exec(
                "INSERT INTO ut VALUES(10, 9),(20, 3) ON CONFLICT(k) DO UPDATE SET v = excluded.v",
            )?;
            assert_eq!(connection_int(db, "SELECT v FROM ut WHERE k = 10")?, 9);
            assert_eq!(connection_int(db, "SELECT v FROM ut WHERE k = 101")?, 9);
            assert_eq!(connection_int(db, "SELECT v FROM ut WHERE k = 102")?, 5);
            let _ = db.exec("ROLLBACK TO sp_u; RELEASE sp_u")?;
            assert_eq!(connection_int(db, "SELECT v FROM ut WHERE k = 10")?, 5);
            assert_eq!(
                connection_int(db, "SELECT count(*) FROM ut WHERE k = 20")?,
                0
            );
        }
        assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
        let dump = mt_run(
            dir,
            "SELECT k, v, length(tag) FROM u ORDER BY k; SELECT k, v FROM c ORDER BY k; SELECT rowid, k, v FROM er ORDER BY k; SELECT id, v, length(pad) FROM ipk ORDER BY id; SELECT k, v, length(pad) FROM wu ORDER BY k; SELECT a, b, c, v FROM mu ORDER BY c; SELECT id, k, v FROM ai ORDER BY id; SELECT k, v FROM ut ORDER BY k",
        )?;
        if fp == 1 {
            snap1 = dump;
        } else {
            snap0 = dump;
        }
    }
    assert_eq!(&*snap1, &*snap0);
    Ok(())
}

pub fn upsert_strict_ok(db: &mut Database, sql: &str, changes: i64) {
    let res = db.exec(sql);
    assert!(matches!(res, Ok(_)));
    assert_eq!(db.session.pager.err_ext, 0);
    assert_eq!(db.changes(), changes);
}

pub fn upsert_strict_err(db: &mut Database, sql: &str, ext: i32) {
    let res = db.exec(sql);
    assert!(matches!(res, Err(Error::Constraint)));
    assert_eq!(db.session.pager.err_ext, ext);
    assert_eq!(db.changes(), 0);
}

#[test]
fn upsert_do_nothing_defers_strict_check_past_rowid_probe_matching_sqlite_3_55() -> TestResult {
    for &fp in [1i64, 0i64].iter() {
        {
            let _fs = MemRoot::new();

            let db = Database::open_writer("/db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec(&Str::from(format!("PRAGMA bsqlite_fast_paths={fp};")))?;
            let _ = db.exec("CREATE TABLE st(id INTEGER PRIMARY KEY, v INT) STRICT; INSERT INTO st VALUES(1, 5)")?;
            upsert_strict_ok(
                db,
                "INSERT INTO st VALUES(1, 'bad') ON CONFLICT DO NOTHING",
                0,
            );
            assert_eq!(db.session.pager.err_ext, 0);
            assert_eq!(connection_int(db, "SELECT v FROM st WHERE id = 1")?, 5);
            upsert_strict_ok(
                db,
                "INSERT INTO st VALUES(1, 'bad') ON CONFLICT(id) DO NOTHING",
                0,
            );
            upsert_strict_err(
                db,
                "INSERT INTO st VALUES(2, 'bad') ON CONFLICT DO NOTHING",
                EXT_CONSTRAINT_DATATYPE,
            );
            upsert_strict_err(
                db,
                "INSERT INTO st VALUES(NULL, 'bad') ON CONFLICT DO NOTHING",
                EXT_CONSTRAINT_DATATYPE,
            );
            upsert_strict_err(
                db,
                "INSERT INTO st VALUES(1, 'bad') ON CONFLICT(id) DO UPDATE SET v = 99",
                EXT_CONSTRAINT_DATATYPE,
            );
            upsert_strict_ok(
                db,
                "INSERT OR REPLACE INTO st VALUES(1, 'bad') ON CONFLICT DO NOTHING",
                0,
            );
            upsert_strict_ok(
                db,
                "INSERT OR REPLACE INTO st VALUES(1, 'bad') ON CONFLICT(id) DO NOTHING",
                0,
            );
            upsert_strict_err(
                db,
                "INSERT OR REPLACE INTO st VALUES(2, 'bad') ON CONFLICT DO NOTHING",
                EXT_CONSTRAINT_DATATYPE,
            );
            upsert_strict_err(
                db,
                "INSERT OR IGNORE INTO st VALUES(1, 'bad') ON CONFLICT(id) DO UPDATE SET v = 99",
                EXT_CONSTRAINT_DATATYPE,
            );
            upsert_strict_ok(
                db,
                "INSERT OR FAIL INTO st VALUES(1, 'bad') ON CONFLICT(id) DO NOTHING",
                0,
            );
            let _ = db.exec("BEGIN IMMEDIATE")?;
            upsert_strict_ok(
                db,
                "INSERT OR ROLLBACK INTO st VALUES(1, 'bad') ON CONFLICT(id) DO NOTHING",
                0,
            );
            assert!(db.is_in_transaction());
            let _ = db.exec("COMMIT")?;
            let mut st = db.prepare("INSERT INTO st VALUES(?1, ?2) ON CONFLICT DO NOTHING")?;
            let run = 'try_7: {
                match st.bind(1, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                match st.bind(2, &OwnedVal::Text(vec![98, 97, 100])) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    }) == StepResult::Done
                );
                assert_eq!(db.session.pager.err_ext, 0);
                assert_eq!(db.changes(), 0);
                match st.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                match st.bind(1, &OwnedVal::Int(2)) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                match st.bind(2, &OwnedVal::Text(vec![98, 97, 100])) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                assert!(matches!(st.step(db), Err(Error::Constraint)));
                assert_eq!(db.session.pager.err_ext, EXT_CONSTRAINT_DATATYPE);
                assert!(matches!(st.reset(db), Err(Error::Constraint)));
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = run {
                return Err(e.into());
            }
            let _ = db.exec("CREATE TABLE ust(id INTEGER PRIMARY KEY, k INT UNIQUE, v INT) STRICT; INSERT INTO ust VALUES(1, 10, 5)")?;
            upsert_strict_ok(
                db,
                "INSERT INTO ust VALUES(1, 20, 'bad') ON CONFLICT DO NOTHING",
                0,
            );
            upsert_strict_ok(
                db,
                "INSERT INTO ust VALUES(1, 'badk', 7) ON CONFLICT DO NOTHING",
                0,
            );
            upsert_strict_ok(
                db,
                "INSERT INTO ust VALUES(1, 10, 'bad') ON CONFLICT DO NOTHING",
                0,
            );
            upsert_strict_err(
                db,
                "INSERT INTO ust VALUES(2, 10, 'bad') ON CONFLICT DO NOTHING",
                EXT_CONSTRAINT_DATATYPE,
            );
            upsert_strict_ok(
                db,
                "INSERT INTO ust VALUES(1, 20, 'bad') ON CONFLICT(id) DO NOTHING ON CONFLICT(k) DO UPDATE SET v = 9",
                0,
            );
            upsert_strict_err(
                db,
                "INSERT INTO ust VALUES(2, 10, 'bad') ON CONFLICT(id) DO NOTHING ON CONFLICT(k) DO UPDATE SET v = 9",
                EXT_CONSTRAINT_DATATYPE,
            );
            upsert_strict_err(
                db,
                "INSERT INTO ust VALUES(1, 20, 'bad') ON CONFLICT(k) DO NOTHING ON CONFLICT DO NOTHING",
                EXT_CONSTRAINT_DATATYPE,
            );
            upsert_strict_err(
                db,
                "INSERT INTO ust VALUES(1, 20, 'bad') ON CONFLICT(k) DO NOTHING",
                EXT_CONSTRAINT_DATATYPE,
            );
            upsert_strict_err(
                db,
                "INSERT INTO ust VALUES(1, 10, 'bad') ON CONFLICT(k) DO NOTHING",
                EXT_CONSTRAINT_DATATYPE,
            );
            upsert_strict_err(
                db,
                "INSERT OR IGNORE INTO ust VALUES(1, 20, 'bad') ON CONFLICT(k) DO NOTHING",
                EXT_CONSTRAINT_DATATYPE,
            );
            upsert_strict_err(
                db,
                "INSERT INTO ust VALUES(1, 20, 'bad') ON CONFLICT(id) DO UPDATE SET v = 9 ON CONFLICT DO NOTHING",
                EXT_CONSTRAINT_DATATYPE,
            );
            upsert_strict_ok(
                db,
                "INSERT INTO ust VALUES(1, 20, 'bad'), (2, 30, 7) ON CONFLICT DO NOTHING",
                1,
            );
            assert_eq!(connection_int(db, "SELECT count(*) FROM ust")?, 2);
            assert_eq!(connection_int(db, "SELECT v FROM ust WHERE id = 1")?, 5);
            assert_eq!(connection_int(db, "SELECT v FROM ust WHERE id = 2")?, 7);
            let _ = db.exec("CREATE TABLE nst(id INTEGER PRIMARY KEY, v INT NOT NULL, x INT) STRICT; INSERT INTO nst VALUES(1, 5, 1)")?;
            upsert_strict_err(
                db,
                "INSERT INTO nst VALUES(1, NULL, 'bad') ON CONFLICT DO NOTHING",
                EXT_CONSTRAINT_NOTNULL,
            );
            upsert_strict_ok(
                db,
                "INSERT OR IGNORE INTO nst VALUES(1, NULL, 'bad') ON CONFLICT DO NOTHING",
                0,
            );
            let _ = db.exec("CREATE TABLE cst(id INTEGER PRIMARY KEY, v INT CHECK(v > 0)) STRICT; INSERT INTO cst VALUES(1, 5)")?;
            upsert_strict_err(
                db,
                "INSERT INTO cst VALUES(1, 'bad') ON CONFLICT DO NOTHING",
                EXT_CONSTRAINT_DATATYPE,
            );
            let _ = db.exec("CREATE TABLE gst(id INTEGER PRIMARY KEY, v INT, g INT GENERATED ALWAYS AS (1) VIRTUAL) STRICT; INSERT INTO gst(id, v) VALUES(1, 5)")?;
            upsert_strict_err(
                db,
                "INSERT INTO gst(id, v) VALUES(1, 'bad') ON CONFLICT DO NOTHING",
                EXT_CONSTRAINT_DATATYPE,
            );
            let _ = db.exec("CREATE TABLE wst(id INT PRIMARY KEY, v INT) WITHOUT ROWID, STRICT; INSERT INTO wst VALUES(1, 5)")?;
            upsert_strict_err(
                db,
                "INSERT INTO wst VALUES(1, 'bad') ON CONFLICT DO NOTHING",
                EXT_CONSTRAINT_DATATYPE,
            );
            let _ = db.exec("CREATE TABLE bst(id INTEGER PRIMARY KEY, v INT) STRICT; INSERT INTO bst VALUES(1, 5); CREATE TRIGGER bst_bi BEFORE INSERT ON bst BEGIN SELECT 1; END")?;
            upsert_strict_err(
                db,
                "INSERT INTO bst VALUES(1, 'bad') ON CONFLICT DO NOTHING",
                EXT_CONSTRAINT_DATATYPE,
            );
            let _ = db.exec("CREATE TABLE bst_w(id INTEGER PRIMARY KEY, v INT) STRICT; INSERT INTO bst_w VALUES(1, 5); CREATE TRIGGER bst_wi BEFORE INSERT ON bst_w WHEN NEW.id = 999 BEGIN SELECT 1; END")?;
            upsert_strict_err(
                db,
                "INSERT INTO bst_w VALUES(1, 'bad') ON CONFLICT DO NOTHING",
                EXT_CONSTRAINT_DATATYPE,
            );
            let _ = db.exec("CREATE TABLE ast(id INTEGER PRIMARY KEY, v INT) STRICT; CREATE TABLE alog(n INT); INSERT INTO ast VALUES(1, 5); CREATE TRIGGER ast_ai AFTER INSERT ON ast BEGIN INSERT INTO alog VALUES(1); END")?;
            upsert_strict_ok(
                db,
                "INSERT INTO ast VALUES(1, 'bad') ON CONFLICT DO NOTHING",
                0,
            );
            assert_eq!(connection_int(db, "SELECT count(*) FROM alog")?, 0);
        }
    }
    Ok(())
}
