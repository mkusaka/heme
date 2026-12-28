use super::*;

#[test]
fn references_consumes_complete_actions_matching_names_and_timing_without_changing_defaults()
-> TestResult {
    let mut sites = DefinitionSites {
        collect: true,
        references: Vec::new(),
        table: None,
        close: 0,
        segments: Vec::new(),
        rules: Vec::new(),
    };
    let def = table_definition_with_key_mode("CREATE TABLE c(a INT DEFAULT 7 REFERENCES p(id) MATCH FULL ON DELETE SET DEFAULT ON UPDATE RESTRICT NOT DEFERRABLE INITIALLY DEFERRED NOT NULL,
        b TEXT REFERENCES q ON UPDATE SET NULL ON DELETE CASCADE DEFERRABLE INITIALLY DEFERRED,
        CONSTRAINT pair FOREIGN KEY(b,a) REFERENCES parent(x,y) ON UPDATE NO ACTION DEFERRABLE INITIALLY IMMEDIATE)", &mut sites, default_hash_key(), DefaultExprMode::Strict)?;
    assert!(
        def.has_references && def.required[0] && matches!(def.table.cols[0].dflt, Dflt::Int(7))
    );
    assert_eq!(sites.references.len() as u64, 3);
    let a = &sites.references[0];
    let b = &sites.references[1];
    let pair = &sites.references[2];
    assert!(
        matches!(a.remove, RefAction::SetDefault)
            && matches!(a.update, RefAction::Restrict)
            && matches!(a.timing, RefTime::Immediate)
    );
    assert!(
        matches!(b.remove, RefAction::Cascade)
            && matches!(b.update, RefAction::SetNull)
            && matches!(b.timing, RefTime::Deferred)
    );
    assert!(
        matches!(pair.update, RefAction::NoAction) && matches!(pair.timing, RefTime::Immediate)
    );
    assert!(pair.columns[0].raw == 1 && pair.columns[1].raw == 0);
    for &clause in [
        "p()",
        "p(a,b)",
        "p(a DESC)",
        "p(a COLLATE nocase)",
        "p ON DELETE",
        "p ON INSERT DEFAULT",
        "p(a) ON UPDATE SET 1",
        "p deferrable initially",
        "p match",
        "p ON key cascade",
        "main.p",
        "p(x) junk",
    ]
    .iter()
    {
        assert!(matches!(
            write_table(&Str::from(format!("CREATE TABLE c(a REFERENCES {clause})"))),
            Err(_)
        ));
    }
    Ok(())
}

