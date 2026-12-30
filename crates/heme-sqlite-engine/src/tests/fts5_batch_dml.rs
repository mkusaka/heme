//! Additional cases from `pkg/bsqlite/fts5/batch_tests.blood` (v0.0.28).
use super::*;
#[test]
fn fts5_insert_select_batches_rows_spills_prior_for_self_read_and_rolls_back() -> TestResult {
    {
        let _fs = MemRoot::new();
        let mut scope = Scoped::new(Database::open_memory_rw()?, Database::close);
        let db = &mut *scope;
        fts_t_exec(db, "CREATE TABLE src(id INT, a TEXT, b TEXT)")?;
        fts_t_exec(
            db,
            "INSERT INTO src VALUES(8,'two one','one two'),(-5,'one two','')",
        )?;
        fts_t_exec(
            db,
            "INSERT INTO src VALUES(2,'one two','two'),(11,'alpha','beta')",
        )?;
        fts_t_exec(db, "INSERT INTO src VALUES(12,'','')")?;
        fts_t_exec(db, "CREATE VIRTUAL TABLE f USING fts5(a, b)")?;
        fts_t_exec(db, "INSERT INTO f(rowid, a, b) SELECT id, a, b FROM src")?;
        assert_eq!(db.changes(), 5);
        assert_eq!(db.last_insert_rowid(), 12);
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM f_idx WHERE length(term)=0")?,
            1
        );
        let q = "SELECT rowid FROM f WHERE a MATCH '\"one two\"' ORDER BY rowid";
        assert_eq!(fts_t_ids(db, q, &[])?, [-5, 2]);

        // Self-insert must spill an unflushed prior VALUES batch before reading s.
        fts_t_exec(db, "CREATE VIRTUAL TABLE s USING fts5(x); BEGIN")?;
        fts_t_exec(db, "INSERT INTO s VALUES('prior')")?;
        fts_t_exec(db, "INSERT INTO s SELECT x FROM s WHERE s MATCH 'prior'")?;
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM s WHERE s MATCH 'prior'")?,
            2
        );
        fts_t_exec(db, "COMMIT")?;

        // Abort after spilling prior and a large SELECT batch restores only the prior row.
        fts_t_exec(db, "CREATE TABLE bad(id INT, x TEXT)")?;
        fts_t_exec(db, "CREATE VIRTUAL TABLE r USING fts5(x)")?;
        let big = OwnedVal::text(&fts_batch_large_doc());
        let _ = db.exec_params(
            "INSERT INTO bad VALUES(2,?1),(3,'discard'),(1,'dup')",
            &[big],
        )?;
        fts_t_exec(db, "BEGIN; INSERT INTO r VALUES('prior')")?;
        assert!(matches!(
            db.exec("INSERT INTO r(rowid, x) SELECT id, x FROM bad"),
            Err(Error::Constraint)
        ));
        assert!(!db.is_poisoned());
        assert_eq!(db.session.work.fts.prior.avg.n_row, 1);
        assert!(matches!(
            db.exec("INSERT OR IGNORE INTO r SELECT 'nope'"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("INSERT INTO r SELECT 'nope' RETURNING rowid"),
            Err(Error::Unsupported)
        ));
        assert!(!db.is_poisoned());
        fts_t_exec(db, "INSERT INTO r VALUES('after prior'); COMMIT")?;
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM r WHERE r MATCH 'prior'")?,
            2
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM r WHERE r MATCH 'discard'")?,
            0
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM r WHERE r MATCH 'term5*'")?,
            0
        );
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM r_idx WHERE length(term)=0")?,
            1
        );
        assert_eq!(
            fts_t_str_at(db, "SELECT hex(block) FROM r_data WHERE id=1", 0, 0)?,
            "0203"
        );
    }
    Ok(())
}

