use super::*;

// Regression tests for system-table DDL restrictions (#3305), ANALYZE
// sqlite_stat* admission (#3306), and read-only ON CONFLICT autoindexes (#2400).
pub fn schema_compat_err(db: &mut Database, sql: &str) -> Option<Error> {
    match db.exec(sql) {
        Ok(_) => None,
        Err(e) => Some(e),
    }
}

pub fn schema_compat_prepare_error(db: &mut Database, sql: &str) -> Option<Error> {
    match db.prepare(sql) {
        Ok(st) => {
            test_close_statement(st, db);
            None
        }
        Err(e) => Some(e),
    }
}

pub fn schema_compat_open_writer_err(path: &str) -> Option<Error> {
    match Database::open_writer(path, "") {
        Ok(db) => {
            Database::close(db);
            None
        }
        Err(e) => Some(e),
    }
}

#[derive(Clone, Copy, Debug)]
pub enum InjectRoot {
    Rootless,
    TableLeaf,
    IndexLeaf,
}

#[derive(Debug)]
pub struct SchemaInject {
    pub kind: Str,
    pub name: Str,
    pub table: Str,
    pub root: InjectRoot,
    pub sql: Str,
}

pub fn schema_compat_inject(db: &mut Database, rows: &[SchemaInject]) -> Result<(), Error> {
    let boundary = begin_statement(&mut db.session)?;
    if let Err(e) = 'try_1: {
        let Some(cat) = &db.session.catalog else {
            break 'try_1 Err(Error::Corrupt);
        };
        let mut next_raw = cat.trees.len() as u64 as u32;
        for row in rows.iter() {
            let root = match row.root {
                InjectRoot::Rootless => PageId { raw: 0 },
                InjectRoot::TableLeaf | InjectRoot::IndexLeaf => {
                    let ty = if matches!(row.root, InjectRoot::TableLeaf) {
                        PAGE_LEAF_TABLE
                    } else {
                        PAGE_LEAF_INDEX
                    };
                    let id = TreeId { raw: next_raw };
                    next_raw += 1;
                    match ss_new_root(&mut db.session.pager, id, ty) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }
                }
            };
            match ss_schema_row(
                &mut db.session.pager,
                cat,
                &row.kind,
                &row.name,
                &row.table,
                root,
                &row.sql,
                &mut db.session.work,
                &mut db.session.tree,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
        }
        match ss_bump_cookie(&mut db.session.pager) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        }
        Ok(())
    } {
        cancel_statement(&mut db.session, boundary)?;
        return Err(e);
    }
    accept_statement(&mut db.session, boundary)
}

#[test]
fn create_trigger_and_create_index_reject_sqlite_system_tables() -> TestResult {
    let tmp = TempDir::with_prefix("bsqlite-systbl-trig")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let path = format!("{dir}/db.sqlite");
    let trigger_sql = "CREATE TRIGGER g AFTER INSERT ON sqlite_sequence BEGIN SELECT 1; END";
    {
        let db = Database::open_writer(&path, "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        // Before sqlite_sequence exists, targeting it reports NotFound like SQLite.
        assert!(matches!(
            schema_compat_err(db, trigger_sql),
            Some(Error::NotFound)
        ));
        assert!(matches!(
            schema_compat_err(db, "CREATE INDEX q ON sqlite_sequence(name)"),
            Some(Error::NotFound)
        ));
        // sqlite_schema and sqlite_master always exist and fail as system tables.
        assert!(matches!(
            schema_compat_err(
                db,
                "CREATE TRIGGER gs AFTER INSERT ON sqlite_schema BEGIN SELECT 1; END"
            ),
            Some(Error::Sql(_))
        ));
        assert!(matches!(
            schema_compat_err(
                db,
                "CREATE TRIGGER gm AFTER INSERT ON sqlite_master BEGIN SELECT 1; END"
            ),
            Some(Error::Sql(_))
        ));
        assert!(matches!(
            schema_compat_err(db, "CREATE INDEX qs ON sqlite_schema(name)"),
            Some(Error::Sql(_))
        ));
        assert!(matches!(
            schema_compat_err(db, "CREATE INDEX qm ON sqlite_master(name)"),
            Some(Error::Sql(_))
        ));
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY AUTOINCREMENT, v)")?;
        let _ = db.exec("INSERT INTO t(v) VALUES('kept')")?;
        for &bad in [
            "CREATE TRIGGER g AFTER INSERT ON sqlite_sequence BEGIN SELECT 1; END",
            "CREATE TRIGGER g AFTER INSERT ON SQLITE_SEQUENCE BEGIN SELECT 1; END",
            "CREATE TRIGGER g AFTER INSERT ON \"sqlite_sequence\" BEGIN SELECT 1; END",
            "CREATE TRIGGER g BEFORE DELETE ON sqlite_sequence BEGIN SELECT 1; END",
            "CREATE TRIGGER g INSTEAD OF INSERT ON sqlite_sequence BEGIN SELECT 1; END",
            "CREATE TRIGGER IF NOT EXISTS g INSERT ON sqlite_sequence BEGIN SELECT 1; END",
            "CREATE INDEX q ON sqlite_sequence(name)",
            "CREATE INDEX q ON SQLITE_SEQUENCE(name)",
            "CREATE UNIQUE INDEX q ON sqlite_sequence(name)",
            "CREATE INDEX IF NOT EXISTS q ON sqlite_sequence(name)",
        ]
        .iter()
        {
            assert!(matches!(schema_compat_err(db, bad), Some(Error::Sql(_))));
        }
        // A view reading sqlite_sequence may still carry an INSTEAD OF trigger.
        let _ = db.exec("CREATE VIEW seq_v AS SELECT * FROM sqlite_sequence")?;
        let _ = db.exec("CREATE TRIGGER gv INSTEAD OF INSERT ON seq_v BEGIN SELECT 1; END")?;
        // Nonexistent sqlite_* table stays NotFound.
        assert!(matches!(
            schema_compat_err(
                db,
                "CREATE TRIGGER gx AFTER INSERT ON sqlite_missing BEGIN SELECT 1; END"
            ),
            Some(Error::NotFound)
        ));
    }
    if b8_has_stock() {
        assert_eq!(
            &*b8_stock(&path, "SELECT id, v FROM t; PRAGMA integrity_check;")?,
            "1\tkept\nok\n"
        );
    }
    // A legacy file storing a trigger on sqlite_sequence fails admission as Corrupt.
    let bad_trig = format!("{dir}/legacy-bad-trig.sqlite");
    {
        let db = Database::open_writer(&bad_trig, "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY AUTOINCREMENT, v)")?;
        schema_compat_inject(
            db,
            &[SchemaInject {
                kind: Str::lit("trigger"),
                name: Str::lit("g"),
                table: Str::lit("sqlite_sequence"),
                root: InjectRoot::Rootless,
                sql: trigger_sql.to_text(),
            }],
        )?;
    }
    assert!(matches!(
        schema_compat_open_writer_err(&bad_trig),
        Some(Error::Corrupt)
    ));
    // A legacy file storing an index on sqlite_sequence fails writer admission as Unsupported
    // (internal sqlite_sequence writers skip secondary indexes), while reads still open it.
    let bad_idx = format!("{dir}/legacy-bad-idx.sqlite");
    {
        let db = Database::open_writer(&bad_idx, "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY AUTOINCREMENT, v)")?;
        schema_compat_inject(
            db,
            &[SchemaInject {
                kind: Str::lit("index"),
                name: Str::lit("q"),
                table: Str::lit("sqlite_sequence"),
                root: InjectRoot::IndexLeaf,
                sql: Str::lit("CREATE INDEX q ON sqlite_sequence(name)"),
            }],
        )?;
    }
    assert!(matches!(
        schema_compat_open_writer_err(&bad_idx),
        Some(Error::Unsupported)
    ));
    {
        let ro = Database::open(&bad_idx)?;
        let mut ro_scope = Scoped::new(ro, Database::close);
        let ro = &mut *ro_scope;
        assert_eq!(connection_int(ro, "SELECT count(*) FROM t")?, 0);
        Ok(())
    }
}

