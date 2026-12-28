use super::*;

#[test]
fn parenthesized_integer_table_keys_alias_the_rowid_even_with_desc_and_collate() -> TestResult {
    {
        let _fs = MemRoot::new();

        for &part in [
            "(x)",
            "((\"x\")) DESC",
            "([x] COLLATE binary) ASC",
            "(('x') COLLATE NOCASE) DESC",
        ]
        .iter()
        {
            let _ = write_test_script(&Str::from(format!(
                "CREATE TABLE aux(x INTEGER,y TEXT,CONSTRAINT pk PRIMARY KEY({part})); INSERT INTO aux VALUES(3,4)"
            )))?;
            {
                let db = Database::open("/db")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                let mut st = db.prepare("SELECT x,rowid,y FROM aux WHERE x=?1")?;
                let run = 'try_1: {
                    match st.bind(1, &OwnedVal::Int(3)) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    for _ in 0u64..2 {
                        assert!(
                            (match st.step(db) {
                                Ok(v) => v,
                                Err(e) => break 'try_1 Err(e),
                            }) == StepResult::Row
                        );
                        assert!(
                            (match test_integer(&st, 0) {
                                Ok(v) => v,
                                Err(e) => break 'try_1 Err(e),
                            }) == 3
                                && (match test_integer(&st, 1) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_1 Err(e),
                                }) == 3
                        );
                        assert!(text_is(
                            match st.column(2) {
                                Ok(v) => v,
                                Err(e) => break 'try_1 Err(e),
                            },
                            b"4"
                        ));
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
                    }
                    Ok(())
                };
                checked_finish(st, db)?;
                if let Err(e) = run {
                    return Err(e.into());
                }
            }
            let _ = write_test_script("UPDATE aux SET x=x+1; DROP TABLE aux")?;
        }
    }
    let plain = write_table("CREATE TABLE t(x INTEGER PRIMARY KEY DESC)")?;
    assert!(matches!(plain.table.rowid_alias, None));
    let wr = write_table(
        "CREATE TABLE t(x INTEGER COLLATE RTRIM,y,PRIMARY KEY((x COLLATE NOCASE) DESC)) WITHOUT ROWID",
    )?;
    assert!(
        matches!(wr.table.rowid_alias, None)
            && wr.primary[0].desc
            && matches!(wr.primary[0].coll, Collation::RTrim)
    );
    for &part in [
        "((x)+0)",
        "(x ASC)",
        "lower(x)",
        "x COLLATE nowhere",
        "(x) DESC junk",
        "(x,y)",
        "(x) WHERE x",
    ]
    .iter()
    {
        assert!(matches!(
            write_table(&Str::from(format!(
                "CREATE TABLE t(x INTEGER,y,PRIMARY KEY({part}))"
            ))),
            Err(_)
        ));
    }
    Ok(())
}

#[test]
fn reader_only_clustered_schemas_retain_repeated_physical_fields_and_exact_key_directions()
-> TestResult {
    let sql = "CREATE TABLE aux(x TEXT REFERENCES a(id),y TEXT,PRIMARY KEY((x COLLATE NOCASE) DESC,((x)) COLLATE BINARY)) WITHOUT ROWID";
    let def = write_table(sql)?;
    assert!(def.has_references && def.primary.len() == 2 && def.table.cols[1].slot == 2);
    let gen_def = write_table(
        "CREATE TABLE aux(x TEXT REFERENCES a(id),y TEXT AS ('z'),PRIMARY KEY((x COLLATE NOCASE) DESC,((x)) COLLATE BINARY)) WITHOUT ROWID",
    )?;
    assert!(
        gen_def.table.generated.len() == 1
            && !dt_unsupported("CREATE TABLE aux(x TEXT, y TEXT AS ('z'))")
    );
    let mut keys: Vec<IndexKey> = Vec::new();
    let cols = table_columns(sql, &mut keys);
    assert!(keys.len() == 2 && keys[0].desc && !keys[1].desc);
    assert!(
        keys[0].column == 0
            && matches!(keys[0].coll, Collation::NoCase)
            && keys[1].column == 0
            && matches!(keys[1].coll, Collation::Binary)
    );
    assert!(cols[1].slot == 2 && !cols[0].integer_pk);
    assert!(simple_cluster(sql.as_bytes(), &keys, 4));
    assert!(!simple_cluster(sql.as_bytes(), &keys, 3));
    let folded =
        "CREATE TABLE aux(x INT REFERENCES a(id), y, UNIQUE(x DESC), PRIMARY KEY(x)) WITHOUT ROWID";
    assert!(!simple_cluster(folded.as_bytes(), &keys, 4));
    Ok(())
}

#[test]
fn correlated_scalar_limit_and_offset_apply_per_outer_key_after_ordering_and_follow_reset()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE p(id INTEGER PRIMARY KEY); CREATE TABLE c(pid INTEGER,v INTEGER); INSERT INTO p VALUES(1),(2),(3); INSERT INTO c VALUES(1,10),(2,30),(1,20),(NULL,99),(1,15)",
        )?;
        let db = Database::open("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let mut st = db.prepare("SELECT id,(SELECT c.v FROM c WHERE c.pid=p.id ORDER BY v DESC LIMIT ?1 OFFSET ?2) AS val FROM p ORDER BY id")?;
        let run = 'try_2: {
            match st.bind(1, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            for &skip in [1i64, 0, 2, i64::MAX, -1].iter() {
                match st.bind(2, &OwnedVal::Int(skip)) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == StepResult::Row
                );
                if skip == i64::MAX {
                    assert!(null_cell(match st.column(1) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }));
                } else {
                    let expected = if skip <= 0 { 20i64 } else { 20 - 5 * skip };
                    assert_eq!(
                        match test_integer(&st, 1) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        },
                        expected
                    );
                }
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == StepResult::Row
                );
                if skip <= 0 {
                    assert_eq!(
                        match test_integer(&st, 1) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        },
                        30
                    );
                } else {
                    assert!(null_cell(match st.column(1) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }));
                }
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == StepResult::Row
                        && null_cell(match st.column(1) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        })
                );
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
            match st.bind(1, &OwnedVal::Int(0)) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(0)) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
                    && null_cell(match st.column(1) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    })
            );
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        assert_eq!(
            connection_int(
                db,
                "SELECT (SELECT c.v FROM c WHERE c.pid=p.id LIMIT 1 OFFSET 1) FROM p WHERE id=1"
            )?,
            20
        );
        assert_eq!(
            connection_int(
                db,
                "SELECT (SELECT abs(-9223372036854775808) FROM c WHERE c.pid=p.id LIMIT 0) IS NULL FROM p WHERE id=1"
            )?,
            1
        );
        Ok(())
    }
}
