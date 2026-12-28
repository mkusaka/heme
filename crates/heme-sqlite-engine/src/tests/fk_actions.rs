use super::*;

#[test]
fn deferred_child_debt_survives_nested_release_and_failed_commit_with_no_wal_publication()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE p(id INTEGER PRIMARY KEY);
            CREATE TABLE c(k INTEGER PRIMARY KEY,a INTEGER REFERENCES p(id)
                ON UPDATE CASCADE ON DELETE SET NULL DEFERRABLE INITIALLY DEFERRED);
            PRAGMA journal_mode=WAL",
        )?;
        {
            let db = Database::open_writer("/db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec(
                "PRAGMA wal_autocheckpoint=0; PRAGMA foreign_keys=ON; BEGIN; SAVEPOINT d;
                INSERT INTO c VALUES(9,1); RELEASE d",
            )?;
            assert_eq!(db.session.rules.log.live.len(), 1);
            for _ in 0u64..2 {
                assert!(matches!(
                    statement_run(db, "COMMIT"),
                    Err(Error::Constraint)
                ));
                assert!(in_transaction(&db.session.pager));
                assert_eq!(db.session.pager.observed.successors, 0);
                assert!(statement_run(db, "PRAGMA foreign_key_check")? == StepResult::Row);
            }
            let _ = db.exec("INSERT INTO p VALUES(1); COMMIT")?;
            assert_eq!(db.session.pager.observed.successors, 1);
            let _ = db.exec("UPDATE p SET id=3")?;
            assert_eq!(connection_int(db, "SELECT a FROM c")?, 3);
            let _ = db.exec("DELETE FROM p")?;
            assert_eq!(
                connection_int(db, "SELECT count(*) FROM c WHERE a IS NULL")?,
                1
            );
            assert!(statement_run(db, "PRAGMA foreign_key_check")? == StepResult::Done);
        }
        assert_eq!(
            &*write_test_script("SELECT * FROM c; PRAGMA foreign_keys; PRAGMA foreign_key_check")?,
            "9\t\n0\n"
        );
        Ok(())
    }
}

#[test]
fn foreign_key_marks_restore_child_and_parent_transitions_including_duplicate_savepoint_names()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE p(k INTEGER PRIMARY KEY); CREATE TABLE c(id INTEGER PRIMARY KEY,k REFERENCES p DEFERRABLE INITIALLY DEFERRED);
            INSERT INTO c VALUES(8,99); PRAGMA foreign_keys=ON; SAVEPOINT root;
            INSERT INTO c VALUES(1,2); SAVEPOINT same; UPDATE c SET id=2 WHERE id=1; SAVEPOINT same; INSERT INTO p VALUES(2)")?;
        assert_eq!(db.session.rules.log.live.len(), 0);
        let _ = db.exec("ROLLBACK TO same; ROLLBACK TO same")?;
        assert_eq!(db.session.rules.log.live.len(), 1);
        assert!(matches!(db.exec("RELEASE root"), Err(Error::Constraint)));
        assert_eq!(db.session.rules.log.marks.len() as u64, 4);
        let _ = db.exec(
            "RELEASE same; ROLLBACK TO same; RELEASE same; DELETE FROM c WHERE id=1; RELEASE root",
        )?;
        assert!(!in_transaction(&db.session.pager));
        assert_eq!(db.session.rules.log.marks.len() as u64, 0);
        assert_eq!(connection_int(db, "SELECT id FROM c")?, 8);
        let _ = db.exec("BEGIN; UPDATE c SET id=10 WHERE id=8; COMMIT")?;
        let _ = db.exec("BEGIN; UPDATE c SET k=k WHERE id=10")?;
        assert!(matches!(db.exec("COMMIT"), Err(Error::Constraint)));
        let _ = db.exec("INSERT INTO p VALUES(99); SAVEPOINT a; DELETE FROM p; RELEASE a")?;
        assert!(matches!(db.exec("COMMIT"), Err(Error::Constraint)));
        let _ = db.exec("DELETE FROM c; COMMIT")?;
        Ok(())
    }
}

#[test]
fn immediate_fk_failure_precedes_returning_deferred_failure_belongs_to_done_reset_or_finish()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE p(i INTEGER PRIMARY KEY); CREATE TABLE c(k REFERENCES p); INSERT INTO p VALUES(1)")?;
        let mut st = db.prepare("INSERT OR IGNORE INTO c VALUES(1),(?1) RETURNING k")?;
        let run = 'try_1: {
            match st.bind(1, &OwnedVal::Int(42)) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let _ = match db.exec("PRAGMA foreign_keys=YES") {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            assert!(matches!(st.step(db), Err(Error::Constraint)));
            assert!(matches!(st.reset(db), Err(Error::Constraint)));
            assert_eq!(
                match connection_int(db, "SELECT count(*) FROM c") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
                0
            );
            for stop in 0u64..3 {
                let _ = match db.exec("PRAGMA defer_foreign_keys=ON") {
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
                if stop == 2 {
                    break;
                }
                if stop == 1 {
                    assert!(
                        (match st.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_1 Err(e),
                        }) == StepResult::Row
                            && (match test_integer(&st, 0) {
                                Ok(v) => v,
                                Err(e) => break 'try_1 Err(e),
                            }) == 42
                    );
                    assert!(matches!(st.step(db), Err(Error::Constraint)));
                }
                assert!(matches!(st.reset(db), Err(Error::Constraint)));
                match st.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                assert!(!in_transaction(&db.session.pager) && !db.session.rules.defer_all);
                assert_eq!(
                    match connection_int(db, "SELECT count(*) FROM c") {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    },
                    0
                );
            }
            Ok(())
        };
        let result = checked_finish(st, db);
        if let Err(e) = run {
            return Err(e.into());
        }
        assert!(matches!(result, Err(Error::Constraint)));
        assert_eq!(connection_int(db, "SELECT count(*) FROM c")?, 0);
        Ok(())
    }
}

#[test]
fn defer_foreign_keys_overrides_restrict_not_set_null_or_normal_constraints() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA foreign_keys=1; CREATE TABLE p(k INTEGER PRIMARY KEY);
            CREATE TABLE c(i INTEGER PRIMARY KEY, k REFERENCES p ON DELETE RESTRICT DEFERRABLE INITIALLY DEFERRED);
            INSERT INTO p VALUES(10); INSERT INTO c VALUES(1,10); BEGIN; PRAGMA foreign_keys=OFF")?;
        assert!(db.session.rules.foreign_keys);
        assert!(matches!(db.exec("DELETE FROM p"), Err(Error::Constraint)));
        assert!(matches!(
            db.exec("REPLACE INTO p VALUES(10)"),
            Err(Error::Constraint)
        ));
        let _ = db.exec("PRAGMA defer_foreign_keys=ON; DELETE FROM p")?;
        assert!(statement_run(db, "PRAGMA foreign_key_check")? == StepResult::Row);
        assert!(matches!(db.exec("COMMIT"), Err(Error::Constraint)));
        let _ = db.exec("ROLLBACK")?;
        assert!(!db.session.rules.defer_all);
        let _ = db.exec("DROP TABLE c; CREATE TABLE c(i INTEGER PRIMARY KEY,k INT NOT NULL REFERENCES p ON DELETE SET NULL);
            INSERT INTO c VALUES(1,10); BEGIN; PRAGMA defer_foreign_keys=TRUE")?;
        assert!(matches!(db.exec("DELETE FROM p"), Err(Error::Constraint)));
        let _ = db.exec("COMMIT")?;
        assert_eq!(connection_int(db, "SELECT k FROM c")?, 10);
        assert_eq!(connection_int(db, "SELECT k FROM p")?, 10);
        Ok(())
    }
}

#[test]
fn clustered_actions_use_parent_comparison_not_child_storage_affinity() -> TestResult {
    {
        let _fs = MemRoot::new();

        let got = write_test_script("CREATE TABLE p(name TEXT COLLATE NOCASE,n INTEGER,PRIMARY KEY(name,n)) WITHOUT ROWID;
            CREATE TABLE c(k INT PRIMARY KEY,a TEXT,b TEXT, FOREIGN KEY(a,b) REFERENCES p ON UPDATE CASCADE) WITHOUT ROWID;
            CREATE INDEX by_name ON c(a); PRAGMA foreign_keys=ON; INSERT INTO p VALUES('A',10);
            INSERT INTO c VALUES(1,'a','010'),(2,NULL,'42'); UPDATE p SET name='a'; SELECT * FROM c WHERE k=1;
            UPDATE p SET name='C',n=20; SELECT * FROM c ORDER BY k; PRAGMA foreign_key_check")?;
        assert_eq!(&*got, "1\ta\t010\n1\tC\t20\n2\t\t42\n");
        assert!(matches!(
            write_test_script("PRAGMA foreign_keys=1; INSERT INTO c VALUES(3,'b',10)"),
            Err(Error::Constraint)
        ));
        assert_eq!(
            &*write_test_script("SELECT k FROM c WHERE a='C'; PRAGMA foreign_key_check")?,
            "1\n"
        );
        Ok(())
    }
}

#[test]
fn cascades_run_depth_first_with_re_seek_normal_checks_and_statement_rollback() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE p(k INTEGER PRIMARY KEY); CREATE TABLE child(k INTEGER PRIMARY KEY REFERENCES p ON UPDATE CASCADE ON DELETE CASCADE);
            CREATE TABLE g(x INTEGER UNIQUE CHECK(x<8) REFERENCES child ON UPDATE CASCADE ON DELETE CASCADE);
            PRAGMA foreign_keys=ON; BEGIN; INSERT INTO p VALUES(1),(3); INSERT INTO child VALUES(1),(3); INSERT INTO g VALUES(1),(3)")?;
        assert!(matches!(
            db.exec("UPDATE p SET k=k+5 RETURNING k"),
            Err(Error::Constraint)
        ));
        assert_eq!(connection_int(db, "SELECT sum(x) FROM g")?, 4);
        let _ = db.exec("UPDATE p SET k=k+4; COMMIT")?;
        assert_eq!(connection_int(db, "SELECT sum(x) FROM g")?, 12);
        let _ = db.exec("DROP TABLE p")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM g")?, 0);
        let _ = db.exec("CREATE TABLE branch(i INTEGER PRIMARY KEY, parent REFERENCES branch ON DELETE CASCADE);
            INSERT INTO branch VALUES(1,1),(2,1),(3,2),(4,3)")?;
        let deleted = db.exec("DELETE FROM branch RETURNING i")?;
        assert!(deleted.rows == 1 && connection_int(db, "SELECT count(*) FROM branch")? == 0);
        Ok(())
    }
}

