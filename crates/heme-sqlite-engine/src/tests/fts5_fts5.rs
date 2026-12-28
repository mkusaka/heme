use super::*;

// External-content FTS5 virtual table tests (DDL, notes schema & triggers,
// ALTER TABLE ADD COLUMN with triggers, MATCH queries, UTF-8 unicode61,
// transactions/savepoints, compaction, and bidirectional C sqlite3 interop).
pub fn fts_t_ids(db: &mut Database, sql: &str, params: &[OwnedVal]) -> Result<Vec<i64>, Error> {
    let mut st = db.prepare(sql)?;
    let mut out: Vec<i64> = Vec::new();
    let res = 'try_1: {
        let mut i: u64 = 0;
        while i < params.len() as u64 {
            match st.bind((i + 1) as u32, &params[i as usize].clone()) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            i += 1;
        }
        loop {
            match match st.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            } {
                StepResult::Row => {
                    let OwnedVal::Int(n) = (match st.column(0) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }) else {
                        break 'try_1 Err(Error::Corrupt);
                    };
                    out.push(*n);
                }
                StepResult::Done => break,
            }
        }
        Ok(())
    };
    checked_finish(st, db)?;
    if let Err(e) = res {
        return Err(e);
    }
    Ok(out)
}

pub fn fts_t_exec(db: &mut Database, sql: &str) -> Result<(), Error> {
    let _ = db.exec(sql)?;
    Ok(())
}

pub fn fts_t_init_notes(db: &mut Database) -> Result<(), Error> {
    fts_t_exec(
        db,
        "CREATE TABLE IF NOT EXISTS notes (id INTEGER PRIMARY KEY AUTOINCREMENT, created_ms INTEGER NOT NULL, draft_text TEXT NOT NULL, body_text TEXT NOT NULL, source_tag TEXT NOT NULL, author_name TEXT NOT NULL, read_ms INTEGER NOT NULL, index_ms INTEGER NOT NULL, word_count INTEGER NOT NULL)",
    )?;
    fts_t_exec(
        db,
        "CREATE VIRTUAL TABLE IF NOT EXISTS notes_fts USING fts5(body_text, source_tag, content='notes', content_rowid='id')",
    )?;
    fts_t_exec(
        db,
        "CREATE TRIGGER IF NOT EXISTS notes_ai AFTER INSERT ON notes BEGIN INSERT INTO notes_fts(rowid, body_text, source_tag) VALUES (new.id, new.body_text, new.source_tag); END",
    )?;
    fts_t_exec(
        db,
        "CREATE TRIGGER IF NOT EXISTS notes_ad AFTER DELETE ON notes BEGIN INSERT INTO notes_fts(notes_fts, rowid, body_text, source_tag) VALUES('delete', old.id, old.body_text, old.source_tag); END",
    )?;
    fts_t_exec(
        db,
        "CREATE TRIGGER IF NOT EXISTS notes_au AFTER UPDATE ON notes BEGIN INSERT INTO notes_fts(notes_fts, rowid, body_text, source_tag) VALUES('delete', old.id, old.body_text, old.source_tag); INSERT INTO notes_fts(rowid, body_text, source_tag) VALUES (new.id, new.body_text, new.source_tag); END",
    )?;
    fts_t_exec(
        db,
        "CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL)",
    )?;
    fts_t_exec(
        db,
        "ALTER TABLE notes ADD COLUMN attachment_path TEXT NOT NULL DEFAULT ''",
    )?;
    fts_t_exec(
        db,
        "ALTER TABLE notes ADD COLUMN attachment_bytes INTEGER NOT NULL DEFAULT 0",
    )?;
    fts_t_exec(
        db,
        "ALTER TABLE notes ADD COLUMN prev_body_text TEXT NOT NULL DEFAULT ''",
    )?;
    fts_t_exec(
        db,
        "ALTER TABLE notes ADD COLUMN format_ms INTEGER NOT NULL DEFAULT 0",
    )?;
    fts_t_exec(db, "PRAGMA user_version = 2")
}

pub fn fts_t_stock_raw(db: &str, sql: &str) -> Result<Str, Error> {
    run_stock_sqlite3(
        db,
        sql,
        &[Str::lit("-cmd"), Str::lit(".dbconfig defensive off")],
    )
}

pub fn fts_t_has_stock_fts5() -> bool {
    if !b8_has_stock() {
        return false;
    }
    let ok = b8_stock(":memory:", "CREATE VIRTUAL TABLE f USING fts5(x);");
    matches!(ok, Ok(_))
}

pub fn fts_t_str_at(
    db: &mut Database,
    sql: &str,
    row_idx: u64,
    col_idx: u32,
) -> Result<Str, Error> {
    let mut st = db.prepare(sql)?;
    let mut out = Str::new();
    let mut found = false;
    let mut r: u64 = 0;
    let res = 'try_2: {
        loop {
            match match st.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            } {
                StepResult::Row => {
                    if r == row_idx {
                        match match st.column(col_idx) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        } {
                            OwnedVal::Text(b) => {
                                out = str_from_utf8(b).unwrap_or_default();
                            }
                            OwnedVal::Int(n) => {
                                let mut buf = Bytes::new();
                                push_i64_text(&mut buf, *n);
                                out = str_from_utf8(&buf).unwrap_or_default();
                            }
                            OwnedVal::Null => {
                                out = Str::lit("<NULL>");
                            }
                            _ => {
                                out = Str::lit("<OTHER>");
                            }
                        }
                        found = true;
                        break;
                    }
                    r += 1;
                }
                StepResult::Done => break,
            }
        }
        Ok(())
    };
    checked_finish(st, db)?;
    if let Err(e) = res {
        return Err(e);
    }
    if !found {
        return Err(Error::NotFound);
    }
    Ok(out)
}

pub fn fts_t_row_count(db: &mut Database, sql: &str) -> Result<u64, Error> {
    let mut st = db.prepare(sql)?;
    let mut n: u64 = 0;
    let res = 'try_3: {
        while (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        }) == StepResult::Row
        {
            n += 1;
        }
        Ok(())
    };
    checked_finish(st, db)?;
    if let Err(e) = res {
        return Err(e);
    }
    Ok(n)
}

pub fn fts_t_is_int(st: &mut Statement, col: u32, want: i64) -> Result<bool, Error> {
    Ok(matches!(st.column(col)?, OwnedVal::Int(n) if *n == want))
}

pub fn fts_t_rows_eq(got: &[i64], want: &[i64]) -> bool {
    if got.len() != want.len() {
        return false;
    }
    let mut i: u64 = 0;
    while i < got.len() as u64 {
        if got[i as usize] != want[i as usize] {
            return false;
        }
        i += 1;
    }
    true
}

#[test]
fn fts5_ddl_validation_collisions_introspection_and_unsupported_forms() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fts_ddl.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        // Unsupported virtual table forms fail closed with Unsupported.
        assert!(matches!(
            db.exec("CREATE VIRTUAL TABLE vt USING fts5(x, content='t', tokenize='trigram')"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec(
                "CREATE VIRTUAL TABLE vt USING fts5(x, content='t', tokenize='porter trigram')"
            ),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("CREATE VIRTUAL TABLE vt USING rtree(id, x0, x1)"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("CREATE VIRTUAL TABLE vt USING fts5(x, contentless_delete=1)"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            db.exec("CREATE VIRTUAL TABLE vt USING fts5(x, content='t', contentless_delete=1)"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            db.exec("CREATE VIRTUAL TABLE vt USING fts5(x, content='', contentless_delete=2)"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(db.exec("CREATE VIRTUAL TABLE vt USING fts5(x, content='t', tokenize='unicode61 remove_diacritics 3')"), Err(Error::Sql(..))));
        assert!(matches!(
            db.exec("CREATE VIRTUAL TABLE vt USING fts5(x, content='t', prefix='2')"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("CREATE VIRTUAL TABLE vt USING fts5(x UNINDEXED, content='t')"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("CREATE VIRTUAL TABLE vt USING fts5(x, content='t', columnsize=0)"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("CREATE VIRTUAL TABLE vt USING fts5(x, content='t', detail=none)"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("CREATE VIRTUAL TABLE vt USING fts5(x, content='t', unknown_opt=1)"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("CREATE VIRTUAL TABLE temp.vt USING fts5(x, content='t')"),
            Err(Error::Unsupported)
        ));
        // Invalid syntax / duplicate columns.
        assert!(matches!(
            db.exec("CREATE VIRTUAL TABLE d1 USING fts5(x, x, content='t')"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            db.exec("CREATE VIRTUAL TABLE d2 USING fts5(d2, content='t')"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            db.exec("CREATE VIRTUAL TABLE d3 USING fts5(rank, content='t')"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            db.exec("CREATE VIRTUAL TABLE d4 USING fts5(rowid, content='t')"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            db.exec("CREATE VIRTUAL TABLE d5 USING fts5(content='t')"),
            Err(Error::Sql(..))
        ));
        // Valid external-content FTS5 DDL + IF NOT EXISTS no-op + default options.
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE IF NOT EXISTS ft USING fts5(a, b, content='t', content_rowid='id', tokenize='unicode61 remove_diacritics 1', columnsize=1, detail=full)",
        )?;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE IF NOT EXISTS ft USING fts5(a, b, content='t', content_rowid='id')",
        )?;
        assert!(matches!(
            db.exec("CREATE VIRTUAL TABLE ft USING fts5(a, content='t')"),
            Err(Error::Sql(..))
        ));
        // IF NOT EXISTS still validates DDL before returning NoChange.
        assert!(matches!(
            db.exec("CREATE VIRTUAL TABLE IF NOT EXISTS ft USING fts5(a, prefix='2')"),
            Err(Error::Unsupported)
        ));
        // Collisions with tables, views, indexes, and shadow tables.
        assert!(matches!(
            db.exec("CREATE TABLE ft(x INT)"),
            Err(Error::Sql(..))
        ));
        fts_t_exec(db, "CREATE TABLE IF NOT EXISTS ft(x INT)")?;
        assert!(matches!(
            db.exec("CREATE VIEW ft AS SELECT 1"),
            Err(Error::Sql(..))
        ));
        fts_t_exec(db, "CREATE VIEW IF NOT EXISTS ft AS SELECT 1")?;
        assert!(matches!(db.exec("DROP VIEW ft"), Err(Error::Sql(..))));
        fts_t_exec(
            db,
            "CREATE TABLE base(x INT); CREATE TABLE pre_data(x INT);",
        )?;
        assert!(matches!(
            db.exec("CREATE VIRTUAL TABLE pre USING fts5(x, content='base')"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            db.exec("CREATE INDEX ft ON base(x)"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            db.exec("CREATE INDEX ix_ft ON ft(a)"),
            Err(Error::Sql(..))
        ));
        // Shadow table protection & unsupported direct DML on virtual tables.
        assert!(matches!(
            db.exec("DROP TABLE ft_data"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("ALTER TABLE ft ADD COLUMN c TEXT"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("ALTER TABLE ft_data ADD COLUMN c TEXT"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("UPDATE ft SET a = 'x'"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(db.exec("DELETE FROM ft"), Err(Error::Sql(..))));
        assert!(matches!(
            db.exec("INSERT INTO ft(a) VALUES('x') RETURNING a"),
            Err(Error::Unsupported)
        ));
        // Canonical sqlite_schema SQL strips IF NOT EXISTS and stores rootpage=0.
        assert_eq!(
            fts_t_row_count(
                db,
                "SELECT sql, rootpage FROM sqlite_schema WHERE name = 'ft'"
            )?,
            1
        );
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT sql, rootpage FROM sqlite_schema WHERE name = 'ft'",
                0,
                0
            )?,
            "CREATE VIRTUAL TABLE ft USING fts5(a, b, content='t', content_rowid='id', tokenize='unicode61 remove_diacritics 1', columnsize=1, detail=full)"
        );
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT sql, rootpage FROM sqlite_schema WHERE name = 'ft'",
                0,
                1
            )?,
            "0"
        );
        // PRAGMA table_info & table_xinfo.
        assert_eq!(fts_t_row_count(db, "PRAGMA table_info(ft)")?, 2);
        assert_eq!(&*fts_t_str_at(db, "PRAGMA table_info(ft)", 0, 1)?, "a");
        assert_eq!(&*fts_t_str_at(db, "PRAGMA table_info(ft)", 1, 1)?, "b");
        assert_eq!(fts_t_row_count(db, "PRAGMA table_xinfo(ft)")?, 4);
        assert_eq!(&*fts_t_str_at(db, "PRAGMA table_xinfo(ft)", 2, 1)?, "ft");
        assert_eq!(&*fts_t_str_at(db, "PRAGMA table_xinfo(ft)", 2, 6)?, "1");
        assert_eq!(&*fts_t_str_at(db, "PRAGMA table_xinfo(ft)", 3, 1)?, "rank");
        assert_eq!(&*fts_t_str_at(db, "PRAGMA table_xinfo(ft)", 3, 6)?, "1");
        // Quoted virtual table names with single and double quotes.
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE \"o'ft\" USING fts5(\"a b\", content='t', tokenize='unicode61')",
        )?;
        fts_t_exec(db, "DROP TABLE \"o'ft\"")?;
        // DROP TABLE removes virtual table + all 4 shadow tables.
        fts_t_exec(db, "DROP TABLE ft")?;
        fts_t_exec(db, "DROP TABLE IF EXISTS ft")?;
        assert_eq!(
            b10e_read_i64(
                db,
                "SELECT count(*) FROM sqlite_schema WHERE name LIKE 'ft%'"
            )?,
            0
        );
        Ok(())
    }
}

#[test]
fn fts5_notes_schema_alter_add_column_with_triggers_and_trigger_sync() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/notes.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_init_notes(db)?;
        // Idempotent re-init on existing v2 schema.
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE IF NOT EXISTS notes_fts USING fts5(body_text, source_tag, content='notes', content_rowid='id')",
        )?;
        assert_eq!(b10e_read_i64(db, "PRAGMA user_version")?, 2);
        // Non-ADD ALTER TABLE still refused when triggers exist.
        assert!(matches!(
            db.exec("ALTER TABLE notes RENAME TO notes2"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("ALTER TABLE notes DROP COLUMN format_ms"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("ALTER TABLE notes RENAME COLUMN format_ms TO fm"),
            Err(Error::Unsupported)
        ));
        // Insert rows and verify changes() / last_insert_rowid() are not polluted.
        fts_t_exec(
            db,
            "INSERT INTO notes (created_ms, draft_text, body_text, source_tag, author_name, read_ms, index_ms, word_count) VALUES (100, 'draft1', 'Hello world from Notes', 'org.example.notes', 'm1', 1000, 50, 4)",
        )?;
        assert_eq!(db.changes(), 1);
        assert_eq!(db.last_insert_rowid(), 1);
        fts_t_exec(
            db,
            "INSERT INTO notes (created_ms, draft_text, body_text, source_tag, author_name, read_ms, index_ms, word_count) VALUES (200, 'draft2', 'Hello there wonderful', 'org.example.reader', 'm1', 1200, 60, 3)",
        )?;
        assert_eq!(db.last_insert_rowid(), 2);
        fts_t_exec(
            db,
            "INSERT INTO notes (created_ms, draft_text, body_text, source_tag, author_name, read_ms, index_ms, word_count) VALUES (200, 'draft3', 'Another world update', 'org.example.notes', 'm1', 800, 40, 3)",
        )?;
        assert_eq!(db.last_insert_rowid(), 3);
        let q_rows = "SELECT t.id FROM notes t JOIN notes_fts f ON t.id = f.rowid WHERE notes_fts MATCH ?1 ORDER BY t.created_ms DESC, t.id DESC LIMIT ?2";
        let q_cnt = "SELECT COUNT(*) FROM notes t JOIN notes_fts f ON t.id = f.rowid WHERE notes_fts MATCH ?1";
        // Reuse one prepared statement across bind/step/reset cycles.
        let mut st = db.prepare(q_rows)?;
        let r_res = 'try_4: {
            match st.bind(1, &OwnedVal::text("\"hel\"*")) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(10)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == StepResult::Row
            );
            assert!(
                (match fts_t_is_int(&mut st, 0, 2) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                })
            );
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == StepResult::Row
            );
            assert!(
                (match fts_t_is_int(&mut st, 0, 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                })
            );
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
            match st.bind(1, &OwnedVal::text("\"hel\"* \"wor\"*")) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(10)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == StepResult::Row
            );
            assert!(
                (match fts_t_is_int(&mut st, 0, 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                })
            );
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
            match st.bind(1, &OwnedVal::text("\"example\"*")) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == StepResult::Row
            );
            assert!(
                (match fts_t_is_int(&mut st, 0, 3) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                })
            );
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == StepResult::Row
            );
            assert!(
                (match fts_t_is_int(&mut st, 0, 2) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                })
            );
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = r_res {
            return Err(e.into());
        }
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, q_cnt, &[OwnedVal::text("\"wor\"*")])?,
            &[2]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                q_rows,
                &[OwnedVal::text("\"notes\"*"), OwnedVal::Int(10)]
            )?,
            &[3, 1]
        ));
        // Metadata-only UPDATE fires au trigger (delete + reinsert same terms).
        fts_t_exec(
            db,
            "UPDATE notes SET attachment_path = 'doc-1.txt', attachment_bytes = 4096 WHERE id = 1",
        )?;
        assert_eq!(db.changes(), 1);
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                q_rows,
                &[OwnedVal::text("\"hel\"* \"wor\"*"), OwnedVal::Int(10)]
            )?,
            &[1]
        ));
        // Text-changing UPDATE replaces old terms with new terms.
        fts_t_exec(
            db,
            "UPDATE notes SET prev_body_text = body_text, body_text = 'Goodbye moon from Notes' WHERE id = 1",
        )?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                q_rows,
                &[OwnedVal::text("\"hel\"* \"wor\"*"), OwnedVal::Int(10)]
            )?,
            &[]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                q_rows,
                &[OwnedVal::text("\"good\"* \"moon\"*"), OwnedVal::Int(10)]
            )?,
            &[1]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, q_rows, &[OwnedVal::text("\"hel\"*"), OwnedVal::Int(10)])?,
            &[2]
        ));
        // DELETE removes row from index without polluting changes().
        fts_t_exec(db, "DELETE FROM notes WHERE id = 2")?;
        assert_eq!(db.changes(), 1);
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, q_rows, &[OwnedVal::text("\"hel\"*"), OwnedVal::Int(10)])?,
            &[]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, q_cnt, &[OwnedVal::text("\"example\"*")])?,
            &[2]
        ));
        // DELETE ALL clears index and resets averages cleanly.
        fts_t_exec(db, "DELETE FROM notes")?;
        assert_eq!(db.changes(), 2);
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, q_cnt, &[OwnedVal::text("\"example\"*")])?,
            &[0]
        ));
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM notes_fts_docsize")?,
            0
        );
        Ok(())
    }
}

#[test]
fn fts5_match_syntax_phrase_prefix_unicode61_and_error_parity() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fts_match.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(
            db,
            "CREATE TABLE docs(id INTEGER PRIMARY KEY, a TEXT, b TEXT)",
        )?;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE f USING fts5(a, b, content='docs', content_rowid='id')",
        )?;
        fts_t_exec(
            db,
            "INSERT INTO docs VALUES(1, 'foo_bar baz', 'app1'), (2, 'foo_bartender', 'app2'), (3, 'foo qux bar', 'app3'), (4, 'café NAÏVE Straße', '日本'), (5, 'cafe\u{0301} naive', '東京タワー'), (6, 'Привет мир 한국어', 'foobar'), (7, 'apple apricot', 'fruit')",
        )?;
        fts_t_exec(db, "INSERT INTO f(rowid, a, b) SELECT id, a, b FROM docs")?;
        let q = "SELECT rowid FROM f WHERE f MATCH ?1 ORDER BY rowid";
        // Phrase prefix across separator `_` (must be adjacent in same column).
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, q, &[OwnedVal::text("\"foo_bar\"*")])?,
            &[1, 2]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, q, &[OwnedVal::text("\"foo_bar\"")])?,
            &[1]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, q, &[OwnedVal::text("\"foo_\"*")])?,
            &[1, 2, 3, 6]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, q, &[OwnedVal::text("\"foo_\"")])?,
            &[1, 2, 3]
        ));
        // Empty-token quoted expressions return [] alone, and are ignored with another term.
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, q, &[OwnedVal::text("\"_\"*")])?,
            &[]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, q, &[OwnedVal::text("\"\"")])?,
            &[]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, q, &[OwnedVal::text("\"   \"*")])?,
            &[]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, q, &[OwnedVal::text("\"baz\" \"_\"")])?,
            &[1]
        ));
        // Explicit AND and constant expression RHS.
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, q, &[OwnedVal::text("\"foo\" AND \"qux\"")])?,
            &[3]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM f WHERE f MATCH '\"ba' || 'z\"'", &[])?,
            &[1]
        ));
        // UTF-8 unicode61: precomposed, combining diacritic, ß != ss, Cyrillic, CJK, Korean.
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, q, &[OwnedVal::text("\"cafe\"*")])?,
            &[4, 5]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, q, &[OwnedVal::text("\"CAFÉ\"*")])?,
            &[4, 5]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, q, &[OwnedVal::text("\"naive\"")])?,
            &[4, 5]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, q, &[OwnedVal::text("\"straße\"")])?,
            &[4]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, q, &[OwnedVal::text("\"strasse\"")])?,
            &[]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, q, &[OwnedVal::text("\"привет\"")])?,
            &[6]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, q, &[OwnedVal::text("\"東\"*")])?,
            &[5]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, q, &[OwnedVal::text("\"한국\"*")])?,
            &[6]
        ));
        // Deleting one prefix sibling leaves the other intact.
        fts_t_exec(
            db,
            "INSERT INTO f(f, rowid, a, b) VALUES('DELETE', 7, 'apple', '')",
        )?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, q, &[OwnedVal::text("\"apple\"")])?,
            &[]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, q, &[OwnedVal::text("\"ap\"*")])?,
            &[1, 2, 3, 7]
        ));
        // Column-scoped MATCH & alias qualification.
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM f WHERE a MATCH '\"ap\"*'", &[])?,
            &[7]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT x.rowid FROM f x WHERE x.f MATCH '\"qux\"'", &[])?,
            &[3]
        ));
        assert!(matches!(
            db.exec("SELECT x.rowid FROM f x WHERE x MATCH '\"qux\"'"),
            Err(Error::NotFound)
        ));
        // Reading declared columns from external content table (with & without MATCH).
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid, a FROM f WHERE f MATCH '\"qux\"'")?,
            1
        );
        assert_eq!(
            &*fts_t_str_at(db, "SELECT rowid, a FROM f WHERE f MATCH '\"qux\"'", 0, 0)?,
            "3"
        );
        assert_eq!(
            &*fts_t_str_at(db, "SELECT rowid, a FROM f WHERE f MATCH '\"qux\"'", 0, 1)?,
            "foo qux bar"
        );
        assert_eq!(b10e_read_i64(db, "SELECT count(*) FROM f")?, 7);
        // Subquery and LEFT JOIN with MATCH in ON.
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                "SELECT id FROM docs WHERE id IN (SELECT rowid FROM f WHERE f MATCH '\"qux\"')",
                &[]
            )?,
            &[3]
        ));
        assert_eq!(
            b10e_read_i64(
                db,
                "SELECT count(*) FROM docs d LEFT JOIN f x ON d.id = x.rowid AND x.f MATCH '\"qux\"'"
            )?,
            7
        );
        assert_eq!(
            b10e_read_i64(
                db,
                "SELECT count(*) FROM docs d LEFT JOIN f x ON d.id = x.rowid WHERE x.f MATCH '\"qux\"'"
            )?,
            1
        );
        // Unqualified ambiguous column across joined table and FTS5 table.
        assert!(matches!(
            db.exec("SELECT d.id FROM docs d JOIN f x ON d.id = x.rowid WHERE a MATCH '\"qux\"'"),
            Err(Error::Ambiguous)
        ));
        // Multiple MATCH conjuncts on the same FTS5 source intersect.
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                "SELECT rowid FROM f WHERE f MATCH '\"foo\"*' AND f MATCH '\"bar\"' ORDER BY rowid",
                &[]
            )?,
            &[1, 3]
        ));
        // Self-join with unqualified MATCH is ambiguous; qualified works.
        assert!(matches!(
            db.exec(
                "SELECT f1.rowid FROM f f1 JOIN f f2 ON f1.rowid = f2.rowid WHERE f MATCH '\"qux\"'"
            ),
            Err(Error::Ambiguous)
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                "SELECT f1.rowid FROM f f1 JOIN f f2 ON f1.rowid = f2.rowid WHERE f1.f MATCH '\"foo\"' AND f2.f MATCH '\"qux\"'",
                &[]
            )?,
            &[3]
        ));
        // Error parity: NULL/empty/bad syntax -> Sql; OR/NOT/NEAR/non-FTS -> Unsupported.
        assert!(matches!(
            db.exec("SELECT rowid FROM f WHERE f MATCH ''"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            db.exec("SELECT rowid FROM f WHERE f MATCH '   '"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            db.exec("SELECT rowid FROM f WHERE f MATCH NULL"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            db.exec("SELECT rowid FROM f WHERE f MATCH '\"unterminated'"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            db.exec("SELECT rowid FROM f WHERE f MATCH '*'"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            db.exec("SELECT rowid FROM f WHERE f MATCH 'a OR b'"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("SELECT rowid FROM f WHERE f MATCH 'a NOT b'"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("SELECT rowid FROM f WHERE f MATCH 'NEAR(a b)'"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("SELECT rowid FROM f WHERE NOT (f MATCH 'a')"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("SELECT rowid FROM f WHERE f MATCH 'a' OR f MATCH 'b'"),
            Err(Error::Unsupported)
        ));
        let bad_prep = match db.prepare("SELECT 1 MATCH 2") {
            Ok(s) => {
                checked_finish(s, db)?;
                false
            }
            Err(e) => matches!(e, Error::Unsupported),
        };
        assert!(bad_prep);
        assert!(matches!(
            db.exec("SELECT id FROM docs WHERE a MATCH 'foo'"),
            Err(Error::Unsupported)
        ));
        // Non-rowid-alias content_rowid.
        fts_t_exec(
            db,
            "CREATE TABLE ext(k INT, body TEXT); INSERT INTO ext VALUES(100, 'zebra'), (200, 'yak');",
        )?;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE fext USING fts5(body, content='ext', content_rowid='k')",
        )?;
        fts_t_exec(db, "INSERT INTO fext(rowid, body) SELECT k, body FROM ext")?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM fext WHERE fext MATCH 'zebra'", &[])?,
            &[100]
        ));
        assert_eq!(
            &*fts_t_str_at(db, "SELECT body FROM fext WHERE fext MATCH 'yak'", 0, 0)?,
            "yak"
        );
        assert_eq!(b10e_read_i64(db, "SELECT count(*) FROM fext")?, 2);
        Ok(())
    }
}

#[test]
fn fts5_rollback_savepoints_empty_docs_extreme_rowids_memory_and_compaction() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fts_tx.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(db, "CREATE TABLE t(id INTEGER PRIMARY KEY, a TEXT, b TEXT)")?;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE ft USING fts5(a, b, content='t', content_rowid='id')",
        )?;
        // Delete on empty index fails Corrupt (matching SQLite).
        assert!(matches!(
            db.exec("INSERT INTO ft(ft, rowid, a, b) VALUES('delete', 1, 'x', '')"),
            Err(Error::Corrupt)
        ));
        // Delete with NULL/omitted rowid is a no-op.
        fts_t_exec(db, "INSERT INTO ft(ft, a, b) VALUES('delete', 'x', '')")?;
        // Unknown command fails Unsupported.
        assert!(matches!(
            db.exec("INSERT INTO ft(ft) VALUES('rebuild')"),
            Err(Error::Unsupported)
        ));
        // Empty-token document does not create a segment.
        fts_t_exec(db, "INSERT INTO ft(rowid, a, b) VALUES(1, '   ', NULL)")?;
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM ft_data WHERE id > 10")?,
            0
        );
        fts_t_exec(
            db,
            "INSERT INTO ft(ft, rowid, a, b) VALUES('delete', 1, '   ', NULL)",
        )?;
        // Savepoint rollback and transaction rollback.
        fts_t_exec(db, "BEGIN")?;
        fts_t_exec(db, "INSERT INTO ft(rowid, a, b) VALUES(10, 'alpha', 'one')")?;
        fts_t_exec(db, "SAVEPOINT sp1")?;
        fts_t_exec(db, "INSERT INTO ft(rowid, a, b) VALUES(11, 'beta', 'two')")?;
        fts_t_exec(
            db,
            "INSERT INTO ft(ft, rowid, a, b) VALUES('delete', 10, 'alpha', 'one')",
        )?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM ft WHERE ft MATCH 'alpha'", &[])?,
            &[]
        ));
        fts_t_exec(db, "ROLLBACK TO sp1")?;
        fts_t_exec(db, "RELEASE sp1")?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM ft WHERE ft MATCH 'alpha'", &[])?,
            &[10]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM ft WHERE ft MATCH 'beta'", &[])?,
            &[]
        ));
        fts_t_exec(db, "ROLLBACK")?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM ft WHERE ft MATCH 'alpha'", &[])?,
            &[]
        ));
        // Automatic rowid & no column list & extreme i64 rowids.
        fts_t_exec(db, "INSERT INTO ft VALUES('auto', 'row')")?;
        assert_eq!(db.last_insert_rowid(), 1);
        fts_t_exec(
            db,
            "INSERT INTO ft(rowid, a, b) VALUES(-9223372036854775808, 'ext', ''), (-1, 'ext', ''), (0, 'ext', ''), (9223372036854775807, 'ext', '')",
        )?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                "SELECT rowid FROM ft WHERE ft MATCH 'ext' ORDER BY rowid",
                &[]
            )?,
            &[-9223372036854775808, -1, 0, 9223372036854775807]
        ));
        // Compaction across > 40 single-row commits with small pgsz = 64.
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE f2 USING fts5(a, content='t', content_rowid='id')",
        )?;
        fts_t_exec(db, "INSERT INTO f2(f2, rank) VALUES('pgsz', 64)")?;
        let mut r: i64 = 1;
        while r <= 40 {
            let _ = db.exec_params(
                "INSERT INTO f2(rowid, a) VALUES(?1, ?2)",
                &[
                    OwnedVal::Int(r),
                    OwnedVal::text(&format!("shared item_{r} tag{r}")),
                ],
            )?;
            if r % 2 == 0 {
                let _ = db.exec_params(
                    "INSERT INTO f2(f2, rowid, a) VALUES('delete', ?1, ?2)",
                    &[
                        OwnedVal::Int(r),
                        OwnedVal::text(&format!("shared item_{r} tag{r}")),
                    ],
                )?;
            }
            r += 1;
        }
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f2 WHERE f2 MATCH 'shared'")?,
            20
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f2 WHERE f2 MATCH '\"item\"*'")?,
            20
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f2 WHERE f2 MATCH 'tag17'")?,
            1
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f2 WHERE f2 MATCH 'tag18'")?,
            0
        );
    }
    // Also verify :memory: database.
    {
        let _fs = MemRoot::new();

        let mdb = Database::open_memory_rw()?;
        let mut mdb_scope = Scoped::new(mdb, Database::close);
        let mdb = &mut *mdb_scope;
        fts_t_init_notes(mdb)?;
        fts_t_exec(
            mdb,
            "INSERT INTO notes (created_ms, draft_text, body_text, source_tag, author_name, read_ms, index_ms, word_count) VALUES (1, 'r', 'memory test', 'org.example.notes', 'm', 1, 1, 2)",
        )?;
        assert_eq!(
            b10e_read_i64(
                mdb,
                "SELECT count(*) FROM notes t JOIN notes_fts f ON t.id = f.rowid WHERE notes_fts MATCH '\"mem\"*'"
            )?,
            1
        );
        Ok(())
    }
}

