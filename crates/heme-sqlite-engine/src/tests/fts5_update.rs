use super::*;

// FTS5 UPDATE tests for content-bearing (.Normal) virtual tables, verified
// against SQLite 3.55.0 behavior.
#[test]
fn fts5_update_on_content_bearing_table_reindexes_binds_params_and_tracks_counters() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_memory_rw()?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(db, "CREATE VIRTUAL TABLE f USING fts5(a, b)")?;
        fts_t_exec(db, "CREATE TABLE k(id INTEGER PRIMARY KEY)")?;
        fts_t_exec(
            db,
            "INSERT INTO f(rowid, a, b) VALUES (1, 'hello', 'keep'), (2, 'alpha', 'beta')",
        )?;
        fts_t_exec(db, "INSERT INTO k VALUES (50)")?;
        // Basic update reindexes old -> new, updates changes() and last_insert_rowid().
        fts_t_exec(db, "UPDATE f SET a = 'world' WHERE rowid = 1")?;
        assert_eq!(
            &*fts_t_str_at(db, "SELECT changes(), last_insert_rowid()", 0, 0)?,
            "1"
        );
        assert_eq!(&*fts_t_str_at(db, "SELECT last_insert_rowid()", 0, 0)?, "1");
        assert_eq!(
            &*fts_t_str_at(db, "SELECT a, b FROM f WHERE rowid = 1", 0, 0)?,
            "world"
        );
        assert_eq!(
            &*fts_t_str_at(db, "SELECT a, b FROM f WHERE rowid = 1", 0, 1)?,
            "keep"
        );
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM f WHERE f MATCH 'world'", &[])?,
            &[1]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM f WHERE f MATCH 'keep'", &[])?,
            &[1]
        ));
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM f WHERE f MATCH 'hello'")?,
            0
        );
        // Zero-row update sets changes() = 0 and leaves last_insert_rowid() untouched.
        fts_t_exec(db, "INSERT INTO k VALUES (60)")?;
        fts_t_exec(db, "UPDATE f SET a = 'nope' WHERE rowid = 999")?;
        assert_eq!(&*fts_t_str_at(db, "SELECT changes()", 0, 0)?, "0");
        assert_eq!(
            &*fts_t_str_at(db, "SELECT last_insert_rowid()", 0, 0)?,
            "60"
        );
        // Simultaneous SET reads pre-update values; duplicate target keeps rightmost.
        fts_t_exec(db, "UPDATE f SET a = a || '!', b = a WHERE rowid = 1")?;
        assert_eq!(
            &*fts_t_str_at(db, "SELECT a, b FROM f WHERE rowid = 1", 0, 0)?,
            "world!"
        );
        assert_eq!(
            &*fts_t_str_at(db, "SELECT a, b FROM f WHERE rowid = 1", 0, 1)?,
            "world"
        );
        fts_t_exec(
            db,
            "UPDATE OR ABORT f AS x SET a = 'first', a = 'second' WHERE x.rowid = 1",
        )?;
        assert_eq!(
            &*fts_t_str_at(db, "SELECT a FROM f WHERE rowid = 1", 0, 0)?,
            "second"
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM f WHERE f MATCH 'first'")?,
            0
        );
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM f WHERE f MATCH 'second'", &[])?,
            &[1]
        ));
        // Affinity stays NONE (NULL, integer, empty <-> tokenized).
        fts_t_exec(db, "UPDATE f SET a = NULL, b = '' WHERE rowid = 1")?;
        assert_eq!(
            &*fts_t_str_at(db, "SELECT typeof(a), b FROM f WHERE rowid = 1", 0, 0)?,
            "null"
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM f WHERE f MATCH 'second'")?,
            0
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM f WHERE f MATCH 'world'")?,
            0
        );
        fts_t_exec(db, "UPDATE f SET a = 42 WHERE rowid = 1")?;
        assert_eq!(
            &*fts_t_str_at(db, "SELECT typeof(a) FROM f WHERE rowid = 1", 0, 0)?,
            "integer"
        );
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM f WHERE f MATCH '42'", &[])?,
            &[1]
        ));
        // Writes to hidden command/rank columns are ignored (no config edit or delete).
        fts_t_exec(db, "UPDATE f SET f = 'pgsz', rank = 64 WHERE rowid = 1")?;
        assert_eq!(
            fts_t_row_count(db, "SELECT k FROM f_config WHERE k = 'pgsz'")?,
            0
        );
        fts_t_exec(db, "UPDATE f SET f = 'delete' WHERE rowid = 1")?;
        assert_eq!(
            &*fts_t_str_at(db, "SELECT a FROM f WHERE rowid = 1", 0, 0)?,
            "42"
        );
        // Multi-row UPDATE observes statement-start last_insert_rowid() on every row.
        fts_t_exec(db, "INSERT INTO k VALUES (77)")?;
        fts_t_exec(db, "UPDATE f SET a = last_insert_rowid()")?;
        assert_eq!(&*fts_t_str_at(db, "SELECT changes()", 0, 0)?, "2");
        assert_eq!(&*fts_t_str_at(db, "SELECT last_insert_rowid()", 0, 0)?, "2");
        assert_eq!(
            &*fts_t_str_at(db, "SELECT a FROM f WHERE rowid = 1", 0, 0)?,
            "77"
        );
        assert_eq!(
            &*fts_t_str_at(db, "SELECT a FROM f WHERE rowid = 2", 0, 0)?,
            "77"
        );
        // Prepared parameterized UPDATE reused across rows.
        let mut st = db.prepare("UPDATE f SET a = ?1 WHERE rowid = ?2")?;
        let res = 'try_1: {
            match st.bind(1, &OwnedVal::Text(b"gamma".to_vec())) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            assert!(matches!(
                match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
                StepResult::Done
            ));
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match st.bind(1, &OwnedVal::Text(b"delta".to_vec())) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            assert!(matches!(
                match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
                StepResult::Done
            ));
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = res {
            return Err(e.into());
        }
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM f WHERE f MATCH 'gamma'", &[])?,
            &[1]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM f WHERE f MATCH 'delta'", &[])?,
            &[2]
        ));
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM f WHERE f MATCH '77'")?,
            0
        );
        Ok(())
    }
}