#[test]
fn mismatched_keys_fail_when_affected_not_on_open_and_alter_migrates_living_rule_ids() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE c(i INTEGER PRIMARY KEY, a TEXT REFERENCES p(x) DEFERRABLE INITIALLY DEFERRED,b); PRAGMA foreign_keys=1")?;
        assert!(matches!(
            prepare_error(db, "INSERT INTO c VALUES(1,NULL,1)"),
            Some(Error::Sql(_))
        ));
        let _ = db.exec(
            "CREATE TABLE p(x TEXT COLLATE NOCASE); CREATE UNIQUE INDEX ix ON p(x COLLATE BINARY)",
        )?;
        assert!(matches!(prepare_error(db, "UPDATE c SET b=b"), None));
        assert!(matches!(
            prepare_error(db, "UPDATE c SET a=a"),
            Some(Error::Sql(_))
        ));
        assert!(matches!(
            prepare_error(db, "DELETE FROM p"),
            Some(Error::Sql(_))
        ));
        let _ = db.exec(
            "DROP INDEX ix; CREATE UNIQUE INDEX ix ON p(x); BEGIN; INSERT INTO c VALUES(1,'a',9)",
        )?;
        assert!(matches!(
            db.exec("ALTER TABLE c ADD COLUMN z REFERENCES p(x) DEFAULT 2"),
            Err(Error::Sql(_))
        ));
        let _ = db.exec("SAVEPOINT b; ALTER TABLE c ADD COLUMN y REFERENCES p(x); ALTER TABLE c DROP COLUMN b; ALTER TABLE p RENAME TO q")?;
        assert!(matches!(db.exec("COMMIT"), Err(Error::Constraint)));
        let _ = db.exec("ROLLBACK TO b; ALTER TABLE c ADD COLUMN y REFERENCES p(x); INSERT INTO p VALUES('A'); COMMIT")?;
        assert!(statement_run(db, "PRAGMA foreign_key_check")? == StepResult::Done);
        Ok(())
    }
}

#[test]
fn parent_actions_compare_the_declared_collation_even_when_an_implicit_pk_overrides_it()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let got = write_test_script(
            "CREATE TABLE p(x TEXT,PRIMARY KEY(x COLLATE NOCASE));
            CREATE TABLE c(k TEXT REFERENCES p ON UPDATE CASCADE); INSERT INTO p VALUES('AX');
            PRAGMA foreign_keys=ON; INSERT INTO c VALUES('AX'),('ax'); UPDATE p SET x='ZZ';
            SELECT * FROM c ORDER BY rowid; PRAGMA foreign_key_check",
        )?;
        assert_eq!(&*got, "ZZ\nax\nc\t2\tp\t0\n");
        Ok(())
    }
}

#[test]
fn missing_fk_parent_or_child_index_entries_cannot_hide_a_write_or_an_action() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script("PRAGMA page_size=512; CREATE TABLE p(k INT UNIQUE); CREATE TABLE c(x REFERENCES p(k) ON DELETE CASCADE);
            CREATE INDEX ic ON c(x); INSERT INTO p VALUES(71),(81); INSERT INTO c VALUES(71),(81)")?;
        let original = fs::read("/db")?;
        for &root in [3u32, 5].iter() {
            let mut image = own_bytes(&original);
            let rows: Vec<WriteRow> = vec![WriteRow {
                id: 1,
                vals: vec![OwnedVal::Int(71)],
            }];
            pack_tree(
                &mut image,
                512,
                root,
                PayloadKind::Index,
                &rows,
                &Vec::new(),
                &vec![0, -2],
            )?;
            fs::write("/db", &image)?;
            if root == 3 {
                assert!(matches!(
                    write_test_script("PRAGMA foreign_keys=ON; INSERT INTO c VALUES(81)"),
                    Err(Error::Corrupt)
                ));
            } else {
                assert!(matches!(
                    write_test_script("PRAGMA foreign_keys=ON; DELETE FROM p WHERE k=81"),
                    Err(Error::Corrupt)
                ));
            }
            let after = fs::read("/db")?;
            assert!(&after == &image);
        }
        Ok(())
    }
}

pub fn fk_debt_test_v(ordinal: u32, id: i64, overridden: bool) -> Violation {
    Violation {
        rule: RuleKey {
            owner: ObjectRef { rowid: 1 },
            ordinal,
        },
        child: SavedKey::Rowid(id),
        overridden,
    }
}

pub fn fk_debt_test_rec(ordinal: u32, tag: &str) -> Violation {
    Violation {
        rule: RuleKey {
            owner: ObjectRef { rowid: 1 },
            ordinal,
        },
        child: SavedKey::Record(tag.as_bytes().to_vec(), 1),
        overridden: false,
    }
}

pub fn fk_debt_test_live_at(log: &ConstraintLog, v: &Violation) -> Option<u64> {
    let b = violation_key(v);
    let Some(pos) = log.live.index_of_slice_opt(&b) else {
        return None;
    };
    Some(log.live.values[pos as usize])
}

#[test]
fn deferred_fk_backlog_keeps_immediate_live_zero_across_dml_and_failing_immediate_writes()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE p(id INTEGER PRIMARY KEY);
            CREATE TABLE dc(id INTEGER PRIMARY KEY, pid INTEGER REFERENCES p(id) DEFERRABLE INITIALLY DEFERRED);
            CREATE TABLE ic(id INTEGER PRIMARY KEY, pid INTEGER REFERENCES p(id));
            CREATE TABLE other(id INTEGER PRIMARY KEY);
            PRAGMA foreign_keys=ON; BEGIN")?;
        for i in 1u64..49 {
            let _ = db.exec(&Str::from(format!(
                "INSERT INTO dc VALUES({i}, {})",
                i + 1000
            )))?;
        }
        assert!(db.session.rules.log.live.len() == 48 && db.session.rules.log.immediate_live == 0);
        let base_retained = db.session.rules.log.retained;
        let base_changes = db.session.rules.log.changes.len() as u64;
        for i in 1u64..17 {
            let _ = db.exec(&Str::from(format!("INSERT INTO other VALUES({i})")))?;
        }
        check_session(&mut db.session, CheckTime::Statement)?;
        let commit_err = matches!(
            check_session(&mut db.session, CheckTime::Transaction),
            Err(Error::Constraint)
        );
        assert!(commit_err);
        assert!(db.session.rules.log.live.len() == 48 && db.session.rules.log.immediate_live == 0);
        assert!(
            db.session.rules.log.retained == base_retained
                && db.session.rules.log.changes.len() as u64 == base_changes
        );
        let _ = db.exec("INSERT INTO p VALUES(1); INSERT INTO ic VALUES(1, 1)")?;
        let bad_single = matches!(
            db.exec("INSERT INTO ic VALUES(2, 9999)"),
            Err(Error::Constraint)
        );
        let bad_multi = matches!(
            db.exec("INSERT INTO ic VALUES(3, 1), (4, 9999)"),
            Err(Error::Constraint)
        );
        assert!(bad_single && bad_multi);
        assert_eq!(connection_int(db, "SELECT count(*) FROM ic")?, 1);
        assert!(db.session.rules.log.live.len() == 48 && db.session.rules.log.immediate_live == 0);
        assert!(
            db.session.rules.log.retained == base_retained
                && db.session.rules.log.changes.len() as u64 == base_changes
        );
        let _ = db.exec("PRAGMA defer_foreign_keys=ON; INSERT INTO ic VALUES(5, 8888)")?;
        assert!(db.session.rules.log.live.len() == 49 && db.session.rules.log.immediate_live == 0);
        let ov_retained = db.session.rules.log.retained;
        let _ = db.exec("SAVEPOINT ov; PRAGMA defer_foreign_keys=OFF")?;
        assert!(db.session.rules.log.live.len() == 0 && db.session.rules.log.immediate_live == 0);
        let _ = db.exec("ROLLBACK TO ov; INSERT INTO other VALUES(99)")?;
        assert!(db.session.rules.log.live.len() == 49 && db.session.rules.log.immediate_live == 0);
        assert_eq!(db.session.rules.log.retained, ov_retained);
        let ov_commit = matches!(db.exec("COMMIT"), Err(Error::Constraint));
        assert!(ov_commit);
        let _ = db.exec("ROLLBACK")?;
        assert!(db.session.rules.log.live.len() == 0 && db.session.rules.log.immediate_live == 0);
        assert!(db.session.rules.log.retained == 0 && db.session.rules.log.changes.is_empty());
        let _ = db.exec("BEGIN; INSERT INTO dc VALUES(1, 500); SAVEPOINT alt")?;
        let alt_changes = db.session.rules.log.changes.len() as u64;
        let _ = db.exec("ALTER TABLE dc ADD COLUMN extra INTEGER REFERENCES p(id)")?;
        assert_eq!(db.session.rules.log.changes.len() as u64, alt_changes + 2);
        assert!(db.session.rules.log.live.len() == 1 && db.session.rules.log.immediate_live == 0);
        let alt_at = db.session.rules.log.live.values[0];
        assert!(
            matches!(&db.session.rules.log.changes[alt_at as usize], DebtDelta::Open(v1) if v1.rule.ordinal == 1)
        );
        let _ = db.exec("ROLLBACK TO alt")?;
        assert_eq!(db.session.rules.log.changes.len() as u64, alt_changes);
        assert!(db.session.rules.log.live.len() == 1 && db.session.rules.log.immediate_live == 0);
        let rest_at = db.session.rules.log.live.values[0];
        assert!(
            matches!(&db.session.rules.log.changes[rest_at as usize], DebtDelta::Open(v2) if v2.rule.ordinal == 0)
        );
        let _ = db.exec("RELEASE alt; INSERT INTO p VALUES(500); COMMIT")?;
        assert!(db.session.rules.log.live.len() == 0 && db.session.rules.log.immediate_live == 0);
        let _ = db.exec("CREATE TRIGGER p_del AFTER DELETE ON p BEGIN SELECT 1; END")?;
        let _ = db.exec("BEGIN; DELETE FROM p WHERE id=500")?;
        assert!(db.session.rules.log.live.len() == 1 && db.session.rules.log.immediate_live == 0);
        assert!(matches!(db.exec("COMMIT"), Err(Error::Constraint)));
        let _ = db.exec("ROLLBACK")?;
        assert!(db.session.rules.log.live.len() == 0 && db.session.rules.log.immediate_live == 0);
        Ok(())
    }
}