#[test]
fn fts5_insert_select_covers_external_contentless_prepared_command_and_stock_parity() -> TestResult
{
    {
        let tmp = Scoped::new(
            TempDir::with_prefix("fts5-sel-batch")?,
            TempDir::close_quiet,
        );
        let dir = tmp.path();
        let path = format!("{dir}/sel.db");
        {
            let mut scope = Scoped::new(Database::open_writer(&path, dir)?, Database::close);
            let db = &mut *scope;
            fts_t_exec(db, "CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT)")?;
            fts_t_exec(
                db,
                "INSERT INTO t VALUES(1,'red blue'),(2,'red red'),(3,'blue')",
            )?;
            let ext_ddl = "CREATE VIRTUAL TABLE ext USING fts5(x,content='t',content_rowid='id')";
            fts_t_exec(db, ext_ddl)?;
            let ins_ext = "INSERT INTO ext(rowid, x) SELECT id, x FROM t WHERE id >= ?1";
            assert_eq!(db.exec_params(ins_ext, &[OwnedVal::Int(1)])?, 3);
            assert_eq!(
                b10e_read_i64(db, "SELECT count(*) FROM ext_idx WHERE length(term)=0")?,
                1
            );
            let ext_q = "SELECT rowid FROM ext WHERE ext MATCH 'red' ORDER BY 1";
            assert_eq!(fts_t_ids(db, ext_q, &[])?, [1, 2]);
            fts_t_exec(db, "CREATE VIRTUAL TABLE cl USING fts5(x, content='')")?;
            fts_t_exec(db, "INSERT INTO cl(rowid, x) SELECT id, x FROM t")?;
            assert_eq!(
                b10e_read_i64(db, "SELECT count(*) FROM cl_idx WHERE length(term)=0")?,
                1
            );
            let cl_q = "SELECT rowid FROM cl WHERE cl MATCH 'red' ORDER BY 1";
            assert_eq!(fts_t_ids(db, cl_q, &[])?, [1, 2]);
            let cd_ddl = "CREATE VIRTUAL TABLE cd USING fts5(x, content='', contentless_delete=1)";
            fts_t_exec(db, cd_ddl)?;
            fts_t_exec(db, "INSERT INTO cd(rowid, x) SELECT id, x FROM t")?;
            assert_eq!(
                b10e_read_i64(db, "SELECT count(*) FROM cd WHERE cd MATCH 'blue'")?,
                2
            );
            fts_t_exec(db, "BEGIN; INSERT INTO cl(rowid, x) VALUES(4, 'green')")?;
            fts_t_exec(db, "INSERT INTO cl(cl, rank) SELECT 'pgsz', 64")?;
            assert_eq!(db.session.work.fts.prior.bytes, 0);
            assert_eq!(db.session.work.fts.batch, FtsBatchPhase::Off);
            fts_t_exec(db, "COMMIT")?;
            assert_eq!(
                b10e_read_i64(db, "SELECT v FROM cl_config WHERE k = 'pgsz'")?,
                64
            );
            assert_eq!(
                b10e_read_i64(db, "SELECT count(*) FROM cl WHERE cl MATCH 'green'")?,
                1
            );
        }
        if !fts_t_has_stock_fts5() {
            return Ok(());
        }
        let q =
            "SELECT rowid, printf('%!.17g',bm25(ext)) FROM ext WHERE ext MATCH 'red' ORDER BY 1";
        let got = b8_stock(
            &path,
            &format!("INSERT INTO ext(ext,rank) VALUES('integrity-check',1); {q}"),
        )?;
        assert!(!got.is_empty());
        assert_eq!(
            got,
            b8_stock(
                &path,
                &format!("INSERT INTO ext(ext) VALUES('rebuild'); {q}")
            )?
        );
    }
    Ok(())
}

