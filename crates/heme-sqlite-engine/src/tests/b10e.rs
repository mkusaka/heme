use super::*;

// B10e: PRAGMA trusted_schema parity with SQLite 3.55.0 (default ON, boolean
// parsing, schema-object safety audit, read-only & in-transaction toggles) and
// locked refusal of PRAGMA temp_store = MEMORY.
pub fn b10e_read_i64(db: &mut Database, sql: &str) -> Result<i64, Error> {
    let mut st = db.prepare(sql)?;
    let res = 'try_1: {
        if (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        }) != StepResult::Row
        {
            break 'try_1 Err(Error::Corrupt);
        }
        let v = (match st.column(0) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        })
        .clone();
        if (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        }) != StepResult::Done
        {
            break 'try_1 Err(Error::Corrupt);
        }
        Ok(v)
    };
    checked_finish(st, db)?;
    match res {
        Ok(OwnedVal::Int(n)) => Ok(n),
        Ok(_) => Err(Error::Corrupt),
        Err(e) => Err(e),
    }
}

#[test]
fn b10e_pragma_trusted_schema_default_metadata_boolean_forms_and_invalid_inputs() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/ts.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        // Default is 1 (SQLITE_TRUSTED_SCHEMA=1 in SQLite 3.55.0).
        assert_eq!(b10e_read_i64(db, "PRAGMA trusted_schema")?, 1);
        assert_eq!(b10e_read_i64(db, "PRAGMA main.trusted_schema")?, 1);
        // Query metadata: 1 column named "trusted_schema", no disk write.
        let q = db.prepare("PRAGMA trusted_schema")?;
        let meta_ok = 'try_2: {
            assert_eq!(q.column_count(), 1);
            assert!(
                match q.column_name(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                } == b"trusted_schema"
            );
            Ok(true)
        };
        checked_finish(q, db)?;
        assert!(matches!(meta_ok, Ok(true)));
        // Setter returns 0 columns.
        let mut s = db.prepare("PRAGMA trusted_schema = OFF")?;
        let set_ok = 'try_3: {
            assert_eq!(s.column_count(), 0);
            assert!(
                (match s.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }) == StepResult::Done
            );
            Ok(true)
        };
        checked_finish(s, db)?;
        assert!(matches!(set_ok, Ok(true)));
        assert_eq!(b10e_read_i64(db, "PRAGMA trusted_schema")?, 0);
        // Boolean spellings matching SQLite 3.55.0 sqlite3GetBoolean.
        let cases: [(String, i64); 20] = [
            ("PRAGMA trusted_schema = ON".to_string(), 1),
            ("PRAGMA trusted_schema = OFF".to_string(), 0),
            ("PRAGMA trusted_schema = 1".to_string(), 1),
            ("PRAGMA trusted_schema = 0".to_string(), 0),
            ("PRAGMA trusted_schema = true".to_string(), 1),
            ("PRAGMA trusted_schema = false".to_string(), 0),
            ("PRAGMA trusted_schema = yes".to_string(), 1),
            ("PRAGMA trusted_schema = no".to_string(), 0),
            ("PRAGMA trusted_schema = 2".to_string(), 1),
            ("PRAGMA trusted_schema = -1".to_string(), 0),
            ("PRAGMA trusted_schema = +1".to_string(), 1),
            ("PRAGMA trusted_schema = -0".to_string(), 0),
            ("PRAGMA trusted_schema = 1.5".to_string(), 1),
            ("PRAGMA trusted_schema = 0x0".to_string(), 0),
            ("PRAGMA trusted_schema = 0x10".to_string(), 1),
            ("PRAGMA trusted_schema = 'off'".to_string(), 0),
            ("PRAGMA trusted_schema = 'on'".to_string(), 1),
            ("PRAGMA trusted_schema = bogus".to_string(), 0),
            ("PRAGMA trusted_schema(ON)".to_string(), 1),
            ("PRAGMA main.trusted_schema(0)".to_string(), 0),
        ];
        for pair in cases.iter() {
            let _ = db.exec(&pair.0)?;
            assert_eq!(b10e_read_i64(db, "PRAGMA trusted_schema")?, pair.1);
        }
        // NULL, trailing tokens, and unsupported schema prefix leave state intact.
        let _ = db.exec("PRAGMA trusted_schema = ON")?;
        assert!(matches!(
            db.exec("PRAGMA trusted_schema = NULL"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            db.exec("PRAGMA trusted_schema = OFF junk"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            db.exec("PRAGMA temp.trusted_schema"),
            Err(Error::Unsupported)
        ));
        assert_eq!(b10e_read_i64(db, "PRAGMA trusted_schema")?, 1);
        // Locked: temp_store = MEMORY stays refused.
        assert!(matches!(
            db.exec("PRAGMA temp_store = MEMORY"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("PRAGMA temp_store = 2"),
            Err(Error::Unsupported)
        ));
        assert_eq!(b10e_read_i64(db, "PRAGMA temp_store")?, 0);
        Ok(())
    }
}

#[test]
fn b10e_pragma_trusted_schema_works_in_transactions_on_readers_and_is_per_connection() -> TestResult
{
    {
        let _fs = MemRoot::new();

        {
            let w = Database::open_writer("/ts_tx.db", "/")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("CREATE TABLE t(a INT); INSERT INTO t VALUES(1);")?;
            // Toggles inside an explicit transaction and is not reverted by ROLLBACK.
            let _ =
                w.exec("BEGIN; PRAGMA defer_foreign_keys = ON; PRAGMA trusted_schema = OFF;")?;
            assert_eq!(b10e_read_i64(w, "PRAGMA trusted_schema")?, 0);
            assert_eq!(b10e_read_i64(w, "PRAGMA defer_foreign_keys")?, 1);
            let _ = w.exec("ROLLBACK;")?;
            assert_eq!(b10e_read_i64(w, "PRAGMA trusted_schema")?, 0);
            let _ = w.exec("BEGIN; PRAGMA trusted_schema = ON; COMMIT;")?;
            assert_eq!(b10e_read_i64(w, "PRAGMA trusted_schema")?, 1);
            let _ = w.exec("PRAGMA trusted_schema = OFF;")?;
        }
        // Setting is connection-local and resets to 1 on reopen.
        let r1 = Database::open("/ts_tx.db")?;
        let mut r1_scope = Scoped::new(r1, Database::close);
        let r1 = &mut *r1_scope;
        let r2 = Database::open("/ts_tx.db")?;
        let mut r2_scope = Scoped::new(r2, Database::close);
        let r2 = &mut *r2_scope;
        assert_eq!(b10e_read_i64(r1, "PRAGMA trusted_schema")?, 1);
        assert_eq!(b10e_read_i64(r2, "PRAGMA trusted_schema")?, 1);
        // Read-only connections can toggle independently without writing disk.
        let _ = r1.exec("PRAGMA trusted_schema = OFF")?;
        assert_eq!(b10e_read_i64(r1, "PRAGMA trusted_schema")?, 0);
        assert_eq!(b10e_read_i64(r2, "PRAGMA trusted_schema")?, 1);
        Ok(())
    }
}

#[test]
fn b10e_pragma_trusted_schema_off_allows_innocuous_schema_expressions_and_rejects_unsupported_non_innocuous_calls()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/ts_safe.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA trusted_schema = OFF;")?;
        let _ = db.exec("CREATE TABLE t(a INT, j TEXT CHECK(json_valid(j)));")?;
        let _ = db.exec("CREATE TABLE log(v TEXT);")?;
        let _ = db.exec("CREATE VIEW v AS SELECT sqlite_version(), changes(), total_changes(), last_insert_rowid(), soundex('Robert');")?;
        let _ = db.exec("CREATE TRIGGER tr AFTER INSERT ON t BEGIN INSERT INTO log VALUES(json_extract(NEW.j, '$.k') || ':' || datetime('2026-01-01')); END;")?;
        let _ = db.exec("INSERT INTO t VALUES(1, '{\"k\":\"ok\"}');")?;
        assert_eq!(b10e_read_i64(db, "SELECT count(*) FROM v")?, 1);
        assert_eq!(b10e_read_i64(db, "SELECT count(*) FROM log")?, 1);
        // SQLite non-INNOCUOUS / DIRECTONLY functions remain unsupported.
        assert!(matches!(
            db.exec("SELECT load_extension('x')"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("SELECT fts3_tokenizer('x')"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("SELECT geopoly_debug('x')"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("SELECT median(a) FROM t"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("SELECT bm25(a) FROM t"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("SELECT sqlite_log(1, 'x')"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            db.exec("SELECT percentile(a, 50) FROM t"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            db.exec("CREATE VIRTUAL TABLE vt USING fts5(x, prefix='2')"),
            Err(Error::Unsupported)
        ));
        Ok(())
    }
}