#[test]
fn fts5_bidirectional_stock_sqlite3_interop_and_integrity_check() -> TestResult {
    if !fts_t_has_stock_fts5() {
        return Ok(());
    }
    let tmp = TempDir::with_prefix("fts5-interop")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    // Direction A: bsqlite writes (with triggers, compaction, pgsz=64, multi-page poslist, Unicode, extreme rowids) -> sqlite3 integrity-check.
    let path_a = format!("{dir}/a.db");
    {
        let db = Database::open_writer(&path_a, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_init_notes(db)?;
        fts_t_exec(
            db,
            "INSERT INTO notes_fts(notes_fts, rank) VALUES('pgsz', 64)",
        )?;
        let mut i: i64 = 1;
        while i <= 25 {
            let txt = if i == 10 {
                Str::from(format!("café NAÏVE 東京 item_{i}"))
            } else if i == 15 {
                Str::lit(
                    "dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup dup enddup",
                )
            } else {
                Str::from(format!("hello world entry{i} common"))
            };
            let _ = db.exec_params("INSERT INTO notes (created_ms, draft_text, body_text, source_tag, author_name, read_ms, index_ms, word_count) VALUES (?1, '', ?2, 'org.example.notes', 'm', 1, 1, 4)", &[OwnedVal::Int(i * 10), OwnedVal::text(&txt)])?;
            if i % 5 == 0 && i != 10 && i != 15 {
                let _ = db.exec_params("DELETE FROM notes WHERE id = ?1", &[OwnedVal::Int(i)])?;
            }
            i += 1;
        }
        fts_t_exec(
            db,
            "UPDATE notes SET body_text = 'updated phrase here' WHERE id = 3",
        )?;
    }
    assert_eq!(&*b8_stock(&path_a, "PRAGMA integrity_check; INSERT INTO notes_fts(notes_fts, rank) VALUES('integrity-check', 1);")?.trim(), "ok");
    assert_eq!(&*b8_stock(&path_a, "SELECT count(*) FROM notes t JOIN notes_fts f ON t.id = f.rowid WHERE notes_fts MATCH '\"hel\"* \"wor\"*';")?.trim(), "19");
    assert_eq!(&*b8_stock(&path_a, "SELECT id FROM notes t JOIN notes_fts f ON t.id = f.rowid WHERE notes_fts MATCH '\"cafe\"* \"東\"*';")?.trim(), "10");
    assert_eq!(&*b8_stock(&path_a, "SELECT id FROM notes t JOIN notes_fts f ON t.id = f.rowid WHERE notes_fts MATCH '\"dup\" \"enddup\"';")?.trim(), "15");
    assert_eq!(&*b8_stock(&path_a, "SELECT id FROM notes t JOIN notes_fts f ON t.id = f.rowid WHERE notes_fts MATCH '\"updated\"';")?.trim(), "3");
    // Direction B: stock sqlite3 creates DB with pgsz=64, multi-page dlidx, and a mid-merge table -> bsqlite reads & mutates -> sqlite3 integrity-check.
    let path_b = format!("{dir}/b.db");
    let mut seed_b = Str::with_capacity(4096);
    seed_b.push_str("CREATE TABLE t(id INTEGER PRIMARY KEY, a TEXT, b TEXT);\n");
    seed_b.push_str("CREATE VIRTUAL TABLE ft USING fts5(a, b, content='t', content_rowid='id');\n");
    seed_b.push_str("CREATE TRIGGER t_ai AFTER INSERT ON t BEGIN INSERT INTO ft(rowid, a, b) VALUES(new.id, new.a, new.b); END;\n");
    seed_b.push_str("CREATE TRIGGER t_ad AFTER DELETE ON t BEGIN INSERT INTO ft(ft, rowid, a, b) VALUES('delete', old.id, old.a, old.b); END;\n");
    seed_b.push_str("CREATE TRIGGER t_au AFTER UPDATE ON t BEGIN INSERT INTO ft(ft, rowid, a, b) VALUES('delete', old.id, old.a, old.b); INSERT INTO ft(rowid, a, b) VALUES(new.id, new.a, new.b); END;\n");
    seed_b.push_str("INSERT INTO ft(ft, rank) VALUES('pgsz', 64);\n");
    seed_b.push_str("INSERT INTO ft(ft, rank) VALUES('automerge', 0);\n");
    let mut s_i: i64 = 1;
    while s_i <= 4 {
        seed_b.push_str("BEGIN;\n");
        let mut k: i64 = 1;
        while k <= 30 {
            let rid = (s_i - 1) * 30 + k;
            seed_b.push_str(&format!(
                "INSERT INTO t VALUES({rid}, 'alpha tok_{rid} common café w{k}', 'bundle');\n"
            ));
            k += 1;
        }
        seed_b.push_str("COMMIT;\n");
        s_i += 1;
    }
    seed_b.push_str("DELETE FROM t WHERE id IN (5, 35, 65, 95);\n");
    // Trigger a partial merge (nMerge > 0) in stock sqlite3.
    seed_b.push_str("INSERT INTO ft(ft, rank) VALUES('merge', -4);\n");
    seed_b.push_str("INSERT INTO ft(ft, rank) VALUES('merge', 1);\n");
    let _ = b8_stock(&path_b, &seed_b)?;
    // Read-only open in bsqlite.
    {
        let rdb = Database::open(&path_b)?;
        let mut rdb_scope = Scoped::new(rdb, Database::close);
        let rdb = &mut *rdb_scope;
        assert_eq!(
            b10e_read_i64(rdb, "SELECT count(*) FROM ft WHERE ft MATCH '\"common\"*'")?,
            116
        );
        assert_eq!(
            b10e_read_i64(rdb, "SELECT count(*) FROM ft WHERE ft MATCH '\"tok_35\"*'")?,
            0
        );
        assert_eq!(
            b10e_read_i64(
                rdb,
                "SELECT count(*) FROM ft WHERE ft MATCH '\"cafe\"* \"w12\"'"
            )?,
            4
        );
    }
    // Read-write admission & mutation in bsqlite (across compaction while nMerge > 0!).
    {
        let wdb = Database::open_writer(&path_b, dir)?;
        let mut wdb_scope = Scoped::new(wdb, Database::close);
        let wdb = &mut *wdb_scope;
        fts_t_exec(wdb, "DELETE FROM t WHERE id = 12")?;
        fts_t_exec(wdb, "UPDATE t SET a = 'brandnew gamma' WHERE id = 13")?;
        let mut j: i64 = 200;
        while j < 220 {
            let _ = wdb.exec_params(
                "INSERT INTO t VALUES(?1, ?2, 'bundle')",
                &[
                    OwnedVal::Int(j),
                    OwnedVal::text(&format!("fresh common row{j}")),
                ],
            )?;
            j += 1;
        }
        assert_eq!(
            b10e_read_i64(wdb, "SELECT count(*) FROM ft WHERE ft MATCH '\"common\"*'")?,
            134
        );
        assert_eq!(
            b10e_read_i64(wdb, "SELECT count(*) FROM ft WHERE ft MATCH '\"fresh\"*'")?,
            20
        );
        assert_eq!(
            b10e_read_i64(wdb, "SELECT rowid FROM ft WHERE ft MATCH '\"brandnew\"'")?,
            13
        );
    }
    assert_eq!(
        &*b8_stock(
            &path_b,
            "PRAGMA integrity_check; INSERT INTO ft(ft, rank) VALUES('integrity-check', 1);"
        )?
        .trim(),
        "ok"
    );
    assert_eq!(
        &*b8_stock(
            &path_b,
            "SELECT count(*) FROM ft WHERE ft MATCH '\"common\"*';"
        )?
        .trim(),
        "134"
    );
    assert_eq!(
        &*b8_stock(
            &path_b,
            "SELECT count(*) FROM ft WHERE ft MATCH '\"fresh\"*';"
        )?
        .trim(),
        "20"
    );
    // Delete-all + re-insert + extreme rowids on Direction A, plus WAL mode.
    {
        let db = Database::open_writer(&path_a, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(db, "DELETE FROM notes")?;
        fts_t_exec(
            db,
            "INSERT INTO notes (id, created_ms, draft_text, body_text, source_tag, author_name, read_ms, index_ms, word_count) VALUES (9000000000, 1, '', 'phoenix reborn', 'org.example.notes', 'm', 1, 1, 2)",
        )?;
        fts_t_exec(
            db,
            "INSERT INTO notes (id, created_ms, draft_text, body_text, source_tag, author_name, read_ms, index_ms, word_count) VALUES (-50, 2, '', 'phoenix negative', 'org.example.notes', 'm', 1, 1, 2)",
        )?;
    }
    assert_eq!(&*b8_stock(&path_a, "PRAGMA integrity_check; INSERT INTO notes_fts(notes_fts, rank) VALUES('integrity-check', 1);")?.trim(), "ok");
    assert_eq!(
        &*b8_stock(
            &path_a,
            "SELECT count(*) FROM notes_fts WHERE notes_fts MATCH 'phoenix';"
        )?
        .trim(),
        "2"
    );
    // Direction C: unsupported FTS5 option (prefix) still rejected on write path, readable on read path.
    let path_c = format!("{dir}/c.db");
    let _ = b8_stock(
        &path_c,
        "CREATE TABLE plain(x INT); INSERT INTO plain VALUES(42); CREATE VIRTUAL TABLE vt USING fts5(x, prefix='2'); INSERT INTO vt VALUES('hi');",
    )?;
    {
        let ro = Database::open(&path_c)?;
        let mut ro_scope = Scoped::new(ro, Database::close);
        let ro = &mut *ro_scope;
        assert_eq!(b10e_read_i64(ro, "SELECT x FROM plain")?, 42);
    }
    let bad_open = match Database::open_writer(&path_c, dir) {
        Ok(w) => {
            Database::close(w);
            false
        }
        Err(e) => matches!(e, Error::Unsupported),
    };
    assert!(bad_open);
    Ok(())
}

#[test]
fn fts5_review_regressions_shadow_lock_ddl_match_grammar_cte_subquery_counters_tokens() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fts_rev.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(db, "CREATE TABLE t(id INTEGER PRIMARY KEY, a TEXT, b TEXT)")?;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE f USING fts5(a, b, content='t', content_rowid='id')",
        )?;
        // Reserved table name `rank` and strict tokenize directive quoting.
        assert!(matches!(
            db.exec("CREATE VIRTUAL TABLE rank USING fts5(x, content='t')"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            db.exec("CREATE VIRTUAL TABLE RANK USING fts5(x, content='t')"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(db.exec("CREATE VIRTUAL TABLE bt1 USING fts5(x, content='t', tokenize='unicode61 \"remove_diacritics\" 1')"), Err(Error::Unsupported)));
        assert!(matches!(db.exec("CREATE VIRTUAL TABLE bt2 USING fts5(x, content='t', tokenize='unicode61 remove_diacritics \"1\"')"), Err(Error::Unsupported)));
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE gt1 USING fts5(x, content='t', tokenize=\"unicode61 'remove_diacritics' '1'\")",
        )?;
        fts_t_exec(db, "DROP TABLE gt1")?;
        // Shadow tables locked against indexes, triggers, FKs, and direct DML; pgsz command validated.
        assert!(matches!(
            db.exec("CREATE INDEX ix_sh ON f_docsize(sz)"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("CREATE TRIGGER tr_sh AFTER INSERT ON f_docsize BEGIN SELECT 1; END"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("CREATE TABLE bad_fk(id INTEGER REFERENCES f_data(id))"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("DELETE FROM f_data WHERE id = 10"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("UPDATE f_config SET v = 5 WHERE k = 'version'"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("INSERT INTO f_docsize VALUES(99, X'0000')"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("INSERT INTO f(f, rank) VALUES('pgsz', 16)"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            db.exec("INSERT INTO f(f, rank) VALUES('pgsz', 70000)"),
            Err(Error::Sql(..))
        ));
        fts_t_exec(db, "INSERT INTO f(f, rank) VALUES('pgsz', 32)")?;
        fts_t_exec(db, "INSERT INTO f(f, rank) VALUES('pgsz', 4050)")?;
        // MATCH rejected in generated columns, partial indexes, ordinary prepared joins, and DML expressions.
        assert!(matches!(
            db.exec("CREATE TABLE g(x TEXT, y GENERATED ALWAYS AS (x MATCH 'foo'))"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("CREATE INDEX ix_m ON t(a) WHERE a MATCH 'foo'"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("UPDATE t SET b = 'x' WHERE a MATCH 'foo'"),
            Err(Error::Unsupported)
        ));
        fts_t_exec(db, "CREATE TABLE u(x TEXT); CREATE TABLE v(y TEXT);")?;
        let bad_join =
            match db.prepare("SELECT u.x FROM u JOIN v ON u.x = v.y WHERE u.x MATCH 'foo'") {
                Ok(s) => {
                    checked_finish(s, db)?;
                    false
                }
                Err(e) => matches!(e, Error::Unsupported),
            };
        assert!(bad_join);
        // Explicit empty conjunction vs implicit whitespace, and AND*/OR*/NOT*.
        fts_t_exec(
            db,
            "INSERT INTO t VALUES(1, 'foo bar', 'x'), (2, 'baz qux', 'y')",
        )?;
        fts_t_exec(db, "INSERT INTO f(rowid, a, b) SELECT id, a, b FROM t")?;
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f WHERE f MATCH 'foo \"\"'")?,
            1
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f WHERE f MATCH 'foo \"_\"*'")?,
            1
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f WHERE f MATCH 'foo AND \"\"'")?,
            0
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f WHERE f MATCH '\"\" AND foo'")?,
            0
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f WHERE f MATCH 'foo AND \"_\"*'")?,
            0
        );
        assert!(matches!(
            db.exec("SELECT rowid FROM f WHERE f MATCH 'AND*'"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            db.exec("SELECT rowid FROM f WHERE f MATCH 'OR*'"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            db.exec("SELECT rowid FROM f WHERE f MATCH 'NOT*'"),
            Err(Error::Sql(..))
        ));
        // Ambiguity against CTEs and earlier ON-clause sources.
        assert!(matches!(db.exec("WITH d(a) AS (VALUES('foo')) SELECT x.rowid FROM f x JOIN d ON 1 WHERE a MATCH 'foo'"), Err(Error::Ambiguous)));
        assert!(matches!(
            db.exec("SELECT x.rowid FROM f x JOIN f y ON x.rowid = y.rowid AND f MATCH 'foo'"),
            Err(Error::Ambiguous)
        ));
        // Subquery RHS placeholder rejected (not silently treated as NULL).
        assert!(matches!(
            db.exec("SELECT rowid FROM f WHERE f MATCH (SELECT 'foo')"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(db.exec("SELECT rowid FROM f WHERE f MATCH coalesce((SELECT a FROM t WHERE t.id = f.rowid LIMIT 1), 'foo')"), Err(Error::Unsupported)));
        // Correlated DML subquery with outer MATCH RHS resolves per row.
        fts_t_exec(
            db,
            "CREATE TABLE qs(id INTEGER PRIMARY KEY, term TEXT, n INT)",
        )?;
        fts_t_exec(
            db,
            "INSERT INTO qs VALUES(1, 'foo', -1), (2, 'none', -1), (3, 'baz', -1)",
        )?;
        fts_t_exec(
            db,
            "UPDATE qs SET n = (SELECT count(*) FROM f WHERE f MATCH qs.term)",
        )?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT n FROM qs ORDER BY id", &[])?,
            &[1, 0, 1]
        ));
        // Column referenced only inside a subquery is still loaded from external content.
        fts_t_exec(
            db,
            "CREATE TABLE tags(v TEXT); INSERT INTO tags VALUES('foo bar');",
        )?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                "SELECT rowid FROM f WHERE f MATCH 'foo' AND EXISTS(SELECT 1 FROM tags WHERE tags.v = f.a)",
                &[]
            )?,
            &[1]
        ));
        // Declared non-PK `rowid` column and numeric TEXT `content_rowid`.
        fts_t_exec(
            db,
            "CREATE TABLE dr(rowid INTEGER, x TEXT); INSERT INTO dr VALUES(12, 'hello');",
        )?;
        fts_t_exec(db, "CREATE VIRTUAL TABLE fdr USING fts5(x, content='dr')")?;
        fts_t_exec(db, "INSERT INTO fdr(rowid, x) VALUES(12, 'hello')")?;
        assert_eq!(&*fts_t_str_at(db, "SELECT rowid, x FROM fdr", 0, 0)?, "12");
        assert_eq!(
            &*fts_t_str_at(db, "SELECT rowid, x FROM fdr WHERE fdr MATCH 'hello'", 0, 1)?,
            "hello"
        );
        fts_t_exec(
            db,
            "CREATE TABLE tk(k TEXT, x TEXT); INSERT INTO tk VALUES('27', 'world');",
        )?;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE ftk USING fts5(x, content='tk', content_rowid='k')",
        )?;
        fts_t_exec(db, "INSERT INTO ftk(rowid, x) VALUES(27, 'world')")?;
        assert_eq!(
            &*fts_t_str_at(db, "SELECT rowid, x FROM ftk WHERE ftk MATCH 'world'", 0, 1)?,
            "world"
        );
        // Trigger-internal changes()/last_insert_rowid() and top-level delete last_insert_rowid() == 0.
        fts_t_exec(db, "CREATE TABLE src(id INTEGER PRIMARY KEY, x TEXT)")?;
        fts_t_exec(db, "CREATE TABLE log(c INT, r INT)")?;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE fsrc USING fts5(x, content='src', content_rowid='id')",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER src_ai AFTER INSERT ON src BEGIN INSERT INTO fsrc(rowid, x) VALUES(new.id + 10, new.x); INSERT INTO log VALUES(changes(), last_insert_rowid()); END",
        )?;
        fts_t_exec(db, "INSERT INTO src VALUES(5, 'please')")?;
        assert_eq!(db.changes(), 1);
        assert_eq!(db.last_insert_rowid(), 5);
        assert_eq!(&*fts_t_str_at(db, "SELECT c, r FROM log", 0, 0)?, "1");
        assert_eq!(&*fts_t_str_at(db, "SELECT c, r FROM log", 0, 1)?, "15");
        fts_t_exec(
            db,
            "INSERT INTO fsrc(fsrc, rowid, x) VALUES('delete', 15, 'please')",
        )?;
        assert_eq!(db.changes(), 1);
        assert_eq!(db.last_insert_rowid(), 0);
        // Token truncation at 32,768 bytes (matches SQLite, does not fail ResourceLimit).
        let mut big = Str::with_capacity(32_780);
        let mut bi: u64 = 0;
        while bi < 32_768 {
            big.push_str("a");
            bi += 1;
        }
        let big_b = format!("{big}b");
        let big_c = format!("{big}c");
        let _ = db.exec_params(
            "INSERT INTO f(rowid, a, b) VALUES(99, ?1, '')",
            &[OwnedVal::text(&big_b)],
        )?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                "SELECT rowid FROM f WHERE f MATCH ?1",
                &[OwnedVal::text(&big_c)]
            )?,
            &[99]
        ));
        Ok(())
    }
}

#[test]
fn fts5_stock_update_merged_delete_poslist_varint_safe_split_invalid_utf_8_and_corrupt_leaf()
-> TestResult {
    if !fts_t_has_stock_fts5() {
        return Ok(());
    }
    let tmp = TempDir::with_prefix("fts5-rev-interop")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    // 1. Stock SQLite AFTER UPDATE trigger produces combined sz_del (delete bit + live poslist).
    let p_upd = format!("{dir}/upd.db");
    let _ = b8_stock(
        &p_upd,
        "CREATE TABLE t(id INTEGER PRIMARY KEY, a TEXT, b TEXT); CREATE VIRTUAL TABLE f USING fts5(a, b, content='t', content_rowid='id'); CREATE TRIGGER ai AFTER INSERT ON t BEGIN INSERT INTO f(rowid,a,b) VALUES(new.id,new.a,new.b); END; CREATE TRIGGER ad AFTER DELETE ON t BEGIN INSERT INTO f(f,rowid,a,b) VALUES('delete',old.id,old.a,old.b); END; CREATE TRIGGER au AFTER UPDATE ON t BEGIN INSERT INTO f(f,rowid,a,b) VALUES('delete',old.id,old.a,old.b); INSERT INTO f(rowid,a,b) VALUES(new.id,new.a,new.b); END; INSERT INTO t VALUES(1, 'foo bar keep', 'meta1'), (2, 'alpha beta', 'meta2'); UPDATE t SET a = 'foo baz keep' WHERE id = 1; UPDATE t SET b = 'meta2b' WHERE id = 2;",
    )?;
    {
        let wdb = Database::open_writer(&p_upd, dir)?;
        let mut wdb_scope = Scoped::new(wdb, Database::close);
        let wdb = &mut *wdb_scope;
        // Must still see retained terms 'foo', 'keep', 'alpha', 'beta', and NOT 'bar'.
        assert!(fts_t_rows_eq(
            &fts_t_ids(wdb, "SELECT rowid FROM f WHERE f MATCH 'foo'", &[])?,
            &[1]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(wdb, "SELECT rowid FROM f WHERE f MATCH 'keep'", &[])?,
            &[1]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(wdb, "SELECT rowid FROM f WHERE f MATCH 'baz'", &[])?,
            &[1]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(wdb, "SELECT rowid FROM f WHERE f MATCH 'bar'", &[])?,
            &[]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(wdb, "SELECT rowid FROM f WHERE f MATCH 'alpha'", &[])?,
            &[2]
        ));
        // Trigger compaction across > 40 segments (multi-level) so combined delete+poslist is merged across levels.
        let mut k: i64 = 10;
        while k < 55 {
            let _ = wdb.exec_params(
                "INSERT INTO t VALUES(?1, ?2, 'm')",
                &[
                    OwnedVal::Int(k),
                    OwnedVal::text(&format!("filler_{k} keep")),
                ],
            )?;
            k += 1;
        }
        // Also update an existing row on the bsqlite side so del+ins spans levels.
        fts_t_exec(wdb, "UPDATE t SET a = 'keep foo baz' WHERE id = 1")?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(wdb, "SELECT rowid FROM f WHERE f MATCH '\"keep foo\"'", &[])?,
            &[1]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(wdb, "SELECT rowid FROM f WHERE f MATCH 'alpha'", &[])?,
            &[2]
        ));
    }
    assert_eq!(
        &*b8_stock(
            &p_upd,
            "PRAGMA integrity_check; INSERT INTO f(f, rank) VALUES('integrity-check', 1);"
        )?
        .trim(),
        "ok"
    );
    assert_eq!(
        &*b8_stock(&p_upd, "SELECT rowid FROM f WHERE f MATCH 'alpha';")?.trim(),
        "2"
    );
    assert_eq!(
        &*b8_stock(&p_upd, "SELECT rowid FROM f WHERE f MATCH '\"keep foo\"';")?.trim(),
        "1"
    );
    // 2. Multi-page poslist with 2-byte varint gaps (pos delta = 150) & pgsz = 32; stock column-filter must read cleanly.
    let p_var = format!("{dir}/var.db");
    {
        let db = Database::open_writer(&p_var, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(db, "CREATE TABLE t(id INTEGER PRIMARY KEY, a TEXT, b TEXT)")?;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE f USING fts5(a, b, content='t', content_rowid='id')",
        )?;
        fts_t_exec(db, "INSERT INTO f(f, rank) VALUES('pgsz', 32)")?;
        let mut txt = Str::with_capacity(8192);
        let mut wi: u64 = 0;
        while wi < 2000 {
            if wi > 0 {
                txt.push_str(" ");
            }
            if wi % 150 == 0 {
                txt.push_str("hit");
            } else {
                txt.push_str(&format!("w{wi}"));
            }
            wi += 1;
        }
        let _ = db.exec_params(
            "INSERT INTO t VALUES(1, ?1, 'hit tail')",
            &[OwnedVal::text(&txt)],
        )?;
        let _ = db.exec_params("INSERT INTO f(rowid, a, b) SELECT id, a, b FROM t", &[])?;
    }
    assert_eq!(
        &*b8_stock(
            &p_var,
            "PRAGMA integrity_check; INSERT INTO f(f, rank) VALUES('integrity-check', 1);"
        )?
        .trim(),
        "ok"
    );
    assert_eq!(
        &*b8_stock(&p_var, "SELECT rowid FROM f WHERE f MATCH 'b : hit';")?.trim(),
        "1"
    );
    assert_eq!(
        &*b8_stock(&p_var, "SELECT rowid FROM f WHERE f MATCH 'a : hit';")?.trim(),
        "1"
    );
    // 3. Invalid UTF-8 (0xB5 -> U+03BC) matches stock sqlite3 tokenization on insert & delete.
    let p_u8 = format!("{dir}/u8.db");
    {
        let db = Database::open_writer(&p_u8, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(db, "CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT)")?;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE f USING fts5(x, content='t', content_rowid='id')",
        )?;
        fts_t_exec(db, "INSERT INTO t VALUES(1, CAST(X'B5' AS TEXT))")?;
        fts_t_exec(db, "INSERT INTO f(rowid, x) SELECT id, x FROM t")?;
    }
    assert_eq!(&*b8_stock(&p_u8, "INSERT INTO f(f, rank) VALUES('integrity-check', 1); SELECT rowid FROM f WHERE f MATCH 'μ';")?.trim(), "1");
    // 4. Writer rejects existing secondary index, trigger, and FK on shadow tables, and crafted PK order.
    let p_ix = format!("{dir}/ix.db");
    let _ = fts_t_stock_raw(
        &p_ix,
        "CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT); CREATE VIRTUAL TABLE f USING fts5(x, content='t'); CREATE INDEX extra ON f_docsize(sz);",
    )?;
    let r_ix = match Database::open_writer(&p_ix, dir) {
        Ok(w) => {
            Database::close(w);
            false
        }
        Err(e) => matches!(e, Error::Unsupported),
    };
    assert!(r_ix);
    let p_tr = format!("{dir}/tr.db");
    let _ = fts_t_stock_raw(
        &p_tr,
        "CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT); CREATE VIRTUAL TABLE f USING fts5(x, content='t'); CREATE TRIGGER extra AFTER INSERT ON f_docsize BEGIN SELECT 1; END;",
    )?;
    let r_tr = match Database::open_writer(&p_tr, dir) {
        Ok(w) => {
            Database::close(w);
            false
        }
        Err(e) => matches!(e, Error::Unsupported),
    };
    assert!(r_tr);
    let p_fk = format!("{dir}/fk.db");
    let _ = fts_t_stock_raw(
        &p_fk,
        "CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT); CREATE VIRTUAL TABLE f USING fts5(x, content='t'); CREATE TABLE child(id INTEGER REFERENCES f_data(id));",
    )?;
    let r_fk = match Database::open_writer(&p_fk, dir) {
        Ok(w) => {
            Database::close(w);
            false
        }
        Err(e) => matches!(e, Error::Unsupported),
    };
    assert!(r_fk);
    let p_pk = format!("{dir}/pk.db");
    let _ = fts_t_stock_raw(
        &p_pk,
        "CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT); CREATE VIRTUAL TABLE f USING fts5(x, content='t'); PRAGMA writable_schema=ON; UPDATE sqlite_schema SET sql='CREATE TABLE f_idx(segid, term, pgno, PRIMARY KEY(term, segid)) WITHOUT ROWID' WHERE name='f_idx'; PRAGMA writable_schema=OFF;",
    )?;
    let r_pk = match Database::open_writer(&p_pk, dir) {
        Ok(w) => {
            Database::close(w);
            false
        }
        Err(e) => matches!(e, Error::Corrupt),
    };
    assert!(r_pk);
    // 5. Crafted leaf page where term varint crosses szLeaf fails Corrupt (never traps).
    let p_bad = format!("{dir}/bad.db");
    let _ = fts_t_stock_raw(
        &p_bad,
        "CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT); CREATE VIRTUAL TABLE f USING fts5(x, content='t'); INSERT INTO f(rowid, x) VALUES(1, 'hello'); UPDATE f_data SET block = X'0000000a00000000008109' WHERE id = (1<<37)|1;",
    )?;
    {
        let ro = Database::open(&p_bad)?;
        let mut ro_scope = Scoped::new(ro, Database::close);
        let ro = &mut *ro_scope;
        assert!(matches!(
            ro.exec("SELECT rowid FROM f WHERE f MATCH 'hello'"),
            Err(Error::Corrupt)
        ));
        Ok(())
    }
}

#[test]
fn fts5_drift_corrupt_laziness_content_rowid_affinity_and_rhs_rowid_shadowing() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fts_w146.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        // 1. Missing external-content row fails Corrupt only when a declared column of the
        // drifted row is actually read (matching SQLite FTS5 xColumn).
        fts_t_exec(
            db,
            "CREATE TABLE d(id INTEGER PRIMARY KEY, body TEXT); INSERT INTO d VALUES(1, 'alpha'), (2, 'alpha');",
        )?;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE f USING fts5(body, content='d', content_rowid='id')",
        )?;
        fts_t_exec(
            db,
            "INSERT INTO f(rowid, body) VALUES(1, 'alpha'), (2, 'alpha')",
        )?;
        fts_t_exec(db, "DELETE FROM d WHERE id = 2")?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                "SELECT rowid FROM f WHERE f MATCH 'alpha' ORDER BY rowid",
                &[]
            )?,
            &[1, 2]
        ));
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f WHERE f MATCH 'alpha'")?,
            2
        );
        assert!(matches!(
            db.exec("SELECT rowid, body FROM f WHERE f MATCH 'alpha'"),
            Err(Error::Corrupt)
        ));
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT rowid, body FROM f WHERE f MATCH 'alpha' AND rowid = 1",
                0,
                1
            )?,
            "alpha"
        );
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                "SELECT rowid, body FROM f WHERE f MATCH 'alpha' AND body = 'nope' AND rowid = 1",
                &[]
            )?,
            &[]
        ));
        assert!(matches!(
            db.exec("SELECT rowid, body FROM f WHERE f MATCH 'alpha' AND rowid = 2"),
            Err(Error::Corrupt)
        ));
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT rowid, body FROM f WHERE f MATCH 'alpha' AND rowid < 2",
                0,
                1
            )?,
            "alpha"
        );
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT rowid, body FROM f WHERE f MATCH 'alpha' AND rowid != 2",
                0,
                1
            )?,
            "alpha"
        );
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT rowid, body FROM f WHERE f MATCH 'alpha' AND rowid IN (1, 99)",
                0,
                1
            )?,
            "alpha"
        );
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                "SELECT rowid, body FROM f WHERE f MATCH 'alpha' AND rowid NOT IN (2, 3)",
                &[]
            )?,
            &[1]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                "SELECT rowid, body FROM f WHERE f MATCH 'alpha' AND 0",
                &[]
            )?,
            &[]
        ));
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT rowid, body FROM f WHERE f MATCH 'alpha' ORDER BY rowid LIMIT 1",
                0,
                1
            )?,
            "alpha"
        );
        assert!(matches!(
            db.exec("SELECT rowid, body FROM f WHERE f MATCH 'alpha' ORDER BY rowid DESC LIMIT 1"),
            Err(Error::Corrupt)
        ));
        // Prepared LIMIT/OFFSET ? queries (q.bounds populated) and ordered OFFSET skip drifted rows
        // without projecting them, both when columns are read and when only rowid is selected.
        fts_t_exec(
            db,
            "CREATE TABLE doff(id INTEGER PRIMARY KEY, body TEXT); INSERT INTO doff VALUES(1, 'alpha 1'), (2, 'alpha 2'), (3, 'alpha 3');",
        )?;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE foff USING fts5(body, content='doff', content_rowid='id')",
        )?;
        fts_t_exec(
            db,
            "INSERT INTO foff(rowid, body) VALUES(1, 'alpha 1'), (2, 'alpha 2'), (3, 'alpha 3')",
        )?;
        fts_t_exec(db, "DELETE FROM doff WHERE id IN (1, 3)")?;
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT body FROM foff WHERE foff MATCH 'alpha' ORDER BY rowid ASC LIMIT 1 OFFSET 1",
                0,
                0
            )?,
            "alpha 2"
        );
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT body FROM foff WHERE foff MATCH 'alpha' ORDER BY rowid DESC LIMIT 1 OFFSET 1",
                0,
                0
            )?,
            "alpha 2"
        );
        // Wildcard projections (all_needed) must still run rowid predicate and slice planning.
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT * FROM foff WHERE foff MATCH 'alpha' ORDER BY rowid LIMIT 1 OFFSET 1",
                0,
                0
            )?,
            "alpha 2"
        );
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT foff.* FROM foff WHERE foff MATCH 'alpha' ORDER BY rowid LIMIT 1 OFFSET 1",
                0,
                0
            )?,
            "alpha 2"
        );
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT a.* FROM foff AS a WHERE foff MATCH 'alpha' ORDER BY rowid DESC LIMIT 1 OFFSET 1",
                0,
                0
            )?,
            "alpha 2"
        );
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT * FROM foff WHERE foff MATCH 'alpha' AND rowid = 2",
                0,
                0
            )?,
            "alpha 2"
        );
        // Projection scalar subquery, rowid alias (ORDER BY rid), and ordinal (ORDER BY 1 / 2) still slice lazily.
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT *, (SELECT 1) FROM foff WHERE foff MATCH 'alpha' ORDER BY rowid LIMIT 1 OFFSET 1",
                0,
                0
            )?,
            "alpha 2"
        );
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT rowid AS rid, * FROM foff WHERE foff MATCH 'alpha' ORDER BY rid LIMIT 1 OFFSET 1",
                0,
                1
            )?,
            "alpha 2"
        );
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT rowid AS rid, * FROM foff WHERE foff MATCH 'alpha' ORDER BY rid DESC LIMIT 1 OFFSET 1",
                0,
                1
            )?,
            "alpha 2"
        );
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT rowid, * FROM foff WHERE foff MATCH 'alpha' ORDER BY 1 LIMIT 1 OFFSET 1",
                0,
                1
            )?,
            "alpha 2"
        );
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT *, rowid FROM foff WHERE foff MATCH 'alpha' ORDER BY 2 DESC LIMIT 1 OFFSET 1",
                0,
                0
            )?,
            "alpha 2"
        );
        // Folded uncorrelated EXISTS / NOT EXISTS / scalar subquery predicates keep lazy slicing (and false yields 0 rows).
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT * FROM foff WHERE foff MATCH 'alpha' AND EXISTS (SELECT 1) ORDER BY rowid LIMIT 1 OFFSET 1",
                0,
                0
            )?,
            "alpha 2"
        );
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT * FROM foff WHERE foff MATCH 'alpha' AND NOT EXISTS (SELECT 1 WHERE 0) ORDER BY rowid LIMIT 1 OFFSET 1",
                0,
                0
            )?,
            "alpha 2"
        );
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT * FROM foff WHERE foff MATCH 'alpha' AND (SELECT 1) ORDER BY rowid LIMIT 1 OFFSET 1",
                0,
                0
            )?,
            "alpha 2"
        );
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                "SELECT body FROM foff WHERE foff MATCH 'alpha' AND EXISTS (SELECT 1 WHERE 0) ORDER BY rowid LIMIT 1 OFFSET 1",
                &[]
            )?,
            &[]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                "SELECT body FROM foff WHERE foff MATCH 'alpha' AND NOT EXISTS (SELECT 1) ORDER BY rowid LIMIT 1",
                &[]
            )?,
            &[]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                "SELECT body FROM foff WHERE foff MATCH 'alpha' AND (SELECT 0) ORDER BY rowid LIMIT 1",
                &[]
            )?,
            &[]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                "SELECT body FROM foff WHERE foff MATCH 'alpha' AND NOT (SELECT NULL) ORDER BY rowid LIMIT 1",
                &[]
            )?,
            &[]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                "SELECT rowid FROM foff WHERE foff MATCH 'alpha' ORDER BY rowid ASC LIMIT -1 OFFSET 1",
                &[]
            )?,
            &[2, 3]
        ));
        assert!(matches!(db.exec("SELECT body FROM foff WHERE foff MATCH 'alpha' ORDER BY rowid ASC LIMIT -1 OFFSET 1"), Err(Error::Corrupt)));
        {
            // Prepared DESC LIMIT ?1 OFFSET ?2 with missing row 3 and row 1; also re-bind and re-run.
            let mut pst = db.prepare("SELECT rowid, body FROM foff WHERE foff MATCH 'alpha' ORDER BY rowid DESC LIMIT ?1 OFFSET ?2")?;
            let res1 = 'try_5: {
                match pst.bind(1, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                match pst.bind(2, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                assert!(matches!(
                    match pst.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    },
                    StepResult::Row
                ));
                let OwnedVal::Int(prid) = (match pst.column(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) else {
                    break 'try_5 Err(Error::Corrupt);
                };
                assert_eq!(*prid, 2);
                assert!(matches!(
                    match pst.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    },
                    StepResult::Done
                ));
                match pst.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                match pst.bind(1, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                match pst.bind(2, &OwnedVal::Int(0)) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                assert!(matches!(pst.step(db), Err(Error::Corrupt)));
                Ok(())
            };
            let fin1 = checked_finish(pst, db);
            assert!(matches!(fin1, Ok(_) | Err(Error::Corrupt)));
            if let Err(e) = res1 {
                return Err(e.into());
            }
        }
        // Prepared DESC LIMIT ?1 with missing row 1 and valid row 2.
        fts_t_exec(
            db,
            "DELETE FROM doff; INSERT INTO doff VALUES(2, 'only two');",
        )?;
        fts_t_exec(
            db,
            "INSERT INTO foff(foff, rowid, body) VALUES('delete', 3, 'alpha 3')",
        )?;
        {
            let mut pst2 = db.prepare("SELECT rowid, body FROM foff WHERE foff MATCH 'alpha' ORDER BY rowid DESC LIMIT ?1")?;
            let res2 = 'try_6: {
                match pst2.bind(1, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                assert!(matches!(
                    match pst2.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    },
                    StepResult::Row
                ));
                let OwnedVal::Int(prid2) = (match pst2.column(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                }) else {
                    break 'try_6 Err(Error::Corrupt);
                };
                assert_eq!(*prid2, 2);
                assert!(matches!(
                    match pst2.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    },
                    StepResult::Done
                ));
                Ok(())
            };
            checked_finish(pst2, db)?;
            if let Err(e) = res2 {
                return Err(e.into());
            }
            let mut pst3 = db.prepare(
                "SELECT * FROM foff WHERE foff MATCH 'alpha' ORDER BY rowid LIMIT ?1 OFFSET ?2",
            )?;
            let res3 = 'try_7: {
                match pst3.bind(1, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                match pst3.bind(2, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                assert!(matches!(
                    match pst3.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    },
                    StepResult::Row
                ));
                let OwnedVal::Text(pbody3) = (match pst3.column(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                }) else {
                    break 'try_7 Err(Error::Corrupt);
                };
                assert_eq!(&*str_from_utf8(pbody3).unwrap_or_default(), "only two");
                assert!(matches!(
                    match pst3.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    },
                    StepResult::Done
                ));
                Ok(())
            };
            checked_finish(pst3, db)?;
            if let Err(e) = res3 {
                return Err(e.into());
            }
        }
        // ORDER BY bare name shadowed by a SELECT alias must sort by the alias, not truncate by physical rowid.
        fts_t_exec(
            db,
            "CREATE TABLE dal(id INTEGER PRIMARY KEY, body TEXT); INSERT INTO dal VALUES(1, 'alpha z'), (2, 'alpha a');",
        )?;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE fal USING fts5(body, content='dal', content_rowid='id')",
        )?;
        fts_t_exec(
            db,
            "INSERT INTO fal(rowid, body) VALUES(1, 'alpha z'), (2, 'alpha a')",
        )?;
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT body AS rowid FROM fal WHERE fal MATCH 'alpha' ORDER BY rowid LIMIT 1",
                0,
                0
            )?,
            "alpha a"
        );
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT body AS oid FROM fal WHERE fal MATCH 'alpha' ORDER BY oid LIMIT 1",
                0,
                0
            )?,
            "alpha a"
        );
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT body AS rowid FROM fal WHERE fal MATCH 'alpha' ORDER BY fal.rowid LIMIT 1",
                0,
                0
            )?,
            "alpha z"
        );
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT body AS rowid FROM fal WHERE fal MATCH 'alpha' ORDER BY rowid DESC LIMIT 1 OFFSET 1",
                0,
                0
            )?,
            "alpha a"
        );
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT body AS rowid, * FROM fal WHERE fal MATCH 'alpha' ORDER BY rowid LIMIT 1",
                0,
                0
            )?,
            "alpha a"
        );
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT * FROM fal WHERE fal MATCH 'alpha' ORDER BY 1 LIMIT 1",
                0,
                0
            )?,
            "alpha a"
        );
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT (SELECT 1) AS rowid, body FROM fal WHERE fal MATCH 'alpha' ORDER BY rowid, body LIMIT 1",
                0,
                1
            )?,
            "alpha a"
        );
        // Repeated large bound ?1 in rowid IN list does not duplicate bytes into FtsSourcePlan.
        let mut big_in_val = Str::with_capacity(65_536);
        let mut bi_k: u64 = 0;
        while bi_k < 65_536 {
            big_in_val.push_str("x");
            bi_k += 1;
        }
        let mut in_sql = Str::with_capacity(1024);
        in_sql.push_str("SELECT rowid FROM fal WHERE fal MATCH 'alpha' AND rowid IN (");
        let mut in_i: u64 = 0;
        while in_i < 64 {
            if in_i > 0 {
                in_sql.push_str(",");
            }
            in_sql.push_str("?1");
            in_i += 1;
        }
        in_sql.push_str(", 2)");
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, &in_sql, &[OwnedVal::text(&big_in_val)])?,
            &[2]
        ));
        // Repeated 8 MiB bound ?1 across 64 MATCH conjuncts (both table and column filters) stays
        // deduplicated in one pooled entry and is parsed once under a shared budget (would be 512 MiB).
        let mut big_q = vec![b' '; 8_388_608];
        big_q[0] = b'a';
        big_q[1] = b'l';
        big_q[2] = b'p';
        big_q[3] = b'h';
        big_q[4] = b'a';
        let mut m_sql = Str::with_capacity(2048);
        m_sql.push_str("SELECT rowid FROM fal WHERE ");
        let mut mi: u64 = 0;
        while mi < 64 {
            if mi > 0 {
                m_sql.push_str(" AND ");
            }
            if (mi & 1) == 0 {
                m_sql.push_str("fal MATCH ?1");
            } else {
                m_sql.push_str("body MATCH ?1");
            }
            mi += 1;
        }
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, &m_sql, &[OwnedVal::Text(big_q)])?,
            &[1, 2]
        ));
        // Non-literal expressions don't collide in lit_cache (eq.lits offsets stay uncached).
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                "SELECT rowid FROM fal WHERE fal MATCH 'al' || 'pha' AND fal MATCH 'al' || 'pha' AND fal MATCH 'zz' || 'zz'",
                &[]
            )?,
            &[]
        ));
        // Computed MATCH RHS expressions bypass set_binding and hit the FTS query pool budget directly:
        // 2 distinct 50 MB queries (100 MB <= 128 MiB) succeed without double-counting in env.retained;
        // 3 distinct 50 MB queries (150 MB > 128 MiB) fail ResourceLimit.
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                "SELECT rowid FROM fal WHERE fal MATCH printf('%50000000s', 'alpha') AND fal MATCH printf('%50000000s', 'beta')",
                &[]
            )?,
            &[]
        ));
        assert!(matches!(
            fts_t_ids(
                db,
                "SELECT rowid FROM fal WHERE fal MATCH printf('%50000000s', 'a') AND fal MATCH printf('%50000000s', 'b') AND fal MATCH printf('%50000000s', 'c')",
                &[]
            ),
            Err(Error::ResourceLimit)
        ));
        // Nested derived-table MATCH pools share Scope.retained for their lifetime (3 x 50 MB > 128 MiB fails),
        // while 3 sequential sibling 50 MB derived tables in one statement each refund on scope exit and succeed.
        let nested_big = "SELECT f3.rowid FROM fal AS f3 JOIN (SELECT f2.rowid AS r2 FROM fal AS f2 JOIN (SELECT f1.rowid AS r1 FROM fal AS f1 WHERE fal MATCH printf('%50000000s', 'alpha')) AS s1 ON s1.r1 = f2.rowid WHERE fal MATCH printf('%50000000s', 'alpha')) AS s2 ON s2.r2 = f3.rowid WHERE fal MATCH printf('%50000000s', 'alpha')";
        assert!(matches!(
            fts_t_ids(db, nested_big, &[]),
            Err(Error::ResourceLimit)
        ));
        let sibling_big = "SELECT s1.r FROM (SELECT rowid AS r FROM fal WHERE fal MATCH printf('%50000000s', 'alpha')) AS s1 JOIN (SELECT rowid AS r FROM fal WHERE fal MATCH printf('%50000000s', 'alpha')) AS s2 ON s1.r = s2.r JOIN (SELECT rowid AS r FROM fal WHERE fal MATCH printf('%50000000s', 'alpha')) AS s3 ON s1.r = s3.r ORDER BY s1.r";
        assert!(fts_t_rows_eq(&fts_t_ids(db, sibling_big, &[])?, &[1, 2]));
        // A derived table failing q.bad_limit (LIMIT 1.5) inside an enclosing 50 MB FTS query (deferred
        // in a short-circuited row comparison) must not drop the outer saved_fts before refunding its pool,
        // so a sibling 100 MB (2 x 50 MB) FTS subquery in the same statement still fits in 128 MiB.
        let bad_lim_defer = "SELECT ((0, 1) = (1, (SELECT 1 FROM fal JOIN (SELECT 1 AS k LIMIT 1.5) WHERE fal MATCH printf('%50000000s', 'alpha')))), (SELECT count(*) FROM fal WHERE fal MATCH printf('%50000000s', 'a') AND fal MATCH printf('%50000000s', 'b'))";
        assert_eq!(&*fts_t_str_at(db, bad_lim_defer, 0, 1)?, "0");
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT f.rowid, f.body FROM f JOIN d ON d.id = f.rowid WHERE f MATCH 'alpha'",
                0,
                1
            )?,
            "alpha"
        );
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT rowid, CASE WHEN rowid = 1 THEN body ELSE 'skip' END FROM f WHERE f MATCH 'alpha' ORDER BY rowid",
                0,
                1
            )?,
            "alpha"
        );
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT rowid, CASE WHEN rowid = 1 THEN body ELSE 'skip' END FROM f WHERE f MATCH 'alpha' ORDER BY rowid",
                1,
                1
            )?,
            "skip"
        );
        assert!(matches!(
            db.exec("SELECT rowid FROM f WHERE f MATCH 'alpha' AND body IS NULL"),
            Err(Error::Corrupt)
        ));
        assert!(matches!(
            db.exec("SELECT rowid FROM f WHERE f MATCH 'alpha' AND body = 'nope'"),
            Err(Error::Corrupt)
        ));
        // Aggregate + LIMIT 1 must NOT truncate MATCH hits before aggregation (has_agg is set later in bind_query).
        assert!(matches!(
            db.exec("SELECT count(body) FROM f WHERE f MATCH 'alpha' LIMIT 1"),
            Err(Error::Corrupt)
        ));
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f WHERE f MATCH 'alpha' LIMIT 1")?,
            2
        );
        // LEFT JOIN NULL-extended row must not trigger a false Corrupt, while matching drifted row 2 does.
        fts_t_exec(db, "INSERT INTO d VALUES(99, 'other')")?;
        assert_eq!(
            b10e_read_i64(
                db,
                "SELECT count(*) FROM d LEFT JOIN f ON f.rowid = d.id AND f MATCH 'alpha'"
            )?,
            2
        );
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                "SELECT d.id FROM d LEFT JOIN f ON f.rowid = d.id AND f MATCH 'alpha' WHERE f.body IS NULL",
                &[]
            )?,
            &[99]
        ));
        fts_t_exec(
            db,
            "CREATE TABLE probe(id INTEGER PRIMARY KEY); INSERT INTO probe VALUES(2), (99);",
        )?;
        assert!(matches!(db.exec("SELECT probe.id, f.body FROM probe LEFT JOIN f ON f.rowid = probe.id AND f MATCH 'alpha'"), Err(Error::Corrupt)));
        // Correlated EXISTS referencing drifted column fails Corrupt; uncorrelated EXISTS does not.
        fts_t_exec(
            db,
            "CREATE TABLE tags(v TEXT); INSERT INTO tags VALUES('alpha');",
        )?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                "SELECT rowid FROM f WHERE f MATCH 'alpha' AND EXISTS(SELECT 1 FROM tags WHERE tags.v = 'alpha') ORDER BY rowid",
                &[]
            )?,
            &[1, 2]
        ));
        assert!(matches!(db.exec("SELECT rowid FROM f WHERE f MATCH 'alpha' AND EXISTS(SELECT 1 FROM tags WHERE tags.v = f.body)"), Err(Error::Corrupt)));
        // 2. Non-rowid-alias content_rowid: full scan filters like BETWEEN i64::MIN AND i64::MAX
        // (no fabricated rowid 0), and MATCH respects column affinity and collation.
        fts_t_exec(
            db,
            "CREATE TABLE cb(k BLOB, body TEXT); INSERT INTO cb VALUES(NULL, 'hello'), ('abc', 'hello'), (X'01', 'hello'), (2.0, 'r2'), (2.5, 'r25'), ('4', 't4'), (5, 'i5');",
        )?;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE fb USING fts5(body, content='cb', content_rowid='k')",
        )?;
        fts_t_exec(
            db,
            "INSERT INTO fb(rowid, body) VALUES(2, 'hello'), (4, 'hello'), (5, 'hello')",
        )?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM fb ORDER BY rowid", &[])?,
            &[2, 2, 5]
        ));
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT body FROM fb WHERE fb MATCH 'hello' AND rowid = 2",
                0,
                0
            )?,
            "r2"
        );
        assert!(matches!(
            db.exec("SELECT body FROM fb WHERE fb MATCH 'hello' AND rowid = 4"),
            Err(Error::Corrupt)
        ));
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT body FROM fb WHERE fb MATCH 'hello' AND rowid = 5",
                0,
                0
            )?,
            "i5"
        );
        fts_t_exec(
            db,
            "CREATE TABLE ct(k TEXT, body TEXT); INSERT INTO ct VALUES(NULL, 'x'), ('abc', 'x'), ('-1', 'x'), ('99', 'x'), ('4', 't4'), ('04', 't04'), (2.0, 'r2');",
        )?;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE ft USING fts5(body, content='ct', content_rowid='k')",
        )?;
        fts_t_exec(
            db,
            "INSERT INTO ft(rowid, body) VALUES(2, 'hello'), (4, 'hello')",
        )?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM ft ORDER BY rowid", &[])?,
            &[2, 4, 4]
        ));
        assert!(matches!(
            db.exec("SELECT body FROM ft WHERE ft MATCH 'hello' AND rowid = 2"),
            Err(Error::Corrupt)
        ));
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT body FROM ft WHERE ft MATCH 'hello' AND rowid = 4",
                0,
                0
            )?,
            "t4"
        );
        fts_t_exec(
            db,
            "CREATE TABLE cr(k TEXT COLLATE RTRIM, body TEXT); INSERT INTO cr VALUES('4  ', 'four');",
        )?;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE fr USING fts5(body, content='cr', content_rowid='k')",
        )?;
        fts_t_exec(db, "INSERT INTO fr(rowid, body) VALUES(4, 'hello')")?;
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT body FROM fr WHERE fr MATCH 'hello' AND rowid = 4",
                0,
                0
            )?,
            "four"
        );
        // 3. Implicit rowid/_rowid_/oid and FTS5 hidden rank shadow outer columns on MATCH RHS.
        fts_t_exec(
            db,
            "CREATE TABLE d2(id INTEGER PRIMARY KEY, body TEXT); INSERT INTO d2 VALUES(1, '1'), (2, '2');",
        )?;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE f2 USING fts5(body, content='d2', content_rowid='id')",
        )?;
        fts_t_exec(db, "INSERT INTO f2(rowid, body) VALUES(1, '1'), (2, '2')")?;
        fts_t_exec(
            db,
            "CREATE TABLE qs(n INT, rank TEXT, q TEXT); INSERT INTO qs VALUES(0, '2', '1');",
        )?;
        assert!(matches!(
            db.exec("UPDATE qs SET n = (SELECT count(*) FROM f2 WHERE f2 MATCH rowid)"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("UPDATE qs SET n = (SELECT count(*) FROM f2 WHERE f2 MATCH _rowid_)"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("UPDATE qs SET n = (SELECT count(*) FROM f2 WHERE f2 MATCH oid)"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("UPDATE qs SET n = (SELECT count(*) FROM f2 WHERE f2 MATCH rank)"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("UPDATE qs SET n = (SELECT count(*) FROM f2 WHERE f2 MATCH '1' || rank)"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("UPDATE qs SET n = (SELECT count(*) FROM f2 WHERE f2 MATCH f2.rowid)"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("UPDATE qs SET n = (SELECT count(*) FROM f2 WHERE f2 MATCH f2.rank)"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("UPDATE qs SET n = (SELECT count(*) FROM f2 qs WHERE qs.f2 MATCH qs.rowid)"),
            Err(Error::Unsupported)
        ));
        fts_t_exec(
            db,
            "UPDATE qs SET n = (SELECT count(*) FROM f2 WHERE f2 MATCH qs.rowid)",
        )?;
        assert_eq!(b10e_read_i64(db, "SELECT n FROM qs")?, 1);
        fts_t_exec(
            db,
            "UPDATE qs SET n = (SELECT count(*) FROM f2 WHERE f2 MATCH qs.rank)",
        )?;
        assert_eq!(b10e_read_i64(db, "SELECT n FROM qs")?, 1);
        Ok(())
    }
}

#[test]
fn fts5_partial_merge_output_preservation_and_averages_n_row_overflow() -> TestResult {
    if !fts_t_has_stock_fts5() {
        return Ok(());
    }
    let tmp = TempDir::with_prefix("fts5-w146-stock")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    // 1. Valid stock SQLite state [(n_merge=16, n_seg=16), (n_merge=0, n_seg=16)]:
    // level 1's last segment is the active output of level 0's partial merge and must not be compacted.
    let p_pm = format!("{dir}/pm.db");
    let mut seed = Str::with_capacity(32_768);
    seed.push_str("CREATE TABLE d(id INTEGER PRIMARY KEY, b TEXT);\n");
    seed.push_str("CREATE VIRTUAL TABLE f USING fts5(b, content='d', content_rowid='id');\n");
    seed.push_str("INSERT INTO f(f, rank) VALUES('pgsz', 64);\n");
    seed.push_str("INSERT INTO f(f, rank) VALUES('usermerge', 16);\n");
    seed.push_str("INSERT INTO f(f, rank) VALUES('automerge', 0);\n");
    seed.push_str("INSERT INTO f(f, rank) VALUES('crisismerge', 64);\n");
    let mut rid: u64 = 1;
    let mut g: u64 = 0;
    while g < 15 {
        let mut j: u64 = 0;
        while j < 16 {
            seed.push_str(&format!(
                "INSERT INTO d VALUES({rid}, 'g{g}w{j} common{g}');\n"
            ));
            seed.push_str(&format!(
                "INSERT INTO f(rowid, b) VALUES({rid}, 'g{g}w{j} common{g}');\n"
            ));
            rid += 1;
            j += 1;
        }
        seed.push_str("INSERT INTO f(f, rank) VALUES('merge', 1000);\n");
        g += 1;
    }
    let mut j0: u64 = 0;
    while j0 < 16 {
        seed.push_str(&format!(
            "INSERT INTO d VALUES({rid}, 'a{j0} b{j0} c{j0}');\n"
        ));
        seed.push_str(&format!(
            "INSERT INTO f(rowid, b) VALUES({rid}, 'a{j0} b{j0} c{j0}');\n"
        ));
        rid += 1;
        j0 += 1;
    }
    seed.push_str("INSERT INTO f(f, rank) VALUES('merge', 1);\n");
    let _ = b8_stock(&p_pm, &seed)?;
    {
        let db = Database::open_writer(&p_pm, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(db, "INSERT INTO d VALUES(999, 'freshrow');")?;
        fts_t_exec(db, "INSERT INTO f(rowid, b) VALUES(999, 'freshrow');")?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM f WHERE f MATCH 'freshrow'", &[])?,
            &[999]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM f WHERE f MATCH 'g0w0'", &[])?,
            &[1]
        ));
    }
    assert_eq!(&*b8_stock(&p_pm, "PRAGMA integrity_check; INSERT INTO f(f, rank) VALUES('integrity-check', 1); INSERT INTO f(f, rank) VALUES('merge', -2000); INSERT INTO f(f, rank) VALUES('integrity-check', 1);")?.trim(), "ok");
    // Corrupt structure record with n_merge > 0 and empty lvl + 1 fails Corrupt.
    let p_bad_st = format!("{dir}/bad_st.db");
    let _ = fts_t_stock_raw(
        &p_bad_st,
        "CREATE TABLE d(id INTEGER PRIMARY KEY, b TEXT); CREATE VIRTUAL TABLE f USING fts5(b, content='d', content_rowid='id'); INSERT INTO f(rowid, b) VALUES(1, 'x'); UPDATE f_data SET block = X'0000000202010101010101010000' WHERE id = 10;",
    )?;
    {
        let ro = Database::open(&p_bad_st)?;
        let mut ro_scope = Scoped::new(ro, Database::close);
        let ro = &mut *ro_scope;
        assert!(matches!(
            ro.exec("SELECT rowid FROM f WHERE f MATCH 'x'"),
            Err(Error::Corrupt)
        ));
    }
    // 2. Crafted averages blob with n_row = u64::MAX fails Corrupt (never traps),
    // including through an AFTER INSERT trigger, and n_row = i64::MAX fails Full.
    let p_ov = format!("{dir}/ov.db");
    let _ = fts_t_stock_raw(
        &p_ov,
        "CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT); CREATE VIRTUAL TABLE f USING fts5(x, content='t', content_rowid='id'); CREATE TRIGGER ai AFTER INSERT ON t BEGIN INSERT INTO f(rowid, x) VALUES(new.id, new.x); END; INSERT INTO t VALUES(1, 'one'); UPDATE f_data SET block = X'FFFFFFFFFFFFFFFFFF01' WHERE id = 1;",
    )?;
    {
        let db = Database::open_writer(&p_ov, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert!(matches!(
            db.exec("INSERT INTO f(rowid, x) VALUES(2, 'two')"),
            Err(Error::Corrupt)
        ));
        assert!(matches!(
            db.exec("INSERT INTO t VALUES(2, 'two')"),
            Err(Error::Corrupt)
        ));
        assert_eq!(b10e_read_i64(db, "SELECT count(*) FROM t")?, 1);
        assert!(matches!(
            db.exec("INSERT INTO f(f, rowid, x) VALUES('delete', 1, 'one')"),
            Err(Error::Corrupt)
        ));
    }
    let p_full = format!("{dir}/full.db");
    let _ = fts_t_stock_raw(
        &p_full,
        "CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT); CREATE VIRTUAL TABLE f USING fts5(x, content='t', content_rowid='id'); INSERT INTO f(rowid, x) VALUES(1, 'one'); UPDATE f_data SET block = X'BFFFFFFFFFFFFFFFFF01' WHERE id = 1;",
    )?;
    {
        let db = Database::open_writer(&p_full, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert!(matches!(
            db.exec("INSERT INTO f(rowid, x) VALUES(2, 'two')"),
            Err(Error::Full)
        ));
        Ok(())
    }
}

#[test]
fn fts5_deleting_missing_or_already_deleted_rowid_on_non_empty_index_fails_corrupt_without_mutating_stats()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fts_missing_del.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(db, "CREATE TABLE t(id INTEGER PRIMARY KEY, a TEXT, b TEXT)")?;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE ft USING fts5(a, b, content='t', content_rowid='id')",
        )?;
        fts_t_exec(
            db,
            "INSERT INTO ft(rowid, a, b) VALUES(1, 'hello world', 'one')",
        )?;
        fts_t_exec(
            db,
            "INSERT INTO ft(rowid, a, b) VALUES(2, 'foo bar', 'two')",
        )?;
        let avg0 = fts_t_str_at(db, "SELECT hex(block) FROM ft_data WHERE id = 1", 0, 0)?;
        let segs0 = b10e_read_i64(db, "SELECT count(*) FROM ft_data WHERE id > 10")?;
        let docs0 = b10e_read_i64(db, "SELECT count(*) FROM ft_docsize")?;
        assert!(matches!(
            db.exec("INSERT INTO ft(ft, rowid, a, b) VALUES('delete', 99, 'hello', 'one')"),
            Err(Error::Corrupt)
        ));
        assert_eq!(
            &*fts_t_str_at(db, "SELECT hex(block) FROM ft_data WHERE id = 1", 0, 0)?,
            &*avg0
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM ft_data WHERE id > 10")?,
            segs0
        );
        assert_eq!(b10e_read_i64(db, "SELECT count(*) FROM ft_docsize")?, docs0);
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM ft WHERE ft MATCH 'hello'", &[])?,
            &[1]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM ft WHERE ft MATCH 'foo'", &[])?,
            &[2]
        ));
        fts_t_exec(
            db,
            "INSERT INTO ft(ft, rowid, a, b) VALUES('delete', 2, 'foo bar', 'two')",
        )?;
        let avg1 = fts_t_str_at(db, "SELECT hex(block) FROM ft_data WHERE id = 1", 0, 0)?;
        let segs1 = b10e_read_i64(db, "SELECT count(*) FROM ft_data WHERE id > 10")?;
        assert_eq!(b10e_read_i64(db, "SELECT count(*) FROM ft_docsize")?, 1);
        // Deleting rowid 2 a second time while rowid 1 remains must fail Corrupt untouched.
        assert!(matches!(
            db.exec("INSERT INTO ft(ft, rowid, a, b) VALUES('delete', 2, 'foo bar', 'two')"),
            Err(Error::Corrupt)
        ));
        assert_eq!(
            &*fts_t_str_at(db, "SELECT hex(block) FROM ft_data WHERE id = 1", 0, 0)?,
            &*avg1
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM ft_data WHERE id > 10")?,
            segs1
        );
        assert_eq!(b10e_read_i64(db, "SELECT count(*) FROM ft_docsize")?, 1);
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM ft WHERE ft MATCH 'hello'", &[])?,
            &[1]
        ));
        // Remaining row 1 still deletes cleanly and empties the index.
        fts_t_exec(
            db,
            "INSERT INTO ft(ft, rowid, a, b) VALUES('delete', 1, 'hello world', 'one')",
        )?;
        assert_eq!(b10e_read_i64(db, "SELECT count(*) FROM ft_docsize")?, 0);
        assert!(matches!(
            db.exec("INSERT INTO ft(ft, rowid, a, b) VALUES('delete', 1, 'hello world', 'one')"),
            Err(Error::Corrupt)
        ));
        Ok(())
    }
}