#[test]
fn fts5_drop_table_fk_cascade_triggers_write_eagerly_and_roll_back_cleanly() -> TestResult {
    {
        let _fs = MemRoot::new();
        let path = "/fts_drop_cascade.db";
        {
            let mut scope = Scoped::new(Database::open_writer(path, "/")?, Database::close);
            let db = &mut *scope;
            fts_t_exec(db,
                "PRAGMA foreign_keys = ON;
                 CREATE TABLE parent(id INTEGER PRIMARY KEY);
                 CREATE TABLE child(id INTEGER PRIMARY KEY, pid INT REFERENCES parent(id) ON DELETE CASCADE, txt TEXT);
                 CREATE TABLE guard(pid INT REFERENCES parent(id) ON DELETE RESTRICT);
                 CREATE VIRTUAL TABLE f1 USING fts5(x);
                 CREATE VIRTUAL TABLE f2 USING fts5(x);
                 CREATE TRIGGER tr_c AFTER DELETE ON child BEGIN
                     INSERT INTO f1(x) VALUES (OLD.txt);
                     INSERT INTO f2(x) VALUES (OLD.txt);
                 END;
                 INSERT INTO parent VALUES (1), (2);
                 INSERT INTO child VALUES (1, 1, 'alpha'), (2, 2, 'beta');
                 INSERT INTO guard VALUES (2);
                 BEGIN;",
)?;
            // Row 1 cascades into f1/f2 before row 2 fails RESTRICT; rollback must leave no pending FTS batch.
            assert!(matches!(
                db.exec("DROP TABLE parent"),
                Err(Error::Constraint)
            ));
            assert_eq!(db.session.work.fts.prior.bytes, 0);
            assert_eq!(db.session.work.fts.batch, FtsBatchPhase::Off);
            assert_eq!(
                b10e_read_i64(db, "SELECT count(*) FROM f1 WHERE f1 MATCH 'alpha'")?,
                0
            );
            assert_eq!(
                b10e_read_i64(db, "SELECT count(*) FROM f2 WHERE f2 MATCH 'alpha'")?,
                0
            );
            // Succeeding DROP TABLE must write both FTS5 tables eagerly without mixing them into one batch.
            fts_t_exec(db, "DELETE FROM guard; DROP TABLE parent")?;
            assert_eq!(db.session.work.fts.prior.bytes, 0);
            assert_eq!(db.session.work.fts.batch, FtsBatchPhase::Off);
            assert_eq!(
                b10e_read_i64(db, "SELECT count(*) FROM f1 WHERE f1 MATCH 'alpha'")?,
                1
            );
            assert_eq!(
                b10e_read_i64(db, "SELECT count(*) FROM f1 WHERE f1 MATCH 'beta'")?,
                1
            );
            assert_eq!(
                b10e_read_i64(db, "SELECT count(*) FROM f2 WHERE f2 MATCH 'alpha'")?,
                1
            );
            assert_eq!(
                b10e_read_i64(db, "SELECT count(*) FROM f2 WHERE f2 MATCH 'beta'")?,
                1
            );
            fts_t_exec(db, "COMMIT")?;
        }
        let mut scope = Scoped::new(Database::open(path)?, Database::close);
        let ro = &mut *scope;
        assert_eq!(
            b10e_read_i64(ro, "SELECT count(*) FROM f1 WHERE f1 MATCH 'alpha'")?,
            1
        );
        assert_eq!(
            b10e_read_i64(ro, "SELECT count(*) FROM f1 WHERE f1 MATCH 'beta'")?,
            1
        );
        assert_eq!(
            b10e_read_i64(ro, "SELECT count(*) FROM f2 WHERE f2 MATCH 'alpha'")?,
            1
        );
        assert_eq!(
            b10e_read_i64(ro, "SELECT count(*) FROM f2 WHERE f2 MATCH 'beta'")?,
            1
        );
    }
    Ok(())
}