#[test]
fn nested_savepoints_and_failing_dml_rewind_interleaved_open_and_resolve_deltas_before_commit()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE p(id INTEGER PRIMARY KEY);
            CREATE TABLE c(id INTEGER PRIMARY KEY, pid INTEGER REFERENCES p(id) DEFERRABLE INITIALLY DEFERRED);
            CREATE TABLE ic(id INTEGER PRIMARY KEY, pid INTEGER REFERENCES p(id));
            PRAGMA foreign_keys=ON; BEGIN")?;
        for i in 1u64..41 {
            let _ = db.exec(&Str::from(format!(
                "INSERT INTO c VALUES({i}, {})",
                i + 1000
            )))?;
        }
        let _ = db.exec("SAVEPOINT s1")?;
        let ret_s1 = db.session.rules.log.retained;
        let chg_s1 = db.session.rules.log.changes.len() as u64;
        assert!(db.session.rules.log.live.len() == 40 && db.session.rules.log.immediate_live == 0);
        for &id in [1i64, 2i64, 10i64, 20i64].iter() {
            let _ = db.exec(&Str::from(format!("DELETE FROM c WHERE id={id}")))?;
        }
        let _ = db.exec(
            "INSERT INTO p VALUES(1005); INSERT INTO c VALUES(41, 1041), (42, 1042), (1, 2001)",
        )?;
        assert!(db.session.rules.log.live.len() == 38 && db.session.rules.log.immediate_live == 0);
        let _ = db.exec("SAVEPOINT s2")?;
        let ret_s2 = db.session.rules.log.retained;
        let chg_s2 = db.session.rules.log.changes.len() as u64;
        let _ = db.exec(
            "DELETE FROM c WHERE id=1; INSERT INTO p VALUES(1030); INSERT INTO c VALUES(43, 1043)",
        )?;
        assert!(db.session.rules.log.live.len() == 37 && db.session.rules.log.immediate_live == 0);
        let bad_ic = matches!(
            db.exec("INSERT INTO ic VALUES(1, 9999)"),
            Err(Error::Constraint)
        );
        assert!(bad_ic);
        assert!(db.session.rules.log.live.len() == 37 && db.session.rules.log.immediate_live == 0);
        let _ = db.exec("ROLLBACK TO s2")?;
        assert!(db.session.rules.log.live.len() == 38 && db.session.rules.log.immediate_live == 0);
        assert!(
            db.session.rules.log.retained == ret_s2
                && db.session.rules.log.changes.len() as u64 == chg_s2
        );
        assert_eq!(connection_int(db, "SELECT pid FROM c WHERE id=1")?, 2001);
        assert_eq!(connection_int(db, "SELECT count(*) FROM c WHERE id=43")?, 0);
        assert_eq!(
            connection_int(db, "SELECT count(*) FROM p WHERE id=1030")?,
            0
        );
        let _ = db.exec("RELEASE s2; ROLLBACK TO s1")?;
        assert!(db.session.rules.log.live.len() == 40 && db.session.rules.log.immediate_live == 0);
        assert!(
            db.session.rules.log.retained == ret_s1
                && db.session.rules.log.changes.len() as u64 == chg_s1
        );
        assert_eq!(connection_int(db, "SELECT pid FROM c WHERE id=1")?, 1001);
        let bad_commit = matches!(db.exec("COMMIT"), Err(Error::Constraint));
        assert!(bad_commit);
        for i in 1u64..41 {
            let _ = db.exec(&Str::from(format!("INSERT INTO p VALUES({})", i + 1000)))?;
        }
        assert!(db.session.rules.log.live.len() == 0 && db.session.rules.log.immediate_live == 0);
        let _ = db.exec("RELEASE s1")?;
        assert!(db.session.rules.log.changes.is_empty() && db.session.rules.log.retained == 0);
        assert!(
            db.session.rules.log.prev_open.is_empty()
                && db.session.rules.log.delta_immediate.is_empty()
        );
        let _ = db.exec("COMMIT")?;
        assert!(statement_run(db, "PRAGMA foreign_key_check")? == StepResult::Done);
        Ok(())
    }
}

#[test]
fn constraint_log_rewind_compaction_and_clear_debt_recovery_preserve_exact_state() -> TestResult {
    let mut log = constraint_log_with_key(default_hash_key());
    debt_mark(&mut log, LevelId { raw: 0 });
    // Open A (immediate), B (deferred), C (immediate), D (record deferred), plus duplicate and absent no-ops.
    open_debt(&mut log, fk_debt_test_v(0, 1, false), true)?;
    open_debt(&mut log, fk_debt_test_v(0, 1, false), true)?;
    resolve_debt(&mut log, fk_debt_test_v(0, 99, false))?;
    open_debt(&mut log, fk_debt_test_v(0, 2, false), false)?;
    open_debt(&mut log, fk_debt_test_v(1, 3, false), true)?;
    open_debt(&mut log, fk_debt_test_rec(0, "key-d"), false)?;
    assert!(log.changes.len() == 4 && log.live.len() == 4 && log.immediate_live == 2);
    assert!(log.prev_open.len() == 4 && log.delta_immediate.len() == 4);
    debt_mark(&mut log, LevelId { raw: 1 });
    let ret1 = log.retained;
    // Interleave resolves and re-opens, including an overridden transition on key A.
    resolve_debt(&mut log, fk_debt_test_v(0, 1, false))?;
    resolve_debt(&mut log, fk_debt_test_rec(0, "key-d"))?;
    open_debt(&mut log, fk_debt_test_v(0, 1, true), false)?;
    open_debt(&mut log, fk_debt_test_v(1, 5, false), true)?;
    resolve_debt(&mut log, fk_debt_test_v(1, 3, false))?;
    assert!(log.changes.len() == 9 && log.live.len() == 3 && log.immediate_live == 1);
    debt_mark(&mut log, LevelId { raw: 2 });
    let ret2 = log.retained;
    // No-op rewind at current tip.
    debt_rewind(&mut log, LevelId { raw: 2 })?;
    assert!(log.changes.len() == 9 && log.retained == ret2 && log.immediate_live == 1);
    // Resolving overridden A via a default Violation (overridden = false) keeps immediate_live unchanged.
    resolve_debt(&mut log, fk_debt_test_v(0, 1, false))?;
    resolve_debt(&mut log, fk_debt_test_v(0, 2, false))?;
    open_debt(&mut log, fk_debt_test_v(1, 6, false), true)?;
    resolve_debt(&mut log, fk_debt_test_v(1, 6, false))?;
    assert!(log.live.len() == 1 && log.immediate_live == 1);
    debt_rewind(&mut log, LevelId { raw: 2 })?;
    assert!(
        log.changes.len() == 9
            && log.retained == ret2
            && log.live.len() == 3
            && log.immediate_live == 1
    );
    assert!(log.prev_open.len() == 9 && log.delta_immediate.len() == 9);
    assert!(fk_debt_test_live_at(&log, &fk_debt_test_v(0, 2, false)) == Some(1));
    assert!(fk_debt_test_live_at(&log, &fk_debt_test_v(0, 1, false)) == Some(6));
    assert!(fk_debt_test_live_at(&log, &fk_debt_test_v(1, 5, false)) == Some(7));
    assert!(fk_debt_test_live_at(&log, &fk_debt_test_v(1, 3, false)) == None);
    assert!(fk_debt_test_live_at(&log, &fk_debt_test_rec(0, "key-d")) == None);
    assert!(fk_debt_test_live_at(&log, &fk_debt_test_v(1, 6, false)) == None);
    // Rewind to level 1 restores original Open indices, retained bytes, and immediate_live.
    debt_rewind(&mut log, LevelId { raw: 1 })?;
    assert!(
        log.changes.len() == 4
            && log.retained == ret1
            && log.live.len() == 4
            && log.immediate_live == 2
    );
    assert!(log.prev_open.len() == 4 && log.delta_immediate.len() == 4);
    assert!(fk_debt_test_live_at(&log, &fk_debt_test_v(0, 1, false)) == Some(0));
    assert!(fk_debt_test_live_at(&log, &fk_debt_test_v(0, 2, false)) == Some(1));
    assert!(fk_debt_test_live_at(&log, &fk_debt_test_v(1, 3, false)) == Some(2));
    assert!(fk_debt_test_live_at(&log, &fk_debt_test_rec(0, "key-d")) == Some(3));
    assert!(fk_debt_test_live_at(&log, &fk_debt_test_v(1, 5, false)) == None);
    // Resolve C and D so release compacts (6 > 2 * 2) while keeping A (immediate) and B (deferred).
    resolve_debt(&mut log, fk_debt_test_v(1, 3, false))?;
    resolve_debt(&mut log, fk_debt_test_rec(0, "key-d"))?;
    debt_release(&mut log, LevelId { raw: 1 })?;
    let key_cost = 256 + violation_key(&fk_debt_test_v(0, 1, false)).len() as u64 * 2;
    assert!(log.changes.len() == 2 && log.prev_open.len() == 2 && log.delta_immediate.len() == 2);
    assert!(log.live.len() == 2 && log.immediate_live == 1 && log.retained == key_cost * 2);
    assert!(fk_debt_test_live_at(&log, &fk_debt_test_v(0, 1, false)) == Some(0));
    assert!(fk_debt_test_live_at(&log, &fk_debt_test_v(0, 2, false)) == Some(1));
    // Partial clear_debt ResourceLimit rewinds cleanly with zero counter or retained drift.
    let tight = MAX_RETAINED - key_cost;
    log.retained = tight;
    let hit_limit = matches!(clear_debt(&mut log), Err(Error::ResourceLimit));
    assert!(hit_limit);
    assert!(log.changes.len() == 2 && log.prev_open.len() == 2 && log.delta_immediate.len() == 2);
    assert!(log.live.len() == 2 && log.immediate_live == 1 && log.retained == tight);
    assert!(
        debt_active(&log, &fk_debt_test_v(0, 1, false))
            && debt_active(&log, &fk_debt_test_v(0, 2, false))
    );
    // Rewind to empty root mark resets all tracking state.
    debt_rewind(&mut log, LevelId { raw: 0 })?;
    assert!(log.changes.is_empty() && log.prev_open.is_empty() && log.delta_immediate.is_empty());
    assert_eq!(log.delta_live.len() as u64, 0);
    assert!(log.live.len() == 0 && log.immediate_live == 0 && log.retained == 0);
    Ok(())
}