#[test]
fn fts5_duplicate_rowid_insert_fails_constraint_and_conflict_clauses_fail_unsupported_without_corrupting_shadow_tables()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fts_dup_rowid.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(db, "CREATE TABLE t(id INTEGER PRIMARY KEY, body TEXT)")?;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE ft USING fts5(body, content='t', content_rowid='id')",
        )?;
        fts_t_exec(db, "INSERT INTO t VALUES(1, 'alpha beta')")?;
        fts_t_exec(db, "INSERT INTO ft(rowid, body) VALUES(1, 'alpha beta')")?;
        let avg0 = fts_t_str_at(db, "SELECT hex(block) FROM ft_data WHERE id = 1", 0, 0)?;
        let doc0 = fts_t_str_at(db, "SELECT hex(sz) FROM ft_docsize WHERE id = 1", 0, 0)?;
        let segs0 = b10e_read_i64(db, "SELECT count(*) FROM ft_data WHERE id > 10")?;
        let docs0 = b10e_read_i64(db, "SELECT count(*) FROM ft_docsize")?;
        // Duplicate explicit rowid fails Constraint and leaves averages, docsize, and postings untouched.
        assert!(matches!(
            db.exec("INSERT INTO ft(rowid, body) VALUES(1, 'gamma delta epsilon')"),
            Err(Error::Constraint)
        ));
        assert_eq!(
            &*fts_t_str_at(db, "SELECT hex(block) FROM ft_data WHERE id = 1", 0, 0)?,
            &*avg0
        );
        assert_eq!(
            &*fts_t_str_at(db, "SELECT hex(sz) FROM ft_docsize WHERE id = 1", 0, 0)?,
            &*doc0
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM ft_data WHERE id > 10")?,
            segs0
        );
        assert_eq!(b10e_read_i64(db, "SELECT count(*) FROM ft_docsize")?, docs0);
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM ft WHERE ft MATCH 'alpha'", &[])?,
            &[1]
        ));
        assert_eq!(
            fts_t_ids(db, "SELECT rowid FROM ft WHERE ft MATCH 'gamma'", &[])?.len() as u64,
            0
        );
        // Multi-row insert duplicating a newly inserted rowid in the same statement fails Constraint cleanly.
        assert!(matches!(
            db.exec("INSERT INTO ft(rowid, body) VALUES(2, 'one'), (2, 'two')"),
            Err(Error::Constraint)
        ));
        assert_eq!(
            &*fts_t_str_at(db, "SELECT hex(block) FROM ft_data WHERE id = 1", 0, 0)?,
            &*avg0
        );
        assert_eq!(b10e_read_i64(db, "SELECT count(*) FROM ft_docsize")?, docs0);
        assert_eq!(
            fts_t_ids(db, "SELECT rowid FROM ft WHERE ft MATCH 'one'", &[])?.len() as u64,
            0
        );
        // Conflict clauses are rejected with Unsupported on both direct inserts and triggers.
        assert!(matches!(
            db.exec("INSERT OR IGNORE INTO ft(rowid, body) VALUES(1, 'gamma')"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("INSERT OR REPLACE INTO ft(rowid, body) VALUES(1, 'gamma')"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("REPLACE INTO ft(rowid, body) VALUES(2, 'gamma')"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("INSERT OR ABORT INTO ft(rowid, body) VALUES(2, 'gamma')"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("INSERT OR FAIL INTO ft(rowid, body) VALUES(2, 'gamma')"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("INSERT OR ROLLBACK INTO ft(rowid, body) VALUES(2, 'gamma')"),
            Err(Error::Unsupported)
        ));
        fts_t_exec(
            db,
            "CREATE TABLE trig_src(id INTEGER PRIMARY KEY, body TEXT)",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER ts_ai AFTER INSERT ON trig_src BEGIN INSERT OR IGNORE INTO ft(rowid, body) VALUES(new.id, new.body); END",
        )?;
        assert!(matches!(
            db.exec("INSERT INTO trig_src VALUES(3, 'zeta')"),
            Err(Error::Unsupported)
        ));
        assert_eq!(
            &*fts_t_str_at(db, "SELECT hex(block) FROM ft_data WHERE id = 1", 0, 0)?,
            &*avg0
        );
        assert_eq!(b10e_read_i64(db, "SELECT count(*) FROM ft_docsize")?, docs0);
        // UPSERT DO UPDATE on the content table synthesizes .Some(.Abort) and still syncs FTS5 via triggers.
        fts_t_exec(
            db,
            "CREATE TRIGGER t_au AFTER UPDATE ON t BEGIN INSERT INTO ft(ft, rowid, body) VALUES('delete', old.id, old.body); INSERT INTO ft(rowid, body) VALUES(new.id, new.body); END",
        )?;
        fts_t_exec(
            db,
            "INSERT INTO t VALUES(1, 'alpha upd') ON CONFLICT(id) DO UPDATE SET body = excluded.body",
        )?;
        assert_eq!(
            fts_t_ids(db, "SELECT rowid FROM ft WHERE ft MATCH 'beta'", &[])?.len() as u64,
            0
        );
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM ft WHERE ft MATCH 'upd'", &[])?,
            &[1]
        ));
        fts_t_exec(db, "DROP TRIGGER t_au")?;
        fts_t_exec(db, "UPDATE t SET body = 'alpha beta' WHERE id = 1")?;
        fts_t_exec(
            db,
            "INSERT INTO ft(ft, rowid, body) VALUES('delete', 1, 'alpha upd')",
        )?;
        fts_t_exec(db, "INSERT INTO ft(rowid, body) VALUES(1, 'alpha beta')")?;
        // Deleting rowid 1 allows re-inserting rowid 1 with updated terms.
        fts_t_exec(
            db,
            "INSERT INTO ft(ft, rowid, body) VALUES('delete', 1, 'alpha beta')",
        )?;
        fts_t_exec(db, "UPDATE t SET body = 'gamma delta' WHERE id = 1")?;
        fts_t_exec(db, "INSERT INTO ft(rowid, body) VALUES(1, 'gamma delta')")?;
        assert_eq!(b10e_read_i64(db, "SELECT count(*) FROM ft_docsize")?, 1);
        assert_eq!(
            fts_t_ids(db, "SELECT rowid FROM ft WHERE ft MATCH 'alpha'", &[])?.len() as u64,
            0
        );
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM ft WHERE ft MATCH 'gamma'", &[])?,
            &[1]
        ));
        Ok(())
    }
}