#[test]
fn fts5_bulk_delete_batches_tombstones_spills_across_modes_and_rolls_back_cleanly() -> TestResult {
    {
        let tmp = Scoped::new(
            TempDir::with_prefix("fts5-del-batch")?,
            TempDir::close_quiet,
        );
        let dir = tmp.path();
        let path = format!("{dir}/del.db");
        {
            let mut scope = Scoped::new(Database::open_writer(&path, dir)?, Database::close);
            let db = &mut *scope;
            fts_t_exec(db, "CREATE VIRTUAL TABLE f USING fts5(a, b)")?;
            let seed = "INSERT INTO f(rowid, a, b) VALUES(-5,'one two','x'),(1,'one','y'),(2,'one two','z'),(3,'',''),(4,'one','keep')";
            fts_t_exec(db, seed)?;
            let segs_q = "SELECT count(*) FROM f_idx WHERE length(term)=0";
            let avg_q = "SELECT hex(block) FROM f_data WHERE id=1";
            assert_eq!(b10e_read_i64(db, segs_q)?, 1);
            // Deleting 4 rows (including negative rowid and tokenless row) writes 1 segment.
            fts_t_exec(db, "DELETE FROM f WHERE rowid <= 3")?;
            assert_eq!(db.changes(), 4);
            assert_eq!(b10e_read_i64(db, segs_q)?, 2);
            let one_q = "SELECT rowid FROM f WHERE f MATCH 'one'";
            assert_eq!(fts_t_ids(db, one_q, &[])?, [4]);
            // Only row 4 ('one', 'keep') remains: n_row=1, sums=[1, 1].
            assert_eq!(fts_t_str_at(db, avg_q, 0, 0)?, "010101");

            // In one tx: INSERT -> DELETE (reading prior insert via subquery) -> INSERT same rowid.
            let ins_tx = "BEGIN; INSERT INTO f(rowid,a,b) VALUES(10,'fresh','k'),(11,'fresh','k')";
            fts_t_exec(db, ins_tx)?;
            let sub_del =
                "DELETE FROM f WHERE rowid IN (SELECT rowid FROM f WHERE f MATCH 'fresh')";
            fts_t_exec(db, sub_del)?;
            assert_eq!(db.changes(), 2);
            // Failed INSERT after batched DELETE restores the pending delete batch.
            let dup = db.exec("INSERT INTO f(rowid, a, b) VALUES(4,'dup','dup')");
            assert!(matches!(dup, Err(Error::Constraint)));
            assert!(!db.is_poisoned());
            assert!(db.session.work.fts.prior.terms.delete);
            // Re-inserting deleted rowid 10 must spill the delete batch first so 10 stays live.
            fts_t_exec(db, "INSERT INTO f(rowid, a, b) VALUES(10,'fresh','new')")?;
            assert!(!db.session.work.fts.prior.terms.delete);
            let fr_q = "SELECT rowid FROM f WHERE f MATCH 'fresh'";
            assert_eq!(fts_t_ids(db, fr_q, &[])?, [10]);
            // SAVEPOINT + ROLLBACK TO discards an unflushed delete batch.
            let sp_sql = "SAVEPOINT sp; DELETE FROM f WHERE rowid = 10; ROLLBACK TO sp; RELEASE sp";
            fts_t_exec(db, sp_sql)?;
            assert_eq!(fts_t_ids(db, fr_q, &[])?, [10]);
            // Aborted DELETE after prior INSERT restores the prior insert batch.
            fts_t_exec(db, "INSERT INTO f(rowid, a, b) VALUES(12,'kept','v')")?;
            assert!(matches!(
                db.exec("DELETE FROM f WHERE f MATCH 'kept'"),
                Err(Error::Unsupported)
            ));
            assert!(matches!(
                db.exec("DELETE FROM f RETURNING rowid"),
                Err(Error::Unsupported)
            ));
            assert!(!db.is_poisoned());
            assert!(!db.session.work.fts.prior.terms.delete);
            assert_eq!(db.session.work.fts.prior.avg.n_row, 3);
            fts_t_exec(db, "COMMIT")?;
            // Tokenless-only DELETE still flushes the decremented average row count.
            fts_t_exec(db, "INSERT INTO f(rowid, a, b) VALUES(20, NULL, '')")?;
            fts_t_exec(db, "DELETE FROM f WHERE rowid = 20")?;
            assert_eq!(fts_t_str_at(db, avg_q, 0, 0)?, "030303");
            // Spill across FTS_BATCH_BYTES resets prior, and a later row re-opens a delete batch.
            let big = OwnedVal::text(&fts_batch_large_doc());
            let _ = db.exec_params("INSERT INTO f(rowid, a, b) VALUES(30, ?1, 'tail')", &[big])?;
            fts_t_exec(
                db,
                "INSERT INTO f(rowid, a, b) VALUES(31, 'afterspill', 'tail')",
            )?;
            fts_t_exec(db, "BEGIN; DELETE FROM f WHERE rowid = 30")?;
            assert_eq!(db.session.work.fts.prior.bytes, 0);
            assert!(db.session.work.fts.prior.setup.is_none());
            fts_t_exec(db, "ROLLBACK")?;
            assert_eq!(
                b10e_read_i64(db, "SELECT count(*) FROM f WHERE f MATCH 'tail'")?,
                2
            );
            fts_t_exec(db, "BEGIN; DELETE FROM f WHERE rowid >= 30")?;
            assert!(db.session.work.fts.prior.bytes > 0);
            assert!(db.session.work.fts.prior.terms.delete);
            fts_t_exec(db, "COMMIT")?;
            assert_eq!(
                b10e_read_i64(db, "SELECT count(*) FROM f WHERE f MATCH 'tail'")?,
                0
            );
            // Trigger-driven DELETE (including DROP TABLE FK cascade) stays eager.
            fts_t_exec(db, "CREATE TABLE log(id INTEGER PRIMARY KEY, x TEXT)")?;
            let tr_sql = "CREATE TRIGGER tr AFTER INSERT ON log BEGIN DELETE FROM f WHERE rowid = NEW.id; END";
            fts_t_exec(db, tr_sql)?;
            fts_t_exec(db, "BEGIN; INSERT INTO log VALUES(12, 'hi')")?;
            assert_eq!(db.session.work.fts.prior.bytes, 0);
            fts_t_exec(db, "COMMIT")?;
            assert_eq!(
                b10e_read_i64(db, "SELECT count(*) FROM f WHERE f MATCH 'kept'")?,
                0
            );
            fts_t_exec(db, "PRAGMA foreign_keys = ON")?;
            fts_t_exec(db, "INSERT INTO f(rowid, a, b) VALUES(40, 'gone', 'v')")?;
            fts_t_exec(db, "CREATE TABLE fp(id INTEGER PRIMARY KEY)")?;
            let fc_ddl = "CREATE TABLE fc(id INT REFERENCES fp(id) ON DELETE CASCADE)";
            fts_t_exec(db, fc_ddl)?;
            let fc_tr = "CREATE TRIGGER fctr AFTER DELETE ON fc BEGIN DELETE FROM f WHERE rowid = OLD.id; INSERT INTO f(rowid, a, b) VALUES(OLD.id + 100, 'casc', 'ok'); END";
            fts_t_exec(db, fc_tr)?;
            let fc_bad = "CREATE TRIGGER fcbad AFTER DELETE ON fc WHEN OLD.id = 41 BEGIN SELECT RAISE(ABORT, 'stop'); END";
            fts_t_exec(db, fc_bad)?;
            fts_t_exec(
                db,
                "INSERT INTO fp VALUES(40),(41); INSERT INTO fc VALUES(40),(41)",
            )?;
            assert!(matches!(
                db.exec("BEGIN; DROP TABLE fp"),
                Err(Error::Constraint)
            ));
            assert_eq!(db.session.work.fts.prior.bytes, 0);
            fts_t_exec(db, "ROLLBACK")?;
            assert_eq!(
                b10e_read_i64(db, "SELECT count(*) FROM f WHERE f MATCH 'gone'")?,
                1
            );
            fts_t_exec(db, "DROP TRIGGER fcbad")?;
            fts_t_exec(db, "DROP TABLE fp")?;
            assert_eq!(db.session.work.fts.prior.bytes, 0);
            assert_eq!(
                b10e_read_i64(db, "SELECT count(*) FROM f WHERE f MATCH 'gone'")?,
                0
            );
            assert_eq!(
                b10e_read_i64(db, "SELECT count(*) FROM f WHERE f MATCH 'casc'")?,
                2
            );
            let ext_ddl = "CREATE VIRTUAL TABLE ext USING fts5(x,content='log',content_rowid='id')";
            fts_t_exec(db, ext_ddl)?;
            assert!(matches!(db.exec("DELETE FROM ext"), Err(Error::Sql(_))));
            fts_t_exec(db, "CREATE VIRTUAL TABLE cl USING fts5(x, content='')")?;
            assert!(matches!(db.exec("DELETE FROM cl"), Err(Error::Sql(_))));
            let cd_ddl = "CREATE VIRTUAL TABLE cd USING fts5(x, content='', contentless_delete=1)";
            fts_t_exec(db, cd_ddl)?;
            fts_t_exec(db, "INSERT INTO cd(rowid, x) VALUES(1,'a'),(2,'a')")?;
            fts_t_exec(db, "DELETE FROM cd WHERE rowid = 1")?;
            let cd_q = "SELECT rowid FROM cd WHERE cd MATCH 'a'";
            assert_eq!(fts_t_ids(db, cd_q, &[])?, [2]);
        }
        if !fts_t_has_stock_fts5() {
            return Ok(());
        }
        let q = "SELECT rowid, printf('%!.17g',bm25(f)) FROM f WHERE f MATCH 'one' ORDER BY 1";
        let got = b8_stock(
            &path,
            &format!("INSERT INTO f(f,rank) VALUES('integrity-check',1); {q}"),
        )?;
        assert!(!got.is_empty());
        assert_eq!(
            got,
            b8_stock(&path, &format!("INSERT INTO f(f) VALUES('rebuild'); {q}"))?
        );
        let cd_probe = "CREATE VIRTUAL TABLE _t USING fts5(x, content='', contentless_delete=1);";
        if b8_stock(":memory:", cd_probe).is_ok() {
            let _ = b8_stock(
                &path,
                "INSERT INTO cd(cd,rank) VALUES('integrity-check',1);",
            )?;
        }
    }
    Ok(())
}