#[test]
fn foreign_key_reports_bind_later_parents_reject_wrong_keys_and_never_invent_a_rowid_alias()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE c(k INTEGER PRIMARY KEY, a REFERENCES P(x), b REFERENCES q); INSERT INTO c VALUES(-3,'A',77),(10,NULL,99)")?;
        let mut st = db.prepare("PRAGMA main.foreign_key_check('C')")?;
        let run = 'try_1: {
            assert!(
                st.column_count() == 4
                    && mu_bytes(
                        match st.column_name(3) {
                            Ok(v) => v,
                            Err(e) => break 'try_1 Err(e),
                        },
                        b"fkid"
                    )
            );
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == StepResult::Row
            );
            assert!(
                text_is(
                    match st.column(0) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    },
                    b"c"
                ) && (match test_integer(&st, 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == -3
            );
            assert!(
                text_is(
                    match st.column(2) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    },
                    b"q"
                ) && (match test_integer(&st, 3) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == 0
            );
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == StepResult::Row
                    && text_is(
                        match st.column(2) {
                            Ok(v) => v,
                            Err(e) => break 'try_1 Err(e),
                        },
                        b"P"
                    )
                    && (match test_integer(&st, 3) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }) == 1
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let _ = match db.exec("CREATE TABLE p(x TEXT COLLATE nocase);CREATE UNIQUE INDEX ux ON p(x COLLATE binary);CREATE TABLE q(v INT UNIQUE)") { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
            assert!(matches!(st.step(db), Err(Error::Sql(_))));
            assert!(matches!(st.reset(db), Err(Error::Sql(_))));
            let _ = match db
                .exec("DROP INDEX ux; CREATE UNIQUE INDEX ux ON p(x); INSERT INTO p VALUES('a')")
            {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            assert!(matches!(
                prepare_error(db, "PRAGMA foreign_key_check"),
                Some(Error::Sql(_))
            ));
            let _ = match db.exec(
                "DROP TABLE q; CREATE TABLE q(id INTEGER PRIMARY KEY); INSERT INTO q VALUES(77)",
            ) {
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
                    }) == 10
                    && (match test_integer(&st, 3) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }) == 0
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
            let _ = match db.exec("BEGIN; INSERT INTO q VALUES(99)") {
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
            let _ = match db.exec("ROLLBACK") {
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
                    }) == 10
            );
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        let _ = db.exec("CREATE TABLE bad(x REFERENCES p(rowid))")?;
        assert!(matches!(
            prepare_error(db, "PRAGMA foreign_key_check(bad)"),
            Some(Error::Sql(_))
        ));
        assert!(matches!(
            prepare_error(db, "PRAGMA foreign_key_check(c)"),
            None
        ));
        assert!(matches!(
            prepare_error(db, "PRAGMA foreign_key_check(no_such_table)"),
            Some(Error::NotFound)
        ));
        Ok(())
    }
}

#[test]
fn foreign_key_metadata_and_clustered_null_rowids_survive_a_reader_reset_alter_and_vacuum()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script("CREATE TABLE p(name TEXT COLLATE NOCASE,n INTEGER,PRIMARY KEY(name,n)) WITHOUT ROWID;
            CREATE TABLE c(k INT PRIMARY KEY,a TEXT,b TEXT, FOREIGN KEY(a,b) REFERENCES p ON UPDATE CASCADE,
            FOREIGN KEY(b,a) REFERENCES p(n,name) ON DELETE SET DEFAULT) WITHOUT ROWID;
            INSERT INTO p VALUES('A',10);INSERT INTO c VALUES(1,'a','010'),(2,NULL,'42'),(3,'b',10)")?;
        {
            let db = Database::open("/db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let mut st = db.prepare("PRAGMA foreign_key_check")?;
            let before = db.session.pager.observed.catalogs;
            let run = 'try_2: {
                for _ in 0u64..2 {
                    for i in 0u64..2 {
                        assert!(
                            (match st.step(db) {
                                Ok(v) => v,
                                Err(e) => break 'try_2 Err(e),
                            }) == StepResult::Row
                        );
                        assert!(
                            text_is(
                                match st.column(0) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_2 Err(e),
                                },
                                b"c"
                            ) && null_cell(match st.column(1) {
                                Ok(v) => v,
                                Err(e) => break 'try_2 Err(e),
                            })
                        );
                        assert!(
                            text_is(
                                match st.column(2) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_2 Err(e),
                                },
                                b"p"
                            ) && (match test_integer(&st, 3) {
                                Ok(v) => v,
                                Err(e) => break 'try_2 Err(e),
                            }) == i as i64
                        );
                    }
                    assert!(
                        (match st.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        }) == StepResult::Done
                    );
                    match st.reset(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                }
                assert_eq!(db.session.pager.observed.catalogs, before);
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = run {
                return Err(e.into());
            }
        }
        let _ = write_test_script(
            "ALTER TABLE p RENAME COLUMN n TO num; ALTER TABLE p RENAME TO words; ALTER TABLE c RENAME a TO tag; VACUUM MAIN",
        )?;
        assert_eq!(
            &*write_test_script("PRAGMA foreign_key_list(c)")?,
            "0\t0\twords\tb\tnum\tNO ACTION\tSET DEFAULT\tNONE\n0\t1\twords\ttag\tname\tNO ACTION\tSET DEFAULT\tNONE\n1\t0\twords\ttag\t\tCASCADE\tNO ACTION\tNONE\n1\t1\twords\tb\t\tCASCADE\tNO ACTION\tNONE\n"
        );
        assert_eq!(
            &*write_test_script("PRAGMA foreign_key_check(c)")?,
            "c\t\twords\t0\nc\t\twords\t1\n"
        );
        assert!(matches!(
            write_test_script("ALTER TABLE c DROP COLUMN tag"),
            Err(_)
        ));
        assert_eq!(
            &*write_test_script("DELETE FROM words;PRAGMA foreign_key_check(c)")?,
            "c\t\twords\t0\nc\t\twords\t1\nc\t\twords\t0\nc\t\twords\t1\n"
        );
        Ok(())
    }
}