#[test]
fn fts_guard_missing_skips_out_of_bounds_table_ids() -> TestResult {
    let mut r0 = relation();
    r0.cols.push(ColSpec {
        name: "rowid".into(),
        decl: "INTEGER".into(),
        affinity: Affinity::Integer,
        coll: Collation::Binary,
        pk: true,
        integer_pk: true,
        slot: -1,
        dflt: Dflt::None,
        generated_virtual: false,
        has_coll: true,
        source: 0,
        visibility: Visibility::Visible,
        not_null: false,
        dflt_text: None,
        generated: false,
        generated_expr: Str::new(),
        autoincrement: false,
        is_json_tvf_val: false,
    });
    r0.cols.push(ColSpec {
        name: "body".into(),
        decl: "TEXT".into(),
        affinity: Affinity::Text,
        coll: Collation::Binary,
        pk: false,
        integer_pk: false,
        slot: 0,
        dflt: Dflt::None,
        generated_virtual: false,
        has_coll: true,
        source: 0,
        visibility: Visibility::Visible,
        not_null: false,
        dflt_text: None,
        generated: false,
        generated_expr: Str::new(),
        autoincrement: false,
        is_json_tvf_val: false,
    });
    r0.fts_missing.push(42);
    let tables: Vec<Relation> = vec![r0];
    let mut q_oob = empty_query();
    q_oob.exprs.push(ExprNode {
        kind: ExprKind::Col(1),
        qualifier: None,
        outer_col: NO_TRIGGER_OUTER_COL,
        in_main: false,
        no_alias: false,
        from_outer: false,
        hint: 0,
        json_lit: JsonLit::None,
        affinity: Affinity::None,
        register_coll: None,
        collate: None,
    });
    q_oob.facts.push(ExprFacts {
        aff: Affinity::None,
        declared: None,
        explicit: None,
        ep_collate: false,
        depth: 1,
        aggregate: false,
        window: false,
        need: 0,
    });
    fts_guard_missing(&mut q_oob, &tables, &[99])?;
    assert!(matches!(q_oob.exprs[0].kind, ExprKind::Col(1)));
    let mut q = empty_query();
    q.exprs.push(ExprNode {
        kind: ExprKind::Col(1),
        qualifier: None,
        outer_col: NO_TRIGGER_OUTER_COL,
        in_main: false,
        no_alias: false,
        from_outer: false,
        hint: 0,
        json_lit: JsonLit::None,
        affinity: Affinity::None,
        register_coll: None,
        collate: None,
    });
    q.facts.push(ExprFacts {
        aff: Affinity::None,
        declared: None,
        explicit: None,
        ep_collate: false,
        depth: 1,
        aggregate: false,
        window: false,
        need: 0,
    });
    fts_guard_missing(&mut q, &tables, &[99, 0, 1])?;
    assert!(
        matches!(q.exprs[0].kind, ExprKind::Call(call) if matches!(call.func, Scalar::Core(CoreFn::FtsCheck)))
    );
    Ok(())
}

#[test]
fn fts5_contentless_default_content_bearing_and_drop_cleanup() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fts_modes.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE cl USING fts5(a, b, content='', contentless_delete=0)",
        )?;
        assert_eq!(
            b10e_read_i64(
                db,
                "SELECT count(*) FROM sqlite_schema WHERE name LIKE 'cl%'"
            )?,
            5
        );
        fts_t_exec(
            db,
            "INSERT INTO cl(rowid, a, b) VALUES (7, 'hello world', 'beta')",
        )?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM cl ORDER BY rowid", &[])?,
            &[7]
        ));
        assert_eq!(
            &*fts_t_str_at(db, "SELECT a FROM cl WHERE rowid = 7", 0, 0)?,
            "<NULL>"
        );
        assert_eq!(
            &*fts_t_str_at(db, "SELECT b FROM cl WHERE cl MATCH 'hello'", 0, 0)?,
            "<NULL>"
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM cl WHERE rowid = 999")?,
            0
        );
        assert!(matches!(
            db.exec("DELETE FROM cl WHERE rowid = 7"),
            Err(Error::Sql(..))
        ));
        fts_t_exec(
            db,
            "INSERT INTO cl(cl, rowid, a, b) VALUES ('delete', 7, 'hello world', 'beta')",
        )?;
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM cl WHERE cl MATCH 'hello'")?,
            0
        );
        assert_eq!(fts_t_row_count(db, "SELECT rowid FROM cl")?, 0);
        fts_t_exec(db, "DROP TABLE cl")?;
        assert_eq!(
            b10e_read_i64(
                db,
                "SELECT count(*) FROM sqlite_schema WHERE name LIKE 'cl%'"
            )?,
            0
        );
        fts_t_exec(db, "CREATE VIRTUAL TABLE df USING fts5(a, b)")?;
        assert_eq!(
            b10e_read_i64(
                db,
                "SELECT count(*) FROM sqlite_schema WHERE name LIKE 'df%'"
            )?,
            6
        );
        assert!(matches!(
            db.exec("DROP TABLE df_content"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("DELETE FROM df_content"),
            Err(Error::Unsupported)
        ));
        fts_t_exec(
            db,
            "INSERT INTO df(rowid, a, b) VALUES (5, 'alpha beta', 'one')",
        )?;
        fts_t_exec(db, "INSERT INTO df(a, b) VALUES ('gamma alpha', 'two')")?;
        assert!(matches!(
            db.exec("INSERT INTO df(rowid, a, b) VALUES (5, 'dup', 'x')"),
            Err(Error::Constraint)
        ));
        assert_eq!(
            &*fts_t_str_at(db, "SELECT a FROM df WHERE rowid = 5", 0, 0)?,
            "alpha beta"
        );
        assert_eq!(
            &*fts_t_str_at(db, "SELECT b FROM df WHERE rowid = 6", 0, 0)?,
            "two"
        );
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                "SELECT rowid FROM df WHERE df MATCH 'alpha' ORDER BY rowid",
                &[]
            )?,
            &[5, 6]
        ));
        assert!(matches!(
            db.exec("INSERT INTO df(df, rowid, a, b) VALUES ('delete', 5, 'alpha beta', 'one')"),
            Err(Error::Sql(..))
        ));
        fts_t_exec(db, "DELETE FROM df WHERE rowid = 5")?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM df WHERE df MATCH 'alpha'", &[])?,
            &[6]
        ));
        assert_eq!(fts_t_row_count(db, "SELECT rowid FROM df")?, 1);
        fts_t_exec(db, "DELETE FROM df WHERE rowid = 999")?;
        assert_eq!(b10e_read_i64(db, "SELECT changes()")?, 0);
        fts_t_exec(db, "DROP TABLE df")?;
        assert_eq!(
            b10e_read_i64(
                db,
                "SELECT count(*) FROM sqlite_schema WHERE name LIKE 'df%'"
            )?,
            0
        );
        Ok(())
    }
}

#[test]
fn fts5_contentless_delete_1_v2_tombstones_edge_rowids_rehash_compaction_and_subqueries()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fts_cd.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE s USING fts5(a, b, content='', contentless_delete=1, tokenize='porter unicode61 remove_diacritics 2')",
        )?;
        assert_eq!(
            &*fts_t_str_at(
                db,
                "SELECT lower(hex(block)) FROM s_data WHERE id = 10",
                0,
                0
            )?,
            "00000000ff000001000000"
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM s WHERE rowid = 0")?,
            0
        );
        assert!(matches!(
            db.exec("INSERT INTO s(s, rowid, a, b) VALUES ('delete', 1, 'x', 'y')"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            db.exec("UPDATE s SET a = 'x' WHERE rowid = 1"),
            Err(Error::Unsupported)
        ));
        fts_t_exec(
            db,
            "INSERT INTO s(rowid, a, b) VALUES (1, 'running cats', 'café')",
        )?;
        fts_t_exec(db, "INSERT INTO s(rowid, a, b) VALUES (2, '', '')")?;
        fts_t_exec(db, "INSERT INTO s(rowid, a, b) VALUES (3, 'dogs', 'ǖ')")?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM s WHERE s MATCH 'run'", &[])?,
            &[1]
        ));
        assert_eq!(
            &*fts_t_str_at(db, "SELECT a FROM s WHERE s MATCH 'cat'", 0, 0)?,
            "<NULL>"
        );
        fts_t_exec(db, "DELETE FROM s WHERE rowid = 1")?;
        assert_eq!(b10e_read_i64(db, "SELECT changes()")?, 1);
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM s WHERE s MATCH 'run'")?,
            0
        );
        fts_t_exec(db, "DELETE FROM s WHERE rowid = 999")?;
        assert_eq!(b10e_read_i64(db, "SELECT changes()")?, 0);
        fts_t_exec(
            db,
            "INSERT INTO s(rowid, a, b) VALUES (1, 'phoenix', 'tea')",
        )?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM s WHERE s MATCH 'phoenix'", &[])?,
            &[1]
        ));
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM s WHERE s MATCH 'cat'")?,
            0
        );
        fts_t_exec(db, "DELETE FROM s WHERE rowid = 2")?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM s WHERE s MATCH 'u'", &[])?,
            &[3]
        ));
        fts_t_exec(db, "INSERT INTO s(rowid, a, b) VALUES (0, 'zero', '')")?;
        fts_t_exec(db, "INSERT INTO s(rowid, a, b) VALUES (-5, 'negative', '')")?;
        fts_t_exec(
            db,
            "INSERT INTO s(rowid, a, b) VALUES (5000000000, 'huge', '')",
        )?;
        fts_t_exec(db, "DELETE FROM s WHERE rowid = 0")?;
        fts_t_exec(db, "DELETE FROM s WHERE rowid = -5")?;
        fts_t_exec(db, "DELETE FROM s WHERE rowid = 5000000000")?;
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM s WHERE s MATCH 'zero'")?,
            0
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM s WHERE s MATCH 'negat'")?,
            0
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM s WHERE s MATCH 'huge'")?,
            0
        );
        fts_t_exec(db, "CREATE TABLE doc(id INTEGER PRIMARY KEY, sid TEXT)")?;
        fts_t_exec(db, "INSERT INTO doc VALUES (10, 'd10'), (11, 'd11')")?;
        fts_t_exec(
            db,
            "INSERT INTO s(rowid, a, b) VALUES (10, 'subqten', ''), (11, 'subqeleven', '')",
        )?;
        fts_t_exec(
            db,
            "DELETE FROM s WHERE rowid = (SELECT id FROM doc WHERE sid = 'missing')",
        )?;
        assert_eq!(b10e_read_i64(db, "SELECT changes()")?, 0);
        fts_t_exec(
            db,
            "BEGIN; DELETE FROM s WHERE rowid = (SELECT id FROM doc WHERE sid = 'd10'); ROLLBACK;",
        )?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM s WHERE s MATCH 'subqten'", &[])?,
            &[10]
        ));
        fts_t_exec(
            db,
            "DELETE FROM s WHERE rowid IN (SELECT id FROM doc WHERE sid IN ('d10', 'd11'))",
        )?;
        assert_eq!(b10e_read_i64(db, "SELECT changes()")?, 2);
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM s WHERE s MATCH 'subqten'")?,
            0
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM s WHERE s MATCH 'subqeleven'")?,
            0
        );
        fts_t_exec(db, "INSERT INTO s(s, rank) VALUES ('pgsz', 64)")?;
        let mut i: i64 = 100;
        while i < 140 {
            fts_t_exec(
                db,
                &format!("INSERT INTO s(rowid, a, b) VALUES ({i}, 'commonitem tok{i}', 'v')"),
            )?;
            i += 1;
        }
        let mut j: i64 = 100;
        while j < 130 {
            fts_t_exec(db, &format!("DELETE FROM s WHERE rowid = {j}"))?;
            j += 1;
        }
        let mut k: i64 = 140;
        while k < 160 {
            fts_t_exec(
                db,
                &format!("INSERT INTO s(rowid, a, b) VALUES ({k}, 'commonitem tok{k}', 'v')"),
            )?;
            k += 1;
        }
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM s WHERE s MATCH 'commonitem'")?,
            30
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM s WHERE s MATCH 'tok105'")?,
            0
        );
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM s WHERE s MATCH 'tok135'", &[])?,
            &[135]
        ));
        fts_t_exec(db, "DELETE FROM s WHERE rowid >= 130")?;
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM s WHERE s MATCH 'commonitem'")?,
            0
        );
        Ok(())
    }
}

