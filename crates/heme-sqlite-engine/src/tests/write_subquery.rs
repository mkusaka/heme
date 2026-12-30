use super::*;

#[test]
fn update_set_column_name_list_tuples_swaps_single_column_and_errors() -> TestResult {
    let _fs = MemRoot::new();
    let mut db_scope = Scoped::new(Database::open_writer("/set_row.db", "")?, Database::close);
    let db = &mut *db_scope;
    db.exec("CREATE TABLE u(a INT, b INT, g INT GENERATED ALWAYS AS (a + b) VIRTUAL)")?;
    db.exec("INSERT INTO u(a, b) VALUES (1, 2)")?;
    for (sql, wa, wb) in [
        ("UPDATE u SET (a, b) = (5, 6)", 5, 6),
        ("UPDATE u SET (a, b) = ((7, 8))", 7, 8),
        ("UPDATE u SET (a, b) = (b, a)", 8, 7),
        ("UPDATE u SET (a, b) = (b + 1, a + 10)", 8, 18),
        ("UPDATE u SET (a, a) = (3, 4)", 4, 18),
        ("UPDATE u SET (a) = 9", 9, 18),
        ("UPDATE u SET (a) = (11)", 11, 18),
        ("UPDATE u SET (a) = (1, 2) = (1, 2)", 1, 18),
        ("UPDATE u SET (a, b) = (20, 30), a = 99", 99, 30),
        ("UPDATE u SET a = 77, (a, b) = (2, 3)", 2, 3),
    ] {
        db.exec(sql)?;
        assert_eq!(connection_int(db, "SELECT a FROM u")?, wa);
        assert_eq!(connection_int(db, "SELECT b FROM u")?, wb);
        assert_eq!(connection_int(db, "SELECT g FROM u")?, wa + wb);
    }
    db.exec("CREATE TABLE p(id INTEGER PRIMARY KEY, a INT, b INT)")?;
    db.exec("INSERT INTO p VALUES (1, 10, 25)")?;
    db.exec("BEGIN IMMEDIATE")?;
    for (sql, a, b) in [
        ("UPDATE p SET (a, b) = (b + 1, a + 2) WHERE id = 1", 26, 12),
        ("UPDATE p SET (a, b) = (b + 0, a + 0) WHERE id = 1", 12, 26),
    ] {
        assert_eq!(fd_kind(db, sql)?, 2);
        assert!(fd_try_one(db, sql, &[])?);
        assert_eq!(connection_int(db, "SELECT a FROM p WHERE id = 1")?, a);
        assert_eq!(connection_int(db, "SELECT b FROM p WHERE id = 1")?, b);
    }
    let swap_bare = "UPDATE p SET (a, b) = (b, a) WHERE id = 1";
    assert_eq!(fd_kind(db, swap_bare)?, 0);
    assert_eq!(db.exec_params(swap_bare, &[])?, 1);
    assert_eq!(connection_int(db, "SELECT a FROM p WHERE id = 1")?, 26);
    assert_eq!(connection_int(db, "SELECT b FROM p WHERE id = 1")?, 12);
    db.exec("COMMIT")?;
    for sql in [
        "UPDATE u SET () = ()",
        "UPDATE u SET (a, b) = 5",
        "UPDATE u SET (a, b) = (5)",
        "UPDATE u SET (a, b) = (5, 6, 7)",
        "UPDATE u SET (u.a, b) = (5, 6)",
        "UPDATE u SET (a, g) = (5, 6)",
        "UPDATE u SET (a, b) = (1, 2) + 1",
        "UPDATE u SET (a, b) = (SELECT 5)",
        "UPDATE u SET (a, b) = (SELECT 5, 6, 7)",
        "UPDATE u SET (a, b) = (SELECT 5) WHERE 0",
        "UPDATE u SET (a, b) = (SELECT 5, 6) = (5, 6)",
        "UPDATE u SET (a, b) = (WITH c AS (SELECT 1) SELECT * FROM c)",
    ] {
        assert!(matches!(db.exec(sql), Err(Error::Sql(_))), "{sql}");
    }
    assert!(db.exec("UPDATE u SET (a) = (SELECT 7, 8)").is_err());
    Ok(())
}