#[test]
fn a_missing_or_stale_secondary_is_not_a_foreign_key_witness() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "PRAGMA page_size=512; CREATE TABLE p(k INT UNIQUE); CREATE TABLE c(x REFERENCES p(k)); INSERT INTO p VALUES(71),(81);INSERT INTO c VALUES(81)",
        )?;
        let mut image = fs::read("/db")?;
        for &missing in [true, false].iter() {
            let mut rows: Vec<WriteRow> = vec![WriteRow {
                id: 1,
                vals: vec![OwnedVal::Int(71)],
            }];
            if !missing {
                rows.push(WriteRow {
                    id: 1,
                    vals: vec![OwnedVal::Int(81)],
                });
            }
            pack_tree(
                &mut image,
                512,
                3,
                PayloadKind::Index,
                &rows,
                &Vec::new(),
                &vec![0, -2],
            )?;
            fs::write("/db", &image)?;
            assert!(matches!(
                write_test_script("PRAGMA foreign_key_check"),
                Err(Error::Corrupt)
            ));
            let after = fs::read("/db")?;
            assert!(&after == &image);
        }
        Ok(())
    }
}

#[test]
fn repeated_parent_columns_keep_separate_implicit_child_operands() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE p(x TEXT,y,PRIMARY KEY(x,x COLLATE nocase)) WITHOUT ROWID;
            CREATE TABLE c(a,b, FOREIGN KEY(a,b) REFERENCES p); INSERT INTO p VALUES('A',9);
            INSERT INTO c VALUES('A','a'),('a','A'),('A','x'),('a',NULL)",
        )?;
        assert_eq!(
            &*write_test_script("PRAGMA foreign_key_check(c)")?,
            "c\t2\tp\t0\nc\t3\tp\t0\n"
        );
        Ok(())
    }
}

#[test]
fn rowid_assignment_and_foreign_key_reporting_distinguish_real_zero_from_a_decimal_string()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script("CREATE TABLE a(i INTEGER PRIMARY KEY); CREATE TABLE c(x REFERENCES a);
            INSERT INTO a VALUES(-0.0),(-9223372036854775808.0);
            INSERT INTO c VALUES('-0.0'),('-0'),(-0.0),('-9223372036854775808.0'),(-9223372036854775808.0),(0.5)")?;
        assert_eq!(
            &*write_test_script("PRAGMA foreign_key_check")?,
            "c\t6\ta\t0\n"
        );
        assert_eq!(
            &*write_test_script("UPDATE a SET i=-0.0 WHERE i=0 RETURNING i")?,
            "0\n"
        );
        assert!(matches!(
            write_test_script("UPDATE a SET i='-0.0' WHERE i=0"),
            Err(Error::Mismatch)
        ));
        Ok(())
    }
}

pub fn fk_check_measured(db: &mut Database, sql: &str) -> Result<(Str, u64), Error> {
    let mut out = Output::memory();
    let result: Result<_, Error> = (|| {
        let before = db.session.pager.requests;
        let _ = execute_one(&mut db.session, sql, false, &mut out)?;
        let spent = db.session.pager.requests - before;
        let text = bytes_to_str(&out.buf).unwrap_or_else(|_| Str::lit("<bad>"));
        Ok((text, spent))
    })();
    out.release();
    result
}