#[test]
fn fts5_porter_stemmer_and_unicode61_remove_diacritics_0_1_2_parity() -> TestResult {
    let vecs: [(Str, Str); 99] = [
        (Str::lit("caresses"), Str::lit("caress")),
        (Str::lit("ponies"), Str::lit("poni")),
        (Str::lit("ties"), Str::lit("ti")),
        (Str::lit("caress"), Str::lit("caress")),
        (Str::lit("cats"), Str::lit("cat")),
        (Str::lit("feed"), Str::lit("feed")),
        (Str::lit("agreed"), Str::lit("agre")),
        (Str::lit("plastered"), Str::lit("plaster")),
        (Str::lit("bled"), Str::lit("bled")),
        (Str::lit("motoring"), Str::lit("motor")),
        (Str::lit("sing"), Str::lit("sing")),
        (Str::lit("conflated"), Str::lit("conflat")),
        (Str::lit("troubled"), Str::lit("troubl")),
        (Str::lit("sized"), Str::lit("size")),
        (Str::lit("hopping"), Str::lit("hop")),
        (Str::lit("tanned"), Str::lit("tan")),
        (Str::lit("falling"), Str::lit("fall")),
        (Str::lit("hissing"), Str::lit("hiss")),
        (Str::lit("fizzed"), Str::lit("fizz")),
        (Str::lit("failing"), Str::lit("fail")),
        (Str::lit("filing"), Str::lit("file")),
        (Str::lit("happy"), Str::lit("happi")),
        (Str::lit("sky"), Str::lit("sky")),
        (Str::lit("relational"), Str::lit("relat")),
        (Str::lit("conditional"), Str::lit("condit")),
        (Str::lit("rational"), Str::lit("ration")),
        (Str::lit("valenci"), Str::lit("valenc")),
        (Str::lit("hesitanci"), Str::lit("hesit")),
        (Str::lit("digitizer"), Str::lit("digit")),
        (Str::lit("conformabli"), Str::lit("conform")),
        (Str::lit("radicalli"), Str::lit("radic")),
        (Str::lit("differentli"), Str::lit("differ")),
        (Str::lit("vileli"), Str::lit("vile")),
        (Str::lit("analogousli"), Str::lit("analog")),
        (Str::lit("vietnamization"), Str::lit("vietnam")),
        (Str::lit("predication"), Str::lit("predic")),
        (Str::lit("operator"), Str::lit("oper")),
        (Str::lit("feudalism"), Str::lit("feudal")),
        (Str::lit("decisiveness"), Str::lit("decis")),
        (Str::lit("hopefulness"), Str::lit("hope")),
        (Str::lit("callousness"), Str::lit("callous")),
        (Str::lit("formaliti"), Str::lit("formal")),
        (Str::lit("sensitiviti"), Str::lit("sensit")),
        (Str::lit("sensibiliti"), Str::lit("sensibl")),
        (Str::lit("triplicate"), Str::lit("triplic")),
        (Str::lit("formative"), Str::lit("form")),
        (Str::lit("formalize"), Str::lit("formal")),
        (Str::lit("electriciti"), Str::lit("electr")),
        (Str::lit("electrical"), Str::lit("electr")),
        (Str::lit("hopeful"), Str::lit("hope")),
        (Str::lit("goodness"), Str::lit("good")),
        (Str::lit("revival"), Str::lit("reviv")),
        (Str::lit("allowance"), Str::lit("allow")),
        (Str::lit("inference"), Str::lit("infer")),
        (Str::lit("airliner"), Str::lit("airlin")),
        (Str::lit("gyroscopic"), Str::lit("gyroscop")),
        (Str::lit("adjustable"), Str::lit("adjust")),
        (Str::lit("defensible"), Str::lit("defens")),
        (Str::lit("irritant"), Str::lit("irrit")),
        (Str::lit("replacement"), Str::lit("replac")),
        (Str::lit("adjustment"), Str::lit("adjust")),
        (Str::lit("dependent"), Str::lit("depend")),
        (Str::lit("adoption"), Str::lit("adopt")),
        (Str::lit("homologou"), Str::lit("homolog")),
        (Str::lit("communism"), Str::lit("commun")),
        (Str::lit("activate"), Str::lit("activ")),
        (Str::lit("angulariti"), Str::lit("angular")),
        (Str::lit("homologous"), Str::lit("homolog")),
        (Str::lit("effective"), Str::lit("effect")),
        (Str::lit("bowdlerize"), Str::lit("bowdler")),
        (Str::lit("probate"), Str::lit("probat")),
        (Str::lit("rate"), Str::lit("rate")),
        (Str::lit("cease"), Str::lit("ceas")),
        (Str::lit("controll"), Str::lit("control")),
        (Str::lit("roll"), Str::lit("roll")),
        (Str::lit("a"), Str::lit("a")),
        (Str::lit("ab"), Str::lit("ab")),
        (Str::lit("aed"), Str::lit("a")),
        (Str::lit("ing"), Str::lit("ing")),
        (Str::lit("ed"), Str::lit("ed")),
        (Str::lit("running"), Str::lit("run")),
        (Str::lit("runner"), Str::lit("runner")),
        (Str::lit("runs"), Str::lit("run")),
        (Str::lit("café"), Str::lit("cafe")),
        (Str::lit("naïve"), Str::lit("naiv")),
        (Str::lit("résumé"), Str::lit("resum")),
        (Str::lit("ǖǘǚǜ"), Str::lit("uuuu")),
        (Str::lit("ǟ"), Str::lit("a")),
        (Str::lit("ǭ"), Str::lit("o")),
        (Str::lit("ǻ"), Str::lit("a")),
        (Str::lit("ȫ"), Str::lit("o")),
        (Str::lit("ế"), Str::lit("e")),
        (Str::lit("ệ"), Str::lit("e")),
        (Str::lit("ở"), Str::lit("o")),
        (Str::lit("ự"), Str::lit("u")),
        (Str::lit("ᾄ"), Str::lit("ᾄ")),
        (
            Str::lit("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaas"),
            Str::lit("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaas"),
        ),
        (
            Str::lit("runningaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"),
            Str::lit("runningaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"),
        ),
        (
            Str::lit("xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxes"),
            Str::lit("xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxe"),
        ),
    ];
    let cfg = FtsTokenizer {
        porter: true,
        remove_diacritics: 2,
    };
    for pair in vecs.iter() {
        let mut out: Vec<Vec<u8>> = Vec::new();
        let mut ret: u64 = 0;
        fts_tokenize_with(cfg, pair.0.as_bytes(), &mut out, &mut ret)?;
        if pair.1.is_empty() {
            assert_eq!(out.len() as u64, 0);
        } else {
            assert_eq!(out.len() as u64, 1);
            let got = str_from_utf8(&(&out[0])[1..out[0].len()]).unwrap_or_default();
            assert_eq!(&*got, &*pair.1);
        }
    }
    let mut out0: Vec<Vec<u8>> = Vec::new();
    let mut ret0: u64 = 0;
    fts_tokenize_with(
        FtsTokenizer {
            porter: false,
            remove_diacritics: 0,
        },
        "Café NAÏVE ǖ É".as_bytes(),
        &mut out0,
        &mut ret0,
    )?;
    assert_eq!(out0.len() as u64, 4);
    assert_eq!(
        &*str_from_utf8(&(&out0[0])[1..out0[0].len()]).unwrap_or_default(),
        "café"
    );
    assert_eq!(
        &*str_from_utf8(&(&out0[1])[1..out0[1].len()]).unwrap_or_default(),
        "naïve"
    );
    assert_eq!(
        &*str_from_utf8(&(&out0[2])[1..out0[2].len()]).unwrap_or_default(),
        "ǖ"
    );
    assert_eq!(
        &*str_from_utf8(&(&out0[3])[1..out0[3].len()]).unwrap_or_default(),
        "é"
    );
    let mut out1: Vec<Vec<u8>> = Vec::new();
    let mut ret1: u64 = 0;
    fts_tokenize_with(
        FtsTokenizer {
            porter: false,
            remove_diacritics: 1,
        },
        "Café ǖ".as_bytes(),
        &mut out1,
        &mut ret1,
    )?;
    assert_eq!(out1.len() as u64, 2);
    assert_eq!(
        &*str_from_utf8(&(&out1[0])[1..out1[0].len()]).unwrap_or_default(),
        "cafe"
    );
    assert_eq!(
        &*str_from_utf8(&(&out1[1])[1..out1[1].len()]).unwrap_or_default(),
        "ǖ"
    );
    Ok(())
}

#[test]
fn fts5_trigger_when_exists_and_delete_from_fts_where_rowid_select_with_new_old() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fts_trig.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(
            db,
            "CREATE TABLE parent(id TEXT PRIMARY KEY, ready INT NOT NULL)",
        )?;
        fts_t_exec(
            db,
            "CREATE TABLE child(id TEXT PRIMARY KEY, pid TEXT NOT NULL, body TEXT NOT NULL)",
        )?;
        fts_t_exec(
            db,
            "CREATE TABLE doc(id INTEGER PRIMARY KEY, sid TEXT NOT NULL UNIQUE)",
        )?;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE idx USING fts5(body, content='', contentless_delete=1, tokenize='porter unicode61 remove_diacritics 2')",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER ch_ai AFTER INSERT ON child WHEN EXISTS (SELECT 1 FROM parent AS p WHERE p.id = NEW.pid AND p.ready = 1) BEGIN DELETE FROM idx WHERE rowid = (SELECT id FROM doc WHERE sid = NEW.id); DELETE FROM doc WHERE sid = NEW.id; INSERT INTO doc(sid) VALUES (NEW.id); INSERT INTO idx(rowid, body) SELECT id, NEW.body FROM doc WHERE sid = NEW.id; END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER ch_au AFTER UPDATE OF body ON child WHEN EXISTS (SELECT 1 FROM parent AS p WHERE p.id = NEW.pid AND p.ready = 1) BEGIN DELETE FROM idx WHERE rowid = (SELECT id FROM doc WHERE sid = NEW.id); DELETE FROM doc WHERE sid = NEW.id; INSERT INTO doc(sid) VALUES (NEW.id); INSERT INTO idx(rowid, body) SELECT id, NEW.body FROM doc WHERE sid = NEW.id; END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER ch_ad AFTER DELETE ON child WHEN EXISTS (SELECT 1 FROM parent AS p WHERE p.id = OLD.pid) BEGIN DELETE FROM idx WHERE rowid = (SELECT id FROM doc WHERE sid = OLD.id); DELETE FROM doc WHERE sid = OLD.id; END",
        )?;
        fts_t_exec(db, "INSERT INTO parent VALUES ('p0', 0), ('p1', 1)")?;
        fts_t_exec(db, "INSERT INTO child VALUES ('c0', 'p0', 'ignored')")?;
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM idx WHERE idx MATCH 'ignor'")?,
            0
        );
        fts_t_exec(
            db,
            "INSERT INTO child VALUES ('c1', 'p1', 'running café ǖ')",
        )?;
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM idx WHERE idx MATCH 'run'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM idx WHERE idx MATCH 'cafe'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM idx WHERE idx MATCH 'u'")?,
            1
        );
        fts_t_exec(
            db,
            "UPDATE child SET body = 'updated phoenix' WHERE id = 'c1'",
        )?;
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM idx WHERE idx MATCH 'run'")?,
            0
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM idx WHERE idx MATCH 'phoenix'")?,
            1
        );
        fts_t_exec(db, "DELETE FROM child WHERE id = 'c1'")?;
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM idx WHERE idx MATCH 'phoenix'")?,
            0
        );
        assert_eq!(b10e_read_i64(db, "SELECT count(*) FROM doc")?, 0);
        Ok(())
    }
}

#[test]
fn fts5_bidirectional_stock_sqlite3_interop_for_contentless_delete_1_and_default() -> TestResult {
    if !fts_t_has_stock_fts5() {
        return Ok(());
    }
    let has_cd = b8_stock(
        ":memory:",
        "CREATE VIRTUAL TABLE _t USING fts5(x, content='', contentless_delete=1);",
    );
    if !matches!(has_cd, Ok(_)) {
        return Ok(());
    }
    let tmp = TempDir::with_prefix("fts5-cd-interop")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let path_a = format!("{dir}/cd_a.db");
    {
        let db = Database::open_writer(&path_a, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE s USING fts5(a, b, content='', contentless_delete=1, tokenize='porter unicode61 remove_diacritics 2')",
        )?;
        fts_t_exec(
            db,
            "INSERT INTO s(rowid, a, b) VALUES (1, 'running cats', 'café')",
        )?;
        fts_t_exec(db, "INSERT INTO s(rowid, a, b) VALUES (0, 'zero', '')")?;
        fts_t_exec(db, "INSERT INTO s(rowid, a, b) VALUES (-5, 'negative', '')")?;
        fts_t_exec(
            db,
            "INSERT INTO s(rowid, a, b) VALUES (5000000000, 'huge', '')",
        )?;
        fts_t_exec(db, "DELETE FROM s WHERE rowid = 1")?;
        fts_t_exec(db, "DELETE FROM s WHERE rowid = 0")?;
        fts_t_exec(db, "DELETE FROM s WHERE rowid = -5")?;
        fts_t_exec(db, "DELETE FROM s WHERE rowid = 5000000000")?;
        fts_t_exec(db, "INSERT INTO s(rowid, a, b) VALUES (1, 'phoenix', 'ǖ')")?;
        let mut i: i64 = 10;
        while i < 35 {
            fts_t_exec(
                db,
                &format!("INSERT INTO s(rowid, a, b) VALUES ({i}, 'batchword w{i}', 'x')"),
            )?;
            i += 1;
        }
        let mut j: i64 = 10;
        while j < 25 {
            fts_t_exec(db, &format!("DELETE FROM s WHERE rowid = {j}"))?;
            j += 1;
        }
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE d USING fts5(a, b, tokenize='porter')",
        )?;
        fts_t_exec(
            db,
            "INSERT INTO d(rowid, a, b) VALUES (1, 'jumping frogs', 'pond'), (2, 'sleeping dogs', 'yard')",
        )?;
        fts_t_exec(db, "DELETE FROM d WHERE rowid = 1")?;
    }
    assert_eq!(&*b8_stock(&path_a, "PRAGMA integrity_check; INSERT INTO s(s) VALUES('integrity-check'); INSERT INTO d(d, rank) VALUES('integrity-check', 1);")?.trim(), "ok");
    assert_eq!(
        &*b8_stock(&path_a, "SELECT rowid FROM s WHERE s MATCH 'phoenix';")?.trim(),
        "1"
    );
    assert_eq!(
        &*b8_stock(&path_a, "SELECT count(*) FROM s WHERE s MATCH 'run';")?.trim(),
        "0"
    );
    assert_eq!(
        &*b8_stock(&path_a, "SELECT count(*) FROM s WHERE s MATCH 'zero';")?.trim(),
        "0"
    );
    assert_eq!(
        &*b8_stock(&path_a, "SELECT count(*) FROM s WHERE s MATCH 'huge';")?.trim(),
        "0"
    );
    assert_eq!(
        &*b8_stock(&path_a, "SELECT count(*) FROM s WHERE s MATCH 'batchword';")?.trim(),
        "10"
    );
    assert_eq!(
        &*b8_stock(&path_a, "SELECT a FROM d WHERE d MATCH 'sleep';")?.trim(),
        "sleeping dogs"
    );
    let path_b = format!("{dir}/cd_b.db");
    let _ = b8_stock(
        &path_b,
        "CREATE VIRTUAL TABLE s USING fts5(a, b, content='', contentless_delete=1, tokenize='porter unicode61 remove_diacritics 2'); INSERT INTO s(rowid, a, b) VALUES (1, 'alpha', 'one'), (2, 'beta', 'two'), (0, 'zero', ''), (6000000000, 'big', ''); DELETE FROM s WHERE rowid IN (0, 2, 6000000000); INSERT INTO s(rowid, a, b) VALUES (2, 'reborn', 'three');",
    )?;
    {
        let db = Database::open_writer(&path_b, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM s WHERE s MATCH 'alpha'", &[])?,
            &[1]
        ));
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM s WHERE s MATCH 'beta'")?,
            0
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM s WHERE s MATCH 'zero'")?,
            0
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM s WHERE s MATCH 'big'")?,
            0
        );
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM s WHERE s MATCH 'reborn'", &[])?,
            &[2]
        ));
        fts_t_exec(db, "DELETE FROM s WHERE rowid = 1")?;
        fts_t_exec(db, "INSERT INTO s(rowid, a, b) VALUES (3, 'final', 'four')")?;
    }
    assert_eq!(
        &*b8_stock(
            &path_b,
            "PRAGMA integrity_check; INSERT INTO s(s) VALUES('integrity-check');"
        )?
        .trim(),
        "ok"
    );
    assert_eq!(
        &*b8_stock(&path_b, "SELECT rowid FROM s ORDER BY rowid;")?.trim(),
        "2\n3"
    );
    // Direction C (NB7): single stock-created 40-row segment with pgsz=64; deleting 25 nonzero rowids
    // forces tombstone page growth/rehash beyond the initial 32-slot page, verified by stock integrity-check.
    let path_r = format!("{dir}/cd_rehash.db");
    let mut seed_r = Str::with_capacity(4096);
    seed_r.push_str("CREATE VIRTUAL TABLE r USING fts5(a, content='', contentless_delete=1);\n");
    seed_r.push_str("INSERT INTO r(r, rank) VALUES('pgsz', 64);\n");
    seed_r.push_str("BEGIN;\n");
    let mut ri: i64 = 1;
    while ri <= 40 {
        seed_r.push_str(&format!(
            "INSERT INTO r(rowid, a) VALUES({ri}, 'rehashword rk{ri}');\n"
        ));
        ri += 1;
    }
    seed_r.push_str("COMMIT;\n");
    let _ = b8_stock(&path_r, &seed_r)?;
    {
        let db = Database::open_writer(&path_r, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let mut di: i64 = 1;
        while di <= 25 {
            fts_t_exec(db, &format!("DELETE FROM r WHERE rowid = {di}"))?;
            di += 1;
        }
        // Must have grown to >= 3 tombstone hash pages under pgsz=64 (rowid >= (1<<53)).
        assert!(
            b10e_read_i64(
                db,
                "SELECT count(*) FROM r_data WHERE id >= 9007199254740992"
            )? >= 3
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM r WHERE r MATCH 'rehashword'")?,
            15
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM r WHERE r MATCH 'rk12'")?,
            0
        );
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM r WHERE r MATCH 'rk30'", &[])?,
            &[30]
        ));
    }
    assert_eq!(
        &*b8_stock(
            &path_r,
            "PRAGMA integrity_check; INSERT INTO r(r) VALUES('integrity-check');"
        )?
        .trim(),
        "ok"
    );
    assert_eq!(
        &*b8_stock(
            &path_r,
            "SELECT count(*) FROM r WHERE r MATCH 'rehashword';"
        )?
        .trim(),
        "15"
    );
    // Round-2 B1: V2 max_origin = i64.MAX - 1 allows one final INSERT at origin i64.MAX,
    // stays readable/deletable afterward, and returns Error.Full (not Corrupt) on the next INSERT.
    let path_o = format!("{dir}/cd_orig_max.db");
    let _ = fts_t_stock_raw(
        &path_o,
        "CREATE VIRTUAL TABLE o USING fts5(a, content='', contentless_delete=1); INSERT INTO o(rowid, a) VALUES (1, 'seed'); UPDATE o_data SET block = X'00000001FF0000010101010001010101BFFFFFFFFFFFFFFFFEBFFFFFFFFFFFFFFFFE000001' WHERE id = 10; UPDATE o_docsize SET origin = 9223372036854775806 WHERE id = 1;",
    )?;
    {
        let db = Database::open_writer(&path_o, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(db, "INSERT INTO o(rowid, a) VALUES (2, 'last')")?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM o WHERE o MATCH 'last'", &[])?,
            &[2]
        ));
        assert!(matches!(
            db.exec("INSERT INTO o(rowid, a) VALUES (3, 'over')"),
            Err(Error::Full)
        ));
        fts_t_exec(db, "DELETE FROM o WHERE rowid = 2")?;
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM o WHERE o MATCH 'last'")?,
            0
        );
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM o WHERE o MATCH 'seed'", &[])?,
            &[1]
        ));
    }
    assert_eq!(
        &*b8_stock(
            &path_o,
            "PRAGMA integrity_check; INSERT INTO o(o) VALUES('integrity-check');"
        )?
        .trim(),
        "ok"
    );
    Ok(())
}