#[test]
fn analyze_sqlite_stat_tables_allow_writes_and_drop_while_rejecting_ddl() -> TestResult {
    let tmp = TempDir::with_prefix("bsqlite-stat-admit")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    // Pure-Blood path (independent of whether stock sqlite3 is installed).
    let path = format!("{dir}/stat-pure.sqlite");
    {
        let db = Database::open_writer(&path, "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert!(matches!(
            schema_compat_err(db, "CREATE TABLE sqlite_stat1(tbl,idx,stat)"),
            Some(Error::Sql(_))
        ));
        assert!(matches!(
            schema_compat_err(db, "ALTER TABLE sqlite_stat1 ADD COLUMN z INT"),
            Some(Error::NotFound)
        ));
        assert!(matches!(
            schema_compat_err(db, "ALTER TABLE sqlite_schema ADD COLUMN z INT"),
            Some(Error::Unsupported)
        ));
        let _ = db.exec("CREATE TABLE t(a INT, b INT)")?;
        let _ = db.exec("CREATE INDEX i ON t(b)")?;
        let _ = db.exec("CREATE TABLE u(a INT)")?;
        let _ = db.exec("CREATE TRIGGER t AFTER INSERT ON u BEGIN SELECT 1; END")?;
        let _ = db.exec("INSERT INTO t VALUES(1, 2)")?;
        schema_compat_inject(
            db,
            &[
                SchemaInject {
                    kind: Str::lit("table"),
                    name: Str::lit("sqlite_stat1"),
                    table: Str::lit("sqlite_stat1"),
                    root: InjectRoot::TableLeaf,
                    sql: Str::lit("CREATE TABLE sqlite_stat1(tbl,idx,stat)"),
                },
                SchemaInject {
                    kind: Str::lit("table"),
                    name: Str::lit("sqlite_stat2"),
                    table: Str::lit("sqlite_stat2"),
                    root: InjectRoot::TableLeaf,
                    sql: Str::lit("CREATE TABLE sqlite_stat2(tbl,idx,sampleno,sample)"),
                },
                SchemaInject {
                    kind: Str::lit("table"),
                    name: Str::lit("sqlite_stat3"),
                    table: Str::lit("sqlite_stat3"),
                    root: InjectRoot::TableLeaf,
                    sql: Str::lit("CREATE TABLE sqlite_stat3(tbl,idx,nEq,nLt,nDLt,sample)"),
                },
                SchemaInject {
                    kind: Str::lit("table"),
                    name: Str::lit("sqlite_stat4"),
                    table: Str::lit("sqlite_stat4"),
                    root: InjectRoot::TableLeaf,
                    sql: Str::lit("CREATE TABLE sqlite_stat4(tbl,idx,neq,nlt,ndlt,sample)"),
                },
            ],
        )?;
    }
    {
        let db = Database::open_writer(&path, "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("INSERT INTO t VALUES(3, 4)")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 2);
        let _ = db.exec("INSERT INTO sqlite_stat1 VALUES('t', 'i', '2 1')")?;
        let _ = db.exec("INSERT INTO sqlite_stat1 VALUES('T', 'I', '9 9')")?;
        let _ = db.exec("INSERT INTO sqlite_stat1(tbl) VALUES('t')")?;
        let _ = db.exec("INSERT INTO sqlite_stat1 VALUES('u', 'i', '1 1')")?;
        let _ = db.exec("INSERT INTO sqlite_stat1 VALUES('u', NULL, '1')")?;
        let _ = db.exec("INSERT INTO sqlite_stat2 VALUES('t', 'i', 0, 2)")?;
        let _ = db.exec("INSERT INTO sqlite_stat2 VALUES('t', NULL, 1, 4)")?;
        let _ = db.exec("INSERT INTO sqlite_stat2 VALUES('T', 'I', 0, 9)")?;
        let _ = db.exec("INSERT INTO sqlite_stat2 VALUES('sqlite_stat1', NULL, 0, 1)")?;
        let _ = db.exec("INSERT INTO sqlite_stat3 VALUES('t', 'i', 1, 0, 1, 2)")?;
        let _ = db.exec("INSERT INTO sqlite_stat3 VALUES('t', NULL, 1, 0, 1, 4)")?;
        let _ = db.exec("INSERT INTO sqlite_stat3 VALUES('sqlite_stat1', NULL, 1, 0, 1, 1)")?;
        let _ = db.exec("INSERT INTO sqlite_stat4 VALUES('t', 'i', '1', '0', '1', 2)")?;
        let _ =
            db.exec("INSERT INTO sqlite_stat4 VALUES('sqlite_stat1', NULL, '1', '0', '1', 1)")?;
        let _ = db.exec("UPDATE sqlite_stat1 SET stat = '3 1' WHERE tbl = 't' AND idx = 'i'")?;
        for &bad in [
            "CREATE TABLE sqlite_stat1(tbl,idx,stat)",
            "CREATE TRIGGER tr AFTER INSERT ON sqlite_stat1 BEGIN SELECT 1; END",
            "CREATE INDEX ix ON sqlite_stat1(tbl)",
            "CREATE INDEX ix ON SQLITE_STAT1(tbl)",
            "CREATE TRIGGER tr4 AFTER INSERT ON sqlite_stat4 BEGIN SELECT 1; END",
            "CREATE INDEX ix4 ON sqlite_stat4(tbl)",
        ]
        .iter()
        {
            assert!(matches!(schema_compat_err(db, bad), Some(Error::Sql(_))));
        }
        for &bad_alter in [
            "ALTER TABLE sqlite_stat1 ADD COLUMN z INT",
            "ALTER TABLE sqlite_stat4 ADD COLUMN z INT",
        ]
        .iter()
        {
            assert!(matches!(
                schema_compat_err(db, bad_alter),
                Some(Error::Unsupported)
            ));
        }
        // DROP TRIGGER sharing a table's name must not clear the table's stats.
        let _ = db.exec("DROP TRIGGER t")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM sqlite_stat1")?, 5);
        // With no triggers left, RENAME TO reaches plan_alter instead of the trigger guard.
        assert!(matches!(
            schema_compat_err(db, "ALTER TABLE sqlite_stat1 RENAME TO stats_copy"),
            Some(Error::Unsupported)
        ));
        // ALTER TABLE RENAME TO leaves sqlite_stat1 rows untouched (matches SQLite 3.55.0).
        let _ = db.exec("ALTER TABLE u RENAME TO u2")?;
        assert_eq!(
            connection_int(db, "SELECT count(*) FROM sqlite_stat1 WHERE tbl = 'u'")?,
            2
        );
        // DROP INDEX clears exact-case idx matches across sqlite_stat1..4
        // and safely skips rows whose idx column is NULL.
        let _ = db.exec("BEGIN")?;
        let _ = db.exec("DROP INDEX i")?;
        assert_eq!(
            &*trig_seq_text(
                db,
                "SELECT tbl, ifnull(idx, '') FROM sqlite_stat1 ORDER BY rowid"
            )?,
            "T|I\nt|\nu|\n"
        );
        assert_eq!(connection_int(db, "SELECT count(*) FROM sqlite_stat2")?, 3);
        assert_eq!(connection_int(db, "SELECT count(*) FROM sqlite_stat3")?, 2);
        assert_eq!(connection_int(db, "SELECT count(*) FROM sqlite_stat4")?, 1);
        // ROLLBACK restores the deleted statistics rows.
        let _ = db.exec("ROLLBACK")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM sqlite_stat1")?, 5);
        assert_eq!(connection_int(db, "SELECT count(*) FROM sqlite_stat2")?, 4);
        assert_eq!(connection_int(db, "SELECT count(*) FROM sqlite_stat3")?, 3);
        assert_eq!(connection_int(db, "SELECT count(*) FROM sqlite_stat4")?, 2);
        // DROP TABLE clears exact-case tbl matches (case-different 'T' survives).
        let _ = db.exec("DROP INDEX I")?;
        let _ = db.exec("DROP TABLE T")?;
        assert_eq!(
            &*trig_seq_text(
                db,
                "SELECT tbl, ifnull(idx, '') FROM sqlite_stat1 ORDER BY rowid"
            )?,
            "T|I\nu|\n"
        );
        assert_eq!(connection_int(db, "SELECT count(*) FROM sqlite_stat2")?, 2);
        assert_eq!(connection_int(db, "SELECT count(*) FROM sqlite_stat3")?, 1);
        assert_eq!(connection_int(db, "SELECT count(*) FROM sqlite_stat4")?, 1);
        // Dropping a sqlite_stat* table clears its rows from sibling stat tables.
        let _ = db.exec("DROP TABLE sqlite_stat1")?;
        assert_eq!(&*trig_seq_text(db, "SELECT tbl FROM sqlite_stat2")?, "T\n");
        assert_eq!(connection_int(db, "SELECT count(*) FROM sqlite_stat3")?, 0);
        assert_eq!(connection_int(db, "SELECT count(*) FROM sqlite_stat4")?, 0);
        let _ = db.exec("DROP TABLE sqlite_stat2")?;
        let _ = db.exec("DROP TABLE sqlite_stat3")?;
        let _ = db.exec("DROP TABLE sqlite_stat4")?;
        let _ = db.exec("DROP TABLE IF EXISTS sqlite_stat1")?;
    }
    // Reopen to confirm the dropped sqlite_stat* tables are gone from sqlite_schema.
    {
        let db = Database::open_writer(&path, "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert_eq!(
            connection_int(
                db,
                "SELECT count(*) FROM sqlite_schema WHERE name LIKE 'sqlite_stat%'"
            )?,
            0
        );
    }
    // Reordered sqlite_stat1 columns are resolved by name via col_index.
    let reordered = format!("{dir}/stat-reordered.sqlite");
    {
        let db = Database::open_writer(&reordered, "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(a INT)")?;
        schema_compat_inject(
            db,
            &[SchemaInject {
                kind: Str::lit("table"),
                name: Str::lit("sqlite_stat1"),
                table: Str::lit("sqlite_stat1"),
                root: InjectRoot::TableLeaf,
                sql: Str::lit("CREATE TABLE sqlite_stat1(idx,tbl,stat)"),
            }],
        )?;
    }
    {
        let db = Database::open_writer(&reordered, "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("INSERT INTO sqlite_stat1(idx, tbl, stat) VALUES(NULL, 't', '1')")?;
        let _ = db.exec("DROP TABLE t")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM sqlite_stat1")?, 0);
    }
    // A virtual table masquerading as sqlite_stat1 fails writer admission as Corrupt.
    let vstat = format!("{dir}/stat-virtual.sqlite");
    {
        let db = Database::open_writer(&vstat, "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(a INT)")?;
        schema_compat_inject(
            db,
            &[SchemaInject {
                kind: Str::lit("table"),
                name: Str::lit("sqlite_stat1"),
                table: Str::lit("sqlite_stat1"),
                root: InjectRoot::Rootless,
                sql: Str::lit("CREATE VIRTUAL TABLE sqlite_stat1 USING fts5(x)"),
            }],
        )?;
    }
    assert!(matches!(
        schema_compat_open_writer_err(&vstat),
        Some(Error::Corrupt)
    ));
    // End-to-end against a database produced by stock sqlite3 ANALYZE.
    if b8_has_stock() {
        assert_eq!(&*b8_stock(&path, "PRAGMA integrity_check;")?, "ok\n");
        let analyzed = format!("{dir}/analyzed.sqlite");
        let s1 = "CREATE TABLE t(a, b); CREATE INDEX i ON t(b); ";
        let s2 = "INSERT INTO t VALUES(1, 2); ANALYZE;";
        let _ = b8_stock(&analyzed, &format!("{s1}{s2}"))?;
        {
            let db = Database::open_writer(&analyzed, "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("INSERT INTO t VALUES(3, 4)")?;
            assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 2);
            let _ = db.exec("CREATE TABLE c(x REFERENCES sqlite_stat1(tbl))")?;
            let _ = db.exec("PRAGMA foreign_keys = ON")?;
            assert!(matches!(
                schema_compat_err(db, "DROP TABLE t"),
                Some(Error::Sql(_))
            ));
            assert_eq!(connection_int(db, "SELECT count(*) FROM sqlite_stat1")?, 1);
            let _ = db.exec("PRAGMA foreign_keys = OFF")?;
            let _ = db.exec("DROP TABLE c")?;
            let _ = db.exec("DROP TABLE sqlite_stat1")?;
        }
        let check_sql = "SELECT count(*) FROM t; PRAGMA integrity_check;";
        assert_eq!(&*b8_stock(&analyzed, check_sql)?, "2\nok\n");
    };
    Ok(())
}

#[test]
fn sqlite_stat_admission_rejects_non_plain_shapes_and_drop_respects_foreign_keys() -> TestResult {
    let tmp = TempDir::with_prefix("bsqlite-stat-guard")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let bad_shapes: [(Str, InjectRoot, Str); 16] = [
        (
            Str::lit("sqlite_stat1"),
            InjectRoot::IndexLeaf,
            Str::lit("CREATE TABLE sqlite_stat1(tbl,idx,stat,PRIMARY KEY(tbl)) WITHOUT ROWID"),
        ),
        (
            Str::lit("sqlite_stat1"),
            InjectRoot::TableLeaf,
            Str::lit("CREATE TABLE sqlite_stat1(id INTEGER PRIMARY KEY,tbl,idx,stat)"),
        ),
        (
            Str::lit("sqlite_stat1"),
            InjectRoot::TableLeaf,
            Str::lit("CREATE TABLE sqlite_stat1(tbl REFERENCES p(id),idx,stat)"),
        ),
        (
            Str::lit("sqlite_stat2"),
            InjectRoot::TableLeaf,
            Str::lit("CREATE TABLE sqlite_stat2(tbl,idx,s,FOREIGN KEY(idx) REFERENCES p(id))"),
        ),
        (
            Str::lit("sqlite_stat1"),
            InjectRoot::TableLeaf,
            Str::lit("CREATE TABLE sqlite_stat1(tbl UNIQUE,idx,stat)"),
        ),
        (
            Str::lit("sqlite_stat1"),
            InjectRoot::TableLeaf,
            Str::lit("CREATE TABLE sqlite_stat1(idx,stat)"),
        ),
        (
            Str::lit("sqlite_stat3"),
            InjectRoot::TableLeaf,
            Str::lit("CREATE TABLE sqlite_stat3(tbl,stat)"),
        ),
        (
            Str::lit("sqlite_stat1"),
            InjectRoot::TableLeaf,
            Str::lit("CREATE TABLE sqlite_stat1(tbl,idx AS (tbl),stat)"),
        ),
        (
            Str::lit("sqlite_stat4"),
            InjectRoot::TableLeaf,
            Str::lit("CREATE TABLE sqlite_stat4(tbl AS (idx) STORED,idx,stat)"),
        ),
        (
            Str::lit("sqlite_stat1"),
            InjectRoot::TableLeaf,
            Str::lit("CREATE TABLE sqlite_stat1(tbl COLLATE NOCASE,idx,stat)"),
        ),
        (
            Str::lit("sqlite_stat1"),
            InjectRoot::TableLeaf,
            Str::lit("CREATE TABLE sqlite_stat1(tbl,idx COLLATE RTRIM,stat)"),
        ),
        (
            Str::lit("sqlite_stat1"),
            InjectRoot::TableLeaf,
            Str::lit("CREATE TABLE sqlite_stat1(tbl INT,idx,stat)"),
        ),
        (
            Str::lit("sqlite_stat1"),
            InjectRoot::TableLeaf,
            Str::lit("CREATE TABLE sqlite_stat1(tbl,idx NUMERIC,stat)"),
        ),
        (
            Str::lit("sqlite_stat1"),
            InjectRoot::TableLeaf,
            Str::lit("CREATE TABLE sqlite_stat1(tbl REAL,idx,stat)"),
        ),
        (
            Str::lit("sqlite_stat1"),
            InjectRoot::TableLeaf,
            Str::lit("CREATE TABLE sqlite_stat1(tbl DEFAULT 't',idx,stat)"),
        ),
        (
            Str::lit("sqlite_stat1"),
            InjectRoot::TableLeaf,
            Str::lit("CREATE TABLE sqlite_stat1(tbl,idx DEFAULT NULL,stat)"),
        ),
    ];
    for i in 0..bad_shapes.len() as u64 {
        let (name, root, sql) = &bad_shapes[i as usize];
        let p = format!("{dir}/bad-{i}.sqlite");
        {
            let db = Database::open_writer(&p, "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("CREATE TABLE p(id INTEGER PRIMARY KEY)")?;
            schema_compat_inject(
                db,
                &[SchemaInject {
                    kind: Str::lit("table"),
                    name: name.to_text(),
                    table: name.to_text(),
                    root: *root,
                    sql: sql.to_text(),
                }],
            )?;
        }
        assert!(matches!(
            schema_compat_open_writer_err(&p),
            Some(Error::Unsupported)
        ));
    }
    // Plain TEXT affinity stays admitted.
    let text_ok = format!("{dir}/ok-text.sqlite");
    {
        let db = Database::open_writer(&text_ok, "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE p(id INT)")?;
        schema_compat_inject(
            db,
            &[SchemaInject {
                kind: Str::lit("table"),
                name: Str::lit("sqlite_stat1"),
                table: Str::lit("sqlite_stat1"),
                root: InjectRoot::TableLeaf,
                sql: Str::lit("CREATE TABLE sqlite_stat1(tbl TEXT,idx TEXT,stat TEXT)"),
            }],
        )?;
    }
    assert!(schema_compat_open_writer_err(&text_ok).is_none());
    // Without any sqlite_stat* table present, a dangling FK does not block DROP.
    let no_stat = format!("{dir}/stat-absent.sqlite");
    {
        let db = Database::open_writer(&no_stat, "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE p(id INT)")?;
        let _ = db.exec("CREATE TABLE c(x REFERENCES sqlite_stat1(tbl))")?;
        let _ = db.exec("PRAGMA foreign_keys = ON")?;
        let _ = db.exec("DROP TABLE p")?;
    }
    // With foreign_keys = ON, a child referencing sqlite_stat4 blocks DROP cleanly
    // at prepare time and before drop_effects, without deleting sibling stat rows.
    let fk_path = format!("{dir}/stat-fk.sqlite");
    {
        let db = Database::open_writer(&fk_path, "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(a INT, b INT); CREATE INDEX i ON t(b)")?;
        let _ = db.exec("CREATE TABLE w(k INT PRIMARY KEY) WITHOUT ROWID")?;
        let _ = db.exec("CREATE VIEW v AS SELECT a FROM t")?;
        let _ = db.exec("CREATE TRIGGER tr_t AFTER INSERT ON t BEGIN SELECT 1; END")?;
        let _ = db.exec("CREATE TABLE p_fail(id INTEGER PRIMARY KEY)")?;
        let _ = db.exec("CREATE TABLE ch_fail(pid REFERENCES p_fail(id) ON DELETE CASCADE)")?;
        let tf_head = "CREATE TRIGGER tr_fail AFTER DELETE ON ch_fail ";
        let _ = db.exec(&format!("{tf_head}BEGIN SELECT RAISE(FAIL, 'boom'); END"))?;
        let _ = db.exec("CREATE TABLE p_rb(id INTEGER PRIMARY KEY)")?;
        let _ = db.exec("CREATE TABLE ch_rb(pid REFERENCES p_rb(id) ON DELETE CASCADE)")?;
        let tr_head = "CREATE TRIGGER tr_rb AFTER DELETE ON ch_rb ";
        let _ = db.exec(&format!(
            "{tr_head}BEGIN SELECT RAISE(ROLLBACK, 'boom'); END"
        ))?;
        let _ = db.exec("CREATE TABLE p_res(id INTEGER PRIMARY KEY)")?;
        let _ = db.exec("CREATE TABLE ch_res(pid REFERENCES p_res(id) ON DELETE RESTRICT)")?;
        let _ = db.exec("INSERT INTO p_fail VALUES(1); INSERT INTO ch_fail VALUES(1)")?;
        let _ = db.exec("INSERT INTO p_rb VALUES(1); INSERT INTO ch_rb VALUES(1)")?;
        let _ = db.exec("INSERT INTO p_res VALUES(1); INSERT INTO ch_res VALUES(1)")?;
        let _ = db.exec("CREATE VIRTUAL TABLE ft USING fts5(x)")?;
        let _ = db.exec("INSERT INTO ft VALUES('hi')")?;
        let _ = db.exec("CREATE TABLE c(x REFERENCES sqlite_stat4(tbl))")?;
        schema_compat_inject(
            db,
            &[
                SchemaInject {
                    kind: Str::lit("table"),
                    name: Str::lit("sqlite_stat1"),
                    table: Str::lit("sqlite_stat1"),
                    root: InjectRoot::TableLeaf,
                    sql: Str::lit("CREATE TABLE sqlite_stat1(tbl,idx,stat)"),
                },
                SchemaInject {
                    kind: Str::lit("table"),
                    name: Str::lit("sqlite_stat4"),
                    table: Str::lit("sqlite_stat4"),
                    root: InjectRoot::TableLeaf,
                    sql: Str::lit("CREATE TABLE sqlite_stat4(tbl,idx,neq,nlt,ndlt,sample)"),
                },
            ],
        )?;
    }
    {
        let db = Database::open_writer(&fk_path, "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("INSERT INTO sqlite_stat1 VALUES('t', 'i', '1 1')")?;
        let _ = db.exec("INSERT INTO sqlite_stat4 VALUES('t', 'i', '1', '0', '1', 1)")?;
        // Prepared with FK OFF, then stepped after enabling FK ON: must fail with Sql.
        let mut drop_t = db.prepare("DROP TABLE t")?;
        let fk_on = db.exec("PRAGMA foreign_keys = ON");
        let step_t = drop_t.step(db);
        let _ = checked_finish(drop_t, db);
        assert!(matches!(fk_on, Ok(_)));
        assert!(matches!(step_t, Err(Error::Sql(_))));
        for &blocked in [
            "DROP TABLE t",
            "DROP INDEX i",
            "DROP TABLE sqlite_stat4",
            "DROP TABLE sqlite_stat1",
            "DROP TABLE c",
            "DROP TABLE w",
            "DROP TABLE ft",
        ]
        .iter()
        {
            assert!(matches!(
                schema_compat_prepare_error(db, blocked),
                Some(Error::Sql(_))
            ));
            assert!(matches!(
                schema_compat_err(db, blocked),
                Some(Error::Sql(_))
            ));
        }
        // No-op IF EXISTS drops and VIEW/TRIGGER drops stay allowed.
        assert!(schema_compat_prepare_error(db, "DROP TABLE IF EXISTS missing").is_none());
        assert!(schema_compat_prepare_error(db, "DROP INDEX IF EXISTS missing").is_none());
        let _ = db.exec("DROP TABLE IF EXISTS missing")?;
        let _ = db.exec("DROP INDEX IF EXISTS missing")?;
        let _ = db.exec("DROP VIEW v")?;
        let _ = db.exec("DROP TRIGGER tr_t")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM sqlite_stat1")?, 1);
        assert_eq!(connection_int(db, "SELECT count(*) FROM sqlite_stat4")?, 1);
        assert_eq!(
            connection_int(
                db,
                "SELECT count(*) FROM sqlite_schema WHERE name = 'sqlite_stat4'"
            )?,
            1
        );
        assert_eq!(
            connection_int(
                db,
                "SELECT count(*) FROM sqlite_schema WHERE name LIKE 'ft%'"
            )?,
            6
        );
        // Validation runs before drop_effects: cascades, RAISE(FAIL/ROLLBACK), and
        // ON DELETE RESTRICT must not fire or abort the caller's outer transaction.
        let _ = db.exec("BEGIN")?;
        assert!(matches!(
            schema_compat_err(db, "DROP TABLE t"),
            Some(Error::Sql(_))
        ));
        assert!(matches!(
            schema_compat_err(db, "DROP TABLE p_fail"),
            Some(Error::Sql(_))
        ));
        assert!(in_transaction(&db.session.pager));
        assert!(matches!(
            schema_compat_err(db, "DROP TABLE p_rb"),
            Some(Error::Sql(_))
        ));
        assert!(in_transaction(&db.session.pager));
        assert!(matches!(
            schema_compat_err(db, "DROP TABLE p_res"),
            Some(Error::Sql(_))
        ));
        assert!(in_transaction(&db.session.pager));
        assert_eq!(connection_int(db, "SELECT count(*) FROM p_fail")?, 1);
        assert_eq!(connection_int(db, "SELECT count(*) FROM ch_fail")?, 1);
        assert_eq!(connection_int(db, "SELECT count(*) FROM p_rb")?, 1);
        assert_eq!(connection_int(db, "SELECT count(*) FROM ch_rb")?, 1);
        assert_eq!(connection_int(db, "SELECT count(*) FROM p_res")?, 1);
        assert_eq!(connection_int(db, "SELECT count(*) FROM ch_res")?, 1);
        assert_eq!(connection_int(db, "SELECT count(*) FROM sqlite_stat1")?, 1);
        assert_eq!(connection_int(db, "SELECT count(*) FROM sqlite_stat4")?, 1);
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 0);
        let _ = db.exec("ROLLBACK")?;
        // Also verify autocommit RAISE(FAIL) cannot commit cascaded deletes, and
        // a rejected DROP preserves PRAGMA defer_foreign_keys = ON.
        let _ = db.exec("PRAGMA defer_foreign_keys = ON")?;
        assert!(matches!(
            schema_compat_err(db, "DROP TABLE p_fail"),
            Some(Error::Sql(_))
        ));
        assert_eq!(connection_int(db, "PRAGMA defer_foreign_keys")?, 1);
        let _ = db.exec("PRAGMA defer_foreign_keys = OFF")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM p_fail")?, 1);
        assert_eq!(connection_int(db, "SELECT count(*) FROM ch_fail")?, 1);
        let _ = db.exec("PRAGMA foreign_keys = OFF")?;
        // Seed FTS5 virtual + shadow stat rows, a NONE-affinity raw int, and a keeper.
        for &tbl in [
            "ft",
            "ft_data",
            "ft_idx",
            "ft_content",
            "ft_docsize",
            "ft_config",
            "keep",
        ]
        .iter()
        {
            let _ = db.exec(&format!(
                "INSERT INTO sqlite_stat1 VALUES('{tbl}', NULL, '1')"
            ))?;
        }
        let _ = db.exec("CREATE TABLE \"123\"(a INT)")?;
        let _ = db.exec("INSERT INTO sqlite_stat1 VALUES(123, NULL, '1')")?;
        let _ = db.exec("DROP TABLE t")?;
        let _ = db.exec("DROP TABLE ft")?;
        let _ = db.exec("DROP TABLE \"123\"")?;
        assert_eq!(
            &*trig_seq_text(
                db,
                "SELECT tbl, typeof(tbl) FROM sqlite_stat1 ORDER BY rowid"
            )?,
            "keep|text\n123|integer\n"
        );
        assert_eq!(connection_int(db, "SELECT count(*) FROM sqlite_stat4")?, 0);
        // With c gone, DROP TABLE clears sqlite_stat* before ON DELETE CASCADE
        // triggers run, so triggers see 0 rows and rows they insert survive;
        // RAISE(ABORT) rolls back the cleared stats while >1024 rows drain cleanly.
        let _ = db.exec("DROP TABLE c")?;
        let _ = db.exec("CREATE TABLE p_ok(id INTEGER PRIMARY KEY)")?;
        let _ = db.exec("CREATE TABLE ch_ok(pid REFERENCES p_ok(id) ON DELETE CASCADE)")?;
        let _ = db.exec("CREATE TABLE audit(n INT)")?;
        let tok1 = "CREATE TRIGGER tr_ok AFTER DELETE ON ch_ok BEGIN ";
        let tok2 = "INSERT INTO audit SELECT count(*) FROM sqlite_stat1 WHERE tbl = 'p_ok'; ";
        let tok3 = "INSERT INTO sqlite_stat1 VALUES('p_ok', NULL, '2'); END";
        let _ = db.exec(&format!("{tok1}{tok2}{tok3}"))?;
        let _ = db.exec("INSERT INTO p_ok VALUES(1); INSERT INTO ch_ok VALUES(1)")?;
        let _ = db.exec("INSERT INTO sqlite_stat1 VALUES('p_ok', NULL, '1')")?;
        let _ = db.exec("INSERT INTO sqlite_stat1 VALUES('p_res', NULL, '1')")?;
        let _ = db.exec("PRAGMA foreign_keys = ON")?;
        assert!(matches!(
            schema_compat_err(db, "DROP TABLE p_res"),
            Some(Error::Constraint)
        ));
        assert_eq!(
            connection_int(db, "SELECT count(*) FROM sqlite_stat1 WHERE tbl = 'p_res'")?,
            1
        );
        let _ = db.exec("DROP TABLE p_ok")?;
        assert_eq!(connection_int(db, "SELECT n FROM audit")?, 0);
        assert_eq!(
            &*trig_seq_text(db, "SELECT stat FROM sqlite_stat1 WHERE tbl = 'p_ok'")?,
            "2\n"
        );
        // Bounded-batch deletion across STAT_DELETE_BATCH (1024) matching rows.
        let _ = db.exec("CREATE TABLE bulk(a INT)")?;
        let _ = db.exec("BEGIN")?;
        for _ in 0u64..1030 {
            let _ = db.exec("INSERT INTO sqlite_stat1 VALUES('bulk', NULL, '1')")?;
        }
        let _ = db.exec("INSERT INTO sqlite_stat1 VALUES('after_bulk', NULL, '1')")?;
        let _ = db.exec("COMMIT")?;
        let _ = db.exec("DROP TABLE bulk")?;
        assert_eq!(
            connection_int(db, "SELECT count(*) FROM sqlite_stat1 WHERE tbl = 'bulk'")?,
            0
        );
        assert_eq!(
            connection_int(
                db,
                "SELECT count(*) FROM sqlite_stat1 WHERE tbl = 'after_bulk'"
            )?,
            1
        );
    }
    // A raw numeric value stored in a TEXT-affinity tbl column (e.g. after a
    // writable_schema edit) matches DROP TABLE "123", while a raw BLOB does not.
    {
        let db = Database::open_writer(&text_ok, "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE \"123\"(a INT)")?;
        let boundary = begin_statement(&mut db.session)?;
        if let Err(e) = 'try_2: {
            let Some(cat) = &db.session.catalog else {
                break 'try_2 Err(Error::Corrupt);
            };
            let Some(si) = cat.schema.table_index("sqlite_stat1") else {
                break 'try_2 Err(Error::Corrupt);
            };
            let spec = &cat.trees[cat.tables[si as usize].primary.raw as usize];
            let r1: Vec<OwnedVal> = vec![OwnedVal::Int(123), OwnedVal::Null, ss_text("1")];
            match put_record(&r1, 1, &[], &mut db.session.work.val_buf.bytes) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            match {
                let change = Change::Add(Key::Rowid(1), &db.session.work.val_buf.bytes);
                change_cell(&mut db.session.pager, spec, change, &mut db.session.tree)
            } {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            let r2: Vec<OwnedVal> = vec![OwnedVal::blob(b"123"), OwnedVal::Null, ss_text("1")];
            match put_record(&r2, 2, &[], &mut db.session.work.val_buf.bytes) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            match {
                let change = Change::Add(Key::Rowid(2), &db.session.work.val_buf.bytes);
                change_cell(&mut db.session.pager, spec, change, &mut db.session.tree)
            } {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            }
            Ok(())
        } {
            cancel_statement(&mut db.session, boundary)?;
            return Err(e.into());
        }
        accept_statement(&mut db.session, boundary)?;
        let _ = db.exec("DROP TABLE \"123\"")?;
        assert_eq!(
            &*trig_seq_text(db, "SELECT typeof(tbl) FROM sqlite_stat1")?,
            "blob\n"
        );
        Ok(())
    }
}

#[test]
fn read_only_metadata_parses_valid_on_conflict_clauses_while_writes_reject_them() -> TestResult {
    let key = default_hash_key();
    for &clause in ["ROLLBACK", "ABORT", "FAIL", "IGNORE", "REPLACE"].iter() {
        let sql = format!("CREATE TABLE a(k TEXT UNIQUE ON CONFLICT {clause}, v BLOB)");
        let def = read_table_with_key(&sql, key)?;
        assert_eq!(def.autos.len() as u64, 1);
        assert_eq!(&*def.autos[0].name, "sqlite_autoindex_a_1");
        assert_eq!(def.autos[0].layout.keys.len() as u64, 1);
        if clause == "ABORT" {
            assert!(matches!(write_table(&sql), Ok(_)));
        } else {
            assert!(matches!(write_table(&sql), Err(Error::Unsupported)));
            assert!(matches!(
                write_table_with_key_mode(&sql, key, DefaultExprMode::DeferUnsupported),
                Err(Error::Unsupported)
            ));
        }
    }
    // Table-level UNIQUE, NOT NULL, CHECK, and WITHOUT ROWID with ON CONFLICT.
    let multi = read_table_with_key(
        "CREATE TABLE m(a INT NOT NULL ON CONFLICT IGNORE, b TEXT, UNIQUE(a, b) ON CONFLICT FAIL)",
        key,
    )?;
    assert_eq!(multi.autos.len() as u64, 1);
    assert_eq!(multi.autos[0].layout.keys.len() as u64, 2);
    let wr_a = "CREATE TABLE w(k TEXT PRIMARY KEY ON CONFLICT REPLACE, ";
    let wr_b = "u INT UNIQUE ON CONFLICT IGNORE) WITHOUT ROWID";
    let wr_sql = format!("{wr_a}{wr_b}");
    let wr = read_table_with_key(&wr_sql, key)?;
    assert_eq!(wr.primary.len() as u64, 1);
    assert_eq!(wr.autos.len() as u64, 1);
    assert_eq!(&*wr.autos[0].name, "sqlite_autoindex_w_2");
    let chk = read_table_with_key(
        "CREATE TABLE c(k TEXT UNIQUE, CHECK(k != '') ON CONFLICT REPLACE)",
        key,
    )?;
    assert_eq!(chk.autos.len() as u64, 1);
    // Invalid or truncated ON CONFLICT clauses fail with Sql in both modes.
    for &bad in [
        "CREATE TABLE b(k TEXT UNIQUE ON CONFLICT BOGUS)",
        "CREATE TABLE b(k TEXT UNIQUE ON CONFLICT)",
        "CREATE TABLE b(k TEXT UNIQUE ON DELETE)",
    ]
    .iter()
    {
        assert!(matches!(read_table_with_key(bad, key), Err(Error::Sql(_))));
        assert!(matches!(write_table(bad), Err(Error::Sql(_))));
    }
    {
        let tmp = TempDir::with_prefix("bsqlite-conflict-idx")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        // ALTER TABLE remains strict (.AbortOnly).
        let alt_path = format!("{dir}/alt.sqlite");
        {
            let db = Database::open_writer(&alt_path, "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("CREATE TABLE t(a INT)")?;
            assert!(matches!(
                schema_compat_err(
                    db,
                    "ALTER TABLE t ADD COLUMN b INT NOT NULL ON CONFLICT IGNORE"
                ),
                Some(Error::Unsupported)
            ));
            assert!(matches!(
                schema_compat_err(
                    db,
                    "ALTER TABLE t ALTER COLUMN a SET NOT NULL ON CONFLICT REPLACE"
                ),
                Some(Error::Unsupported)
            ));
        }
        // Pure-Blood autoindex checks (run even when stock sqlite3 is absent).
        // Inject the implicit autoindex row with empty sql (stored as NULL) so
        // open_writer cannot fail solely from a missing autoindex reservation.
        let pure_rep = format!("{dir}/pure-replace.sqlite");
        {
            let db = Database::open_writer(&pure_rep, "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("CREATE TABLE seed(x INT)")?;
            schema_compat_inject(
                db,
                &[
                    SchemaInject {
                        kind: Str::lit("table"),
                        name: Str::lit("a"),
                        table: Str::lit("a"),
                        root: InjectRoot::TableLeaf,
                        sql: Str::lit("CREATE TABLE a(k TEXT UNIQUE ON CONFLICT REPLACE, v BLOB)"),
                    },
                    SchemaInject {
                        kind: Str::lit("index"),
                        name: Str::lit("sqlite_autoindex_a_1"),
                        table: Str::lit("a"),
                        root: InjectRoot::IndexLeaf,
                        sql: Str::new(),
                    },
                ],
            )?;
        }
        assert!(matches!(
            schema_compat_open_writer_err(&pure_rep),
            Some(Error::Unsupported)
        ));
        {
            let ro = Database::open(&pure_rep)?;
            let mut ro_scope = Scoped::new(ro, Database::close);
            let ro = &mut *ro_scope;
            assert_eq!(
                &*trig_seq_text(ro, "PRAGMA index_info(sqlite_autoindex_a_1)")?,
                "0|0|k\n"
            );
            let (out, plan) = isp_query_tsv(ro, "SELECT v FROM a WHERE k = 'x'")?;
            assert_eq!(&*out, "");
            assert!(matches!(plan, Plan::IndexEq));
        }
        // Including UNIQUE disables the simple_cluster fallback, covering both
        // load_schema_with clustered-key parsing and introspect.blood without sqlite3.
        let pure_wr = format!("{dir}/pure-replace-wr.sqlite");
        let pw1 = "CREATE TABLE w(k TEXT COLLATE NOCASE PRIMARY KEY ON CONFLICT REPLACE, ";
        let pw2 = "u INT UNIQUE ON CONFLICT IGNORE, v INT) WITHOUT ROWID";
        {
            let db = Database::open_writer(&pure_wr, "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("CREATE TABLE seed(x INT)")?;
            schema_compat_inject(
                db,
                &[
                    SchemaInject {
                        kind: Str::lit("table"),
                        name: Str::lit("w"),
                        table: Str::lit("w"),
                        root: InjectRoot::IndexLeaf,
                        sql: Str::from(format!("{pw1}{pw2}")),
                    },
                    SchemaInject {
                        kind: Str::lit("index"),
                        name: Str::lit("sqlite_autoindex_w_2"),
                        table: Str::lit("w"),
                        root: InjectRoot::IndexLeaf,
                        sql: Str::new(),
                    },
                ],
            )?;
        }
        assert!(matches!(
            schema_compat_open_writer_err(&pure_wr),
            Some(Error::Unsupported)
        ));
        {
            let ro = Database::open(&pure_wr)?;
            let mut ro_scope = Scoped::new(ro, Database::close);
            let ro = &mut *ro_scope;
            assert_eq!(
                &*trig_seq_text(ro, "PRAGMA index_info(sqlite_autoindex_w_1)")?,
                "0|0|k\n"
            );
            assert_eq!(
                &*trig_seq_text(ro, "PRAGMA index_info(sqlite_autoindex_w_2)")?,
                "0|1|u\n"
            );
            let (wout, wplan) = isp_query_tsv(ro, "SELECT v FROM w WHERE k = 'ALPHA'")?;
            assert_eq!(&*wout, "");
            assert!(matches!(wplan, Plan::IndexEq));
            let (uout, uplan) = isp_query_tsv(ro, "SELECT v FROM w WHERE u = 7")?;
            assert_eq!(&*uout, "");
            assert!(matches!(uplan, Plan::IndexEq));
        }
        // End-to-end index seek on separate stock sqlite3 DBs.
        if b8_has_stock() {
            let rowid_path = format!("{dir}/replace-rowid.sqlite");
            let d1 = "CREATE TABLE a(key TEXT UNIQUE ON CONFLICT REPLACE, value BLOB);";
            let fill = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<200) ";
            let ins1 = format!("{fill}INSERT INTO a SELECT 'k'||i, zeroblob(i) FROM n;");
            let _ = b8_stock(&rowid_path, &format!("{d1}{ins1}"))?;
            {
                let ro = Database::open(&rowid_path)?;
                let mut ro_scope = Scoped::new(ro, Database::close);
                let ro = &mut *ro_scope;
                let (out, plan) =
                    isp_query_tsv(ro, "SELECT length(value) FROM a WHERE key = 'k123'")?;
                assert_eq!(&*out, "123\n");
                assert!(matches!(plan, Plan::IndexEq));
                assert_eq!(
                    &*trig_seq_text(ro, "PRAGMA index_info(sqlite_autoindex_a_1)")?,
                    "0|0|key\n"
                );
            }
            assert!(matches!(
                schema_compat_open_writer_err(&rowid_path),
                Some(Error::Unsupported)
            ));
            // Including UNIQUE disables the simple_cluster fallback, proving read_table_with_key
            // drove both the NOCASE clustered PK probe and the secondary autoindex probe.
            let wr_path = format!("{dir}/replace-wr.sqlite");
            let w1 = "CREATE TABLE w(k TEXT COLLATE NOCASE PRIMARY KEY ON CONFLICT REPLACE, ";
            let w2 = "u INT UNIQUE ON CONFLICT IGNORE, v INT) WITHOUT ROWID;";
            let ins2 = "INSERT INTO w VALUES('alpha', 7, 42),('beta', 9, 99);";
            let _ = b8_stock(&wr_path, &format!("{w1}{w2}{ins2}"))?;
            {
                let ro = Database::open(&wr_path)?;
                let mut ro_scope = Scoped::new(ro, Database::close);
                let ro = &mut *ro_scope;
                let (wout, wplan) = isp_query_tsv(ro, "SELECT v FROM w WHERE k = 'ALPHA'")?;
                assert_eq!(&*wout, "42\n");
                assert!(matches!(wplan, Plan::IndexEq));
                let (uout, uplan) = isp_query_tsv(ro, "SELECT v FROM w WHERE u = 7")?;
                assert_eq!(&*uout, "42\n");
                assert!(matches!(uplan, Plan::IndexEq));
            }
            assert!(matches!(
                schema_compat_open_writer_err(&wr_path),
                Some(Error::Unsupported)
            ));
        };
        Ok(())
    }
}