#[test]
fn fts5_update_set_rowid_coercion_shifts_and_atomic_collision_rollback() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_memory_rw()?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(db, "CREATE VIRTUAL TABLE f USING fts5(a)")?;
        fts_t_exec(db, "INSERT INTO f(rowid, a) VALUES (1, 'one'), (2, 'two')")?;
        // Same-rowid and integer-text coercions (matching SQLite 3.55.0).
        fts_t_exec(db, "UPDATE f SET rowid = 1, a = 'same' WHERE rowid = 1")?;
        fts_t_exec(db, "UPDATE f SET rowid = ' 30 ' WHERE rowid = 1")?;
        assert_eq!(
            &*fts_t_str_at(db, "SELECT last_insert_rowid()", 0, 0)?,
            "30"
        );
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM f WHERE f MATCH 'same'", &[])?,
            &[30]
        ));
        fts_t_exec(db, "UPDATE f SET rowid = '+31' WHERE rowid = 30")?;
        fts_t_exec(db, "UPDATE f SET rowid = '-5' WHERE rowid = 31")?;
        fts_t_exec(db, "UPDATE f SET rowid = '007' WHERE rowid = -5")?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM f ORDER BY rowid", &[])?,
            &[2, 7]
        ));
        // Non-integer rowids fail with Mismatch (including 20.0 and '20.0').
        let bad_rowids = [
            "NULL",
            "'abc'",
            "20.0",
            "'20.0'",
            "20.5",
            "'1e2'",
            "X'01'",
            "''",
            "'9223372036854775808'",
        ];
        for &expr in bad_rowids.iter() {
            assert!(matches!(
                db.exec(&format!("UPDATE f SET rowid = {expr} WHERE rowid = 7")),
                Err(Error::Mismatch)
            ));
        }
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM f ORDER BY rowid", &[])?,
            &[2, 7]
        ));
        // Collision on direct move, upward shift, CASE swap, and partial multi-row IN roll back atomically.
        assert!(matches!(
            db.exec("UPDATE f SET rowid = 2 WHERE rowid = 7"),
            Err(Error::Constraint)
        ));
        fts_t_exec(
            db,
            "DELETE FROM f; INSERT INTO f(rowid, a) VALUES (1, 'one'), (3, 'three'), (4, 'four')",
        )?;
        assert!(matches!(
            db.exec("UPDATE f SET rowid = rowid + 1 WHERE rowid IN (1, 3)"),
            Err(Error::Constraint)
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM f ORDER BY rowid", &[])?,
            &[1, 3, 4]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM f WHERE f MATCH 'one'", &[])?,
            &[1]
        ));
        assert!(matches!(
            db.exec("UPDATE f SET rowid = CASE rowid WHEN 3 THEN 4 WHEN 4 THEN 3 ELSE rowid END"),
            Err(Error::Constraint)
        ));
        // Non-colliding downward and disjoint upward shifts succeed in ascending order.
        fts_t_exec(db, "UPDATE f SET rowid = rowid - 1")?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM f ORDER BY rowid", &[])?,
            &[0, 2, 3]
        ));
        fts_t_exec(db, "UPDATE f SET rowid = rowid + 10")?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM f ORDER BY rowid", &[])?,
            &[10, 12, 13]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM f WHERE f MATCH 'three'", &[])?,
            &[12]
        ));
        Ok(())
    }
}