#[test]
fn fts5_review_fixes_rd0_leading_diacritics_real_rowid_bounds_hidden_col_delete_trigger_scope_affinity_corrupt_tomb()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fts_edge_cases.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        // B1: remove_diacritics 0 drops leading/standalone combining diacritics while preserving mid-token ones.
        let rd0 = FtsTokenizer {
            porter: false,
            remove_diacritics: 0,
        };
        let mut t_only: Vec<Vec<u8>> = Vec::new();
        let mut r0: u64 = 0;
        fts_tokenize_with(rd0, "\u{0300}\u{0301}".as_bytes(), &mut t_only, &mut r0)?;
        assert_eq!(t_only.len() as u64, 0);
        let mut t_lead: Vec<Vec<u8>> = Vec::new();
        fts_tokenize_with(rd0, "\u{0300}a \u{0301}bc".as_bytes(), &mut t_lead, &mut r0)?;
        assert_eq!(t_lead.len() as u64, 2);
        assert_eq!(
            &*str_from_utf8(&(&t_lead[0])[1..t_lead[0].len()]).unwrap_or_default(),
            "a"
        );
        assert_eq!(
            &*str_from_utf8(&(&t_lead[1])[1..t_lead[1].len()]).unwrap_or_default(),
            "bc"
        );
        let mut t_mid: Vec<Vec<u8>> = Vec::new();
        fts_tokenize_with(rd0, "a\u{0300}b".as_bytes(), &mut t_mid, &mut r0)?;
        assert_eq!(t_mid.len() as u64, 1);
        assert_eq!(
            &*str_from_utf8(&(&t_mid[0])[1..t_mid[0].len()]).unwrap_or_default(),
            "a\u{0300}b"
        );
        // B2: exact-integer REAL and decimal-text rowid = / IS predicates on default and contentless_delete=1 tables.
        fts_t_exec(db, "CREATE VIRTUAL TABLE df USING fts5(x)")?;
        fts_t_exec(
            db,
            "INSERT INTO df(rowid, x) VALUES (-9223372036854775808, 'min'), (0, 'zero'), (1, 'one')",
        )?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM df WHERE rowid = 1.0", &[])?,
            &[1]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM df WHERE rowid IS 1.0", &[])?,
            &[1]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM df WHERE rowid = '1.0'", &[])?,
            &[1]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM df WHERE rowid = '1e0'", &[])?,
            &[1]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM df WHERE rowid = -0.0", &[])?,
            &[0]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                "SELECT rowid FROM df WHERE rowid = -9223372036854775808.0",
                &[]
            )?,
            &[-9223372036854775808]
        ));
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM df WHERE rowid = 1.5")?,
            0
        );
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE cd_b USING fts5(x, content='', contentless_delete=1)",
        )?;
        fts_t_exec(db, "INSERT INTO cd_b(rowid, x) VALUES (1, 'one')")?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM cd_b WHERE rowid = 1.0", &[])?,
            &[1]
        ));
        // B7: DELETE reading hidden FTS command or rank column fails Unsupported (never fabricates NULL).
        assert!(matches!(
            db.exec("DELETE FROM df WHERE df IS NULL"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("DELETE FROM df WHERE rank IS NULL"),
            Err(Error::Unsupported)
        ));
        assert_eq!(fts_t_row_count(db, "SELECT rowid FROM df")?, 3);
        // Point DELETE via folded CmpCol fast path removes exact rowid.
        fts_t_exec(db, "DELETE FROM df WHERE rowid = 1")?;
        assert_eq!(fts_t_row_count(db, "SELECT rowid FROM df")?, 2);
        // B3 + B4: trigger subqueries require explicit NEW./OLD. qualifier, reject main.new.*,
        // and use Affinity.None for non-rowid columns (Affinity.Integer for INTEGER PRIMARY KEY).
        fts_t_exec(
            db,
            "CREATE TABLE t(id INTEGER PRIMARY KEY, n INT, s TEXT, r REAL, b INT)",
        )?;
        fts_t_exec(db, "CREATE TABLE u(x INT)")?;
        fts_t_exec(db, "CREATE TABLE log(tag TEXT)")?;
        fts_t_exec(db, "INSERT INTO u VALUES (1)")?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_aff_n AFTER INSERT ON t WHEN EXISTS (SELECT 1 WHERE NEW.n = '1') BEGIN INSERT INTO log VALUES ('bad_n'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_aff_s AFTER INSERT ON t WHEN EXISTS (SELECT 1 WHERE NEW.s = 1) BEGIN INSERT INTO log VALUES ('bad_s'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_aff_id AFTER INSERT ON t WHEN EXISTS (SELECT 1 WHERE NEW.id = '7') BEGIN INSERT INTO log VALUES ('ok_id'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_alias AFTER INSERT ON t WHEN EXISTS (SELECT 1 FROM u AS old WHERE old.x = NEW.n) BEGIN INSERT INTO log VALUES ('ok_alias'); END",
        )?;
        fts_t_exec(db, "INSERT INTO t VALUES (7, 1, '1', 1, 2)")?;
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log WHERE tag LIKE 'bad%'")?,
            0
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log WHERE tag = 'ok_id'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log WHERE tag = 'ok_alias'")?,
            1
        );
        // REAL promotion for OLD.r stored as integer.
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_real AFTER DELETE ON t WHEN EXISTS (SELECT 1 WHERE typeof(OLD.r) = 'real') BEGIN INSERT INTO log VALUES ('ok_real'); END",
        )?;
        fts_t_exec(db, "DELETE FROM t WHERE id = 7")?;
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log WHERE tag = 'ok_real'")?,
            1
        );
        // Unqualified owner column and main.new.* must fail closed, never silently bind to NEW.
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_unqual AFTER INSERT ON t WHEN EXISTS (SELECT 1 FROM u WHERE u.x = NEW.n AND b = 2) BEGIN INSERT INTO log VALUES ('unqual'); END",
        )?;
        assert!(matches!(
            db.exec("INSERT INTO t VALUES (8, 1, '1', 1.0, 2)"),
            Err(Error::NotFound)
        ));
        fts_t_exec(db, "DROP TRIGGER tr_unqual")?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_main_new AFTER INSERT ON t WHEN EXISTS (SELECT 1 WHERE NEW.n = 1 AND main.new.b = 2) BEGIN INSERT INTO log VALUES ('main_new'); END",
        )?;
        assert!(matches!(
            db.exec("INSERT INTO t VALUES (9, 1, '1', 1.0, 2)"),
            Err(Error::NotFound)
        ));
        fts_t_exec(db, "DROP TRIGGER tr_main_new")?;
        // NB3: bind variables or invalid SQL inside WHEN/DELETE subqueries fail at CREATE TRIGGER time.
        assert!(matches!(db.exec("CREATE TRIGGER tr_param AFTER INSERT ON t WHEN EXISTS (SELECT ?1) BEGIN SELECT 1; END"), Err(_)));
        assert!(matches!(db.exec("CREATE TRIGGER tr_bad_del AFTER INSERT ON t BEGIN DELETE FROM log WHERE tag = (SELECT FROM); END"), Err(_)));
        assert!(matches!(db.exec("CREATE TRIGGER tr_bad_union AFTER INSERT ON t WHEN EXISTS (SELECT 1 UNION SELECT 1 FROM (SELECT FROM)) BEGIN SELECT 1; END"), Err(_)));
        assert!(matches!(db.exec("CREATE TRIGGER tr_bad_deep AFTER INSERT ON t WHEN EXISTS (SELECT 1 FROM (SELECT 1 FROM (SELECT ?1))) BEGIN SELECT 1; END"), Err(_)));
        assert!(matches!(db.exec("CREATE TRIGGER tr_bad_cte AFTER INSERT ON t BEGIN DELETE FROM log WHERE tag = (WITH c AS (SELECT 1 FROM (SELECT ?1)) SELECT 1 FROM c); END"), Err(_)));
        assert!(matches!(db.exec("CREATE TRIGGER tr_bad_expr AFTER INSERT ON t WHEN EXISTS (SELECT 1 FROM (SELECT 1 FROM (SELECT 1 + ))) BEGIN SELECT 1; END"), Err(_)));
        // Round-2 trigger scope/shadowing: aliased/unused CTE named `new`, column-level alias shadowing,
        // AFTER UPDATE shadowing, nested EXISTS under rowid table, and main.new.* in nested EXISTS.
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_cte_new AFTER INSERT ON t WHEN EXISTS (WITH new AS (SELECT 1 AS k) SELECT 1 FROM new AS c WHERE c.k = NEW.n) BEGIN INSERT INTO log VALUES ('cte_new'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_cte_unused AFTER INSERT ON t WHEN EXISTS (WITH new AS (SELECT 1 AS k) SELECT 1 WHERE NEW.n = 1) BEGIN INSERT INTO log VALUES ('cte_unused'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_col_fall AFTER INSERT ON t WHEN EXISTS (SELECT 1 FROM u AS new WHERE new.n = 1 AND new.x = 1) BEGIN INSERT INTO log VALUES ('col_fall'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_nested_rowid AFTER INSERT ON t WHEN EXISTS (SELECT 1 FROM u WHERE NEW.n = 1 AND EXISTS (SELECT 1 WHERE NEW.n = 1)) BEGIN INSERT INTO log VALUES ('nested_rowid'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_upd_alias AFTER UPDATE ON t WHEN EXISTS (SELECT 1 FROM u AS old WHERE old.x = NEW.n) BEGIN INSERT INTO log VALUES ('upd_alias'); END",
        )?;
        fts_t_exec(db, "INSERT INTO t VALUES (10, 1, 'a', 1.0, 2)")?;
        fts_t_exec(db, "UPDATE t SET b = 3 WHERE id = 10")?;
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log WHERE tag = 'cte_new'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log WHERE tag = 'cte_unused'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log WHERE tag = 'col_fall'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log WHERE tag = 'nested_rowid'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log WHERE tag = 'upd_alias'")?,
            1
        );
        fts_t_exec(
            db,
            "DROP TRIGGER tr_cte_new; DROP TRIGGER tr_cte_unused; DROP TRIGGER tr_col_fall; DROP TRIGGER tr_nested_rowid; DROP TRIGGER tr_upd_alias",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_nested_main AFTER INSERT ON t WHEN EXISTS (SELECT 1 FROM u WHERE NEW.n = 1 AND EXISTS (SELECT 1 FROM u AS v WHERE main.new.b = 2)) BEGIN INSERT INTO log VALUES ('bad'); END",
        )?;
        assert!(matches!(
            db.exec("INSERT INTO t VALUES (11, 1, 'a', 1.0, 2)"),
            Err(Error::NotFound)
        ));
        fts_t_exec(db, "DROP TRIGGER tr_nested_main")?;
        // Round-2 NB4: completely full 32-slot tombstone page fails Corrupt on both probe and insert.
        let mut full_pg = vec![0; (8 + 32 * 4) as usize];
        full_pg[0] = 4;
        store_u32_be(&mut full_pg, 4, 1);
        let mut fi: u64 = 0;
        while fi < 32 {
            store_u32_be(&mut full_pg, 8 + fi * 4, (fi + 1) as u32);
            fi += 1;
        }
        assert!(matches!(
            fts_tomb_page_has(&full_pg, 1, 33),
            Err(Error::Corrupt)
        ));
        assert!(matches!(
            fts_tomb_add_to_page(&mut full_pg, false, 1, 33),
            Err(Error::Corrupt)
        ));
        // Delta-audit c74/s78: reject unknown sz_key, empty body, and unaligned lengths;
        // intentionally use both slots on a synthetic 16-byte 4-byte-key page (unlike SQLite's
        // TOMBSTONE_NSLOT `nn <= 16` cap; real SQLite pages are >= 32 slots) and round-trip 8-byte BE keys.
        for &bad_sz in [0u8, 1u8, 2u8, 255u8].iter() {
            let mut bad_pg = vec![0; 16];
            bad_pg[0] = bad_sz;
            assert!(matches!(fts_tomb_page_shape(&bad_pg), Err(Error::Corrupt)));
        }
        let mut empty_pg = vec![0; 8];
        empty_pg[0] = 4;
        assert!(matches!(
            fts_tomb_page_shape(&empty_pg),
            Err(Error::Corrupt)
        ));
        let mut unaligned4 = vec![0; 14];
        unaligned4[0] = 4;
        assert!(matches!(
            fts_tomb_page_shape(&unaligned4),
            Err(Error::Corrupt)
        ));
        let mut short8 = vec![0; 12];
        short8[0] = 8;
        assert!(matches!(fts_tomb_page_shape(&short8), Err(Error::Corrupt)));
        let mut unaligned8 = vec![0; 20];
        unaligned8[0] = 8;
        assert!(matches!(
            fts_tomb_page_shape(&unaligned8),
            Err(Error::Corrupt)
        ));
        let mut p12 = vec![0; 12];
        p12[0] = 4;
        let (k12, n12) = fts_tomb_page_shape(&p12)?;
        assert!(k12 == 4 && n12 == 1);
        let mut p16_8 = vec![0; 16];
        p16_8[0] = 8;
        let (k16_8, n16_8) = fts_tomb_page_shape(&p16_8)?;
        assert!(k16_8 == 8 && n16_8 == 1);
        let mut p16_4 = vec![0; 16];
        p16_4[0] = 4;
        let (k16_4, n16_4) = fts_tomb_page_shape(&p16_4)?;
        assert!(k16_4 == 4 && n16_4 == 2);
        store_u32_be(&mut p16_4, 12, 3);
        assert!(fts_tomb_page_has(&p16_4, 1, 3)?);
        assert!(!fts_tomb_page_has(&p16_4, 1, 2)?);
        let mut pg8 = vec![0; (8 + 32 * 8) as usize];
        pg8[0] = 8;
        assert_eq!(
            fts_tomb_add_to_page(&mut pg8, false, 1, 0x0102_0304_0506_0708)?,
            0
        );
        assert!(fts_tomb_page_has(&pg8, 1, 0x0102_0304_0506_0708)?);
        assert_eq!(be32(&pg8, 4)?, 1);
        // Round-3: U+0331 is recognized as a diacritic; non-id/rowid content_rowid rejected on non-external FTS5.
        assert!(fts_is_diacritic(0x331));
        assert!(matches!(
            db.exec("CREATE VIRTUAL TABLE bad_cr1 USING fts5(x, content_rowid='c0')"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("CREATE VIRTUAL TABLE bad_cr2 USING fts5(x, content='', content_rowid='c0')"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("CREATE VIRTUAL TABLE bad_cr3 USING fts5(x, content_rowid='')"),
            Err(Error::Unsupported)
        ));
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE ok_cr USING fts5(x, content_rowid='id')",
        )?;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE ok_cr2 USING fts5(x, content='', content_rowid='rowid')",
        )?;
        // Round-3: nested trigger NEW./OLD. binds before enclosing AS new/AS old aliases (SQLite resolve.c).
        fts_t_exec(
            db,
            "CREATE TABLE u_sh(x INT); INSERT INTO u_sh VALUES (10);",
        )?;
        fts_t_exec(
            db,
            "CREATE TABLE u_sh2(x INT); INSERT INTO u_sh2 VALUES (20);",
        )?;
        fts_t_exec(db, "CREATE TABLE t_sh(id INT, x INT, n INT);")?;
        fts_t_exec(db, "CREATE TABLE log_sh(tag TEXT);")?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_sh_ok AFTER INSERT ON t_sh WHEN EXISTS (SELECT 1 FROM u_sh AS new WHERE (SELECT new.x) = 999) BEGIN INSERT INTO log_sh VALUES ('ok'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_sh_no AFTER INSERT ON t_sh WHEN EXISTS (SELECT 1 FROM u_sh AS new WHERE (SELECT new.x) = 10) BEGIN INSERT INTO log_sh VALUES ('bad'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_sh_in AFTER INSERT ON t_sh WHEN EXISTS (SELECT 1 FROM u_sh AS new WHERE EXISTS (SELECT 1 FROM u_sh2 AS new WHERE new.x = 20)) BEGIN INSERT INTO log_sh VALUES ('in'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_sh_fall AFTER INSERT ON t_sh WHEN EXISTS (SELECT 1 FROM u_sh AS new WHERE EXISTS (SELECT 1 WHERE new.n = 7)) BEGIN INSERT INTO log_sh VALUES ('fall'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_sh_u2 AFTER INSERT ON t_sh WHEN EXISTS (SELECT 1 FROM u_sh AS new WHERE EXISTS (SELECT 1 FROM u_sh2 WHERE new.x = 999)) BEGIN INSERT INTO log_sh VALUES ('u2'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_sh_upd AFTER UPDATE ON t_sh WHEN EXISTS (SELECT 1 FROM (SELECT NEW.n AS a) AS old WHERE old.a = 8) BEGIN INSERT INTO log_sh VALUES ('upd'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_sh_upd_cte AFTER UPDATE ON t_sh WHEN EXISTS (WITH old AS (SELECT NEW.n AS a) SELECT 1 FROM old WHERE old.a = 8) BEGIN INSERT INTO log_sh VALUES ('upd_cte'); END",
        )?;
        fts_t_exec(db, "INSERT INTO t_sh VALUES (1, 999, 7)")?;
        fts_t_exec(db, "UPDATE t_sh SET n = 8 WHERE id = 1")?;
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_sh WHERE tag = 'ok'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_sh WHERE tag = 'bad'")?,
            0
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_sh WHERE tag = 'in'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_sh WHERE tag = 'fall'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_sh WHERE tag = 'u2'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_sh WHERE tag = 'upd'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_sh WHERE tag = 'upd_cte'")?,
            1
        );
        // Decorrelated v.x = new.x inside u_sh AS new must fail closed (Unsupported), never bind to u_sh.x.
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_sh_dec AFTER INSERT ON t_sh BEGIN DELETE FROM log_sh WHERE EXISTS (SELECT 1 FROM u_sh AS new WHERE EXISTS (SELECT 1 FROM u_sh AS v WHERE v.x = new.x)); END",
        )?;
        assert!(matches!(
            db.exec("INSERT INTO t_sh VALUES (2, 999, 7)"),
            Err(Error::Unsupported)
        ));
        fts_t_exec(db, "DROP TRIGGER tr_sh_dec")?;
        // Shared 128-statement cap across sibling WHEN subqueries.
        let mut many_when = Str::with_capacity(3072);
        many_when.push_str("CREATE TRIGGER tr_many AFTER INSERT ON t_sh WHEN ");
        let mut wi: u64 = 0;
        while wi < 129 {
            if wi > 0 {
                many_when.push_str(" AND ");
            }
            many_when.push_str("EXISTS (SELECT 1)");
            wi += 1;
        }
        many_when.push_str(" BEGIN SELECT 1; END");
        assert!(matches!(db.exec(&many_when), Err(Error::ResourceLimit)));
        // Round 4: lift_projection early return on shadowed trigger qualifier must still reject
        // unqualified outer references (including quoted "true"/"false" columns and HAVING aliases).
        fts_t_exec(
            db,
            "CREATE TABLE u_truth(\"true\" INT, x INT); INSERT INTO u_truth VALUES (0, 1);",
        )?;
        fts_t_exec(db, "CREATE TABLE t_r4(x INT);")?;
        fts_t_exec(db, "CREATE TABLE log_r4(tag TEXT);")?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_truth AFTER INSERT ON t_r4 WHEN EXISTS (SELECT 1 FROM u_truth AS new WHERE (SELECT new.x WHERE true) = 999) BEGIN INSERT INTO log_r4 VALUES ('bad'); END",
        )?;
        assert!(matches!(
            db.exec("INSERT INTO t_r4 VALUES (999)"),
            Err(Error::Unsupported)
        ));
        fts_t_exec(db, "DROP TRIGGER tr_truth")?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_r4_alias AFTER INSERT ON t_r4 WHEN EXISTS (SELECT 1 AS a FROM u_truth AS new GROUP BY x HAVING (SELECT new.x WHERE a = 1) = 999) BEGIN INSERT INTO log_r4 VALUES ('bad'); END",
        )?;
        assert!(matches!(
            db.exec("INSERT INTO t_r4 VALUES (999)"),
            Err(Error::Unsupported)
        ));
        fts_t_exec(db, "DROP TRIGGER tr_r4_alias")?;
        // Round 4: trigger NEW./OLD. rowid beats implicit local rowid; explicit local rowid wins.
        fts_t_exec(
            db,
            "CREATE TABLE u_imp(x INT); INSERT INTO u_imp(rowid, x) VALUES (90, 2);",
        )?;
        fts_t_exec(
            db,
            "CREATE TABLE u_ipk(id INTEGER PRIMARY KEY, x INT); INSERT INTO u_ipk VALUES (90, 2);",
        )?;
        fts_t_exec(
            db,
            "CREATE TABLE u_exp(rowid INT, x INT); INSERT INTO u_exp VALUES (90, 2);",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_imp_new AFTER INSERT ON t_r4 WHEN EXISTS (SELECT 1 FROM u_imp AS new WHERE new.rowid = 77 AND new.x = 2) BEGIN INSERT INTO log_r4 VALUES ('imp_new'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_imp_u AFTER INSERT ON t_r4 WHEN EXISTS (SELECT 1 FROM u_imp AS new WHERE new.rowid = 90) BEGIN INSERT INTO log_r4 VALUES ('imp_u'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_imp_oid AFTER INSERT ON t_r4 WHEN EXISTS (SELECT 1 FROM u_imp AS new WHERE new.oid = 77 AND new._rowid_ = 77) BEGIN INSERT INTO log_r4 VALUES ('imp_oid'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_ipk_new AFTER INSERT ON t_r4 WHEN EXISTS (SELECT 1 FROM u_ipk AS new WHERE new.rowid = 77) BEGIN INSERT INTO log_r4 VALUES ('ipk_new'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_exp_u AFTER INSERT ON t_r4 WHEN EXISTS (SELECT 1 FROM u_exp AS new WHERE new.rowid = 90 AND new._rowid_ = 77) BEGIN INSERT INTO log_r4 VALUES ('exp_u'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_exp_new AFTER INSERT ON t_r4 WHEN EXISTS (SELECT 1 FROM u_exp AS new WHERE new.rowid = 77) BEGIN INSERT INTO log_r4 VALUES ('exp_new'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_dup_imp AFTER INSERT ON t_r4 WHEN EXISTS (SELECT 1 FROM u_imp AS new, u_imp AS new WHERE new.rowid = 77) BEGIN INSERT INTO log_r4 VALUES ('dup_imp'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_imp_old AFTER DELETE ON t_r4 WHEN EXISTS (SELECT 1 FROM u_imp AS old WHERE old.rowid = 77) BEGIN INSERT INTO log_r4 VALUES ('imp_old'); END",
        )?;
        fts_t_exec(db, "INSERT INTO t_r4(rowid, x) VALUES (77, 4);")?;
        fts_t_exec(db, "DELETE FROM t_r4;")?;
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r4 WHERE tag = 'imp_new'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r4 WHERE tag = 'imp_u'")?,
            0
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r4 WHERE tag = 'imp_oid'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r4 WHERE tag = 'ipk_new'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r4 WHERE tag = 'exp_u'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r4 WHERE tag = 'exp_new'")?,
            0
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r4 WHERE tag = 'dup_imp'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r4 WHERE tag = 'imp_old'")?,
            1
        );
        // WITHOUT ROWID trigger target + local implicit rowid reports Ambiguous (matching SQLite).
        fts_t_exec(db, "CREATE TABLE t_wr(x INT PRIMARY KEY) WITHOUT ROWID;")?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_wr_amb AFTER INSERT ON t_wr WHEN EXISTS (SELECT 1 FROM u_imp AS new WHERE new.rowid = 90) BEGIN INSERT INTO log_r4 VALUES ('wr'); END",
        )?;
        assert!(matches!(
            db.exec("INSERT INTO t_wr VALUES (4)"),
            Err(Error::Ambiguous)
        ));
        fts_t_exec(db, "DROP TRIGGER tr_wr_amb")?;
        // Round 4: trigger_describe_shadow retries with NEW/OLD for INSERT and DELETE too, so
        // an aliased derived column matching an unreferenced owner column is not marked used.
        fts_t_exec(db, "CREATE TABLE t_sel(a INT, big TEXT);")?;
        let Some(cat_sel) = &db.session.catalog else {
            return Err(Error::Corrupt.into());
        };
        let s_r4 = cat_sel.schema.clone();
        let Some(sel_ti) = s_r4.table_index("t_sel") else {
            return Err(Error::Corrupt.into());
        };
        let sel_tbl = s_r4.tables[sel_ti as usize].clone();
        let (ins_side, ins_used) = trigger_sub_outer_side(
            &mut db.session.pager,
            &s_r4,
            &sel_tbl,
            "SELECT 1 FROM (SELECT NEW.a AS big) AS new WHERE new.big = 1",
            RowVerb::Insert,
        )?;
        assert!(ins_side == 1 && ins_used.len() == 2 && ins_used[0] && !ins_used[1]);
        let (del_side, del_used) = trigger_sub_outer_side(
            &mut db.session.pager,
            &s_r4,
            &sel_tbl,
            "SELECT 1 FROM (SELECT OLD.a AS big) AS old WHERE old.big = 1",
            RowVerb::Delete,
        )?;
        assert!(del_side == 2 && del_used.len() == 2 && del_used[0] && !del_used[1]);
        // Round 4: trigger_outer_scope rejects > MAX_RETAINED / 4 before cloning (skipping
        // unreferenced columns), and run_query charges the 4x baseline + each nested OuterScope clone.
        let over_opt: Option<WriteRow> = Some(WriteRow {
            id: 1,
            vals: vec![
                OwnedVal::Int(1),
                OwnedVal::Blob(vec![0x42; (MAX_RETAINED / 4 + 1) as usize]),
            ],
        });
        assert!(matches!(
            trigger_outer_scope(&sel_tbl, 1, &over_opt, &[true, true]),
            Err(Error::ResourceLimit)
        ));
        assert!(matches!(
            trigger_outer_scope(&sel_tbl, 1, &over_opt, &[true, false]),
            Ok(Some(_))
        ));
        let one_mb: u64 = 1_048_576;
        let os_1m = OuterScope {
            name: Some(Str::lit("new")),
            cols: sel_tbl.cols.clone(),
            vals: vec![
                OwnedVal::Int(1),
                OwnedVal::Blob(vec![0x41; one_mb as usize]),
            ],
            rowid: 1,
            without_rowid: false,
            require_qualifier: true,
            rowid_null: false,
            depth: 0,
            rowid_alias: None,
            from_main: true,
            parent_cols: Vec::new(),
            track_table: None,
            track_aliased: false,
            track_cols: Vec::new(),
        };
        // depth 1 needs 4 * 1 MiB.
        let mut q_fit = parse_read(b"SELECT 1 WHERE NEW.a = 1", &[], None)?;
        q_fit.outer = Some(os_1m.clone());
        let mut env_fit = Scope {
            tables: Vec::new(),
            retained: MAX_RETAINED - one_mb * 4,
            statements: 0,
            params: &[],
            outer: Some(os_1m.clone()),
            hash_key: s_r4.hash_key,
            bindings: Vec::new(),
            visible: None,
            view_stack: Vec::new(),
            pass: ReadPass::Direct,
            describe_only: false,
            no_values_merge: false,
            no_cte_cache: false,
            cte_cache_floor: 0,
            temp_desc: Vec::new(),
            outer_extra: Vec::new(),
            used_outer: false,
            used_nondet: false,
            spec_work: 0,
            total_spec_work: 0,
            push_work: 0,
            correlated_execs: 0,
            min_non_trig_depth: u32::MAX,
            min_outer_depth: u32::MAX,
            outer_refs: Vec::new(),
            fragments: Vec::new(),
            tracking: false,
            resolved: Vec::new(),
            fts_plans: Vec::new(),
            schema_trust: SchemaTrust::Trusted,
            trust_check: TrustCheck::Enforce,
            saw_untrusted: false,
            trust_rejected: false,
        };
        let mut r_fit = relation();
        let mut o_fit = Output::memory();
        let _ = run_query(
            &mut db.session.pager,
            &mut q_fit,
            &s_r4,
            &mut env_fit,
            Run {
                destination: Destination::Typed,
                depth: 1,
                header: false,
                pull: false,
                exists_only: false,
                trusted_indexes: false,
                key_proj: KeyProj::None,
                pushed: PushedRef::Absent,
            },
            &mut r_fit,
            &mut o_fit,
        )?;
        assert_eq!(env_fit.retained, MAX_RETAINED - one_mb * 4);
        let mut q_fail1 = parse_read(b"SELECT 1 WHERE NEW.a = 1", &[], None)?;
        q_fail1.outer = Some(os_1m.clone());
        let mut env_fail1 = Scope {
            tables: Vec::new(),
            retained: MAX_RETAINED - one_mb * 4 + 1,
            statements: 0,
            params: &[],
            outer: Some(os_1m.clone()),
            hash_key: s_r4.hash_key,
            bindings: Vec::new(),
            visible: None,
            view_stack: Vec::new(),
            pass: ReadPass::Direct,
            describe_only: false,
            no_values_merge: false,
            no_cte_cache: false,
            cte_cache_floor: 0,
            temp_desc: Vec::new(),
            outer_extra: Vec::new(),
            used_outer: false,
            used_nondet: false,
            spec_work: 0,
            total_spec_work: 0,
            push_work: 0,
            correlated_execs: 0,
            min_non_trig_depth: u32::MAX,
            min_outer_depth: u32::MAX,
            outer_refs: Vec::new(),
            fragments: Vec::new(),
            tracking: false,
            resolved: Vec::new(),
            fts_plans: Vec::new(),
            schema_trust: SchemaTrust::Trusted,
            trust_check: TrustCheck::Enforce,
            saw_untrusted: false,
            trust_rejected: false,
        };
        let mut r_fail1 = relation();
        let mut o_fail1 = Output::memory();
        assert!(matches!(
            run_query(
                &mut db.session.pager,
                &mut q_fail1,
                &s_r4,
                &mut env_fail1,
                Run {
                    destination: Destination::Typed,
                    depth: 1,
                    header: false,
                    pull: false,
                    exists_only: false,
                    trusted_indexes: false,
                    key_proj: KeyProj::None,
                    pushed: PushedRef::Absent
                },
                &mut r_fail1,
                &mut o_fail1
            ),
            Err(Error::ResourceLimit)
        ));
        assert_eq!(env_fail1.retained, MAX_RETAINED - one_mb * 4 + 1);
        // Nested EXISTS and derived table at depth 2 need 5 * 1 MiB (4x baseline + 1 child clone).
        let mut q_nest_fail = parse_read(
            b"SELECT 1 WHERE EXISTS (SELECT 1 WHERE NEW.a = 1)",
            &[],
            None,
        )?;
        q_nest_fail.outer = Some(os_1m.clone());
        let mut env_nf = Scope {
            tables: Vec::new(),
            retained: MAX_RETAINED - one_mb * 5 + 1,
            statements: 0,
            params: &[],
            outer: Some(os_1m.clone()),
            hash_key: s_r4.hash_key,
            bindings: Vec::new(),
            visible: None,
            view_stack: Vec::new(),
            pass: ReadPass::Direct,
            describe_only: false,
            no_values_merge: false,
            no_cte_cache: false,
            cte_cache_floor: 0,
            temp_desc: Vec::new(),
            outer_extra: Vec::new(),
            used_outer: false,
            used_nondet: false,
            spec_work: 0,
            total_spec_work: 0,
            push_work: 0,
            correlated_execs: 0,
            min_non_trig_depth: u32::MAX,
            min_outer_depth: u32::MAX,
            outer_refs: Vec::new(),
            fragments: Vec::new(),
            tracking: false,
            resolved: Vec::new(),
            fts_plans: Vec::new(),
            schema_trust: SchemaTrust::Trusted,
            trust_check: TrustCheck::Enforce,
            saw_untrusted: false,
            trust_rejected: false,
        };
        let mut r_nf = relation();
        let mut o_nf = Output::memory();
        assert!(matches!(
            run_query(
                &mut db.session.pager,
                &mut q_nest_fail,
                &s_r4,
                &mut env_nf,
                Run {
                    destination: Destination::Typed,
                    depth: 1,
                    header: false,
                    pull: false,
                    exists_only: false,
                    trusted_indexes: false,
                    key_proj: KeyProj::None,
                    pushed: PushedRef::Absent
                },
                &mut r_nf,
                &mut o_nf
            ),
            Err(Error::ResourceLimit)
        ));
        assert_eq!(env_nf.retained, MAX_RETAINED - one_mb * 5 + 1);
        let mut q_nest_ok = parse_read(
            b"SELECT 1 WHERE EXISTS (SELECT 1 WHERE NEW.a = 1)",
            &[],
            None,
        )?;
        q_nest_ok.outer = Some(os_1m.clone());
        let mut env_no = Scope {
            tables: Vec::new(),
            retained: MAX_RETAINED - one_mb * 5,
            statements: 0,
            params: &[],
            outer: Some(os_1m.clone()),
            hash_key: s_r4.hash_key,
            bindings: Vec::new(),
            visible: None,
            view_stack: Vec::new(),
            pass: ReadPass::Direct,
            describe_only: false,
            no_values_merge: false,
            no_cte_cache: false,
            cte_cache_floor: 0,
            temp_desc: Vec::new(),
            outer_extra: Vec::new(),
            used_outer: false,
            used_nondet: false,
            spec_work: 0,
            total_spec_work: 0,
            push_work: 0,
            correlated_execs: 0,
            min_non_trig_depth: u32::MAX,
            min_outer_depth: u32::MAX,
            outer_refs: Vec::new(),
            fragments: Vec::new(),
            tracking: false,
            resolved: Vec::new(),
            fts_plans: Vec::new(),
            schema_trust: SchemaTrust::Trusted,
            trust_check: TrustCheck::Enforce,
            saw_untrusted: false,
            trust_rejected: false,
        };
        let mut r_no = relation();
        let mut o_no = Output::memory();
        let _ = run_query(
            &mut db.session.pager,
            &mut q_nest_ok,
            &s_r4,
            &mut env_no,
            Run {
                destination: Destination::Typed,
                depth: 1,
                header: false,
                pull: false,
                exists_only: false,
                trusted_indexes: false,
                key_proj: KeyProj::None,
                pushed: PushedRef::Absent,
            },
            &mut r_no,
            &mut o_no,
        )?;
        assert_eq!(env_no.retained, MAX_RETAINED - one_mb * 5);
        let mut q_der_fail = parse_read(b"SELECT 1 FROM (SELECT 1 WHERE NEW.a = 1)", &[], None)?;
        q_der_fail.outer = Some(os_1m.clone());
        let mut env_df = Scope {
            tables: Vec::new(),
            retained: MAX_RETAINED - one_mb * 5 + 1,
            statements: 0,
            params: &[],
            outer: Some(os_1m.clone()),
            hash_key: s_r4.hash_key,
            bindings: Vec::new(),
            visible: None,
            view_stack: Vec::new(),
            pass: ReadPass::Direct,
            describe_only: false,
            no_values_merge: false,
            no_cte_cache: false,
            cte_cache_floor: 0,
            temp_desc: Vec::new(),
            outer_extra: Vec::new(),
            used_outer: false,
            used_nondet: false,
            spec_work: 0,
            total_spec_work: 0,
            push_work: 0,
            correlated_execs: 0,
            min_non_trig_depth: u32::MAX,
            min_outer_depth: u32::MAX,
            outer_refs: Vec::new(),
            fragments: Vec::new(),
            tracking: false,
            resolved: Vec::new(),
            fts_plans: Vec::new(),
            schema_trust: SchemaTrust::Trusted,
            trust_check: TrustCheck::Enforce,
            saw_untrusted: false,
            trust_rejected: false,
        };
        let mut r_df = relation();
        let mut o_df = Output::memory();
        assert!(matches!(
            run_query(
                &mut db.session.pager,
                &mut q_der_fail,
                &s_r4,
                &mut env_df,
                Run {
                    destination: Destination::Typed,
                    depth: 1,
                    header: false,
                    pull: false,
                    exists_only: false,
                    trusted_indexes: false,
                    key_proj: KeyProj::None,
                    pushed: PushedRef::Absent
                },
                &mut r_df,
                &mut o_df
            ),
            Err(Error::ResourceLimit)
        ));
        assert_eq!(env_df.retained, MAX_RETAINED - one_mb * 5 + 1);
        // Compound arm and CTE OuterScope clone charge/refund paths.
        let mut q_cmp_fail = parse_read(b"SELECT 1 UNION ALL SELECT 2 WHERE NEW.a = 1", &[], None)?;
        q_cmp_fail.outer = Some(os_1m.clone());
        let mut env_cf = Scope {
            tables: Vec::new(),
            retained: MAX_RETAINED - one_mb * 5 + 1,
            statements: 0,
            params: &[],
            outer: Some(os_1m.clone()),
            hash_key: s_r4.hash_key,
            bindings: Vec::new(),
            visible: None,
            view_stack: Vec::new(),
            pass: ReadPass::Direct,
            describe_only: false,
            no_values_merge: false,
            no_cte_cache: false,
            cte_cache_floor: 0,
            temp_desc: Vec::new(),
            outer_extra: Vec::new(),
            used_outer: false,
            used_nondet: false,
            spec_work: 0,
            total_spec_work: 0,
            push_work: 0,
            correlated_execs: 0,
            min_non_trig_depth: u32::MAX,
            min_outer_depth: u32::MAX,
            outer_refs: Vec::new(),
            fragments: Vec::new(),
            tracking: false,
            resolved: Vec::new(),
            fts_plans: Vec::new(),
            schema_trust: SchemaTrust::Trusted,
            trust_check: TrustCheck::Enforce,
            saw_untrusted: false,
            trust_rejected: false,
        };
        let mut r_cf = relation();
        let mut o_cf = Output::memory();
        assert!(matches!(
            run_query(
                &mut db.session.pager,
                &mut q_cmp_fail,
                &s_r4,
                &mut env_cf,
                Run {
                    destination: Destination::Typed,
                    depth: 1,
                    header: false,
                    pull: false,
                    exists_only: false,
                    trusted_indexes: false,
                    key_proj: KeyProj::None,
                    pushed: PushedRef::Absent
                },
                &mut r_cf,
                &mut o_cf
            ),
            Err(Error::ResourceLimit)
        ));
        assert_eq!(env_cf.retained, MAX_RETAINED - one_mb * 5 + 1);
        let mut q_cte_fail = parse_read(
            b"WITH c AS (SELECT 1 AS v WHERE NEW.a = 1) SELECT v FROM c",
            &[],
            None,
        )?;
        q_cte_fail.outer = Some(os_1m.clone());
        let mut env_tf = Scope {
            tables: Vec::new(),
            retained: MAX_RETAINED - one_mb * 5 + 1,
            statements: 0,
            params: &[],
            outer: Some(os_1m.clone()),
            hash_key: s_r4.hash_key,
            bindings: Vec::new(),
            visible: None,
            view_stack: Vec::new(),
            pass: ReadPass::Direct,
            describe_only: false,
            no_values_merge: false,
            no_cte_cache: false,
            cte_cache_floor: 0,
            temp_desc: Vec::new(),
            outer_extra: Vec::new(),
            used_outer: false,
            used_nondet: false,
            spec_work: 0,
            total_spec_work: 0,
            push_work: 0,
            correlated_execs: 0,
            min_non_trig_depth: u32::MAX,
            min_outer_depth: u32::MAX,
            outer_refs: Vec::new(),
            fragments: Vec::new(),
            tracking: false,
            resolved: Vec::new(),
            fts_plans: Vec::new(),
            schema_trust: SchemaTrust::Trusted,
            trust_check: TrustCheck::Enforce,
            saw_untrusted: false,
            trust_rejected: false,
        };
        let mut r_tf = relation();
        let mut o_tf = Output::memory();
        assert!(matches!(
            run_query(
                &mut db.session.pager,
                &mut q_cte_fail,
                &s_r4,
                &mut env_tf,
                Run {
                    destination: Destination::Typed,
                    depth: 1,
                    header: false,
                    pull: false,
                    exists_only: false,
                    trusted_indexes: false,
                    key_proj: KeyProj::None,
                    pushed: PushedRef::Absent
                },
                &mut r_tf,
                &mut o_tf
            ),
            Err(Error::ResourceLimit)
        ));
        assert_eq!(env_tf.retained, MAX_RETAINED - one_mb * 5 + 1);
        let mut q_cte_ok = parse_read(
            b"WITH c AS (SELECT 1 AS v WHERE NEW.a = 1) SELECT v FROM c",
            &[],
            None,
        )?;
        q_cte_ok.outer = Some(os_1m.clone());
        let mut env_to = Scope {
            tables: Vec::new(),
            retained: MAX_RETAINED - one_mb * 5,
            statements: 0,
            params: &[],
            outer: Some(os_1m),
            hash_key: s_r4.hash_key,
            bindings: Vec::new(),
            visible: None,
            view_stack: Vec::new(),
            pass: ReadPass::Direct,
            describe_only: false,
            no_values_merge: false,
            no_cte_cache: false,
            cte_cache_floor: 0,
            temp_desc: Vec::new(),
            outer_extra: Vec::new(),
            used_outer: false,
            used_nondet: false,
            spec_work: 0,
            total_spec_work: 0,
            push_work: 0,
            correlated_execs: 0,
            min_non_trig_depth: u32::MAX,
            min_outer_depth: u32::MAX,
            outer_refs: Vec::new(),
            fragments: Vec::new(),
            tracking: false,
            resolved: Vec::new(),
            fts_plans: Vec::new(),
            schema_trust: SchemaTrust::Trusted,
            trust_check: TrustCheck::Enforce,
            saw_untrusted: false,
            trust_rejected: false,
        };
        let mut r_to = relation();
        let mut o_to = Output::memory();
        let _ = run_query(
            &mut db.session.pager,
            &mut q_cte_ok,
            &s_r4,
            &mut env_to,
            Run {
                destination: Destination::Typed,
                depth: 1,
                header: false,
                pull: false,
                exists_only: false,
                trusted_indexes: false,
                key_proj: KeyProj::None,
                pushed: PushedRef::Absent,
            },
            &mut r_to,
            &mut o_to,
        )?;
        assert_eq!(env_to.retained, MAX_RETAINED - one_mb * 5);
        // Round 5: match_compound_order ignores implicit local rowid for trigger-qualified NEW./OLD.
        // ORDER BY terms, while keeping main.new.rowid local and matching explicit rowid arms.
        fts_t_exec(
            db,
            "CREATE TABLE u_ca(y INT); INSERT INTO u_ca(rowid, y) VALUES (1, 999);",
        )?;
        fts_t_exec(
            db,
            "CREATE TABLE u_ce(x INT, rowid INT); INSERT INTO u_ce VALUES (500, 2);",
        )?;
        fts_t_exec(
            db,
            "CREATE TABLE u_cn(x INT); INSERT INTO u_cn VALUES (500);",
        )?;
        fts_t_exec(db, "CREATE TABLE t_r5(x INT);")?;
        fts_t_exec(db, "CREATE TABLE log_r5(tag TEXT);")?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_cmp_exp AFTER INSERT ON t_r5 WHEN (SELECT b FROM (SELECT rowid AS a, y AS b FROM u_ca AS new UNION ALL SELECT x, rowid FROM u_ce AS new ORDER BY new.rowid LIMIT 1)) = 2 BEGIN INSERT INTO log_r5 VALUES ('cmp_exp'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_cmp_main AFTER INSERT ON t_r5 WHEN (SELECT b FROM (SELECT rowid AS a, y AS b FROM u_ca AS new WHERE new.x = 4 UNION ALL SELECT x, rowid FROM u_ce AS new ORDER BY main.new.rowid LIMIT 1)) = 999 BEGIN INSERT INTO log_r5 VALUES ('cmp_main'); END",
        )?;
        fts_t_exec(db, "CREATE VIRTUAL TABLE ft_r5 USING fts5(body);")?;
        fts_t_exec(db, "INSERT INTO ft_r5(rowid, body) VALUES (90, '77');")?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_fts_rid AFTER INSERT ON t_r5 WHEN EXISTS (SELECT 1 FROM ft_r5 AS new WHERE new.rowid = 77) BEGIN INSERT INTO log_r5 VALUES ('fts_rid'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_fts_match AFTER INSERT ON t_r5 WHEN EXISTS (SELECT 1 FROM ft_r5 AS new WHERE new.body MATCH new.rowid) BEGIN INSERT INTO log_r5 VALUES ('fts_match'); END",
        )?;
        fts_t_exec(db, "INSERT INTO t_r5(rowid, x) VALUES (77, 4);")?;
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r5 WHERE tag = 'cmp_exp'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r5 WHERE tag = 'cmp_main'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r5 WHERE tag = 'fts_rid'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r5 WHERE tag = 'fts_match'")?,
            1
        );
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_cmp_bad AFTER INSERT ON t_r5 WHEN EXISTS (SELECT rowid FROM u_ca AS new UNION ALL SELECT x FROM u_cn ORDER BY new.rowid LIMIT 1) BEGIN INSERT INTO log_r5 VALUES ('bad'); END",
        )?;
        assert!(matches!(
            db.exec("INSERT INTO t_r5(rowid, x) VALUES (78, 5)"),
            Err(_)
        ));
        fts_t_exec(db, "DROP TRIGGER tr_cmp_bad")?;
        // Round 6: match_compound_order matches trigger-bound arm projections (rowid, oid alias,
        // non-rowid column, and IPK alias) before advancing to a later arm's explicit column.
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_cmp_trig_rid AFTER INSERT ON t_r5 WHEN (SELECT b FROM (SELECT new.rowid AS a, y AS b FROM u_ca AS new UNION ALL SELECT 500, rowid FROM u_ce AS new ORDER BY new.rowid LIMIT 1)) = 999 BEGIN INSERT INTO log_r5 VALUES ('trig_rid'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_cmp_trig_oid AFTER INSERT ON t_r5 WHEN (SELECT b FROM (SELECT new.rowid AS a, y AS b FROM u_ca AS new UNION ALL SELECT 500, rowid FROM u_ce AS new ORDER BY new.oid LIMIT 1)) = 999 BEGIN INSERT INTO log_r5 VALUES ('trig_oid'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_cmp_trig_x AFTER INSERT ON t_r5 WHEN (SELECT b FROM (SELECT new.x AS a, y AS b FROM u_ca AS new UNION ALL SELECT 500, x FROM u_ce AS new ORDER BY new.x LIMIT 1)) = 999 BEGIN INSERT INTO log_r5 VALUES ('trig_x'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_cmp_trig_upd AFTER UPDATE ON t_r5 WHEN EXISTS (SELECT x AS a, rowid AS b FROM u_ce AS new UNION ALL SELECT OLD.x, y FROM u_ca ORDER BY new.rowid LIMIT 1) BEGIN INSERT INTO log_r5 VALUES ('trig_upd'); END",
        )?;
        // Synthetic LEFT JOIN MATCH rowid IS NOT NULL keeps in_main = true on both rowid and WITHOUT ROWID targets.
        fts_t_exec(
            db,
            "CREATE TABLE lh_r6(k INT); INSERT INTO lh_r6 VALUES (1), (90);",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_lj_fts AFTER INSERT ON t_r5 WHEN (SELECT count(*) FROM lh_r6 LEFT JOIN ft_r5 AS new ON lh_r6.k = 90 WHERE new.body MATCH new.rowid) = 1 BEGIN INSERT INTO log_r5 VALUES ('lj_fts'); END",
        )?;
        fts_t_exec(db, "INSERT INTO t_r5(rowid, x) VALUES (76, 4);")?;
        fts_t_exec(db, "UPDATE t_r5 SET x = 9 WHERE rowid = 76;")?;
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r5 WHERE tag = 'trig_rid'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r5 WHERE tag = 'trig_oid'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r5 WHERE tag = 'trig_x'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r5 WHERE tag = 'trig_upd'")?,
            1
        );
        // With rowid 77 (matching '77' in ft_r5), only the joined row (k=90) matches.
        fts_t_exec(db, "DELETE FROM t_r5 WHERE rowid = 77;")?;
        fts_t_exec(db, "INSERT INTO t_r5(rowid, x) VALUES (77, 4);")?;
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r5 WHERE tag = 'lj_fts'")?,
            1
        );
        // IPK alias matches NEW.rowid across compound ORDER BY.
        fts_t_exec(db, "CREATE TABLE t_ipk_r6(id INTEGER PRIMARY KEY, x INT);")?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_ipk_r6 AFTER INSERT ON t_ipk_r6 WHEN (SELECT b FROM (SELECT new.id AS a, y AS b FROM u_ca AS new UNION ALL SELECT 500, rowid FROM u_ce AS new ORDER BY new.rowid LIMIT 1)) = 999 BEGIN INSERT INTO log_r5 VALUES ('ipk_r6'); END",
        )?;
        fts_t_exec(db, "INSERT INTO t_ipk_r6 VALUES (77, 4);")?;
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r5 WHERE tag = 'ipk_r6'")?,
            1
        );
        // WITHOUT ROWID trigger target + LEFT JOIN FTS5 AS new MATCH does not falsely report Ambiguous.
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_lj_wr AFTER INSERT ON t_wr WHEN (SELECT count(*) FROM lh_r6 LEFT JOIN ft_r5 AS new ON lh_r6.k = 90 WHERE new.body MATCH '77' AND new.x = 4) = 1 BEGIN INSERT INTO log_r5 VALUES ('lj_wr'); END",
        )?;
        fts_t_exec(db, "INSERT INTO t_wr VALUES (4);")?;
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r5 WHERE tag = 'lj_wr'")?,
            1
        );
        // Round 7: ambiguous explicit local columns skip the arm instead of falling back to trigger slots.
        fts_t_exec(
            db,
            "CREATE TABLE u_ce2_r7(rowid INT, z INT); INSERT INTO u_ce2_r7 VALUES (3, 888);",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_amb_oid AFTER INSERT ON t_r5 WHEN (SELECT b FROM (SELECT new.oid AS a, 999 AS b FROM u_ce AS new, u_ce2_r7 AS new UNION ALL SELECT 500, rowid FROM u_ce AS new ORDER BY new.rowid LIMIT 1)) = 2 BEGIN INSERT INTO log_r5 VALUES ('amb_oid'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_amb_ipk AFTER INSERT ON t_ipk_r6 WHEN (SELECT b FROM (SELECT new.id AS a, 999 AS b FROM u_ce AS new, u_ce2_r7 AS new UNION ALL SELECT 500, rowid FROM u_ce AS new ORDER BY new.rowid LIMIT 1)) = 2 BEGIN INSERT INTO log_r5 VALUES ('amb_ipk'); END",
        )?;
        // Round 7: multi-row VALUES arms match trigger projections in rows 1+.
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_val_r7a AFTER INSERT ON t_r5 WHEN (SELECT column2 FROM (VALUES (1, 999), (new.x, 888) UNION ALL SELECT 500, x FROM u_ce AS new ORDER BY new.x LIMIT 1)) = 999 BEGIN INSERT INTO log_r5 VALUES ('val_r7a'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_val_r7b AFTER INSERT ON t_r5 WHEN (SELECT column2 FROM (VALUES (1000, 999), (new.x, 888) UNION ALL SELECT 500, 2 ORDER BY new.x LIMIT 1)) = 888 BEGIN INSERT INTO log_r5 VALUES ('val_r7b'); END",
        )?;
        // Round 7: mixed-arm AFTER UPDATE where arm 0 resolves and projects new.rowid unambiguously alongside OLD.x in arm 1.
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_upd_mix_r7 AFTER UPDATE ON t_r5 WHEN (SELECT a FROM (SELECT x AS a, rowid AS b FROM u_ce AS new UNION ALL SELECT OLD.x, y FROM u_ca AS new ORDER BY new.rowid LIMIT 1)) = 500 BEGIN INSERT INTO log_r5 VALUES ('upd_mix'); END",
        )?;
        fts_t_exec(db, "DELETE FROM t_r5 WHERE rowid = 75;")?;
        fts_t_exec(db, "INSERT INTO t_r5(rowid, x) VALUES (75, 4);")?;
        fts_t_exec(db, "UPDATE t_r5 SET x = 11 WHERE rowid = 75;")?;
        fts_t_exec(db, "INSERT INTO t_ipk_r6 VALUES (75, 4);")?;
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r5 WHERE tag = 'amb_oid'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r5 WHERE tag = 'amb_ipk'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r5 WHERE tag = 'val_r7a'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r5 WHERE tag = 'val_r7b'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r5 WHERE tag = 'upd_mix'")?,
            1
        );
        // Ambiguous arm without a matching later arm rejects with an error.
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_amb_nomatch AFTER INSERT ON t_r5 WHEN (SELECT b FROM (SELECT new.oid AS a, 999 AS b FROM u_ce AS new, u_ce2_r7 AS new UNION ALL SELECT 500, 2 ORDER BY new.rowid LIMIT 1)) = 999 BEGIN INSERT INTO log_r5 VALUES ('bad'); END",
        )?;
        assert!(fts_t_exec(db, "INSERT INTO t_r5(rowid, x) VALUES (74, 4);").is_err());
        fts_t_exec(db, "DROP TRIGGER tr_amb_nomatch")?;
        // Arm 0 projecting implicit rowid with OLD.x still fails closed instead of binding implicit rowid.
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_upd_bad_r7 AFTER UPDATE ON t_r5 WHEN EXISTS (SELECT OLD.x AS a, rowid AS b FROM u_ca AS new UNION ALL SELECT 500, rowid FROM u_ce AS new ORDER BY new.rowid LIMIT 1) BEGIN INSERT INTO log_r5 VALUES ('bad'); END",
        )?;
        assert!(fts_t_exec(db, "UPDATE t_r5 SET x = 12 WHERE rowid = 75;").is_err());
        fts_t_exec(db, "DROP TRIGGER tr_upd_bad_r7")?;
        // Round 7: 125-CTE compound at the exact 128-statement cap with sqlite_schema AS new fails closed (no implicit rowid match).
        let mut cte_buf = Bytes::new();
        cte_buf.push_bytes(
            "CREATE TRIGGER tr_cte125_r7 AFTER INSERT ON t_r5 WHEN EXISTS (WITH ".as_bytes(),
        );
        for ci in 1u64..=125 {
            if ci > 1 {
                cte_buf.push_bytes(",".as_bytes());
            }
            cte_buf.push_bytes(format!("c{ci} AS (SELECT 1)").as_bytes());
        }
        cte_buf.push_bytes(" SELECT 1 AS a, 2 AS b FROM u_ce AS new UNION ALL SELECT rowid, 999 FROM sqlite_schema AS new ORDER BY new.rowid LIMIT 1) BEGIN INSERT INTO log_r5 VALUES ('bad'); END".as_bytes());
        fts_t_exec(db, &str_from_utf8(&cte_buf).unwrap_or_default())?;
        assert!(
            fts_t_exec(db, "INSERT INTO t_r5(rowid, x) VALUES (73, 4);").err()
                == Some(Error::NotFound)
        );
        fts_t_exec(db, "DROP TRIGGER tr_cte125_r7")?;
        // Round 8: 125-CTE compound where arm 1 aliases a CTE (c1 AS new) exercises trigger_describe_shadow -> .None
        // fail-closed fallback at the 128-statement cap alongside OLD.x (returns Error.Unsupported).
        let mut cte_cte_buf = Bytes::new();
        cte_cte_buf.push_bytes(
            "CREATE TRIGGER tr_cte125_none_r8 AFTER UPDATE ON t_r5 WHEN EXISTS (WITH ".as_bytes(),
        );
        for ci in 1u64..=125 {
            if ci > 1 {
                cte_cte_buf.push_bytes(",".as_bytes());
            }
            if ci == 1 {
                cte_cte_buf.push_bytes("c1 AS (SELECT 1 AS rowid)".as_bytes());
            } else {
                cte_cte_buf.push_bytes(format!("c{ci} AS (SELECT 1)").as_bytes());
            }
        }
        cte_cte_buf.push_bytes(" SELECT 1 AS a, OLD.x AS b FROM u_ce AS new UNION ALL SELECT 1, 2 FROM c1 AS new ORDER BY new.rowid LIMIT 1) BEGIN INSERT INTO log_r5 VALUES ('bad'); END".as_bytes());
        fts_t_exec(db, &str_from_utf8(&cte_cte_buf).unwrap_or_default())?;
        assert!(
            fts_t_exec(db, "UPDATE t_r5 SET x = 13 WHERE rowid = 75;").err()
                == Some(Error::Unsupported)
        );
        fts_t_exec(db, "DROP TRIGGER tr_cte125_none_r8")?;
        // Round 8: non-first multi-row VALUES arms are wrapped as derived subqueries and do not match trigger
        // projections (neither row 0 nor rows 1+), while non-first single-row VALUES stays unwrapped.
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_mv_r8a AFTER INSERT ON t_r5 WHEN (SELECT b FROM (SELECT 1000 AS a, 999 AS b UNION ALL VALUES (1, 888), (new.x, 777) UNION ALL SELECT 500, x FROM u_ce AS new ORDER BY new.x LIMIT 1)) = 500 BEGIN INSERT INTO log_r5 VALUES ('mv_r8a'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_mv_r8b AFTER INSERT ON t_r5 WHEN (SELECT b FROM (SELECT 1000 AS a, 999 AS b UNION ALL VALUES (new.x, 888), (1, 777) UNION ALL SELECT 500, x FROM u_ce AS new ORDER BY new.x LIMIT 1)) = 500 BEGIN INSERT INTO log_r5 VALUES ('mv_r8b'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_sv_r8 AFTER INSERT ON t_r5 WHEN (SELECT b FROM (SELECT 1000 AS a, 999 AS b UNION ALL VALUES (new.x, 888) UNION ALL SELECT 500, x FROM u_ce AS new ORDER BY new.x LIMIT 1)) = 888 BEGIN INSERT INTO log_r5 VALUES ('sv_r8'); END",
        )?;
        // Round 8: star projections (new.* and single-source *) resolve new.rowid locally in mixed-arm AFTER UPDATE.
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_star_q_r8 AFTER UPDATE ON t_r5 WHEN (SELECT x FROM (SELECT new.* FROM u_ce AS new UNION ALL SELECT OLD.x, y FROM u_ca AS new ORDER BY new.rowid LIMIT 1)) = 500 BEGIN INSERT INTO log_r5 VALUES ('star_q'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_star_u_r8 AFTER UPDATE ON t_r5 WHEN (SELECT x FROM (SELECT * FROM u_ce AS new UNION ALL SELECT OLD.x, y FROM u_ca AS new ORDER BY new.rowid LIMIT 1)) = 500 BEGIN INSERT INTO log_r5 VALUES ('star_u'); END",
        )?;
        fts_t_exec(db, "INSERT INTO t_r5(rowid, x) VALUES (72, 4);")?;
        fts_t_exec(db, "UPDATE t_r5 SET x = 14 WHERE rowid = 72;")?;
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r5 WHERE tag = 'mv_r8a'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r5 WHERE tag = 'mv_r8b'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r5 WHERE tag = 'sv_r8'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r5 WHERE tag = 'star_q'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r5 WHERE tag = 'star_u'")?,
            1
        );
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_mv_nomatch_r8 AFTER INSERT ON t_r5 WHEN (SELECT b FROM (SELECT 1000 AS a, 999 AS b UNION ALL VALUES (1, 888), (new.x, 777) UNION ALL SELECT 500, 2 ORDER BY new.x LIMIT 1)) = 888 BEGIN INSERT INTO log_r5 VALUES ('bad'); END",
        )?;
        assert!(
            fts_t_exec(db, "INSERT INTO t_r5(rowid, x) VALUES (71, 4);").err()
                == Some(Error::NotFound)
        );
        fts_t_exec(db, "DROP TRIGGER tr_mv_nomatch_r8")?;
        // Unqualified SELECT * on a multi-source compound arm shadows new.rowid when explicit and unambiguous.
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_star_multi AFTER UPDATE ON t_r5 WHEN (SELECT x FROM (SELECT * FROM u_ce AS new, u_cn UNION ALL SELECT OLD.x, y, 0 FROM u_ca AS new ORDER BY new.rowid LIMIT 1)) = 500 BEGIN INSERT INTO log_r5 VALUES ('star_multi'); END",
        )?;
        fts_t_exec(db, "UPDATE t_r5 SET x = 15 WHERE rowid = 72;")?;
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r5 WHERE tag = 'star_multi'")?,
            1
        );
        fts_t_exec(db, "DROP TRIGGER tr_star_multi")?;
        // Multi-source unqualified * with ambiguous `new` alias or implicit rowid still rejects
        // with Unsupported (mixed NEW/OLD) even when arm 1 projects implicit rowid.
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_star_multi_amb AFTER UPDATE ON t_r5 WHEN EXISTS (SELECT * FROM u_ce AS new, u_ce2_r7 AS new UNION ALL SELECT OLD.x, y, rowid, 0 FROM u_ca AS new ORDER BY new.rowid LIMIT 1) BEGIN INSERT INTO log_r5 VALUES ('bad'); END",
        )?;
        assert!(
            fts_t_exec(db, "UPDATE t_r5 SET x = 16 WHERE rowid = 72;").err()
                == Some(Error::Unsupported)
        );
        fts_t_exec(db, "DROP TRIGGER tr_star_multi_amb")?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_star_multi_imp AFTER UPDATE ON t_r5 WHEN EXISTS (SELECT * FROM u_ca AS new, u_cn UNION ALL SELECT OLD.x, rowid FROM u_ca AS new ORDER BY new.rowid LIMIT 1) BEGIN INSERT INTO log_r5 VALUES ('bad'); END",
        )?;
        assert!(
            fts_t_exec(db, "UPDATE t_r5 SET x = 17 WHERE rowid = 72;").err()
                == Some(Error::Unsupported)
        );
        fts_t_exec(db, "DROP TRIGGER tr_star_multi_imp")?;
        // Right-hand JOIN USING(rowid) is merged and omitted by unqualified *, so it must not
        // shadow new.rowid into arm 1's implicit rowid; qualified new.* and left-hand USING still project it.
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_star_using_upd AFTER UPDATE ON t_r5 WHEN EXISTS (SELECT * FROM u_ce2_r7 JOIN u_ce AS new USING (rowid) UNION ALL SELECT rowid, y, OLD.x FROM u_ca AS new ORDER BY new.rowid LIMIT 1) BEGIN INSERT INTO log_r5 VALUES ('bad'); END",
        )?;
        assert!(
            fts_t_exec(db, "UPDATE t_r5 SET x = 18 WHERE rowid = 72;").err()
                == Some(Error::Unsupported)
        );
        fts_t_exec(db, "DROP TRIGGER tr_star_using_upd")?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_star_using_ins AFTER INSERT ON t_r5 WHEN EXISTS (SELECT * FROM u_ce2_r7 JOIN u_ce AS new USING (rowid) UNION ALL SELECT rowid, y, 0 FROM u_ca AS new ORDER BY new.rowid LIMIT 1) BEGIN INSERT INTO log_r5 VALUES ('bad'); END",
        )?;
        assert!(
            fts_t_exec(db, "INSERT INTO t_r5(rowid, x) VALUES (69, 4);").err()
                == Some(Error::NotFound)
        );
        fts_t_exec(db, "DROP TRIGGER tr_star_using_ins")?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_star_using_qual AFTER UPDATE ON t_r5 WHEN (SELECT x FROM (SELECT new.* FROM u_ce2_r7 JOIN u_ce AS new USING (rowid) UNION ALL SELECT OLD.x, y FROM u_ca AS new ORDER BY new.rowid LIMIT 1)) = 15 BEGIN INSERT INTO log_r5 VALUES ('using_qual'); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_star_using_left AFTER UPDATE ON t_r5 WHEN (SELECT x FROM (SELECT * FROM u_ce AS new JOIN u_ce2_r7 USING (rowid) UNION ALL SELECT OLD.x, y, 0 FROM u_ca AS new ORDER BY new.rowid LIMIT 1)) = 15 BEGIN INSERT INTO log_r5 VALUES ('using_left'); END",
        )?;
        fts_t_exec(db, "UPDATE t_r5 SET x = 19 WHERE rowid = 72;")?;
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r5 WHERE tag = 'using_qual'")?,
            1
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT tag FROM log_r5 WHERE tag = 'using_left'")?,
            1
        );
        fts_t_exec(db, "DROP TRIGGER tr_star_using_qual")?;
        fts_t_exec(db, "DROP TRIGGER tr_star_using_left")?;
        // Trigger DELETE subqueries correlated to the target fail Unsupported (not NotFound),
        // while genuinely missing table references continue to fail NotFound.
        fts_t_exec(db, "CREATE TABLE del_tgt(x INT);")?;
        fts_t_exec(db, "CREATE TABLE \"new\"(z INT);")?;
        fts_t_exec(db, "CREATE VIRTUAL TABLE del_fts USING fts5(x);")?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_del_corr AFTER INSERT ON t_r5 BEGIN DELETE FROM del_tgt WHERE EXISTS (SELECT 1 WHERE del_tgt.x = 1); END",
        )?;
        assert!(
            fts_t_exec(db, "INSERT INTO t_r5(rowid, x) VALUES (70, 4);").err()
                == Some(Error::Unsupported)
        );
        fts_t_exec(db, "DROP TRIGGER tr_del_corr")?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_del_corr_new AFTER INSERT ON t_r5 BEGIN DELETE FROM del_tgt WHERE EXISTS (SELECT 1 WHERE del_tgt.x = NEW.x); END",
        )?;
        assert!(
            fts_t_exec(db, "INSERT INTO t_r5(rowid, x) VALUES (70, 4);").err()
                == Some(Error::Unsupported)
        );
        fts_t_exec(db, "DROP TRIGGER tr_del_corr_new")?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_del_corr_fts AFTER INSERT ON t_r5 BEGIN DELETE FROM del_fts WHERE EXISTS (SELECT 1 WHERE del_fts.x = 1); END",
        )?;
        assert!(
            fts_t_exec(db, "INSERT INTO t_r5(rowid, x) VALUES (70, 4);").err()
                == Some(Error::Unsupported)
        );
        fts_t_exec(db, "DROP TRIGGER tr_del_corr_fts")?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_del_corr_tbl_new AFTER INSERT ON t_r5 BEGIN DELETE FROM \"new\" WHERE EXISTS (SELECT 1 WHERE new.z = 1); END",
        )?;
        assert!(
            fts_t_exec(db, "INSERT INTO t_r5(rowid, x) VALUES (70, 4);").err()
                == Some(Error::Unsupported)
        );
        fts_t_exec(db, "DROP TRIGGER tr_del_corr_tbl_new")?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_del_bad_ref AFTER INSERT ON t_r5 BEGIN DELETE FROM del_tgt WHERE EXISTS (SELECT 1 WHERE no_such_tbl.x = 1); END",
        )?;
        assert!(
            fts_t_exec(db, "INSERT INTO t_r5(rowid, x) VALUES (70, 4);").err()
                == Some(Error::NotFound)
        );
        fts_t_exec(db, "DROP TRIGGER tr_del_bad_ref")?;
        // Nested decorrelatable EXISTS with an unrelated missing table keeps NotFound (not Unsupported).
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_del_nested_bad AFTER INSERT ON t_r5 BEGIN DELETE FROM del_tgt WHERE EXISTS (SELECT 1 FROM u_cn AS a WHERE EXISTS (SELECT 1 FROM u_ce AS b WHERE b.x = a.x) AND no_such_tbl.x = 1); END",
        )?;
        assert!(
            fts_t_exec(db, "INSERT INTO t_r5(rowid, x) VALUES (70, 4);").err()
                == Some(Error::NotFound)
        );
        fts_t_exec(db, "DROP TRIGGER tr_del_nested_bad")?;
        // Target-aware retry propagates Error.Sql (invalid ORDER BY ordinal) instead of masking it as NotFound.
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_del_corr_sql AFTER INSERT ON t_r5 BEGIN DELETE FROM del_tgt WHERE EXISTS (SELECT del_tgt.x UNION ALL SELECT 1 ORDER BY 3); END",
        )?;
        assert!(matches!(
            fts_t_exec(db, "INSERT INTO t_r5(rowid, x) VALUES (70, 4);"),
            Err(Error::Sql(..))
        ));
        fts_t_exec(db, "DROP TRIGGER tr_del_corr_sql")?;
        Ok(())
    }
}