#[test]
fn constraint_log_with_key_tracks_rewinds_and_compacts_debt_with_a_non_zero_sipkey() -> TestResult {
    let key = SipKey::from_bytes([
        0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff,
        0x01,
    ]);
    let mut log = constraint_log_with_key(key);
    debt_mark(&mut log, LevelId { raw: 0 });
    // Open 6 entries to promote SecureMap past small mode (4), then rewind to 0 via live.clear().
    for i in 1u64..7 {
        let imm = (i & 1) == 1;
        open_debt(&mut log, fk_debt_test_v(0, i as i64, imm), imm)?;
    }
    assert!(log.changes.len() == 6 && log.live.len() == 6 && log.immediate_live == 3);
    assert!(debt_active(&log, &fk_debt_test_v(0, 6, false)));
    debt_rewind(&mut log, LevelId { raw: 0 })?;
    assert!(
        log.changes.is_empty()
            && log.live.len() == 0
            && log.immediate_live == 0
            && log.retained == 0
    );
    assert!(!debt_active(&log, &fk_debt_test_v(0, 1, false)));
    // Re-populate past small mode, rewind a Resolve delta, then compact via debt_release (live.clear()).
    debt_mark(&mut log, LevelId { raw: 1 });
    for i in 1u64..7 {
        open_debt(&mut log, fk_debt_test_v(0, i as i64, false), i <= 2)?;
    }
    resolve_debt(&mut log, fk_debt_test_v(0, 3, false))?;
    resolve_debt(&mut log, fk_debt_test_v(0, 4, false))?;
    resolve_debt(&mut log, fk_debt_test_v(0, 5, false))?;
    debt_mark(&mut log, LevelId { raw: 2 });
    resolve_debt(&mut log, fk_debt_test_v(0, 1, false))?;
    assert!(log.live.len() == 2 && log.immediate_live == 1);
    debt_rewind(&mut log, LevelId { raw: 2 })?;
    assert!(log.live.len() == 3 && log.immediate_live == 2);
    assert!(fk_debt_test_live_at(&log, &fk_debt_test_v(0, 1, false)) == Some(0));
    debt_release(&mut log, LevelId { raw: 2 })?;
    debt_release(&mut log, LevelId { raw: 1 })?;
    let key_cost = 256 + violation_key(&fk_debt_test_v(0, 1, false)).len() as u64 * 2;
    assert!(
        log.changes.len() == 3
            && log.live.len() == 3
            && log.immediate_live == 2
            && log.retained == key_cost * 3
    );
    assert!(fk_debt_test_live_at(&log, &fk_debt_test_v(0, 1, false)) == Some(0));
    assert!(fk_debt_test_live_at(&log, &fk_debt_test_v(0, 2, false)) == Some(1));
    assert!(fk_debt_test_live_at(&log, &fk_debt_test_v(0, 6, false)) == Some(2));
    assert!(!debt_active(&log, &fk_debt_test_v(0, 3, false)));
    assert!(!debt_active(&log, &fk_debt_test_v(0, 4, false)));
    assert!(!debt_active(&log, &fk_debt_test_v(0, 5, false)));
    Ok(())
}

#[test]
fn keyed_writer_admission_preserve_classes_and_fk_reset_accept_a_non_zero_sipkey() -> TestResult {
    let key = SipKey::from_bytes([
        0xa1, 0xb2, 0xc3, 0xd4, 0xe5, 0xf6, 0x07, 0x18, 0x29, 0x3a, 0x4b, 0x5c, 0x6d, 0x7e, 0x8f,
        0x90,
    ]);
    {
        let _fs = MemRoot::new();

        let mut script = Bytes::with_capacity(4096);
        for i in 0u64..20 {
            script.extend_from_slice(Str::from(format!("CREATE TABLE T_{i}(id INTEGER PRIMARY KEY, u INT UNIQUE, k INT); CREATE INDEX Ix_{i} ON t_{i}(k);")).as_bytes());
        }
        assert_eq!(&*write_test_script(&bytes_to_str(&script)?)?, "");
        {
            let p = test_pager("/db", 4)?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            let mut facts = empty_evidence();
            let w = admit_writer_with_key(p, &mut facts, key)?;
            assert!(w.schema.tables.len() == 20 && w.schema.indexes.len() == 40);
            let mut out: Vec<Classes> = Vec::new();
            for ti in 0u64..20 {
                record_classes(p, &w, TableId { raw: ti as u32 }, &mut out)?;
            }
            let kept = preserve_classes_with_key(
                p,
                &w,
                &w,
                &Evidence {
                    coverage: Vec::new(),
                    committed: out,
                    current: ClassWork::Same,
                    trusted: false,
                },
                key,
            )?;
            assert!(matches!(kept, ClassWork::Active(_)));
        }
        let db = Database::open_writer_with_key("/db", "", key)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE p(id INTEGER PRIMARY KEY);
            CREATE TABLE c(id INTEGER PRIMARY KEY, pid INTEGER REFERENCES p(id) DEFERRABLE INITIALLY DEFERRED);
            PRAGMA foreign_keys=ON; BEGIN; INSERT INTO c VALUES(1, 99)")?;
        assert_eq!(db.session.rules.log.live.len(), 1);
        let _ = db.exec("ROLLBACK")?;
        assert_eq!(db.session.rules.log.live.len(), 0);
        let _ = db.exec("BEGIN; INSERT INTO c VALUES(1, 99); INSERT INTO p VALUES(99); COMMIT")?;
        assert_eq!(db.session.rules.log.live.len(), 0);
        Ok(())
    }
}

#[test]
fn deferred_fk_reconciliation_indexes_parent_keys_and_skips_unrelated_or_non_key_writes()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE p(id INTEGER PRIMARY KEY, note TEXT);
            CREATE TABLE c(id INTEGER PRIMARY KEY, pid INTEGER REFERENCES p(id) DEFERRABLE INITIALLY DEFERRED);
            CREATE TABLE p2(id INTEGER PRIMARY KEY);
            CREATE TABLE c2(id INTEGER PRIMARY KEY, pid INTEGER REFERENCES p2(id) DEFERRABLE INITIALLY DEFERRED);
            CREATE TABLE other(id INTEGER PRIMARY KEY);
            PRAGMA foreign_keys=ON; BEGIN")?;
        for i in 1u64..101 {
            let _ = db.exec(&Str::from(format!(
                "INSERT INTO c VALUES({i}, {})",
                i + 1000
            )))?;
        }
        assert!(db.session.rules.log.live.len() == 100 && db.session.rules.log.repair_checks == 0);
        assert!(
            db.session.rules.log.repair_idx.len() == 1
                && !db.session.rules.log.repair_idx[0].index_valid
        );
        for i in 1u64..17 {
            let _ = db.exec(&Str::from(format!(
                "INSERT INTO other VALUES({i}); INSERT INTO p2 VALUES({i})"
            )))?;
        }
        assert!(
            db.session.rules.log.repair_checks == 0
                && !db.session.rules.log.repair_idx[0].index_valid
        );
        let _ = db.exec("INSERT INTO p VALUES(1, 'a')")?;
        assert!(db.session.rules.log.live.len() == 100 && db.session.rules.log.repair_checks == 0);
        assert!(
            db.session.rules.log.repair_idx[0].index_valid
                && db.session.rules.log.repair_idx[0].index_scans == 100
        );
        for i in 2u64..18 {
            let _ = db.exec(&Str::from(format!("INSERT INTO p VALUES({i}, 'a')")))?;
        }
        for i in 1u64..18 {
            let _ = db.exec(&Str::from(format!("UPDATE p SET note='b' WHERE id={i}")))?;
        }
        assert!(
            db.session.rules.log.repair_checks == 0
                && db.session.rules.log.repair_idx[0].index_scans == 100
        );
        for i in 1u64..101 {
            let _ = db.exec(&Str::from(format!(
                "INSERT INTO p VALUES({}, 'ok')",
                i + 1000
            )))?;
        }
        assert!(db.session.rules.log.live.len() == 0 && db.session.rules.log.repair_checks == 100);
        assert!(db.session.rules.log.repair_idx[0].index_scans <= 320);
        let _ = db.exec("COMMIT")?;
        assert!(statement_run(db, "PRAGMA foreign_key_check")? == StepResult::Done);
        Ok(())
    }
}

