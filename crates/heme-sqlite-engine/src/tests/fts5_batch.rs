use super::*;

#[test]
fn fts5_combine_direct_inserts_until_reads_and_transaction_boundaries() -> TestResult {
    {
        let _fs = MemRoot::new();

        let path = "/fts_batch.db";
        {
            let db = Database::open_writer(path, "/")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            fts_t_exec(db, "CREATE VIRTUAL TABLE f USING fts5(a, b); BEGIN")?;
            fts_t_exec(
                db,
                "INSERT INTO f(rowid,a,b) VALUES(8,'two one','one two'),(-5,'one two','')",
            )?;
            let _ = db.exec_params(
                "INSERT INTO f(rowid,a,b) VALUES(?1,?2,?3)",
                &[
                    OwnedVal::Int(2),
                    OwnedVal::text("one two"),
                    OwnedVal::text("two"),
                ],
            )?;
            assert!(db.changes() == 1 && db.last_insert_rowid() == 2);
            assert!(matches!(
                db.exec("INSERT INTO f(rowid,a) VALUES(9,'discard'),(8,'duplicate')"),
                Err(Error::Constraint)
            ));
            assert!(fts_t_rows_eq(
                &fts_t_ids(
                    db,
                    "SELECT rowid FROM f WHERE a MATCH '\"one two\"' ORDER BY rowid",
                    &[]
                )?,
                &[-5, 2]
            ));
            assert_eq!(
                b10e_read_i64(db, "SELECT count(*) FROM f_idx WHERE length(term)=0")?,
                1
            );
            assert_eq!(
                b10e_read_i64(db, "SELECT count(*) FROM f WHERE f MATCH 'discard'")?,
                0
            );
            fts_t_exec(
                db,
                "INSERT INTO f VALUES('keep',''); SAVEPOINT sp; INSERT INTO f VALUES('gone',''); ROLLBACK TO sp; RELEASE sp",
            )?;
            fts_t_exec(
                db,
                "INSERT INTO f VALUES('gone',''); DELETE FROM f WHERE rowid=10; INSERT INTO f(rowid,a) VALUES(10,'new')",
            )?;
            assert_eq!(
                db.query("SELECT rowid FROM f WHERE f MATCH 'new'")?.len(),
                1
            );
            fts_t_exec(db, "INSERT INTO f VALUES('last',''),('last',''); COMMIT")?;
            fts_t_exec(db, "BEGIN; INSERT INTO f VALUES('gone',''); ROLLBACK")?;
            fts_t_exec(
                db,
                "SAVEPOINT outermost; INSERT INTO f VALUES('saved',''); RELEASE outermost",
            )?;
        }
        let db = Database::open(path)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f WHERE f MATCH 'gone'")?,
            0
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f WHERE f MATCH 'keep'")?,
            1
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f WHERE f MATCH 'last'")?,
            2
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f WHERE f MATCH 'saved'")?,
            1
        );
        Ok(())
    }
}

#[test]
fn fts5_inserts_stay_visible_while_a_shadow_reader_is_parked() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_memory_rw()?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(db, "CREATE VIRTUAL TABLE f USING fts5(x); BEGIN")?;
        let mut st = db.prepare("SELECT id FROM f_data ORDER BY id")?;
        let res = 'try_1: {
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == StepResult::Row
            );
            match fts_t_exec(db, "INSERT INTO f VALUES('visible')") {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            assert_eq!(db.session.work.fts.prior.bytes, 0);
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = res {
            return Err(e.into());
        }
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f WHERE f MATCH 'visible'")?,
            1
        );
        Ok(())
    }
}

#[test]
fn fts5_switching_tables_and_reading_from_a_write_preserve_posting_order() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_memory_rw()?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE a USING fts5(body); CREATE VIRTUAL TABLE b USING fts5(body); BEGIN",
        )?;
        fts_t_exec(
            db,
            "INSERT INTO a VALUES('first'),('second'); INSERT INTO b VALUES('third'),('fourth')",
        )?;
        fts_t_exec(db, "INSERT INTO a SELECT body FROM b WHERE b MATCH 'third'")?;
        fts_t_exec(
            db,
            "INSERT INTO b VALUES('extra'); INSERT INTO b(b,rank) VALUES('pgsz',64); COMMIT",
        )?;
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM a WHERE a MATCH 'third'")?,
            1
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM b WHERE b MATCH 'first'")?,
            0
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM b WHERE b MATCH 'extra'")?,
            1
        );
        Ok(())
    }
}

// More than one batch of distinct terms, without relying on a particular
// charge per posting or on the size of a heap object.
pub fn fts_batch_large_doc() -> Str {
    let pad = "x".repeat(256);
    let mut text = Str::with_capacity(1_100_000);
    for i in 0u64..4096 {
        text.push_str(&Str::from(format!("term{i}{pad} ")));
    }
    text
}