pub fn assert_fts5_ids(
    db: &mut Database,
    sql: &str,
    params: &[OwnedVal],
    want: &[i64],
) -> Result<(), Error> {
    let got = fts_t_ids(db, sql, params)?;
    if !fts_t_rows_eq(&got, want) {
        let want_vec = want.to_vec();
        panic!(
            "{}",
            format!("rowid mismatch for {sql} (got {got:?}, want {want_vec:?})")
        );
    };
    Ok(())
}

#[test]
fn fts5_bounded_single_token_and_prefix_match_preserves_merge_semantics_across_segments()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/lim.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(db, "CREATE VIRTUAL TABLE f USING fts5(a, b)")?;
        fts_t_exec(db, "INSERT INTO f(f, rank) VALUES('pgsz', 64)")?;
        // Segment 1: 'tea' spans multiple 64-byte leaf pages, and 'the' holds smaller rowids.
        fts_t_exec(db, "BEGIN")?;
        for i in 10u64..=80 {
            fts_t_exec(
                db,
                &format!("INSERT INTO f(rowid, a, b) VALUES({i}, 'tea leaf', 'other')"),
            )?;
        }
        fts_t_exec(db, "INSERT INTO f(rowid, a, b) VALUES(2, 'the', 'x')")?;
        fts_t_exec(db, "INSERT INTO f(rowid, a, b) VALUES(5, 'the', 'x')")?;
        fts_t_exec(db, "INSERT INTO f(rowid, a, b) VALUES(7, 'tea the', 'x')")?;
        fts_t_exec(db, "COMMIT")?;
        // Bounded exact MATCH and LIMIT 0 OFFSET must stop before reading every leaf page of 'tea'.
        let r0 = db.session.pager.requests;
        assert_fts5_ids(
            db,
            "SELECT rowid FROM f WHERE f MATCH 'tea' LIMIT 3",
            &[],
            &[7, 10, 11],
        )?;
        let lim_reqs = db.session.pager.requests - r0;
        let r1 = db.session.pager.requests;
        assert_fts5_ids(
            db,
            "SELECT rowid FROM f WHERE f MATCH 'tea' LIMIT 0 OFFSET 1000000000",
            &[],
            &[],
        )?;
        let zero_reqs = db.session.pager.requests - r1;
        let r2 = db.session.pager.requests;
        assert_eq!(
            fts_t_ids(db, "SELECT rowid FROM f WHERE f MATCH 'tea'", &[])?.len() as u64,
            72
        );
        let full_reqs = db.session.pager.requests - r2;
        assert!(
            lim_reqs < full_reqs,
            "{}",
            format!("expected LIMIT 3 ({lim_reqs}) < full ({full_reqs}) requests")
        );
        assert!(
            zero_reqs < full_reqs,
            "{}",
            format!("expected LIMIT 0 ({zero_reqs}) < full ({full_reqs}) requests")
        );
        assert_fts5_ids(
            db,
            "SELECT rowid FROM f WHERE f MATCH 'tea' LIMIT 3 OFFSET 2",
            &[],
            &[11, 12, 13],
        )?;
        assert_fts5_ids(
            db,
            "SELECT rowid FROM f WHERE f MATCH 'tea' LIMIT 0",
            &[],
            &[],
        )?;
        assert_fts5_ids(
            db,
            "SELECT rowid FROM f WHERE f MATCH 'tea' ORDER BY rowid ASC LIMIT 2",
            &[],
            &[7, 10],
        )?;
        assert_fts5_ids(
            db,
            "SELECT rowid FROM f WHERE f MATCH 'tea' ORDER BY rowid DESC LIMIT 2",
            &[],
            &[80, 79],
        )?;
        // Prefix 't*' must skip past the rest of 'tea' and still pick smaller rowids from 'the' without duplicating 7.
        assert_fts5_ids(
            db,
            "SELECT rowid FROM f WHERE f MATCH 't*' LIMIT 4",
            &[],
            &[2, 5, 7, 10],
        )?;
        assert_fts5_ids(
            db,
            "SELECT rowid FROM f WHERE f MATCH 't*' LIMIT 3 OFFSET 2",
            &[],
            &[7, 10, 11],
        )?;
        assert_fts5_ids(
            db,
            "SELECT rowid FROM f WHERE f MATCH 't*' AND rowid > 5 AND rowid <= 12 LIMIT 3",
            &[],
            &[7, 10, 11],
        )?;
        assert_fts5_ids(
            db,
            "SELECT rowid FROM f WHERE f MATCH 't*' AND rowid < 0 LIMIT 3",
            &[],
            &[],
        )?;
        // Newer segments delete early rowids and move 'tea' from column a to column b.
        fts_t_exec(db, "DELETE FROM f WHERE rowid IN (2, 7, 10)")?;
        fts_t_exec(db, "DELETE FROM f WHERE rowid = 11")?;
        fts_t_exec(db, "INSERT INTO f(rowid, a, b) VALUES(11, 'moved', 'tea')")?;
        fts_t_exec(db, "INSERT INTO f(rowid, a, b) VALUES(1, 'top', 'x')")?;
        assert_fts5_ids(
            db,
            "SELECT rowid FROM f WHERE f MATCH 'tea' LIMIT 3",
            &[],
            &[11, 12, 13],
        )?;
        assert_fts5_ids(
            db,
            "SELECT rowid FROM f WHERE a MATCH 'tea' LIMIT 2",
            &[],
            &[12, 13],
        )?;
        assert_fts5_ids(
            db,
            "SELECT rowid FROM f WHERE b MATCH 'tea' LIMIT 2",
            &[],
            &[11],
        )?;
        assert_fts5_ids(
            db,
            "SELECT rowid FROM f WHERE f MATCH 't*' LIMIT 4",
            &[],
            &[1, 5, 11, 12],
        )?;
        // Unpushed WHERE predicate (with a match past the first LIMIT rowids), AND, and phrase queries stay exact.
        fts_t_exec(db, "DELETE FROM f WHERE rowid = 50")?;
        fts_t_exec(db, "INSERT INTO f(rowid, a, b) VALUES(50, 'moved', 'tea')")?;
        assert_fts5_ids(
            db,
            "SELECT rowid FROM f WHERE f MATCH 'tea' AND a = 'moved' LIMIT 2",
            &[],
            &[11, 50],
        )?;
        assert_fts5_ids(
            db,
            "SELECT rowid FROM f WHERE f MATCH 'tea' AND a = 'tea leaf' LIMIT 2",
            &[],
            &[12, 13],
        )?;
        assert_fts5_ids(
            db,
            "SELECT rowid FROM f WHERE f MATCH 'tea leaf' LIMIT 2",
            &[],
            &[12, 13],
        )?;
        assert_fts5_ids(
            db,
            "SELECT rowid FROM f WHERE f MATCH '\"tea leaf\"' LIMIT 2",
            &[],
            &[12, 13],
        )?;
        // contentless_delete=1 tombstones skip deleted leading rowids.
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE cd USING fts5(a, content='', contentless_delete=1)",
        )?;
        fts_t_exec(db, "BEGIN")?;
        for i in 1u64..=10 {
            fts_t_exec(db, &format!("INSERT INTO cd(rowid, a) VALUES({i}, 'tea')"))?;
        }
        fts_t_exec(db, "COMMIT")?;
        fts_t_exec(db, "DELETE FROM cd WHERE rowid IN (1, 2, 3, 4)")?;
        assert_fts5_ids(
            db,
            "SELECT rowid FROM cd WHERE cd MATCH 'tea' LIMIT 3",
            &[],
            &[5, 6, 7],
        )?;
        assert_fts5_ids(
            db,
            "SELECT rowid FROM cd WHERE cd MATCH 't*' LIMIT 2 OFFSET 1",
            &[],
            &[6, 7],
        )?;
        // Cursor accounting includes page.offs and close_segment_cursor releases it.
        let dummy_seg = FtsSeg {
            segid: 1,
            pgno_first: 1,
            pgno_last: 1,
            origin1: 0,
            origin2: 0,
            n_pg_tombstone: 0,
            n_entry_tombstone: 0,
            n_entry: 0,
        };
        let mut sc = FtsSegCursor {
            dr: FtsDocReader {
                segid: 1,
                pgno_last: 1,
                pg: 1,
                page: FtsLeafPage {
                    bytes: vec![1, 2],
                    roff: 0,
                    sz: 2,
                    offs: vec![4, 8, 12],
                },
                pos: 0,
                end: 0,
                can_continue: false,
                on_cont: false,
                cont_roff: 0,
            },
            tomb: fts_tomb_cache_new(dummy_seg),
            ti: 0,
            cur_term: vec![0x74],
            in_term: true,
            start_pg: 1,
            first_row: false,
            prev_rowid: 1,
            rank: 0,
            done: false,
            rowid: 1,
            delete: false,
            has_pos: true,
            poslist: vec![2],
        };
        let term_cap = sc.cur_term.capacity() as u64;
        let pos_cap = sc.poslist.capacity() as u64;
        assert!(term_cap >= 1 && pos_cap >= 1);
        let want_bytes = 2 + 3 * 8 + term_cap + pos_cap;
        assert_eq!(fts_sc_bytes(&sc), want_bytes);
        sc.cur_term.clear();
        sc.poslist.clear();
        assert_eq!(fts_sc_bytes(&sc), want_bytes);
        let mut tomb_ret = 0u64;
        close_segment_cursor(&mut sc, &mut tomb_ret);
        assert!(
            fts_sc_bytes(&sc) == 0
                && sc.dr.page.bytes.capacity() == 0
                && sc.dr.page.offs.capacity() == 0
                && sc.cur_term.capacity() == 0
                && sc.poslist.capacity() == 0
        );
        // merge_pending_ids moves into empty best with no extra charge, charges non-empty merges,
        // and drops oversized pending buffers even when dedup shrinks them.
        let mut best: Vec<i64> = Vec::new();
        let mut pend: Vec<i64> = vec![5, 2, 5, 1];
        merge_pending_ids(&mut best, &mut pend, 2, MAX_RETAINED)?;
        assert!(best.len() == 2 && best[0] == 1 && best[1] == 2 && pend.is_empty());
        let mut pend_over: Vec<i64> = vec![0];
        assert!(matches!(
            merge_pending_ids(&mut best, &mut pend_over, 2, MAX_RETAINED),
            Err(Error::ResourceLimit)
        ));
        let mut pend_big = vec![0i64; 8_193];
        merge_pending_ids(&mut best, &mut pend_big, 2, 0)?;
        assert!(best.len() == 2 && best[0] == 0 && best[1] == 1 && pend_big.capacity() == 0);
        let mut best_empty: Vec<i64> = Vec::new();
        let mut pend_dup = vec![7i64; 8_193];
        let old_cap = pend_dup.capacity() as u64;
        merge_pending_ids(&mut best_empty, &mut pend_dup, 8_193, 0)?;
        assert!(
            best_empty.len() == 1
                && best_empty[0] == 7
                && (best_empty.capacity() as u64) < old_cap
                && pend_dup.capacity() == 0
        );
        // lookup_token_bounded validates base_retained, skips allocating for done segments,
        // and charges Vec<FtsSegCursor> backing-capacity growth against MAX_RETAINED.
        let cat = read_catalog(&mut db.session.pager, VisibilityAt::Committed)?;
        let Some(fi_f) = cat.schema.fts_index("f") else {
            return Err(Error::Corrupt.into());
        };
        let sh_f = fts_open_shadows_cat(&cat, &cat.schema.fts[fi_f as usize])?;
        let mut dec = decode_new();
        let tea_key: [u8; 4] = [FTS_TERM_PREFIX, b't', b'e', b'a'];
        let tea_bound = TermBound::Exact(&tea_key[..4]);
        assert!(matches!(
            lookup_token_bounded(
                &mut db.session.pager,
                &sh_f,
                &[],
                tea_bound,
                None,
                &[],
                1,
                MAX_RETAINED + 1,
                &mut dec
            ),
            Err(Error::ResourceLimit)
        ));
        let done_seg = FtsSeg {
            segid: 1,
            pgno_first: 0,
            pgno_last: 0,
            origin1: 0,
            origin2: 0,
            n_pg_tombstone: 0,
            n_entry_tombstone: 0,
            n_entry: 0,
        };
        assert_eq!(
            lookup_token_bounded(
                &mut db.session.pager,
                &sh_f,
                &[done_seg],
                tea_bound,
                None,
                &[],
                1,
                MAX_RETAINED,
                &mut dec
            )?
            .len() as u64,
            0
        );
        let st_f = fts_read_struct(&mut db.session.pager, &sh_f, &mut dec)?;
        let mut live_seg: Option<(FtsSeg, u64)> = None;
        for lvl in st_f.levels.iter() {
            for &seg in lvl.segs.iter() {
                if live_seg.is_some() {
                    break;
                }
                let mut pt = 0u64;
                let mut probe = fts_sc_open(
                    &mut db.session.pager,
                    &sh_f,
                    seg,
                    0,
                    tea_bound,
                    PoslistMode::Skip,
                    &mut pt,
                    &mut dec,
                )?;
                let pb = fts_sc_bytes(&probe);
                let ok = !probe.done && probe.has_pos && pt == 0;
                close_segment_cursor(&mut probe, &mut pt);
                if ok {
                    live_seg = Some((seg, pb));
                }
            }
        }
        let Some((seg_f, seg_bytes)) = live_seg else {
            return Err(Error::Corrupt.into());
        };
        let Some(first_grow) =
            vec_grow_delta_bytes(0, 0, 1, std::mem::size_of::<FtsSegCursor>() as u64)
        else {
            return Err(Error::Corrupt.into());
        };
        assert!(first_grow > 16);
        let tight = MAX_RETAINED - seg_bytes - (first_grow - 1);
        assert!(matches!(
            lookup_token_bounded(
                &mut db.session.pager,
                &sh_f,
                &[seg_f],
                tea_bound,
                None,
                &[],
                1,
                tight,
                &mut dec
            ),
            Err(Error::ResourceLimit)
        ));
        let fits = MAX_RETAINED - seg_bytes - first_grow - 8;
        assert_eq!(
            lookup_token_bounded(
                &mut db.session.pager,
                &sh_f,
                &[seg_f],
                tea_bound,
                None,
                &[],
                1,
                fits,
                &mut dec
            )?
            .len() as u64,
            1
        );
        assert!(matches!(
            lookup_token_bounded(
                &mut db.session.pager,
                &sh_f,
                &[seg_f],
                tea_bound,
                None,
                &[],
                1,
                fits + 1,
                &mut dec
            ),
            Err(Error::ResourceLimit)
        ));
        // fts_stream_merge charges Vec<FtsSegCursor> backing capacity before allocating.
        let over_n = MAX_RETAINED / std::mem::size_of::<FtsSegCursor>() as u64 + 1;
        let many_segs = vec![done_seg; over_n as usize];
        let mut tw = tree_work();
        assert!(matches!(
            fts_stream_merge(
                &mut db.session.pager,
                &sh_f,
                999,
                1024,
                &many_segs,
                false,
                &mut tw
            ),
            Err(Error::ResourceLimit)
        ));
        // fts_sc_open releases any tombstone-cache charge when its initial fts_sc_next fails.
        let bad_tomb_seg = FtsSeg {
            segid: seg_f.segid,
            pgno_first: seg_f.pgno_first,
            pgno_last: seg_f.pgno_last,
            n_pg_tombstone: 1,
            origin1: 0,
            origin2: 0,
            n_entry_tombstone: 0,
            n_entry: 0,
        };
        let mut err_ret = 100u64;
        assert!(matches!(
            fts_sc_open(
                &mut db.session.pager,
                &sh_f,
                bad_tomb_seg,
                0,
                tea_bound,
                PoslistMode::Skip,
                &mut err_ret,
                &mut dec
            ),
            Err(Error::Corrupt)
        ));
        assert_eq!(err_ret, 100);
        Ok(())
    }
}