#[test]
fn fts5_update_subqueries_batch_spill_rollback_triggers_and_unsupported_forms() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_memory_rw()?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(db, "CREATE VIRTUAL TABLE f USING fts5(a)")?;
        fts_t_exec(
            db,
            "CREATE TABLE u(id INT, v TEXT); INSERT INTO u VALUES (1, 'fromsub')",
        )?;
        fts_t_exec(
            db,
            "INSERT INTO f(rowid, a) VALUES (1, 'seed'), (2, 'other')",
        )?;
        // Uncorrelated subqueries in SET and WHERE (including MATCH inside SET subquery and 0-row WHERE).
        fts_t_exec(
            db,
            "UPDATE f SET a = (SELECT v FROM u WHERE id = 1) WHERE rowid = (SELECT id FROM u)",
        )?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM f WHERE f MATCH 'fromsub'", &[])?,
            &[1]
        ));
        fts_t_exec(
            db,
            "UPDATE f SET a = (SELECT count(*) FROM f WHERE f MATCH 'fromsub') WHERE rowid = 2",
        )?;
        assert_eq!(
            &*fts_t_str_at(db, "SELECT a FROM f WHERE rowid = 2", 0, 0)?,
            "1"
        );
        fts_t_exec(db, "UPDATE f SET a = (SELECT v FROM u) WHERE rowid = 999")?;
        fts_t_exec(db, "UPDATE f SET a = (SELECT 'allsub')")?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                "SELECT rowid FROM f WHERE f MATCH 'allsub' ORDER BY rowid",
                &[]
            )?,
            &[1, 2]
        ));
        assert!(matches!(
            db.exec("UPDATE f SET a = (SELECT v FROM u WHERE u.id = f.rowid) WHERE rowid = 1"),
            Err(Error::Unsupported)
        ));
        // Pending INSERT batch spills before UPDATE; a failed UPDATE preserves prior batched INSERTs.
        fts_t_exec(
            db,
            "BEGIN; INSERT INTO f(rowid, a) VALUES (10, 'batched ten'); INSERT INTO f(rowid, a) VALUES (11, 'batched eleven')",
        )?;
        assert!(matches!(
            db.exec("UPDATE f SET rowid = 11, a = 'boom' WHERE rowid = 10"),
            Err(Error::Constraint)
        ));
        fts_t_exec(
            db,
            "UPDATE f SET a = 'batched updated' WHERE rowid = 10; COMMIT",
        )?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                "SELECT rowid FROM f WHERE f MATCH 'batched' ORDER BY rowid",
                &[]
            )?,
            &[10, 11]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM f WHERE f MATCH 'updated'", &[])?,
            &[10]
        ));
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM f WHERE f MATCH 'ten'")?,
            0
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM f WHERE f MATCH 'boom'")?,
            0
        );
        // AFTER UPDATE trigger (including UPSERT DO UPDATE) updates inner last_insert_rowid() only.
        fts_t_exec(
            db,
            "CREATE TABLE src(id INTEGER PRIMARY KEY, a TEXT); CREATE TABLE log(v INT)",
        )?;
        fts_t_exec(db, "INSERT INTO src VALUES (10, 'init'), (99, 'tail')")?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr AFTER UPDATE ON src BEGIN UPDATE f SET a = NEW.a WHERE rowid = OLD.id; INSERT INTO log VALUES (last_insert_rowid()); END",
        )?;
        fts_t_exec(db, "UPDATE src SET a = 'triggered' WHERE id = 10")?;
        assert_eq!(
            &*fts_t_str_at(db, "SELECT last_insert_rowid()", 0, 0)?,
            "99"
        );
        assert_eq!(&*fts_t_str_at(db, "SELECT v FROM log", 0, 0)?, "10");
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM f WHERE f MATCH 'triggered'", &[])?,
            &[10]
        ));
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM f WHERE f MATCH 'updated'")?,
            0
        );
        fts_t_exec(
            db,
            "INSERT INTO src VALUES (10, 'upserted') ON CONFLICT(id) DO UPDATE SET a = excluded.a",
        )?;
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM f WHERE f MATCH 'upserted'", &[])?,
            &[10]
        ));
        // Multi-row FTS5 UPDATE inside a trigger reads command-start last_insert_rowid() on every row,
        // exposes the last updated rowid to later trigger statements, and preserves the outer value.
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE fm USING fts5(a); INSERT INTO fm(rowid, a) VALUES (1, 'one'), (2, 'two')",
        )?;
        fts_t_exec(
            db,
            "CREATE TABLE sm(id INTEGER PRIMARY KEY); CREATE TABLE mlog(v INT); INSERT INTO sm VALUES (1), (99)",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER trm AFTER UPDATE ON sm BEGIN UPDATE fm SET a = last_insert_rowid(); INSERT INTO mlog VALUES (last_insert_rowid()); END",
        )?;
        fts_t_exec(db, "UPDATE sm SET id = 10 WHERE id = 1")?;
        assert_eq!(
            &*fts_t_str_at(db, "SELECT last_insert_rowid()", 0, 0)?,
            "99"
        );
        assert_eq!(
            &*fts_t_str_at(db, "SELECT a FROM fm WHERE rowid = 1", 0, 0)?,
            "99"
        );
        assert_eq!(
            &*fts_t_str_at(db, "SELECT a FROM fm WHERE rowid = 2", 0, 0)?,
            "99"
        );
        assert_eq!(&*fts_t_str_at(db, "SELECT v FROM mlog", 0, 0)?, "2");
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                "SELECT rowid FROM fm WHERE fm MATCH '99' ORDER BY rowid",
                &[]
            )?,
            &[1, 2]
        ));
        // Unsupported clauses and non-content-bearing FTS5 modes fail with Error.Unsupported.
        fts_t_exec(db, "CREATE TABLE ext(id INTEGER PRIMARY KEY, a TEXT)")?;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE fe USING fts5(a, content='ext', content_rowid='id')",
        )?;
        fts_t_exec(db, "CREATE VIRTUAL TABLE fc USING fts5(a, content='')")?;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE fcd USING fts5(a, content='', contentless_delete=1)",
        )?;
        let unsupported = [
            "UPDATE fe SET a = 'x'",
            "UPDATE fc SET a = 'x'",
            "UPDATE fcd SET a = 'x' WHERE rowid = 1",
            "UPDATE f SET a = 'x' WHERE rowid = 1 RETURNING a",
            "UPDATE OR IGNORE f SET a = 'x' WHERE rowid = 1",
            "UPDATE OR REPLACE f SET a = 'x' WHERE rowid = 1",
            "UPDATE OR FAIL f SET a = 'x' WHERE rowid = 1",
            "UPDATE OR ROLLBACK f SET a = 'x' WHERE rowid = 1",
            "UPDATE f SET a = 'x' WHERE f MATCH 'allsub'",
            "UPDATE f SET a = rank WHERE rowid = 1",
            "UPDATE f SET a = 'x' WHERE f IS NULL",
        ];
        for &sql in unsupported.iter() {
            assert!(matches!(db.exec(sql), Err(Error::Unsupported)));
        }
        for &sql in [
            "UPDATE fe SET a = ?1 WHERE rowid = ?2",
            "UPDATE fcd SET a = ?1 WHERE rowid = ?2",
        ]
        .iter()
        {
            match db.prepare(sql) {
                Ok(s) => {
                    checked_finish(s, db)?;
                    assert!(false);
                }
                Err(e) => {
                    assert!(matches!(e, Error::Unsupported));
                }
            }
        }
        fts_t_exec(
            db,
            "CREATE TABLE t_ext(id INT); INSERT INTO t_ext VALUES (1)",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER tr_ext AFTER UPDATE ON t_ext BEGIN UPDATE fe SET a = 'x' WHERE rowid = OLD.id; END",
        )?;
        assert!(matches!(
            db.exec("UPDATE t_ext SET id = 2"),
            Err(Error::Unsupported)
        ));
        Ok(())
    }
}