#[test]
fn deferred_fk_reconciliation_matches_nocase_rtrim_pk_collation_override_and_numeric_affinity()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE p_nc(k TEXT COLLATE NOCASE PRIMARY KEY);
            CREATE TABLE c_nc(id INTEGER PRIMARY KEY, k TEXT REFERENCES p_nc(k) DEFERRABLE INITIALLY DEFERRED);
            CREATE TABLE p_rt(k TEXT COLLATE RTRIM PRIMARY KEY);
            CREATE TABLE c_rt(id INTEGER PRIMARY KEY, k TEXT REFERENCES p_rt(k) DEFERRABLE INITIALLY DEFERRED);
            CREATE TABLE p_ovr(x TEXT COLLATE NOCASE, PRIMARY KEY(x COLLATE BINARY));
            CREATE TABLE c_ovr(id INTEGER PRIMARY KEY, k TEXT REFERENCES p_ovr DEFERRABLE INITIALLY DEFERRED);
            CREATE TABLE p_real(k REAL UNIQUE);
            CREATE TABLE c_real(id INTEGER PRIMARY KEY, x REFERENCES p_real(k) DEFERRABLE INITIALLY DEFERRED);
            CREATE TABLE p_int(id INTEGER PRIMARY KEY);
            CREATE TABLE c_int(id INTEGER PRIMARY KEY, pid REFERENCES p_int(id) DEFERRABLE INITIALLY DEFERRED);
            PRAGMA foreign_keys=ON")?;
        let _ = db.exec(
            "BEGIN; INSERT INTO c_nc VALUES(1, 'alpha'), (2, 'ALPHA'), (3, 'beta');
            INSERT INTO c_rt VALUES(1, 'hi   '), (2, 'hi'), (3, 'hi!')",
        )?;
        let _ = db.exec("INSERT INTO p_nc VALUES('AlPhA')")?;
        assert!(db.session.rules.log.live.len() == 4 && db.session.rules.log.repair_checks == 2);
        let _ = db.exec("INSERT INTO p_rt VALUES('hi ')")?;
        assert!(db.session.rules.log.live.len() == 2 && db.session.rules.log.repair_checks == 4);
        let _ =
            db.exec("INSERT INTO p_nc VALUES('BETA'); INSERT INTO p_rt VALUES('hi!'); COMMIT")?;
        assert!(statement_run(db, "PRAGMA foreign_key_check")? == StepResult::Done);
        let _ =
            db.exec("INSERT INTO p_ovr VALUES('AX'); BEGIN; INSERT INTO c_ovr VALUES(1, 'ax')")?;
        assert_eq!(db.session.rules.log.live.len(), 1);
        let _ = db.exec("UPDATE p_ovr SET x='ax' WHERE x='AX'")?;
        assert_eq!(db.session.rules.log.live.len(), 0);
        let _ = db.exec("COMMIT")?;
        let _ =
            db.exec("BEGIN; INSERT INTO c_real VALUES(1, 1), (2, -0.0), (3, 9007199254740993)")?;
        let _ = db.exec("INSERT INTO p_real VALUES(1.0)")?;
        assert_eq!(db.session.rules.log.live.len(), 2);
        let _ = db.exec("INSERT INTO p_real VALUES(0)")?;
        assert_eq!(db.session.rules.log.live.len(), 1);
        let r0 = db.session.rules.log.repair_checks;
        let _ = db.exec("INSERT INTO p_real VALUES(9007199254740992.0)")?;
        assert!(db.session.rules.log.live.len() == 1 && db.session.rules.log.repair_checks == r0);
        let _ = db.exec("DELETE FROM c_real WHERE id=3; COMMIT")?;
        let _ = db.exec(
            "BEGIN; INSERT INTO c_int VALUES(1, '007'), (2, 7.0), (3, -0.0), (4, 'nope'), (5, 1.5)",
        )?;
        let _ = db.exec("INSERT INTO p_int VALUES(7)")?;
        assert_eq!(db.session.rules.log.live.len(), 3);
        let _ = db.exec("INSERT INTO p_int VALUES(0)")?;
        assert_eq!(db.session.rules.log.live.len(), 2);
        let bad = matches!(db.exec("COMMIT"), Err(Error::Constraint));
        assert!(bad);
        let _ = db.exec("DELETE FROM c_int WHERE id IN (4, 5); COMMIT")?;
        assert!(statement_run(db, "PRAGMA foreign_key_check")? == StepResult::Done);
        Ok(())
    }
}

#[test]
fn deferred_fk_reconciliation_handles_composite_keys_savepoints_bulk_promotion_and_overrides()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE p_comp(a TEXT COLLATE NOCASE, b INTEGER, note TEXT, PRIMARY KEY(a, b)) WITHOUT ROWID;
            CREATE TABLE c_comp(id INTEGER PRIMARY KEY, x TEXT, y TEXT,
                FOREIGN KEY(x, y) REFERENCES p_comp(b, a) DEFERRABLE INITIALLY DEFERRED);
            CREATE TABLE node(id INTEGER PRIMARY KEY, pid INTEGER REFERENCES node(id) DEFERRABLE INITIALLY DEFERRED);
            CREATE TABLE ps(id INTEGER PRIMARY KEY);
            CREATE TABLE cs(id INTEGER PRIMARY KEY, pid INTEGER REFERENCES ps(id) DEFERRABLE INITIALLY DEFERRED);
            CREATE TABLE po(id INTEGER PRIMARY KEY);
            CREATE TABLE co(id INTEGER PRIMARY KEY, pid INTEGER REFERENCES po(id));
            PRAGMA foreign_keys=ON")?;
        let _ = db.exec("BEGIN; INSERT INTO c_comp VALUES(1, '010', 'foo'), (2, '020', 'bar'), (3, '010', 'FOO');
            INSERT INTO p_comp VALUES('Foo', 10, 'n1')")?;
        assert!(db.session.rules.log.live.len() == 1 && db.session.rules.log.repair_checks == 2);
        let _ = db.exec("UPDATE p_comp SET note='n2' WHERE a='foo' AND b=10")?;
        assert_eq!(db.session.rules.log.repair_checks, 2);
        let _ = db.exec(
            "INSERT INTO p_comp VALUES('tmp', 99, 't'); UPDATE p_comp SET a='BAR', b=20 WHERE b=99",
        )?;
        assert_eq!(db.session.rules.log.live.len(), 0);
        let _ = db.exec("INSERT INTO node VALUES(1, 2), (2, 3), (3, 1); COMMIT")?;
        assert!(statement_run(db, "PRAGMA foreign_key_check")? == StepResult::Done);
        let _ = db.exec("BEGIN")?;
        for i in 1u64..21 {
            let _ = db.exec(&Str::from(format!(
                "INSERT INTO cs VALUES({i}, {})",
                i + 100
            )))?;
        }
        let _ = db.exec("INSERT INTO ps VALUES(1); SAVEPOINT s1; INSERT INTO ps VALUES(105)")?;
        assert!(
            db.session.rules.log.live.len() == 19
                && db.session.rules.log.repair_idx[0].index_scans == 20
        );
        let _ = db.exec("ROLLBACK TO s1")?;
        assert!(
            db.session.rules.log.live.len() == 20 && db.session.rules.log.repair_idx[0].index_valid
        );
        let _ = db.exec("INSERT INTO ps VALUES(105)")?;
        assert!(
            db.session.rules.log.live.len() == 19
                && db.session.rules.log.repair_idx[0].index_scans == 20
        );
        let _ = db.exec("SAVEPOINT s2; INSERT INTO cs VALUES(21, 121); INSERT INTO ps VALUES(2); ROLLBACK TO s2")?;
        assert!(
            db.session.rules.log.live.len() == 19
                && !db.session.rules.log.repair_idx[0].index_valid
        );
        let _ = db.exec("INSERT INTO ps VALUES(106)")?;
        assert!(
            db.session.rules.log.live.len() == 18 && db.session.rules.log.repair_idx[0].index_valid
        );
        let _ = db.exec("SAVEPOINT s3; INSERT INTO cs VALUES(22, 122); SAVEPOINT s4; DELETE FROM cs WHERE id=22;
            INSERT INTO ps VALUES(3); ROLLBACK TO s4")?;
        assert!(
            db.session.rules.log.live.len() == 19
                && !db.session.rules.log.repair_idx[0].index_valid
        );
        let _ = db.exec("INSERT INTO ps VALUES(122)")?;
        assert_eq!(db.session.rules.log.live.len(), 18);
        let _ = db.exec("ROLLBACK")?;
        let _ = db.exec("BEGIN")?;
        for i in 1u64..21 {
            let _ = db.exec(&Str::from(format!("INSERT INTO cs VALUES({i}, {i})")))?;
        }
        let _ = db.exec("INSERT INTO ps VALUES(1),(2),(3),(4),(5),(6),(7),(8),(9),(10),(11),(12),(13),(14),(15),(16),(17),(18),(19),(20)")?;
        assert!(db.session.rules.log.live.len() == 0 && db.session.rules.log.repair_checks == 20);
        assert_eq!(db.session.rules.log.repair_idx[0].index_scans, 0);
        let _ = db.exec("COMMIT; BEGIN")?;
        for i in 21u64..41 {
            let _ = db.exec(&Str::from(format!("INSERT INTO cs VALUES({i}, {i})")))?;
        }
        let _ = db.exec("INSERT INTO ps VALUES(999)")?;
        assert!(
            db.session.rules.log.repair_idx[0].index_valid
                && db.session.rules.log.repair_idx[0].index_scans == 20
        );
        let _ = db.exec("INSERT INTO ps VALUES(21),(22),(23),(24),(25),(26),(27),(28),(29),(30),(31),(32),(33),(34),(35),(36),(37),(38),(39),(40)")?;
        assert!(db.session.rules.log.live.len() == 0 && db.session.rules.log.repair_checks == 20);
        assert_eq!(db.session.rules.log.repair_idx[0].index_scans, 20);
        let _ = db.exec("COMMIT")?;
        let _ = db.exec(
            "BEGIN; PRAGMA defer_foreign_keys=ON; INSERT INTO co VALUES(1, 50);
            SAVEPOINT ov; PRAGMA defer_foreign_keys=OFF; ROLLBACK TO ov; INSERT INTO po VALUES(50)",
        )?;
        assert!(
            db.session.rules.log.live.len() == 1
                && db.session.rules.log.repair_idx[0].override_seen
        );
        let _ = db.exec("PRAGMA defer_foreign_keys=ON; INSERT INTO po VALUES(51)")?;
        assert_eq!(db.session.rules.log.live.len(), 0);
        let _ = db.exec("INSERT INTO co VALUES(2, 60)")?;
        let u0 = db.session.rules.log.repair_checks;
        db.session.rules.repair = true;
        let Some(cat) = &db.session.catalog else {
            return Err(Error::Corrupt.into());
        };
        reconcile_debt(
            &mut db.session.pager,
            cat,
            &db.session.facts,
            &mut db.session.rules,
        )?;
        assert!(!db.session.rules.repair && db.session.rules.log.repair_checks == u0 + 1);
        assert_eq!(db.session.rules.log.live.len(), 1);
        let _ = db.exec("INSERT INTO po VALUES(60); COMMIT")?;
        assert!(statement_run(db, "PRAGMA foreign_key_check")? == StepResult::Done);
        Ok(())
    }
}