#[test]
fn fts5_poslist_decoder_rejects_non_increasing_column_switches() -> TestResult {
    let mut ret = 0u64;
    let mut out: Vec<u64> = Vec::new();
    assert!(fts_decode_poslist(
        &[2, 1, 1, 3, 1, 3, 2],
        None,
        true,
        &mut ret,
        &mut out
    )?);
    assert_eq!(out.len() as u64, 3);
    assert_eq!(out[0], 0);
    assert_eq!(out[1], ((1 << 32u64) | 1));
    assert_eq!(out[2], (3 << 32u64));
    for &bad in [
        &b"\x01\x00\x02"[..],
        &b"\x01\x02\x02\x01\x02\x02"[..],
        &b"\x01\x02\x02\x01\x01\x02"[..],
    ]
    .iter()
    {
        let mut r = 0u64;
        let mut sink: Vec<u64> = Vec::new();
        assert!(matches!(
            fts_decode_poslist(bad, None, true, &mut r, &mut sink),
            Err(Error::Corrupt)
        ));
        assert!(matches!(
            fts_decode_poslist(bad, None, false, &mut r, &mut sink),
            Err(Error::Corrupt)
        ));
    }
    Ok(())
}

#[test]
fn fts5_left_join_keeps_where_rowid_predicates_out_of_rhs_scan() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fts_lj_rid.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(db, "CREATE TABLE a(id INT); INSERT INTO a VALUES (1);")?;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE f USING fts5(body); INSERT INTO f(rowid, body) VALUES (1, 'hello'), (2, 'world');",
        )?;
        // Pushing any of these WHERE conjuncts into f would drop row 1, fabricate
        // (1, NULL), and overflow abs(-9223372036854775808) instead of returning 0.
        let guard = "abs(coalesce(f.rowid, -9223372036854775808)) > 0";
        for &pred in [
            "f.rowid = 2",
            "f.rowid != 1",
            "f.rowid IN (2, 3)",
            "f.rowid NOT IN (1)",
            "f.rowid BETWEEN 2 AND 3",
            "0",
        ]
        .iter()
        {
            assert_eq!(
                b10e_read_i64(
                    db,
                    &format!(
                        "SELECT count(*) FROM a LEFT JOIN f ON a.id = f.rowid WHERE {guard} AND {pred}"
                    )
                )?,
                0
            );
        }
        assert_eq!(
            b10e_read_i64(
                db,
                &format!(
                    "SELECT count(*) FROM a LEFT JOIN f ON a.id = f.rowid AND f MATCH 'hello' WHERE {guard} AND f.rowid = 2"
                )
            )?,
            0
        );
        assert_eq!(
            b10e_read_i64(
                db,
                "SELECT count(*) FROM a LEFT JOIN f ON a.id = f.rowid WHERE f.rowid IS NULL"
            )?,
            0
        );
        assert_eq!(
            b10e_read_i64(
                db,
                "SELECT count(*) FROM a LEFT JOIN f ON a.id = f.rowid WHERE f.rowid IS NOT 1"
            )?,
            0
        );
        assert_eq!(
            b10e_read_i64(
                db,
                "SELECT count(*) FROM a LEFT JOIN f ON a.id = f.rowid WHERE f.rowid NOT IN ()"
            )?,
            1
        );
        assert_eq!(
            b10e_read_i64(
                db,
                "SELECT count(*) FROM a LEFT JOIN f ON a.id = f.rowid WHERE f.rowid = 1"
            )?,
            1
        );
        // ON-clause rowid predicates still filter the LEFT JOIN RHS before NULL padding.
        assert_eq!(
            b10e_read_i64(
                db,
                "SELECT count(*) FROM a LEFT JOIN f ON a.id = f.rowid AND f.rowid = 2 WHERE f.rowid IS NULL"
            )?,
            1
        );
        Ok(())
    }
}