#[test]
fn update_set_column_name_list_subqueries_correlation_params_upsert_and_trigger() -> TestResult {
    let _fs = MemRoot::new();
    let mut db_scope = Scoped::new(
        Database::open_writer("/set_row_sub.db", "")?,
        Database::close,
    );
    let db = &mut *db_scope;
    db.exec("CREATE TABLE u(id INTEGER PRIMARY KEY, a INT, b TEXT)")?;
    db.exec("INSERT INTO u VALUES (1, 10, 'x'), (2, 20, 'y')")?;
    db.exec("CREATE TABLE s(id INT, x INT, y TEXT)")?;
    db.exec("INSERT INTO s VALUES (1, 100, 'one')")?;
    let check = |db: &mut Database, a: i64, b: &[u8]| -> Result<(), Error> {
        let r = db.query("SELECT a, b FROM u WHERE id = 1")?;
        assert!(matches!(r.rows[0].vals[0], OwnedVal::Int(v) if v == a));
        assert!(text_is(&r.rows[0].vals[1], b));
        Ok(())
    };
    db.exec("UPDATE u SET (a, b) = (SELECT 5, 'six') WHERE id = 1")?;
    check(db, 5, b"six")?;
    db.exec("UPDATE u SET (a, b) = ((SELECT '7', 'eight')) WHERE id = 1")?;
    check(db, 7, b"eight")?;
    db.exec("UPDATE u SET (a, b) = ((SELECT 8), (SELECT 'nine')) WHERE id = 1")?;
    check(db, 8, b"nine")?;
    db.exec("UPDATE u SET (a, b) = (SELECT 1, 'a' UNION ALL SELECT 9, 'z') WHERE id = 1")?;
    assert_eq!(connection_int(db, "SELECT a FROM u WHERE id = 1")?, 1);
    db.exec("UPDATE u SET (a, b) = (VALUES (3, 'v1'), (4, 'v2')) WHERE id = 1")?;
    check(db, 3, b"v1")?;
    db.exec("UPDATE u SET (a, b) = (WITH c AS (SELECT 12, 'ct') SELECT * FROM c) WHERE id = 1")?;
    check(db, 12, b"ct")?;
    db.exec("UPDATE u SET (a) = (SELECT 15) WHERE id = 1")?;
    assert_eq!(connection_int(db, "SELECT a FROM u WHERE id = 1")?, 15);
    db.exec("UPDATE u SET (a, b) = (SELECT 50, 'keep'), a = 99 WHERE id = 1")?;
    check(db, 99, b"keep")?;
    db.exec("UPDATE u SET (a, b) = (SELECT 0, 'no') WHERE 0")?;
    assert_eq!(connection_int(db, "SELECT a FROM u WHERE id = 1")?, 99);
    db.exec("UPDATE u SET (a, b) = (SELECT 1, 'z' WHERE 0) WHERE id = 1")?;
    let re = db.query("SELECT a, b FROM u WHERE id = 1")?;
    assert!(matches!(re.rows[0].vals[0], OwnedVal::Null));
    assert!(matches!(re.rows[0].vals[1], OwnedVal::Null));
    db.exec("UPDATE u SET (a, b) = (SELECT 61, 'in') WHERE id IN (SELECT id FROM s)")?;
    assert_eq!(connection_int(db, "SELECT a FROM u WHERE id = 1")?, 61);
    assert_eq!(connection_int(db, "SELECT a FROM u WHERE id = 2")?, 20);
    db.exec("UPDATE u SET (a, b) = (SELECT x, y FROM s WHERE s.id = u.id)")?;
    let rc = db.query("SELECT a, b FROM u ORDER BY id")?;
    assert!(matches!(rc.rows[0].vals[0], OwnedVal::Int(100)));
    assert!(text_is(&rc.rows[0].vals[1], b"one"));
    assert!(matches!(rc.rows[1].vals[0], OwnedVal::Null));
    assert!(matches!(rc.rows[1].vals[1], OwnedVal::Null));
    let mut st = db.prepare("UPDATE u SET (a, b) = (SELECT ?1, ?2) WHERE id = ?3 RETURNING a")?;
    let run = (|| -> Result<(), Error> {
        st.bind(1, &OwnedVal::Int(42))?;
        st.bind(2, &OwnedVal::Text(vec![111, 107]))?;
        st.bind(3, &OwnedVal::Int(2))?;
        assert_eq!(st.step(db)?, StepResult::Row);
        assert_eq!(test_integer(&st, 0)?, 42);
        assert_eq!(st.step(db)?, StepResult::Done);
        st.reset(db)?;
        st.bind(1, &OwnedVal::Int(43))?;
        assert_eq!(st.step(db)?, StepResult::Row);
        assert_eq!(test_integer(&st, 0)?, 43);
        assert_eq!(st.step(db)?, StepResult::Done);
        Ok(())
    })();
    checked_finish(st, db)?;
    run?;
    let rp = db.query("SELECT a, b FROM u WHERE id = 2")?;
    assert!(matches!(rp.rows[0].vals[0], OwnedVal::Int(43)));
    assert!(text_is(&rp.rows[0].vals[1], b"ok"));
    db.exec("INSERT INTO u VALUES (1, 300, 'new') ON CONFLICT(id) DO UPDATE SET (a, b) = (excluded.a, b || '!')")?;
    check(db, 300, b"one!")?;
    let up_sub =
        "INSERT INTO u VALUES (1, 0, '') ON CONFLICT(id) DO UPDATE SET (a, b) = (SELECT 7, 'z')";
    assert!(matches!(db.exec(up_sub), Err(Error::Unsupported)));
    db.exec("CREATE TABLE log(x INT, y INT); INSERT INTO log VALUES (0, 0)")?;
    db.exec(
        "CREATE TRIGGER tr AFTER INSERT ON s BEGIN UPDATE log SET (x, y) = (NEW.id, NEW.x); END",
    )?;
    db.exec("INSERT INTO s VALUES (9, 88, 'n')")?;
    let rl = db.query("SELECT x, y FROM log")?;
    assert!(matches!(rl.rows[0].vals[0], OwnedVal::Int(9)));
    assert!(matches!(rl.rows[0].vals[1], OwnedVal::Int(88)));
    let tr_sub =
        "CREATE TRIGGER tr2 AFTER INSERT ON s BEGIN UPDATE log SET (x, y) = (SELECT 1, 2); END";
    assert!(matches!(db.exec(tr_sub), Err(Error::Unsupported)));
    Ok(())
}