#[test]
fn deferred_fk_reconciliation_preserves_override_state_across_savepoints_and_rescans_after_ddl()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "CREATE TABLE po(id INTEGER PRIMARY KEY);
            CREATE TABLE co(id INTEGER PRIMARY KEY, pid INTEGER REFERENCES po(id));
            CREATE TABLE p(k INTEGER);
            CREATE UNIQUE INDEX ux ON p(k);
            CREATE TABLE c(k INTEGER REFERENCES p(k));
            PRAGMA foreign_keys=ON",
        )?;
        let _ = db.exec(
            "BEGIN; PRAGMA defer_foreign_keys=ON; INSERT INTO co VALUES(1, 50);
            SAVEPOINT ov; PRAGMA defer_foreign_keys=OFF; ROLLBACK TO ov; INSERT INTO po VALUES(50)",
        )?;
        assert!(
            db.session.rules.log.live.len() == 1
                && db.session.rules.log.repair_idx[0].override_seen
        );
        let _ = db.exec("SAVEPOINT s2; PRAGMA defer_foreign_keys=ON; INSERT INTO po VALUES(51)")?;
        assert!(
            db.session.rules.log.live.len() == 0
                && !db.session.rules.log.repair_idx[0].override_seen
        );
        let _ = db.exec("ROLLBACK TO s2")?;
        assert!(
            db.session.rules.log.live.len() == 1
                && db.session.rules.log.repair_idx[0].override_seen
        );
        let _ = db.exec("INSERT INTO po VALUES(52); COMMIT")?;
        assert_eq!(db.session.rules.log.live.len(), 0);
        let _ = db.exec("DELETE FROM co; DELETE FROM po;
            BEGIN; PRAGMA defer_foreign_keys=ON; INSERT INTO co VALUES(1, 50);
            SAVEPOINT ov; PRAGMA defer_foreign_keys=OFF; ROLLBACK TO ov; INSERT INTO po VALUES(50);
            SAVEPOINT s2; DELETE FROM po WHERE id=50; PRAGMA defer_foreign_keys=ON; INSERT INTO po VALUES(51)")?;
        assert!(
            db.session.rules.log.live.len() == 1
                && !db.session.rules.log.repair_idx[0].override_seen
        );
        let _ = db.exec("ROLLBACK TO s2")?;
        assert!(
            db.session.rules.log.live.len() == 1
                && db.session.rules.log.repair_idx[0].override_seen
        );
        let _ = db.exec("INSERT INTO po VALUES(52); COMMIT")?;
        assert_eq!(db.session.rules.log.live.len(), 0);
        let _ = db.exec(
            "BEGIN; PRAGMA defer_foreign_keys=ON; INSERT INTO c VALUES(1);
            DROP INDEX ux; INSERT INTO p VALUES(1); CREATE UNIQUE INDEX ux ON p(k);
            INSERT INTO p VALUES(2); COMMIT",
        )?;
        assert!(statement_run(db, "PRAGMA foreign_key_check")? == StepResult::Done);
        let _ = db.exec("BEGIN; PRAGMA defer_foreign_keys=ON; INSERT INTO c VALUES(10); INSERT INTO p VALUES(99)")?;
        assert!(
            db.session.rules.log.live.len() == 1 && db.session.rules.log.repair_idx[0].index_valid
        );
        let _ = db.exec(
            "DROP INDEX ux; INSERT INTO p VALUES(10); CREATE UNIQUE INDEX ux ON p(k);
            SAVEPOINT ds0; DELETE FROM p WHERE k=10; INSERT INTO p VALUES(11)",
        )?;
        assert_eq!(db.session.rules.log.live.len(), 1);
        let _ = db.exec("ROLLBACK TO ds0; SAVEPOINT ds; INSERT INTO p VALUES(11)")?;
        assert_eq!(db.session.rules.log.live.len(), 0);
        let _ = db.exec("ROLLBACK TO ds; INSERT INTO p VALUES(12); COMMIT")?;
        assert!(statement_run(db, "PRAGMA foreign_key_check")? == StepResult::Done);
        Ok(())
    }
}