#[test]
fn fts5_two_table_triggers_stay_eager_around_pending_delete_batches() -> TestResult {
    {
        let tmp = Scoped::new(TempDir::with_prefix("fts5-two-trig")?, TempDir::close_quiet);
        let dir = tmp.path();
        let path = format!("{dir}/two.db");
        {
            let mut scope = Scoped::new(Database::open_writer(&path, dir)?, Database::close);
            let db = &mut *scope;
            fts_t_exec(
                db,
                "PRAGMA foreign_keys = ON;
                 CREATE VIRTUAL TABLE f1 USING fts5(x);
                 CREATE VIRTUAL TABLE f2 USING fts5(x);
                 CREATE TABLE t1(id INTEGER PRIMARY KEY, x TEXT);
                 CREATE TABLE t2(id INTEGER PRIMARY KEY, x TEXT);
                 CREATE TRIGGER tr_t1_del AFTER DELETE ON t1 BEGIN
                     DELETE FROM f1 WHERE rowid = OLD.id;
                     INSERT INTO f2(rowid, x) VALUES (OLD.id + 100, OLD.x);
                     DELETE FROM f2 WHERE rowid = OLD.id;
                     INSERT INTO f1(rowid, x) VALUES (OLD.id + 100, OLD.x);
                     DELETE FROM t2 WHERE id = OLD.id;
                 END;
                 CREATE TRIGGER tr_t2_del AFTER DELETE ON t2 BEGIN
                     INSERT INTO f2(rowid, x) VALUES (OLD.id + 200, 'nest ' || OLD.x);
                     INSERT INTO f1(rowid, x) VALUES (OLD.id + 200, 'nest ' || OLD.x);
                     SELECT RAISE(ABORT, 'stop') WHERE OLD.id = 2;
                 END;
                 CREATE TRIGGER tr_t1_ins AFTER INSERT ON t1 BEGIN
                     INSERT INTO f1(rowid, x) VALUES (NEW.id + 300, NEW.x);
                     INSERT INTO f2(rowid, x) VALUES (NEW.id + 300, NEW.x);
                 END;
                 CREATE TRIGGER tr_t1_upd AFTER UPDATE ON t1 BEGIN
                     DELETE FROM f2 WHERE rowid = OLD.id + 300;
                     DELETE FROM f1 WHERE rowid = OLD.id + 300;
                     INSERT INTO f2(rowid, x) VALUES (NEW.id + 300, NEW.x);
                     INSERT INTO f1(rowid, x) VALUES (NEW.id + 300, NEW.x);
                 END;
                 CREATE TABLE p(id INTEGER PRIMARY KEY);
                 CREATE TABLE c(id INT REFERENCES p(id) ON DELETE CASCADE, x TEXT);
                 CREATE TABLE g(pid INT REFERENCES p(id) ON DELETE RESTRICT);
                 CREATE TRIGGER tr_c_del AFTER DELETE ON c BEGIN
                     DELETE FROM f1 WHERE rowid = OLD.id;
                     DELETE FROM f2 WHERE rowid = OLD.id;
                     INSERT INTO f2(rowid, x) VALUES (OLD.id + 400, OLD.x);
                     INSERT INTO f1(rowid, x) VALUES (OLD.id + 400, OLD.x);
                 END;
                 INSERT INTO f1(rowid, x) VALUES
                     (1,'k1'),(2,'k2'),(3,'k3'),(4,'k4'),(5,'k5'),
                     (6,'k6'),(7,'k7'),(8,'k8'),(9,'k9');
                 INSERT INTO f2(rowid, x) VALUES
                     (1,'k1'),(2,'k2'),(3,'k3'),(4,'k4'),(5,'k5'),
                     (6,'k6'),(7,'k7'),(8,'k8'),(9,'k9');
                 INSERT INTO t1 VALUES (2,'two'),(3,'three'),(6,'six');
                 INSERT INTO t2 VALUES (2,'two'),(3,'three'),(6,'six');
                 INSERT INTO p VALUES (8),(9);
                 INSERT INTO c VALUES (8,'c8'),(9,'c9');
                 INSERT INTO g VALUES (9);
                 BEGIN;",
            )?;
            // Aborted nested 2-table trigger restores f1's pending delete batch.
            fts_t_exec(db, "DELETE FROM f1 WHERE rowid = 1")?;
            assert!(db.session.work.fts.prior.bytes > 0);
            assert!(db.session.work.fts.prior.terms.delete);
            assert!(matches!(
                db.exec("DELETE FROM t1 WHERE id = 2"),
                Err(Error::Constraint)
            ));
            assert!(db.session.work.fts.prior.bytes > 0);
            assert!(db.session.work.fts.prior.terms.delete);
            assert_eq!(db.session.work.fts.batch, FtsBatchPhase::Off);
            // Succeeding nested 2-table trigger spills f1's delete batch and writes eagerly.
            fts_t_exec(db, "DELETE FROM t1 WHERE id = 3")?;
            assert_eq!(db.session.work.fts.prior.bytes, 0);
            assert_eq!(db.session.work.fts.batch, FtsBatchPhase::Off);
            // AFTER INSERT and AFTER UPDATE triggers interleaved with direct f1/f2 deletes.
            fts_t_exec(
                db,
                "DELETE FROM f1 WHERE rowid = 4; INSERT INTO t1 VALUES (10, 'ten')",
            )?;
            assert_eq!(db.session.work.fts.prior.bytes, 0);
            let upd = "DELETE FROM f1 WHERE rowid = 5; UPDATE t1 SET x = 'ten2' WHERE id = 10";
            fts_t_exec(db, upd)?;
            assert_eq!(db.session.work.fts.prior.bytes, 0);
            fts_t_exec(db, "DELETE FROM f2 WHERE rowid = 5")?;
            fts_t_exec(db, "INSERT INTO f1(rowid, x) VALUES (5, 're5')")?;
            // SAVEPOINT rollback discards both a pending delete and 2-table trigger writes.
            fts_t_exec(db, "SAVEPOINT sp; DELETE FROM f1 WHERE rowid = 6")?;
            fts_t_exec(
                db,
                "DELETE FROM t1 WHERE id = 6; ROLLBACK TO sp; RELEASE sp",
            )?;
            assert_eq!(db.session.work.fts.prior.bytes, 0);
            assert_eq!(db.session.work.fts.batch, FtsBatchPhase::Off);
            // DROP TABLE FK cascade touching f1 and f2 after a pending f1 delete stays eager.
            fts_t_exec(db, "DELETE FROM f1 WHERE rowid = 7")?;
            assert!(matches!(db.exec("DROP TABLE p"), Err(Error::Constraint)));
            assert_eq!(db.session.work.fts.prior.bytes, 0);
            assert_eq!(db.session.work.fts.batch, FtsBatchPhase::Off);
            fts_t_exec(db, "DELETE FROM g; DROP TABLE p")?;
            assert_eq!(db.session.work.fts.prior.bytes, 0);
            assert_eq!(db.session.work.fts.batch, FtsBatchPhase::Off);
            fts_t_exec(db, "COMMIT")?;
            let f1_ids = fts_t_ids(db, "SELECT rowid FROM f1 ORDER BY rowid", &[])?;
            let f2_ids = fts_t_ids(db, "SELECT rowid FROM f2 ORDER BY rowid", &[])?;
            let f1_exp: [i64; 11] = [2, 5, 6, 103, 203, 302, 303, 306, 310, 408, 409];
            assert_eq!(f1_ids, f1_exp);
            let f2_exp: [i64; 13] = [1, 2, 4, 6, 7, 103, 203, 302, 303, 306, 310, 408, 409];
            assert_eq!(f2_ids, f2_exp);
            assert_eq!(
                b10e_read_i64(db, "SELECT count(*) FROM f1 WHERE f1 MATCH 'k1'")?,
                0
            );
            assert_eq!(
                b10e_read_i64(db, "SELECT count(*) FROM f1 WHERE f1 MATCH 'k7'")?,
                0
            );
            assert_eq!(
                b10e_read_i64(db, "SELECT count(*) FROM f1 WHERE f1 MATCH 'ten'")?,
                0
            );
            assert_eq!(
                b10e_read_i64(db, "SELECT count(*) FROM f1 WHERE f1 MATCH 'ten2'")?,
                1
            );
            assert_eq!(
                b10e_read_i64(db, "SELECT count(*) FROM f2 WHERE f2 MATCH 'ten2'")?,
                1
            );
            assert_eq!(
                b10e_read_i64(db, "SELECT count(*) FROM f1 WHERE f1 MATCH 'nest'")?,
                1
            );
            assert_eq!(
                b10e_read_i64(db, "SELECT count(*) FROM f2 WHERE f2 MATCH 'nest'")?,
                1
            );
            assert_eq!(
                b10e_read_i64(db, "SELECT count(*) FROM f1 WHERE f1 MATCH 'k6'")?,
                1
            );
            assert_eq!(
                b10e_read_i64(db, "SELECT count(*) FROM f2 WHERE f2 MATCH 'k8'")?,
                0
            );
            assert_eq!(
                b10e_read_i64(db, "SELECT count(*) FROM f2 WHERE f2 MATCH 'c9'")?,
                1
            );
        }
        if !fts_t_has_stock_fts5() {
            return Ok(());
        }
        let q1 =
            "SELECT rowid, printf('%!.17g',bm25(f1)) FROM f1 WHERE f1 MATCH 'three' ORDER BY 1";
        let g1 = b8_stock(
            &path,
            &format!("INSERT INTO f1(f1,rank) VALUES('integrity-check',1); {q1}"),
        )?;
        assert!(!g1.is_empty());
        assert_eq!(
            g1,
            b8_stock(
                &path,
                &format!("INSERT INTO f1(f1) VALUES('rebuild'); {q1}")
            )?
        );
        let q2 =
            "SELECT rowid, printf('%!.17g',bm25(f2)) FROM f2 WHERE f2 MATCH 'three' ORDER BY 1";
        let g2 = b8_stock(
            &path,
            &format!("INSERT INTO f2(f2,rank) VALUES('integrity-check',1); {q2}"),
        )?;
        assert!(!g2.is_empty());
        assert_eq!(
            g2,
            b8_stock(
                &path,
                &format!("INSERT INTO f2(f2) VALUES('rebuild'); {q2}")
            )?
        );
    }
    Ok(())
}