#[test]
fn fts5_repeated_same_token_update_across_compaction_and_stock_integrity_check() -> TestResult {
    // 20 updates append 40 segments (> 2 * FTS_MERGE_FANIN), exercising both
    // drop_tomb=true and drop_tomb=false merges with retained tokens.
    {
        let _fs = MemRoot::new();

        let db = Database::open_memory_rw()?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(db, "CREATE VIRTUAL TABLE f USING fts5(a, b)")?;
        fts_t_exec(
            db,
            "INSERT INTO f(rowid, a, b) VALUES (1, 'hello v0', 'stay'), (2, 'hello peer', 'stay')",
        )?;
        for i in 1u64..=20 {
            fts_t_exec(
                db,
                &format!("UPDATE f SET a = 'hello v{i}' WHERE rowid = 1"),
            )?;
        }
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                "SELECT rowid FROM f WHERE f MATCH 'hello' ORDER BY rowid",
                &[]
            )?,
            &[1, 2]
        ));
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM f WHERE f MATCH 'v20'", &[])?,
            &[1]
        ));
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM f WHERE f MATCH 'v0'")?,
            0
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM f WHERE f MATCH 'v19'")?,
            0
        );
        assert!(fts_t_rows_eq(
            &fts_t_ids(db, "SELECT rowid FROM f WHERE f MATCH '\"hello v20\"'", &[])?,
            &[1]
        ));
    }
    {
        if !fts_t_has_stock_fts5() {
            return Ok(());
        }
        let tmp = TempDir::with_prefix("fts5-update-interop")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = format!("{dir}/upd.db");
        {
            let db = Database::open_writer(&path, dir)?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            fts_t_exec(db, "CREATE VIRTUAL TABLE f USING fts5(a, b)")?;
            fts_t_exec(db, "INSERT INTO f(f, rank) VALUES ('pgsz', 64)")?;
            fts_t_exec(
                db,
                "INSERT INTO f(rowid, a, b) VALUES (1, 'hello v0', 'stay'), (2, 'hello peer', 'gone')",
            )?;
            for i in 1u64..=20 {
                fts_t_exec(
                    db,
                    &format!("UPDATE f SET a = 'hello v{i}' WHERE rowid = 1"),
                )?;
            }
            fts_t_exec(db, "UPDATE f SET rowid = 50, b = NULL WHERE rowid = 2")?;
        }
        assert_eq!(
            &*b8_stock(
                &path,
                "PRAGMA integrity_check; INSERT INTO f(f, rank) VALUES('integrity-check', 1);"
            )?
            .trim(),
            "ok"
        );
        assert_eq!(
            &*b8_stock(
                &path,
                "SELECT rowid FROM f WHERE f MATCH 'hello' ORDER BY rowid;"
            )?
            .trim(),
            "1\n50"
        );
        assert_eq!(
            &*b8_stock(&path, "SELECT rowid FROM f WHERE f MATCH 'v20';")?.trim(),
            "1"
        );
        assert_eq!(
            &*b8_stock(
                &path,
                "SELECT count(*) FROM f WHERE f MATCH 'gone OR v0 OR v19';"
            )?
            .trim(),
            "0"
        );
        Ok(())
    }
}