#[test]
fn deferred_fk_debtrepair_maps_work_past_sm_small_max_with_a_non_zero_sipkey_across_clear_and_reset()
-> TestResult {
    let key = SipKey::from_bytes([
        0x31, 0x42, 0x53, 0x64, 0x75, 0x86, 0x97, 0xa8, 0xb9, 0xca, 0xdb, 0xec, 0xfd, 0x0e, 0x1f,
        0x20,
    ]);
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer_with_key("/db", "", key)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        for i in 0u64..8 {
            let _ = db.exec(&Str::from(format!("CREATE TABLE p{i}(id INTEGER PRIMARY KEY);
                CREATE TABLE c{i}(id INTEGER PRIMARY KEY, pid INTEGER REFERENCES p{i}(id) DEFERRABLE INITIALLY DEFERRED)")))?;
        }
        // Populate rule_slots past SM_SMALL_MAX (4), then roll back to 0 to trigger debt_repair_reset.
        let _ = db.exec("PRAGMA foreign_keys=ON; BEGIN; SAVEPOINT s0")?;
        for i in 0u64..8 {
            let _ = db.exec(&Str::from(format!(
                "INSERT INTO c{i} VALUES(1, {})",
                500 + i
            )))?;
        }
        assert!(
            db.session.rules.log.live.len() == 8
                && db.session.rules.log.repair_idx[0].rule_slots.len() == 8
        );
        let _ = db.exec("ROLLBACK TO s0")?;
        assert_eq!(db.session.rules.log.live.len(), 0);
        assert_eq!(db.session.rules.log.repair_idx[0].rule_slots.len(), 0);
        assert_eq!(db.session.rules.log.repair_idx[0].hint_slots.len(), 0);
        assert_eq!(db.session.rules.log.repair_idx[0].index_map.len(), 0);
        // Promote rule_slots (8), hint_slots (1 rule + 8 keys = 9), and index_map (13 + 14 = 27) past SM_SMALL_MAX.
        for i in 1u64..13 {
            let _ = db.exec(&Str::from(format!(
                "INSERT INTO c0 VALUES({i}, {})",
                100 + i
            )))?;
        }
        for i in 1u64..8 {
            let _ = db.exec(&Str::from(format!(
                "INSERT INTO c{i} VALUES(1, {})",
                100 + i
            )))?;
        }
        assert!(
            db.session.rules.log.live.len() == 19
                && db.session.rules.log.repair_idx[0].rule_slots.len() == 8
        );
        let _ = db.exec("INSERT INTO p0 VALUES(101),(102),(103),(104),(105),(106),(107),(108)")?;
        assert!(db.session.rules.log.live.len() == 11 && db.session.rules.log.repair_checks == 8);
        assert_eq!(db.session.rules.log.repair_idx[0].hint_slots.len(), 0);
        assert!(
            db.session.rules.log.repair_idx[0].index_valid
                && db.session.rules.log.repair_idx[0].index_map.len() == 27
        );
        // Invalidate index_map via savepoint rollback (clear path), then reuse cleared hint_slots and index_map past SM_SMALL_MAX.
        let _ = db.exec("SAVEPOINT s1; INSERT INTO c0 VALUES(13, 113); INSERT INTO p0 VALUES(999); ROLLBACK TO s1")?;
        assert!(
            db.session.rules.log.live.len() == 11
                && !db.session.rules.log.repair_idx[0].index_valid
        );
        assert_eq!(db.session.rules.log.repair_idx[0].index_map.len(), 0);
        let _ = db.exec("INSERT INTO p0 VALUES(109),(110),(111),(112),(901),(902),(903),(904)")?;
        assert!(db.session.rules.log.live.len() == 7 && db.session.rules.log.repair_checks == 12);
        assert!(
            db.session.rules.log.repair_idx[0].index_valid
                && db.session.rules.log.repair_idx[0].index_map.len() == 19
        );
        // Drain remaining debt to trigger debt_repair_reset (drop_storage = true), then repopulate past SM_SMALL_MAX and commit.
        for i in 1u64..8 {
            let _ = db.exec(&Str::from(format!("INSERT INTO p{i} VALUES({})", 100 + i)))?;
        }
        assert!(db.session.rules.log.live.len() == 0 && db.session.rules.log.repair_checks == 19);
        assert_eq!(db.session.rules.log.repair_idx[0].rule_slots.len(), 0);
        assert_eq!(db.session.rules.log.repair_idx[0].hint_slots.len(), 0);
        assert_eq!(db.session.rules.log.repair_idx[0].index_map.len(), 0);
        for i in 0u64..8 {
            let _ = db.exec(&Str::from(format!(
                "INSERT INTO c{i} VALUES(20, {})",
                200 + i
            )))?;
        }
        assert!(
            db.session.rules.log.live.len() == 8
                && db.session.rules.log.repair_idx[0].rule_slots.len() == 8
        );
        let _ = db.exec("INSERT INTO p0 VALUES(200),(911),(912),(913),(914),(915),(916),(917)")?;
        assert!(db.session.rules.log.live.len() == 7 && db.session.rules.log.repair_checks == 20);
        assert!(
            db.session.rules.log.repair_idx[0].index_valid
                && db.session.rules.log.repair_idx[0].index_map.len() == 16
        );
        for i in 1u64..8 {
            let _ = db.exec(&Str::from(format!("INSERT INTO p{i} VALUES({})", 200 + i)))?;
        }
        let _ = db.exec("COMMIT")?;
        assert!(statement_run(db, "PRAGMA foreign_key_check")? == StepResult::Done);
        Ok(())
    }
}

#[test]
fn incoming_fk_checks_and_actions_on_parent_delete_and_update_seek_without_rowid_pk_prefixes_and_certified_child_indexes_83()
-> TestResult {
    let tmp = TempDir::with_prefix("fk-incoming-idx-835")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    // 1. O(log N) page-request proof for parent DELETE with WITHOUT ROWID child PK prefix AND rowid child index vs unindexed child.
    let db = Database::open_rw(&Str::from(format!("{dir}/fk.db")))?;
    let mut db_scope = Scoped::new(db, Database::close);
    let db = &mut *db_scope;
    let _ = db.exec("    PRAGMA page_size = 512;
    PRAGMA foreign_keys = ON;
    CREATE TABLE p_wr(id INTEGER PRIMARY KEY) STRICT;
    CREATE TABLE c_wr(parent_id INTEGER NOT NULL REFERENCES p_wr(id), pos INTEGER NOT NULL, pad TEXT NOT NULL, PRIMARY KEY(parent_id, pos)) STRICT, WITHOUT ROWID;
    CREATE TABLE p_rw(id INTEGER PRIMARY KEY) STRICT;
    CREATE TABLE c_rw(id INTEGER PRIMARY KEY, parent_id INTEGER NOT NULL REFERENCES p_rw(id), pos INTEGER NOT NULL, pad TEXT NOT NULL) STRICT;
    CREATE INDEX c_rw_pid ON c_rw(parent_id, pos);
    CREATE TABLE p_un(id INTEGER PRIMARY KEY) STRICT;
    CREATE TABLE c_un(id INTEGER PRIMARY KEY, parent_id INTEGER NOT NULL REFERENCES p_un(id), pad TEXT NOT NULL) STRICT;
    BEGIN;")?;
    let pad64 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    for i in 1i64..801 {
        let _ = db.exec_params("INSERT INTO p_wr VALUES (?)", &[OwnedVal::Int(i)])?;
        if i < 799 {
            let _ = db.exec_params(
                "INSERT INTO c_wr VALUES (?, 0, ?)",
                &[OwnedVal::Int(i), OwnedVal::Text(pad64.as_bytes().to_vec())],
            )?;
        }
        let _ = db.exec_params("INSERT INTO p_rw VALUES (?)", &[OwnedVal::Int(i)])?;
        if i < 798 {
            let _ = db.exec_params(
                "INSERT INTO c_rw VALUES (?, ?, 0, ?)",
                &[
                    OwnedVal::Int(i),
                    OwnedVal::Int(i),
                    OwnedVal::Text(pad64.as_bytes().to_vec()),
                ],
            )?;
        }
        let _ = db.exec_params("INSERT INTO p_un VALUES (?)", &[OwnedVal::Int(i)])?;
        if i < 799 {
            let _ = db.exec_params(
                "INSERT INTO c_un VALUES (?, ?, ?)",
                &[
                    OwnedVal::Int(i),
                    OwnedVal::Int(i),
                    OwnedVal::Text(pad64.as_bytes().to_vec()),
                ],
            )?;
        }
    }
    let _ = db.exec("COMMIT")?;
    // Existing child blocks parent DELETE (NO ACTION); absent child succeeds in O(log N) requests.
    assert!(matches!(
        db.exec_params("DELETE FROM p_wr WHERE id = ?", &[OwnedVal::Int(10)]),
        Err(Error::Constraint)
    ));
    let q0 = db.session.pager.requests;
    let _ = db.exec_params("DELETE FROM p_wr WHERE id = ?", &[OwnedVal::Int(800)])?;
    let wr_fk_reqs = db.session.pager.requests - q0;
    // Rowid child: first parent DELETE certifies c_rw_pid once; second parent DELETE runs in O(log N) requests.
    assert!(matches!(
        db.exec_params("DELETE FROM p_rw WHERE id = ?", &[OwnedVal::Int(10)]),
        Err(Error::Constraint)
    ));
    let _ = db.exec_params("DELETE FROM p_rw WHERE id = ?", &[OwnedVal::Int(799)])?;
    let q1 = db.session.pager.requests;
    let _ = db.exec_params("DELETE FROM p_rw WHERE id = ?", &[OwnedVal::Int(800)])?;
    let rw_fk_reqs = db.session.pager.requests - q1;
    let q2 = db.session.pager.requests;
    let _ = db.exec_params("DELETE FROM p_un WHERE id = ?", &[OwnedVal::Int(800)])?;
    let un_fk_reqs = db.session.pager.requests - q2;
    assert!(wr_fk_reqs * 4 < un_fk_reqs);
    assert!(rw_fk_reqs * 4 < un_fk_reqs);
    // 2. FK actions (RESTRICT, CASCADE, SET NULL, SET DEFAULT), multi-column composite FK, NULL exemption,
    //    self-referencing WITHOUT ROWID FK, partial child index safety control, and mismatched collation safety control.
    let _ = db.exec("    CREATE TABLE par_act(a INT NOT NULL, b TEXT NOT NULL, PRIMARY KEY(a, b));
    CREATE TABLE ch_casc(a INT NOT NULL, b TEXT NOT NULL, seq INT NOT NULL, PRIMARY KEY(a, b, seq), FOREIGN KEY(a, b) REFERENCES par_act(a, b) ON DELETE CASCADE ON UPDATE CASCADE) WITHOUT ROWID;
    CREATE TABLE ch_null(id INTEGER PRIMARY KEY, a INT, b TEXT, FOREIGN KEY(a, b) REFERENCES par_act(a, b) ON DELETE SET NULL ON UPDATE CASCADE);
    CREATE INDEX ch_null_ab ON ch_null(a, b);
    CREATE TABLE ch_dflt(id INTEGER PRIMARY KEY, a INT DEFAULT 0, b TEXT DEFAULT 'root', FOREIGN KEY(a, b) REFERENCES par_act(a, b) ON DELETE SET DEFAULT);
    CREATE INDEX ch_dflt_ab ON ch_dflt(a, b);
    INSERT INTO par_act VALUES(0, 'root'), (1, 'x'), (2, 'y');
    INSERT INTO ch_casc VALUES(1, 'x', 1), (1, 'x', 2), (2, 'y', 1);
    INSERT INTO ch_null VALUES(10, 1, 'x'), (11, NULL, 'x'), (12, 2, 'y');
    INSERT INTO ch_dflt VALUES(20, 2, 'y');")?;
    let _ = db.exec("UPDATE par_act SET a = 9 WHERE a = 1 AND b = 'x'")?;
    assert_eq!(
        connection_int(db, "SELECT count(*) FROM ch_casc WHERE a = 9 AND b = 'x'")?,
        2
    );
    assert_eq!(
        connection_int(db, "SELECT count(*) FROM ch_null WHERE a = 9 AND b = 'x'")?,
        1
    );
    let _ = db.exec("DELETE FROM par_act WHERE a = 9 AND b = 'x'")?;
    assert_eq!(connection_int(db, "SELECT count(*) FROM ch_casc")?, 1);
    assert_eq!(
        connection_int(db, "SELECT count(*) FROM ch_null WHERE a IS NULL")?,
        2
    );
    let _ = db.exec("DELETE FROM par_act WHERE a = 2 AND b = 'y'")?;
    assert_eq!(connection_int(db, "SELECT count(*) FROM ch_casc")?, 0);
    assert_eq!(
        connection_int(db, "SELECT a FROM ch_dflt WHERE id = 20")?,
        0
    );
    let _ = db.exec("    CREATE TABLE self_wr(pid INT NOT NULL, id INT NOT NULL UNIQUE, PRIMARY KEY(pid, id), FOREIGN KEY(pid) REFERENCES self_wr(id) ON DELETE CASCADE) WITHOUT ROWID;
    INSERT INTO self_wr VALUES(1, 1), (1, 2), (2, 3), (4, 4);
    DELETE FROM self_wr WHERE id = 1;")?;
    assert_eq!(connection_int(db, "SELECT count(*) FROM self_wr")?, 1);
    assert_eq!(connection_int(db, "SELECT id FROM self_wr")?, 4);
    let _ = db.exec("    CREATE TABLE p_part(id INTEGER PRIMARY KEY);
    CREATE TABLE c_part(id INTEGER PRIMARY KEY, pid INT REFERENCES p_part(id) ON DELETE RESTRICT, active INT);
    CREATE INDEX ic_part ON c_part(pid) WHERE active = 1;
    INSERT INTO p_part VALUES(10), (20);
    INSERT INTO c_part VALUES(1, 10, 0);")?;
    assert!(matches!(
        db.exec("DELETE FROM p_part WHERE id = 10"),
        Err(Error::Constraint)
    ));
    let _ = db.exec("DELETE FROM p_part WHERE id = 20")?;
    assert_eq!(connection_int(db, "SELECT count(*) FROM p_part")?, 1);
    let _ = db.exec(
        "    CREATE TABLE p_nc(k TEXT COLLATE NOCASE, PRIMARY KEY(k));
    CREATE TABLE c_nc(id INTEGER PRIMARY KEY, k TEXT REFERENCES p_nc(k) ON DELETE RESTRICT);
    CREATE INDEX ic_bin ON c_nc(k COLLATE BINARY);
    INSERT INTO p_nc VALUES('Alpha');
    INSERT INTO c_nc VALUES(1, 'ALPHA');",
    )?;
    assert!(matches!(
        db.exec("DELETE FROM p_nc WHERE k = 'Alpha'"),
        Err(Error::Constraint)
    ));
    assert!(statement_run(db, "PRAGMA foreign_key_check")? == StepResult::Done);
    Ok(())
}

#[test]
fn cascaded_delete_preserves_child_delete_trigger_conflict_policy() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fk_casc_mode.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "    PRAGMA foreign_keys = ON;
    CREATE TABLE p_rep(id TEXT PRIMARY KEY);
    CREATE TABLE ch_rep(p TEXT REFERENCES p_rep(id) ON DELETE CASCADE);
    CREATE TABLE d_rep(id TEXT PRIMARY KEY, k TEXT);
    CREATE TRIGGER t_rep AFTER DELETE ON ch_rep BEGIN
        INSERT OR REPLACE INTO d_rep VALUES(OLD.p, 'new');
    END;
    INSERT INTO d_rep VALUES('p', 'old');
    INSERT INTO p_rep VALUES('p');
    INSERT INTO ch_rep VALUES('p');
    DELETE FROM p_rep;",
        )?;
        assert_eq!(
            connection_int(
                db,
                "SELECT count(*) FROM d_rep WHERE id = 'p' AND k = 'new'"
            )?,
            1
        );
        let _ = db.exec(
            "    CREATE TABLE p_ign(id TEXT PRIMARY KEY);
    CREATE TABLE ch_ign(p TEXT REFERENCES p_ign(id) ON DELETE CASCADE);
    CREATE TABLE d_ign(id TEXT PRIMARY KEY, k TEXT);
    CREATE TRIGGER t_ign AFTER DELETE ON ch_ign BEGIN
        INSERT OR IGNORE INTO d_ign VALUES(OLD.p, 'new');
    END;
    INSERT INTO d_ign VALUES('p', 'old');
    INSERT INTO p_ign VALUES('p');
    INSERT INTO ch_ign VALUES('p');
    DELETE FROM p_ign;",
        )?;
        assert_eq!(
            connection_int(
                db,
                "SELECT count(*) FROM d_ign WHERE id = 'p' AND k = 'old'"
            )?,
            1
        );
        let _ = db.exec(
            "    CREATE TABLE p_bef(id TEXT PRIMARY KEY);
    CREATE TABLE ch_bef(p TEXT REFERENCES p_bef(id) ON DELETE CASCADE);
    CREATE TABLE d_bef(id TEXT PRIMARY KEY, k TEXT);
    CREATE TRIGGER t_bef BEFORE DELETE ON ch_bef BEGIN
        INSERT OR REPLACE INTO d_bef VALUES(OLD.p, 'new');
    END;
    INSERT INTO d_bef VALUES('p', 'old');
    INSERT INTO p_bef VALUES('p');
    INSERT INTO ch_bef VALUES('p');
    DELETE FROM p_bef;",
        )?;
        assert_eq!(
            connection_int(
                db,
                "SELECT count(*) FROM d_bef WHERE id = 'p' AND k = 'new'"
            )?,
            1
        );
        // Multi-level cascade keeps the grandchild trigger's OR REPLACE.
        let _ = db.exec(
            "    CREATE TABLE p_ml(id TEXT PRIMARY KEY);
    CREATE TABLE ch_ml(id TEXT PRIMARY KEY, p TEXT REFERENCES p_ml(id) ON DELETE CASCADE);
    CREATE TABLE gc_ml(c TEXT REFERENCES ch_ml(id) ON DELETE CASCADE);
    CREATE TABLE d_ml(id TEXT PRIMARY KEY, k TEXT);
    CREATE TRIGGER t_ml AFTER DELETE ON gc_ml BEGIN
        INSERT OR REPLACE INTO d_ml VALUES(OLD.c, 'new');
    END;
    INSERT INTO d_ml VALUES('c', 'old');
    INSERT INTO p_ml VALUES('p');
    INSERT INTO ch_ml VALUES('c', 'p');
    INSERT INTO gc_ml VALUES('c');
    DELETE FROM p_ml;",
        )?;
        assert_eq!(
            connection_int(db, "SELECT count(*) FROM d_ml WHERE id = 'c' AND k = 'new'")?,
            1
        );
        // Plain INSERT in the cascaded delete trigger still aborts on conflict.
        let _ = db.exec(
            "    CREATE TABLE p_plain(id TEXT PRIMARY KEY);
    CREATE TABLE ch_plain(p TEXT REFERENCES p_plain(id) ON DELETE CASCADE);
    CREATE TABLE d_plain(id TEXT PRIMARY KEY, k TEXT);
    CREATE TRIGGER t_plain AFTER DELETE ON ch_plain BEGIN
        INSERT INTO d_plain VALUES(OLD.p, 'new');
    END;
    INSERT INTO d_plain VALUES('p', 'old');
    INSERT INTO p_plain VALUES('p');
    INSERT INTO ch_plain VALUES('p');",
        )?;
        assert!(matches!(
            db.exec("DELETE FROM p_plain"),
            Err(Error::Constraint)
        ));
        // Parent INSERT OR REPLACE does not leak REPLACE into the cascaded delete trigger.
        let _ = db.exec(
            "    CREATE TABLE p_pr(id TEXT PRIMARY KEY, v INT);
    CREATE TABLE ch_pr(p TEXT REFERENCES p_pr(id) ON DELETE CASCADE);
    CREATE TABLE d_pr(id TEXT PRIMARY KEY, k TEXT);
    CREATE TRIGGER t_pr AFTER DELETE ON ch_pr BEGIN
        INSERT INTO d_pr VALUES(OLD.p, 'new');
    END;
    INSERT INTO d_pr VALUES('p', 'old');
    INSERT INTO p_pr VALUES('p', 1);
    INSERT INTO ch_pr VALUES('p');",
        )?;
        assert!(matches!(
            db.exec("INSERT OR REPLACE INTO p_pr VALUES('p', 2)"),
            Err(Error::Constraint)
        ));
        let _ = db.exec(
            "    CREATE TABLE p_pri(id TEXT PRIMARY KEY, v INT);
    CREATE TABLE ch_pri(p TEXT REFERENCES p_pri(id) ON DELETE CASCADE);
    CREATE TABLE d_pri(id TEXT PRIMARY KEY, k TEXT);
    CREATE TRIGGER t_pri AFTER DELETE ON ch_pri BEGIN
        INSERT OR IGNORE INTO d_pri VALUES(OLD.p, 'new');
    END;
    INSERT INTO d_pri VALUES('p', 'old');
    INSERT INTO p_pri VALUES('p', 1);
    INSERT INTO ch_pri VALUES('p');
    INSERT OR REPLACE INTO p_pri VALUES('p', 2);",
        )?;
        assert_eq!(
            connection_int(
                db,
                "SELECT count(*) FROM d_pri WHERE id = 'p' AND k = 'old'"
            )?,
            1
        );
        // SET NULL, SET DEFAULT, and ON UPDATE CASCADE still run as UPDATE OR ABORT.
        let _ = db.exec(
            "    CREATE TABLE p_sn(id TEXT PRIMARY KEY);
    CREATE TABLE ch_sn(p TEXT REFERENCES p_sn(id) ON DELETE SET NULL);
    CREATE TABLE d_sn(id TEXT PRIMARY KEY, k TEXT);
    CREATE TRIGGER t_sn AFTER UPDATE ON ch_sn BEGIN
        INSERT OR REPLACE INTO d_sn VALUES(OLD.p, 'new');
    END;
    INSERT INTO d_sn VALUES('p', 'old');
    INSERT INTO p_sn VALUES('p');
    INSERT INTO ch_sn VALUES('p');",
        )?;
        assert!(matches!(
            db.exec("DELETE FROM p_sn"),
            Err(Error::Constraint)
        ));
        let _ = db.exec(
            "    CREATE TABLE p_sd(id TEXT PRIMARY KEY);
    CREATE TABLE ch_sd(p TEXT DEFAULT NULL REFERENCES p_sd(id) ON DELETE SET DEFAULT);
    CREATE TABLE d_sd(id TEXT PRIMARY KEY, k TEXT);
    CREATE TRIGGER t_sd AFTER UPDATE ON ch_sd BEGIN
        INSERT OR REPLACE INTO d_sd VALUES(OLD.p, 'new');
    END;
    INSERT INTO d_sd VALUES('p', 'old');
    INSERT INTO p_sd VALUES('p');
    INSERT INTO ch_sd VALUES('p');",
        )?;
        assert!(matches!(
            db.exec("DELETE FROM p_sd"),
            Err(Error::Constraint)
        ));
        let _ = db.exec(
            "    CREATE TABLE p_uc(id TEXT PRIMARY KEY);
    CREATE TABLE ch_uc(p TEXT REFERENCES p_uc(id) ON UPDATE CASCADE);
    CREATE TABLE d_uc(id TEXT PRIMARY KEY, k TEXT);
    CREATE TRIGGER t_uc AFTER UPDATE ON ch_uc BEGIN
        INSERT OR REPLACE INTO d_uc VALUES(OLD.p, 'new');
    END;
    INSERT INTO d_uc VALUES('p', 'old');
    INSERT INTO p_uc VALUES('p');
    INSERT INTO ch_uc VALUES('p');",
        )?;
        assert!(matches!(
            db.exec("UPDATE p_uc SET id = 'q'"),
            Err(Error::Constraint)
        ));
        Ok(())
    }
}