#[test]
fn fts5_statement_abort_after_a_batch_spill_retains_prior_inserts_only() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_memory_rw()?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE f USING fts5(x); BEGIN; INSERT INTO f VALUES('prior')",
        )?;
        let big = OwnedVal::text(&fts_batch_large_doc());
        assert!(matches!(
            db.exec_params(
                "INSERT INTO f(rowid,x) VALUES(2,?1),(3,'discard'),(1,'duplicate')",
                &[big]
            ),
            Err(Error::Constraint)
        ));
        assert_eq!(db.session.work.fts.prior.avg.n_row, 1);
        assert_eq!(db.session.work.fts.prior.terms.ids.len(), 1);
        fts_t_exec(db, "INSERT INTO f VALUES('after prior'); COMMIT")?;
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f WHERE f MATCH 'prior'")?,
            2
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f WHERE f MATCH 'term5*'")?,
            0
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f WHERE f MATCH 'discard'")?,
            0
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f_idx WHERE length(term)=0")?,
            1
        );
        assert_eq!(
            &*fts_t_str_at(db, "SELECT hex(block) FROM f_data WHERE id=1", 0, 0)?,
            "0203"
        );
        Ok(())
    }
}

#[test]
fn fts5_failed_table_switch_and_compile_error_preserve_tokenless_rows() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_memory_rw()?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE f USING fts5(a,b); CREATE VIRTUAL TABLE g USING fts5(x); BEGIN; INSERT INTO f VALUES('',NULL)",
        )?;
        assert!(matches!(
            db.exec("INSERT INTO g(rowid,x) VALUES(1,'gone'),(1,'duplicate')"),
            Err(Error::Constraint)
        ));
        assert!(matches!(
            db.exec("INSERT INTO f(missing) VALUES('bad')"),
            Err(_)
        ));
        fts_t_exec(db, "INSERT INTO f VALUES('one','two two'); COMMIT")?;
        assert_eq!(
            &*fts_t_str_at(db, "SELECT hex(block) FROM f_data WHERE id=1", 0, 0)?,
            "020102"
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM g WHERE g MATCH 'gone'")?,
            0
        );
        Ok(())
    }
}

#[test]
fn fts5_multiple_spills_preserve_positions_and_weighted_bm25_after_reopen() -> TestResult {
    if !fts_t_has_stock_fts5() {
        return Ok(());
    }
    let tmp = TempDir::with_prefix("fts5-batch")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let path = Str::from(format!("{dir}/batch.db"));
    {
        let db = Database::open_writer(&path, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE f USING fts5(a,b); BEGIN; INSERT INTO f VALUES('red blue red','red')",
        )?;
        let big = OwnedVal::text(&fts_batch_large_doc());
        let _ = db.exec_params("INSERT INTO f VALUES('other',?1),('red','blue red blue'),('more',?1),('',''),('last','red blue')", &[big])?;
        fts_t_exec(db, "COMMIT")?;
    }
    {
        let db = Database::open(&path)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f_idx WHERE length(term)=0")?,
            3
        );
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                "SELECT rowid FROM f WHERE b MATCH '\"red blue\"' ORDER BY rowid",
                &[]
            )?,
            &[3, 6]
        ));
    }
    // Stock SQLite supplies the ranking function. Rebuild from content
    // to compare the index, document sizes and averages independently.
    let query =
        "SELECT rowid, printf('%!.17g',bm25(f,7.0,1.0)) FROM f WHERE f MATCH 'red' ORDER BY rowid";
    let scores = b8_stock(
        &path,
        &Str::from(format!(
            "INSERT INTO f(f,rank) VALUES('integrity-check',1); {query}"
        )),
    )?;
    assert!(!scores.is_empty());
    assert_eq!(
        &*scores,
        &*b8_stock(
            &path,
            &Str::from(format!("INSERT INTO f(f) VALUES('rebuild'); {query}"))
        )?
    );
    Ok(())
}

#[test]
fn fts5_external_content_update_and_delete_triggers_see_pending_inserts() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_memory_rw()?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        fts_t_exec(
            db,
            "CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT); INSERT INTO t VALUES(1,'old phrase'),(2,'gone')",
        )?;
        fts_t_exec(
            db,
            "CREATE VIRTUAL TABLE f USING fts5(x,content='t',content_rowid='id')",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER au AFTER UPDATE ON t BEGIN INSERT INTO f(f,rowid,x) VALUES('delete',old.id,old.x); INSERT INTO f(rowid,x) VALUES(new.id,new.x); END",
        )?;
        fts_t_exec(
            db,
            "CREATE TRIGGER ad AFTER DELETE ON t BEGIN INSERT INTO f(f,rowid,x) VALUES('delete',old.id,old.x); END",
        )?;
        fts_t_exec(
            db,
            "BEGIN; INSERT INTO f(rowid,x) VALUES(1,'old phrase'); UPDATE t SET x='new phrase' WHERE id=1",
        )?;
        fts_t_exec(
            db,
            "INSERT INTO f(rowid,x) VALUES(2,'gone'); DELETE FROM t WHERE id=2; COMMIT",
        )?;
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f WHERE f MATCH 'old'")?,
            0
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f WHERE f MATCH 'gone'")?,
            0
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT rowid FROM f WHERE f MATCH '\"new phrase\"'")?,
            1
        );
        assert_eq!(
            &*fts_t_str_at(db, "SELECT hex(block) FROM f_data WHERE id=1", 0, 0)?,
            "0102"
        );
        Ok(())
    }
}