pub fn fk_check_is_corrupt(db: &mut Database) -> bool {
    let mut out = Output::memory();
    let result = (|| {
        let res = execute_one(&mut db.session, "PRAGMA foreign_key_check", false, &mut out);
        matches!(res, Err(Error::Corrupt)) && db.session.pager.work.spool_top == 0
    })();
    out.release();
    result
}

#[test]
fn foreign_key_check_certifies_parent_secondary_index_once_across_multiple_orphans() -> TestResult {
    {
        let _fs = MemRoot::new();

        // Ascending UNIQUE parent (lockstep certification path), 0 / 1 / 100 orphans across two child tables.
        {
            let db = Database::open_writer("/fk-cert-asc.db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec(
                "CREATE TABLE p(id INTEGER PRIMARY KEY, k INT UNIQUE);
                CREATE TABLE c(id INTEGER PRIMARY KEY, x INT REFERENCES p(k));
                CREATE TABLE c2(id INTEGER PRIMARY KEY, x INT REFERENCES p(k))",
            )?;
            let mut ins_p = Str::lit("INSERT INTO p VALUES");
            for i in 1i64..201 {
                if i > 1 {
                    ins_p.push_str(",");
                }
                let k = i * 2;
                ins_p.push_str(&Str::from(format!("({i},{k})")));
            }
            let _ = db.exec(&ins_p)?;
            let _ = db.exec("INSERT INTO c VALUES(1,2),(2,4),(3,6),(4,8),(5,10),(6,12),(7,14),(8,16),(9,18),(10,20),(11,NULL)")?;
        }
        {
            let ro = Database::open("/fk-cert-asc.db")?;
            let mut ro_scope = Scoped::new(ro, Database::close);
            let ro = &mut *ro_scope;
            assert!(!ro.session.facts.trusted && ro.session.facts.coverage.is_empty());
            let (got0, _) = fk_check_measured(ro, "PRAGMA foreign_key_check")?;
            assert!(got0 == "" && ro.session.pager.work.spool_top == 0);
        }
        {
            let db = Database::open_writer("/fk-cert-asc.db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("INSERT INTO c VALUES(12,999)")?;
        }
        {
            let w1 = Database::open_writer("/fk-cert-asc.db", "")?;
            let mut w1_scope = Scoped::new(w1, Database::close);
            let w1 = &mut *w1_scope;
            assert!(!w1.session.facts.trusted);
            let (got1, _) = fk_check_measured(w1, "PRAGMA foreign_key_check")?;
            assert!(got1 == "c\t12\tp\t0\n" && w1.session.pager.work.spool_top == 0);
        }
        let mut expected = Str::new();
        {
            let db = Database::open_writer("/fk-cert-asc.db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let mut ins_c2 = Str::lit("INSERT INTO c2 VALUES(1,2),(2,NULL)");
            for id in 3i64..23 {
                let bad = 2000 + id * 2 + 1;
                ins_c2.push_str(&Str::from(format!(",({id},{bad})")));
                expected.push_str(&Str::from(format!("c2\t{id}\tp\t0\n")));
            }
            let _ = db.exec(&ins_c2)?;
            expected.push_str("c\t12\tp\t0\n");
            let mut ins_c = Str::lit("INSERT INTO c VALUES");
            for id in 13i64..92 {
                if id > 13 {
                    ins_c.push_str(",");
                }
                let bad = 1000 + id * 2 + 1;
                ins_c.push_str(&Str::from(format!("({id},{bad})")));
                expected.push_str(&Str::from(format!("c\t{id}\tp\t0\n")));
            }
            let _ = db.exec(&ins_c)?;
        }
        // Without per-report certification, 100 orphans * 200 parents exceeds 60,000 page requests.
        {
            let w = Database::open_writer("/fk-cert-asc.db", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            assert!(!w.session.facts.trusted);
            let (got, spent) = fk_check_measured(w, "PRAGMA foreign_key_check")?;
            assert!(got == expected && spent < 16_000 && w.session.pager.work.spool_top == 0);
        }
        {
            let r = Database::open("/fk-cert-asc.db")?;
            let mut r_scope = Scoped::new(r, Database::close);
            let r = &mut *r_scope;
            assert!(!r.session.facts.trusted && r.session.facts.coverage.is_empty());
            let (got, spent) = fk_check_measured(r, "PRAGMA foreign_key_check")?;
            assert!(got == expected && spent < 16_000 && r.session.pager.work.spool_top == 0);
        }
        // Out-of-order parent keys plus NULL (sort certification path) and composite NOCASE key.
        let mut exp_desc = Str::new();
        {
            let db = Database::open_writer("/fk-cert-desc.db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec(
                "CREATE TABLE p(id INTEGER PRIMARY KEY, k INT UNIQUE);
                CREATE TABLE c(id INTEGER PRIMARY KEY, x INT REFERENCES p(k));
                CREATE TABLE pc(a TEXT COLLATE NOCASE, b INT, UNIQUE(a, b));
                CREATE TABLE cc(x TEXT, y INT, FOREIGN KEY(x, y) REFERENCES pc(a, b))",
            )?;
            let mut ins_p = Str::lit("INSERT INTO p VALUES");
            for i in 1i64..201 {
                if i > 1 {
                    ins_p.push_str(",");
                }
                let k = (201 - i) * 2;
                ins_p.push_str(&Str::from(format!("({i},{k})")));
            }
            ins_p.push_str(",(201,NULL)");
            let _ = db.exec(&ins_p)?;
            let mut ins_c = Str::lit("INSERT INTO c VALUES(1,2),(2,400),(3,NULL)");
            for id in 4i64..84 {
                let bad = 1000 + id * 2 + 1;
                ins_c.push_str(&Str::from(format!(",({id},{bad})")));
                exp_desc.push_str(&Str::from(format!("c\t{id}\tp\t0\n")));
            }
            let _ = db.exec(&ins_c)?;
            let _ = db.exec("INSERT INTO pc VALUES('Alpha',1),('Beta',2),(NULL,3);
                INSERT INTO cc VALUES('alpha',1),(NULL,3),('beta',NULL),('gamma',1),('alpha',2),('delta',4)")?;
        }
        {
            let w = Database::open_writer("/fk-cert-desc.db", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            assert!(!w.session.facts.trusted);
            let (got, spent) = fk_check_measured(w, "PRAGMA foreign_key_check(c)")?;
            assert!(got == exp_desc && spent < 16_000 && w.session.pager.work.spool_top == 0);
            let (got_cc, _) = fk_check_measured(w, "PRAGMA foreign_key_check(cc)")?;
            assert_eq!(&*got_cc, "cc\t4\tpc\t0\ncc\t5\tpc\t0\ncc\t6\tpc\t0\n");
        }
        {
            let r = Database::open("/fk-cert-desc.db")?;
            let mut r_scope = Scoped::new(r, Database::close);
            let r = &mut *r_scope;
            assert!(!r.session.facts.trusted);
            let (got, spent) = fk_check_measured(r, "PRAGMA foreign_key_check(c)")?;
            assert!(got == exp_desc && spent < 16_000 && r.session.pager.work.spool_top == 0);
            Ok(())
        }
    }
}

#[test]
fn foreign_key_check_catches_missing_and_stale_secondary_entries_across_multiple_misses()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let cases: Vec<(Str, Str, Vec<WriteRow>)> = vec![
            (
                Str::lit("/fk-c1.db"),
                Str::lit("INSERT INTO c VALUES(99),(81)"),
                vec![
                    WriteRow {
                        id: 1,
                        vals: vec![OwnedVal::Int(71)],
                    },
                    WriteRow {
                        id: 3,
                        vals: vec![OwnedVal::Int(91)],
                    },
                ],
            ),
            (
                Str::lit("/fk-c2.db"),
                Str::lit("INSERT INTO c VALUES(71),(99),(100),(81),(101)"),
                vec![
                    WriteRow {
                        id: 1,
                        vals: vec![OwnedVal::Int(71)],
                    },
                    WriteRow {
                        id: 3,
                        vals: vec![OwnedVal::Int(91)],
                    },
                ],
            ),
            (
                Str::lit("/fk-c3.db"),
                Str::lit("INSERT INTO c VALUES(99),(100),(81)"),
                vec![
                    WriteRow {
                        id: 1,
                        vals: vec![OwnedVal::Int(71)],
                    },
                    WriteRow {
                        id: 1,
                        vals: vec![OwnedVal::Int(81)],
                    },
                    WriteRow {
                        id: 3,
                        vals: vec![OwnedVal::Int(91)],
                    },
                ],
            ),
        ];
        for entry in cases {
            {
                let db = Database::open_writer(&entry.0, "")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                let _ = db.exec("PRAGMA page_size=512; CREATE TABLE p(k INT UNIQUE); CREATE TABLE c(x REFERENCES p(k));
                    INSERT INTO p VALUES(71),(81),(91)")?;
                let _ = db.exec(&entry.1)?;
            }
            let mut image = fs::read(&entry.0)?;
            pack_tree(
                &mut image,
                512,
                3,
                PayloadKind::Index,
                &entry.2,
                &Vec::new(),
                &vec![0, -2],
            )?;
            fs::write(&entry.0, &image)?;
            {
                let w = Database::open_writer(&entry.0, "")?;
                let mut w_scope = Scoped::new(w, Database::close);
                let w = &mut *w_scope;
                assert!(!w.session.facts.trusted && fk_check_is_corrupt(w));
            }
            {
                let r = Database::open(&entry.0)?;
                let mut r_scope = Scoped::new(r, Database::close);
                let r = &mut *r_scope;
                assert!(!r.session.facts.trusted && fk_check_is_corrupt(r));
            }
            let after = fs::read(&entry.0)?;
            assert!(&after == &image);
        }
        Ok(())
    }
}

#[test]
fn foreign_key_check_on_read_only_reader_falls_back_when_sort_certification_would_spill()
-> TestResult {
    {
        let _fs = MemRoot::new();

        {
            let db = Database::open_writer("/fk-ro-spill.db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec(
                "CREATE TABLE p(k BLOB UNIQUE); CREATE TABLE c(x REFERENCES p(k));
                INSERT INTO p VALUES(zeroblob(40000)),(zeroblob(40001)),(zeroblob(40002));
                INSERT INTO c VALUES(zeroblob(40001)),(zeroblob(1)),(zeroblob(2)),(zeroblob(3))",
            )?;
        }
        let want = "c\t2\tp\t0\nc\t3\tp\t0\nc\t4\tp\t0\n";
        {
            let r = Database::open("/fk-ro-spill.db")?;
            let mut r_scope = Scoped::new(r, Database::close);
            let r = &mut *r_scope;
            assert!(
                !r.session.facts.trusted
                    && matches!(r.session.pager.work.policy, ScratchPolicy::ReadOnly)
            );
            let (got, _) = fk_check_measured(r, "PRAGMA foreign_key_check")?;
            assert!(got == *want && r.session.pager.work.spool_top == 0);
        }
        {
            let w = Database::open_writer("/fk-ro-spill.db", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            assert!(!w.session.facts.trusted);
            let (got, _) = fk_check_measured(w, "PRAGMA foreign_key_check")?;
            assert!(got == *want && w.session.pager.work.spool_top == 0);
            Ok(())
        }
    }
}
