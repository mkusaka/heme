use super::*;

// Expected TSV is stock SQLite 3.55.0 or the frozen transaction suite.
pub fn mt_run(dir: &str, sql: &str) -> Result<Str, Error> {
    ss_t_run(dir, sql)
}

pub fn mt_fails(dir: &str, sql: &str) -> Result<Error, Error> {
    ss_t_fails(dir, sql)
}

#[test]
fn mutation_insert_values_defaults_implicit_rowids_and_returning() -> TestResult {
    let tmp = TempDir::with_prefix("w3-mins")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let sql = "BEGIN IMMEDIATE; CREATE TABLE t(id INTEGER PRIMARY KEY, k TEXT UNIQUE, v INT NOT NULL DEFAULT 5 CHECK(v>0)); INSERT INTO t(k) VALUES('a;1'),('b') RETURNING id,v; SAVEPOINT s; UPDATE t SET v=v+3 WHERE id=2; SAVEPOINT other; DROP TABLE t; ROLLBACK TO s; RELEASE s; SELECT k,v FROM t ORDER BY id; COMMIT";
    assert_eq!(&*mt_run(dir, sql)?, "1\t5\n2\t5\na;1\t5\nb\t5\n");
    assert_eq!(
        &*mt_run(
            dir,
            "BEGIN; DELETE FROM t; ROLLBACK; SELECT count(*) FROM t"
        )?,
        "2\n"
    );
    assert_eq!(
        &*mt_run(
            dir,
            "INSERT INTO t VALUES(-7,'n',1); INSERT INTO t(k) VALUES('m') RETURNING id"
        )?,
        "3\n"
    );
    assert_eq!(
        &*mt_run(dir, "INSERT INTO t DEFAULT VALUES RETURNING id,k,v")?,
        "4\t\t5\n"
    );
    Ok(())
}

#[test]
fn mutation_failed_multi_row_statements_never_publish_a_prefix_or_returning_rows() -> TestResult {
    let tmp = TempDir::with_prefix("w3-mfail")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*mt_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY, k TEXT UNIQUE NOT NULL, n INT CHECK(n>=0))"
        )?,
        ""
    );
    assert_eq!(&*mt_run(dir, "INSERT INTO t VALUES(1,'a',3)")?, "");
    for &sql in [
        "INSERT INTO t VALUES(2,'b',4),(3,'a',5) RETURNING id",
        "UPDATE t SET n=-1",
        "INSERT INTO t VALUES(2,NULL,1)",
    ]
    .iter()
    {
        assert!(matches!(mt_fails(dir, sql)?, Error::Constraint));
        assert_eq!(ss_t_out(dir)?, 0);
        assert_eq!(&*mt_run(dir, "SELECT id,k,n FROM t")?, "1\ta\t3\n");
    }
    assert_eq!(
        &*mt_run(
            dir,
            "INSERT OR IGNORE INTO t VALUES(1,'b',2),(2,'b',2) RETURNING id"
        )?,
        "2\n"
    );
    assert_eq!(
        &*mt_run(dir, "INSERT OR REPLACE INTO t VALUES(2,'a',9) RETURNING *")?,
        "2\ta\t9\n"
    );
    assert_eq!(&*mt_run(dir, "SELECT id,k,n FROM t")?, "2\ta\t9\n");
    Ok(())
}

#[test]
fn mutation_p07_unique_is_enforced_at_the_first_colliding_row_and_or_ignore_skips_it() -> TestResult
{
    let tmp = TempDir::with_prefix("w3-muniq")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*mt_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY,u INTEGER UNIQUE); INSERT INTO t VALUES(1,1),(2,2),(3,3)"
        )?,
        ""
    );
    assert!(matches!(
        mt_fails(dir, "UPDATE t SET u=u+1")?,
        Error::Constraint
    ));
    assert_eq!(
        &*mt_run(
            dir,
            "UPDATE OR IGNORE t SET u=u+1; SELECT id,u FROM t ORDER BY id"
        )?,
        "1\t1\n2\t2\n3\t4\n"
    );
    Ok(())
}

#[test]
fn mutation_p07_colliding_count_buckets_enumerate_the_primary_and_update_each_row_once()
-> TestResult {
    let tmp = TempDir::with_prefix("w3-mbucket")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*mt_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY,k INT); CREATE INDEX ix ON t(k); INSERT INTO t VALUES(1,1),(2,2),(3,3),(4,16385)"
        )?,
        ""
    );
    assert_eq!(
        &*mt_run(
            dir,
            "BEGIN; DELETE FROM t WHERE k=1 RETURNING id; SELECT id,k FROM t ORDER BY id; ROLLBACK"
        )?,
        "1\n2\t2\n3\t3\n4\t16385\n"
    );
    assert_eq!(
        &*mt_run(
            dir,
            "UPDATE t SET k=k+1 WHERE k<4; SELECT id,k FROM t ORDER BY id"
        )?,
        "1\t2\n2\t3\n3\t4\n4\t16385\n"
    );
    assert_eq!(
        &*mt_run(dir, "SELECT count(*) FROM t INDEXED BY ix WHERE k=4")?,
        "1\n"
    );
    Ok(())
}

#[test]
fn mutation_p07_two_victims_two_nulls_no_ignored_output() -> TestResult {
    let tmp = TempDir::with_prefix("w3-mvict")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let sql = "CREATE TABLE t(id INTEGER PRIMARY KEY,k TEXT COLLATE NOCASE UNIQUE, u INT UNIQUE, n INT CHECK(n>0)); INSERT INTO t VALUES(1,'A',7,1),(2,'B',8,2),(3,NULL,9,3),(4,NULL,10,4); BEGIN; INSERT OR IGNORE INTO t VALUES(5,'a',11,5); UPDATE OR IGNORE t SET u=7 WHERE id=2; SELECT count(*),sum(u) FROM t; INSERT OR REPLACE INTO t VALUES(6,'a',8,6) RETURNING id,k,u; SELECT id,u FROM t ORDER BY id; UPDATE t SET id=id+10 WHERE id BETWEEN 3 AND 6; SELECT id,n FROM t ORDER BY id; COMMIT";
    assert_eq!(
        &*mt_run(dir, sql)?,
        "4\t34\n6\ta\t8\n3\t9\n4\t10\n6\t8\n13\t3\n14\t4\n16\t6\n"
    );
    assert!(matches!(
        mt_fails(dir, "INSERT INTO t VALUES(20,'z',20,0)")?,
        Error::Constraint
    ));
    assert_eq!(ss_t_out(dir)?, 0);
    assert_eq!(
        &*mt_run(
            dir,
            "SELECT count(*) FROM t INDEXED BY sqlite_autoindex_t_1; SELECT count(*) FROM t INDEXED BY sqlite_autoindex_t_2"
        )?,
        "3\n3\n"
    );
    Ok(())
}

#[test]
fn mutation_p07_insert_select_from_its_own_table_and_an_update_after_a_preview() -> TestResult {
    let tmp = TempDir::with_prefix("w3-mself")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let sql = "CREATE TABLE t(id INTEGER PRIMARY KEY,v INT); INSERT INTO t VALUES(1,10),(2,20);BEGIN; UPDATE t SET v=v+1 WHERE id=1; INSERT INTO t SELECT id+2,v+100 FROM t; CREATE INDEX ix ON t(v); SELECT count(*),sum(v) FROM t INDEXED BY ix WHERE v>=11; UPDATE t SET v=v+1 WHERE id=1; SELECT v FROM t INDEXED BY ix WHERE v=12; COMMIT; SELECT id,v FROM t ORDER BY id";
    assert_eq!(
        &*mt_run(dir, sql)?,
        "4\t262\n12\n1\t12\n2\t20\n3\t111\n4\t120\n"
    );
    assert_eq!(
        &*mt_run(dir, "SELECT count(*) FROM t INDEXED BY ix WHERE v=12")?,
        "1\n"
    );
    Ok(())
}

#[test]
fn mutation_p07_without_rowid_mixed_collations_and_a_changed_locator() -> TestResult {
    let tmp = TempDir::with_prefix("w3-mwr")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let sql = "CREATE TABLE t(k TEXT COLLATE NOCASE, n INT, s TEXT COLLATE RTRIM, PRIMARY KEY(k DESC,n)) WITHOUT ROWID; CREATE INDEX ix ON t(s COLLATE RTRIM DESC,k COLLATE BINARY); INSERT INTO t VALUES('A',1,'x '),('B',2,'x'),('c',3,'y'); UPDATE t SET k='D',n=4 WHERE k='a'; SELECT k,n FROM t INDEXED BY ix WHERE s='x' ORDER BY n; SELECT k,n FROM t ORDER BY k DESC,n";
    assert_eq!(&*mt_run(dir, sql)?, "B\t2\nD\t4\nD\t4\nc\t3\nB\t2\n");
    Ok(())
}

#[test]
fn mutation_delete_and_update_reuse_a_cached_operand_program_with_a_fresh_value() -> TestResult {
    let tmp = TempDir::with_prefix("w3-mcache")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT, name TEXT)"
        )?,
        ""
    );
    ss_t_fill(dir, "t", 1, 6)?;
    let sql = "DELETE FROM t WHERE id=1; DELETE FROM t WHERE id=2 RETURNING name; DELETE FROM t WHERE id=-3; UPDATE t SET v=0 WHERE id=4; UPDATE t SET v=0 WHERE id=5; SELECT id,v FROM t ORDER BY id";
    assert_eq!(&*mt_run(dir, sql)?, "n2\n3\t30\n4\t0\n5\t0\n6\t60\n");
    Ok(())
}

#[test]
fn mutation_insert_select_into_without_rowid_in_wal_mode() -> TestResult {
    let tmp = TempDir::with_prefix("w3-mwal")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*mt_run(
            dir,
            "PRAGMA journal_mode=WAL; CREATE TABLE w(v TEXT, k INTEGER PRIMARY KEY) WITHOUT ROWID; INSERT INTO w VALUES('two',2),('one',1)"
        )?,
        "wal\n"
    );
    assert_eq!(
        &*mt_run(dir, "INSERT INTO w SELECT v||'!', k+2 FROM w")?,
        ""
    );
    assert_eq!(
        &*mt_run(dir, "SELECT * FROM w ORDER BY k")?,
        "one\t1\ntwo\t2\none!\t3\ntwo!\t4\n"
    );
    assert_eq!(
        &*mt_run(
            dir,
            "INSERT INTO w VALUES('three',5); PRAGMA wal_checkpoint(TRUNCATE)"
        )?,
        "0\t0\t0\n"
    );
    Ok(())
}

// Leave both trees structurally valid and change only the secondary. This
// isolates the mutation proof from the writer's page-ownership admission.
pub fn mt_break(dir: &str, k: i64, id: i64, replacement: Option<(i64, i64)>) -> Result<(), Error> {
    let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
    let mut s_scope = Scoped::new(s, close_session);
    let s = &mut *s_scope;
    begin(&mut s.pager, Transaction::Auto)?;
    let Some(cat) = &s.catalog else {
        return Err(Error::Corrupt);
    };
    let ix = &cat.trees[cat.tables[0].secondaries[0].raw as usize];
    let mut vals: Vec<OwnedVal> = vec![OwnedVal::Int(k), OwnedVal::Int(id)];
    let mut buf = Bytes::new();
    put_record(&vals, 0, &[], &mut buf)?;
    change_cell(
        &mut s.pager,
        ix,
        Change::Remove(Key::Record(&buf, 2)),
        &mut s.tree,
    )?;
    if let Some(pair) = replacement {
        let (x, y) = pair;
        vals[0] = OwnedVal::Int(x);
        vals[1] = OwnedVal::Int(y);
        put_record(&vals, 0, &[], &mut buf)?;
        change_cell(
            &mut s.pager,
            ix,
            Change::Add(Key::Record(&buf, 2), &buf),
            &mut s.tree,
        )?;
    }
    commit_session(s)
}

pub fn mt_bound(s: &Session, col: u32, value: i64) -> Option<u64> {
    class_bound(&s.facts, TableId { raw: 0 }, ColumnId { raw: col }, value)
}

pub fn mt_proof(s: &mut Session, sql: &str) -> Result<SearchProof, Error> {
    let Some(cat) = &s.catalog else {
        return Err(Error::Corrupt);
    };
    let prog = compile(sql, cat, &[])?;
    let ProgramBody::Delete(m) = &prog.body else {
        return Err(Error::Corrupt);
    };
    bind_slots(&prog, sql, &[], &mut s.exec)?;
    let result: Result<_, Error> =
        (|| targets(&mut s.pager, cat, m, &s.facts, &mut s.exec, &mut s.work))();
    reset_work(&mut s.pager.work, &mut s.work);
    result
}

#[test]
fn mutation_p07_zero_bound_still_seeks_wrong_and_missing_primary_fail_before_fallback() -> TestResult
{
    for &id in [99i64, 2i64, 3i64].iter() {
        let tmp = TempDir::with_prefix("w3-mfake")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        assert_eq!(
            &*mt_run(
                dir,
                "CREATE TABLE t(id INTEGER PRIMARY KEY,k INT); CREATE INDEX ix ON t(k); INSERT INTO t VALUES(1,10),(2,20)"
            )?,
            ""
        );
        {
            let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
            let mut s_scope = Scoped::new(s, close_session);
            let s = &mut *s_scope;
            assert!(mt_bound(s, 1, 99) == Some(0));
            let start = s.pager.requests;
            assert!(matches!(
                mt_proof(s, "DELETE FROM t WHERE k=99")?,
                SearchProof::Bounded(_, 0)
            ));
            assert!(s.pager.requests > start);
            assert!(matches!(
                mt_proof(s, "DELETE FROM t WHERE k=10")?,
                SearchProof::Bounded(_, 1)
            ));
            s.facts.current = ClassWork::Unavailable;
            assert!(matches!(
                mt_proof(s, "DELETE FROM t WHERE k=10")?,
                SearchProof::Primary
            ));
        }
        if id == 99 {
            mt_break(dir, 20, 2, Some((99, 2)))?;
        } else {
            mt_break(dir, 10, 1, Some((10, id)))?;
        }
        let k = if id == 99 { 99i64 } else { 10 };
        assert!(matches!(
            mt_fails(
                dir,
                &Str::from(format!("DELETE FROM t WHERE k={k} RETURNING id"))
            )?,
            Error::Corrupt
        ));
        assert_eq!(ss_t_out(dir)?, 0);
        assert_eq!(
            &*mt_run(dir, "SELECT id,k FROM t ORDER BY id")?,
            "1\t10\n2\t20\n"
        );
    }
    Ok(())
}

#[test]
fn mutation_p07_missing_ordinary_and_unique_keys_defeat_both_ignore_and_replace() -> TestResult {
    for &unique in ["", "UNIQUE"].iter() {
        let tmp = TempDir::with_prefix("w3-mmiss")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        assert_eq!(
            &*mt_run(
                dir,
                &Str::from(format!(
                    "PRAGMA journal_mode=WAL; CREATE TABLE t(id INTEGER PRIMARY KEY,k INT); CREATE {unique} INDEX ix ON t(k); INSERT INTO t VALUES(1,1),(6,6),(7,7)"
                ))
            )?,
            "wal\n"
        );
        mt_break(dir, 6, 6, None)?;
        assert_eq!(
            &*mt_run(dir, "PRAGMA wal_checkpoint(TRUNCATE)")?,
            "0\t0\t0\n"
        );
        assert!(matches!(
            mt_fails(dir, "DELETE FROM t WHERE k=6 RETURNING id")?,
            Error::Corrupt
        ));
        assert_eq!(ss_t_out(dir)?, 0);
        assert!(matches!(
            mt_fails(dir, "UPDATE t SET k=8 WHERE id=6")?,
            Error::Corrupt
        ));
        if !unique.is_empty() {
            for &mode in ["IGNORE", "REPLACE", "ABORT"].iter() {
                assert!(matches!(
                    mt_fails(
                        dir,
                        &Str::from(format!("INSERT OR {mode} INTO t VALUES(8,6) RETURNING id"))
                    )?,
                    Error::Corrupt
                ));
                assert_eq!(ss_t_out(dir)?, 0);
            }
        }
        assert_eq!(ss_t_wal(dir)?, 0);
        assert_eq!(&*mt_run(dir, "SELECT id,k FROM t WHERE id=6")?, "6\t6\n");
    }
    Ok(())
}

#[test]
fn mutation_p07_serial_7_integral_real_survives_lookup_and_is_removed_from_both_trees() -> TestResult
{
    let tmp = TempDir::with_prefix("w3-mreal")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    fs::write(
        &Str::from(format!("{dir}/db")),
        &cluster_seed(ClusterCase::SerialSeven),
    )?;
    {
        let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        assert!(matches!(mt_bound(s, 1, 1), None));
        assert!(mt_bound(s, 0, 2) == Some(1));
        assert!(matches!(
            mt_proof(s, "DELETE FROM c WHERE k=1")?,
            SearchProof::Primary
        ));
    }
    assert_eq!(
        &*mt_run(
            dir,
            "SELECT typeof(k) FROM c WHERE pk=2; DELETE FROM c WHERE k=1 RETURNING pk; SELECT pk,k FROM c ORDER BY pk"
        )?,
        "real\n2\n1\t10\n3\t20\n"
    );
    assert_eq!(
        &*mt_run(dir, "SELECT count(*) FROM c INDEXED BY ck WHERE k=1")?,
        "0\n"
    );
    Ok(())
}

#[test]
fn mutation_p07_pre_alter_short_fields_use_7_and_explicit_null_stays_null() -> TestResult {
    let tmp = TempDir::with_prefix("w3-mshort")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    fs::write(&Str::from(format!("{dir}/db")), &default_rows()?)?;
    let sql = "BEGIN; INSERT INTO t(id) VALUES(5); DELETE FROM t WHERE k=7 RETURNING id; SELECT id,k FROM t ORDER BY id; COMMIT";
    assert_eq!(&*mt_run(dir, sql)?, "1\n2\n5\n3\t\n4\t16391\n");
    assert_eq!(
        &*mt_run(dir, "SELECT count(*) FROM t INDEXED BY ix WHERE k=7")?,
        "0\n"
    );
    Ok(())
}

#[test]
fn mutation_p07_class_evidence_forks_once_ignore_victims_nonintegers_and_rollback() -> TestResult {
    let tmp = TempDir::with_prefix("w3-mclass")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*mt_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY,k INT UNIQUE,v INT); INSERT INTO t VALUES(1,1,9),(2,2,9)"
        )?,
        ""
    );
    let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
    let mut s_scope = Scoped::new(s, close_session);
    let s = &mut *s_scope;
    let mut out = Output::memory();
    for &value in ["1.5", "'text'", "x'ff'"].iter() {
        assert!(mt_bound(s, 1, 1) == Some(1));
        assert!(mt_bound(s, 2, 9) == Some(2));
        let _ = execute_one(s, "BEGIN", false, &mut out)?;
        let _ = execute_one(
            s,
            &Str::from(format!(
                "INSERT OR IGNORE INTO t VALUES(1,{value},0) RETURNING id"
            )),
            false,
            &mut out,
        )?;
        assert!(out.buf.is_empty() && matches!(s.facts.current, ClassWork::Same));
        let _ = execute_one(
            s,
            &Str::from(format!("UPDATE t SET k={value},v=8 WHERE id=1")),
            false,
            &mut out,
        )?;
        assert!(matches!(mt_bound(s, 1, 1), None));
        assert!(mt_bound(s, 2, 8) == Some(1) && mt_bound(s, 2, 9) == Some(1));
        let _ = execute_one(s, "DELETE FROM t WHERE id=1", false, &mut out)?;
        assert!(matches!(mt_bound(s, 1, 1), None) && mt_bound(s, 2, 8) == Some(0));
        let _ = execute_one(s, "ROLLBACK", false, &mut out)?;
    }
    let _ = execute_one(
        s,
        "INSERT OR REPLACE INTO t VALUES(1,2,-1)",
        false,
        &mut out,
    )?;
    assert!(mt_bound(s, 1, 1) == Some(0) && mt_bound(s, 1, 2) == Some(1));
    assert!(mt_bound(s, 2, 9) == Some(0) && mt_bound(s, 2, -1) == Some(1));
    Ok(())
}

#[test]
fn mutation_implicit_negative_maximum_and_max_rowid_use_current_storage() -> TestResult {
    let tmp = TempDir::with_prefix("w3-mmax")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*mt_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY); INSERT INTO t VALUES(-7),(NULL),(NULL) RETURNING id"
        )?,
        "-7\n-6\n-5\n"
    );
    assert_eq!(
        &*mt_run(
            dir,
            "INSERT INTO t VALUES(9223372036854775807),(NULL),(NULL); SELECT count(*) FROM t WHERE id BETWEEN 1 AND 4611686018427387904"
        )?,
        "2\n"
    );
    assert!(matches!(
        mt_fails(dir, "UPDATE t SET rowid=NULL WHERE id=-7")?,
        Error::Mismatch
    ));
    assert!(matches!(
        mt_fails(dir, "INSERT OR IGNORE INTO t VALUES(1.5)")?,
        Error::Mismatch
    ));
    Ok(())
}

#[test]
fn mutation_values_cache_never_replays_tuples_check_null_defaults_old_rhs_and_alias() -> TestResult
{
    let tmp = TempDir::with_prefix("w3-mvals")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let sql = "CREATE TABLE t(id INTEGER PRIMARY KEY,k INT NOT NULL DEFAULT 7,v INT CHECK(v>0)); INSERT INTO t VALUES(1,'4',NULL) RETURNING *; INSERT INTO t VALUES(2,3,2),(3,5,1) RETURNING *; INSERT OR REPLACE INTO t VALUES(1,NULL,9) RETURNING k; UPDATE t SET rowid=id+10,k=v,v=k WHERE id=2 RETURNING id,k,v";
    assert_eq!(
        &*mt_run(dir, sql)?,
        "1\t4\t\n2\t3\t2\n3\t5\t1\n7\n12\t2\t3\n"
    );
    assert_eq!(
        &*mt_run(dir, "UPDATE OR IGNORE t SET v=0 RETURNING id")?,
        ""
    );
    Ok(())
}

pub fn mt_requests(s: &mut Session, sql: &str) -> Result<u64, Error> {
    let mut out = Output::memory();
    let before = s.pager.requests;
    let result = execute_one(
        s,
        &Str::from(format!("{sql} RETURNING id")),
        false,
        &mut out,
    )?;
    if result.rows != 1 || result.peak_rows != 1 {
        return Err(Error::Corrupt);
    }
    Ok(s.pager.requests - before)
}

#[test]
fn mutation_disjoint_update_has_zero_extra_probes_and_no_secondary_version() -> TestResult {
    let tmp = TempDir::with_prefix("w3-mslots")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let seed = "CREATE TABLE t(id INTEGER PRIMARY KEY,k TEXT COLLATE NOCASE UNIQUE,v INT); CREATE TABLE u(id INTEGER PRIMARY KEY,k TEXT,v INT); INSERT INTO t VALUES(1,'A',2); INSERT INTO u VALUES(1,'A',2)";
    assert_eq!(&*mt_run(dir, seed)?, "");
    let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
    let mut s_scope = Scoped::new(s, close_session);
    let s = &mut *s_scope;
    begin(&mut s.pager, Transaction::Explicit)?;
    let ix = {
        let Some(cat) = &s.catalog else {
            return Err(Error::Corrupt.into());
        };
        let prog = compile("UPDATE t SET v=3 WHERE id=1", cat, &[])?;
        assert_eq!(&*ss_t_indexes(cat, &prog), "");
        cat.trees[cat.tables[0].secondaries[0].raw as usize].root
    };
    let baseline = mt_requests(s, "UPDATE u SET v=3 WHERE id=1")?;
    assert_eq!(mt_requests(s, "UPDATE t SET v=3 WHERE id=1")?, baseline);
    assert!(matches!(
        {
            let d = s.pager.edits.heads;
            lookup_entry(&mut s.pager.work, d, ix)
        }?,
        None
    ));
    let _ = mt_requests(s, "UPDATE t SET k=k WHERE id=1")?;
    assert!(matches!(
        {
            let d = s.pager.edits.heads;
            lookup_entry(&mut s.pager.work, d, ix)
        }?,
        None
    ));
    let _ = mt_requests(s, "UPDATE t SET k='a' WHERE id=1")?;
    assert!(matches!(
        {
            let d = s.pager.edits.heads;
            lookup_entry(&mut s.pager.work, d, ix)
        }?,
        Some(_)
    ));
    Ok(())
}

#[test]
fn mutation_statement_spool_resets_on_success_and_error_and_retains_only_the_private_file()
-> TestResult {
    let tmp = TempDir::with_prefix("w3-mreset")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let wide = bytes_to_str(&tt_text(0, 68000))?;
    assert_eq!(
        &*mt_run(
            dir,
            &Str::from(format!(
                "CREATE TABLE t(id INTEGER PRIMARY KEY,v TEXT); INSERT INTO t VALUES(1,'{wide}'),(2,'small')"
            ))
        )?,
        ""
    );
    let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
    let mut s_scope = Scoped::new(s, close_session);
    let s = &mut *s_scope;
    let mut out = Output::memory();
    begin(&mut s.pager, Transaction::Explicit)?;
    let res = execute_one(s, "INSERT INTO t SELECT id+2,v FROM t", false, &mut out)?;
    assert!(res.rows == 0 && res.peak_rows == 0);
    let Some(file) = s.pager.work.spool_file else {
        return Err(Error::Corrupt.into());
    };
    assert!(s.pager.work.spool_top == 0 && matches!(s.work.targets.span, None));
    assert!(s.work.targets.memory.is_empty() && s.work.targets.pos == 0);
    let _ = execute_one(s, "DELETE FROM t WHERE id=3 RETURNING id", false, &mut out)?;
    assert_eq!(&*bytes_to_str(&out.buf)?, "3\n");
    let attempted = execute_one(s, "INSERT INTO t SELECT id,v FROM t", false, &mut out);
    assert!(matches!(attempted, Err(Error::Constraint)));
    let Some(reused) = s.pager.work.spool_file else {
        return Err(Error::Corrupt.into());
    };
    assert!(reused.id == file.id && reused.read == file.read && reused.write == file.write);
    assert!(
        s.pager.work.spool_top == 0
            && matches!(s.work.targets.span, None)
            && s.work.targets.pos == 0
    );
    assert!(s.work.affected == 0 && s.work.conflicts.is_empty());
    assert!(s.work.key_buf.bytes.is_empty() && s.work.val_buf.bytes.is_empty());
    Ok(())
}

#[test]
fn mutation_verified_composite_range_returns_original_signed_and_clustered_locators_in_primary_order()
-> TestResult {
    let tmp = TempDir::with_prefix("w3-morder")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let sql = "CREATE TABLE t(id INTEGER PRIMARY KEY,k INT,v INT); CREATE INDEX ix ON t(k DESC,v); INSERT INTO t VALUES(2,4,1),(-3,4,6),(1,4,2); CREATE TABLE w(k TEXT COLLATE NOCASE,n INT,v INT,PRIMARY KEY(k DESC,n),UNIQUE(v,n)) WITHOUT ROWID; INSERT INTO w VALUES('a',1,4),('c',2,4),('B',3,4)";
    assert_eq!(&*mt_run(dir, sql)?, "");
    assert_eq!(
        &*mt_run(dir, "UPDATE t SET id=id+10 WHERE k=4 RETURNING id")?,
        "7\n11\n12\n"
    );
    assert_eq!(
        &*mt_run(
            dir,
            "UPDATE w SET k='z',n=5 WHERE n=3 AND k='b' RETURNING k,n"
        )?,
        "z\t5\n"
    );
    assert_eq!(
        &*mt_run(dir, "DELETE FROM w WHERE v=4 RETURNING k,n")?,
        "z\t5\nc\t2\na\t1\n"
    );
    assert_eq!(
        &*mt_run(
            dir,
            "SELECT count(*) FROM w INDEXED BY sqlite_autoindex_w_2"
        )?,
        "0\n"
    );
    Ok(())
}

#[test]
fn mutation_p07_verified_equality_consumes_promoted_entries_loose_bounds_and_disabled_counts()
-> TestResult {
    let tmp = TempDir::with_prefix("w3-mrange")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let mut sql = Bytes::new();
    sql.extend_from_slice(
        b"CREATE TABLE t(id INTEGER PRIMARY KEY,k INT,v TEXT); INSERT INTO t VALUES",
    );
    for i in 1u64..801 {
        if i > 1 {
            sql.push(b',');
        }
        sql.extend_from_slice(Str::from(format!("({i},7,'v{i}')")).as_bytes());
    }
    sql.extend_from_slice(b"; CREATE INDEX ix ON t(k); CREATE UNIQUE INDEX ux ON t(v)");
    assert_eq!(&*mt_run(dir, &bytes_to_str(&sql)?)?, "");
    let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
    let mut s_scope = Scoped::new(s, close_session);
    let s = &mut *s_scope;
    let mut out = Output::memory();
    begin(&mut s.pager, Transaction::Explicit)?;
    assert!(mt_bound(s, 1, 7) == Some(800));
    assert!(matches!(
        mt_proof(s, "DELETE FROM t WHERE k=7")?,
        SearchProof::Bounded(_, 800)
    ));
    let _ = execute_one(
        s,
        "INSERT INTO t VALUES(801,16391,'y'),(802,NULL,'z')",
        false,
        &mut out,
    )?;
    assert!(mt_bound(s, 1, 7) == Some(801));
    assert!(matches!(
        mt_proof(s, "DELETE FROM t WHERE k=7")?,
        SearchProof::Primary
    ));
    assert!(coverage_matches(
        s.facts.coverage[1],
        s.pager.schema_epoch,
        s.pager.mutation
    ));
    s.facts.current = ClassWork::Unavailable;
    assert!(matches!(
        mt_proof(s, "DELETE FROM t WHERE k=7")?,
        SearchProof::Primary
    ));
    let _ = execute_one(
        s,
        "DELETE FROM t WHERE k=16391 RETURNING id",
        true,
        &mut out,
    )?;
    assert_eq!(&*bytes_to_str(&out.buf)?, "id\n801\n");
    Ok(())
}

#[test]
fn mutation_p07_accepted_integral_real_disables_only_its_column_even_when_numerically_equal()
-> TestResult {
    let tmp = TempDir::with_prefix("w3-mserial")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*mt_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY,k INT,v INT); CREATE INDEX ix ON t(k); INSERT INTO t VALUES(1,1,9)"
        )?,
        ""
    );
    let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
    let mut s_scope = Scoped::new(s, close_session);
    let s = &mut *s_scope;
    begin(&mut s.pager, Transaction::Explicit)?;
    assert!(mt_bound(s, 1, 1) == Some(1));
    // Bypass literal affinity: the editor must account for a real serial 7.
    let Some(cat) = &s.catalog else {
        return Err(Error::Corrupt.into());
    };
    let before = WriteRow {
        id: 1,
        vals: vec![OwnedVal::Int(1), OwnedVal::Int(1), OwnedVal::Int(9)],
    };
    let after = WriteRow {
        id: 1,
        vals: vec![OwnedVal::Int(1), OwnedVal::Real(1.0), OwnedVal::Int(9)],
    };
    let edit = RowChange::Update(before, after);
    let table = TableId { raw: 0 };
    let set = IndexSet::Selected(&cat.tables[0].secondaries);
    assert!(matches!(
        check_change(
            &mut s.pager,
            cat,
            table,
            set,
            &s.facts,
            &edit,
            Conflict::Abort,
            &mut s.work
        )?,
        Decision::Apply
    ));
    apply_change(
        &mut s.pager,
        cat,
        table,
        set,
        &mut s.facts,
        edit,
        &mut s.work,
        &mut s.tree,
    )?;
    assert!(matches!(mt_bound(s, 1, 1), None) && mt_bound(s, 2, 9) == Some(1));
    reset_work(&mut s.pager.work, &mut s.work);
    let mut out = Output::memory();
    let _ = execute_one(
        s,
        "DELETE FROM t WHERE k=1 RETURNING typeof(k)",
        false,
        &mut out,
    )?;
    assert_eq!(&*bytes_to_str(&out.buf)?, "real\n");
    Ok(())
}

#[test]
fn mutation_single_row_inserts_in_rowid_order_keep_table_leaves_packed() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA page_size=512; CREATE TABLE t(a); BEGIN")?;
        for _ in 0..500u64 {
            let _ = db.exec("INSERT INTO t VALUES(zeroblob(90))")?;
        }
        let _ = db.exec("COMMIT")?;
        assert_eq!(
            connection_int(db, "SELECT count(*) FROM t WHERE length(a)=90")?,
            500
        );
        // Five rows fit per leaf. Allow room for the schema, the initial
        // root split and the branch pages above the 100 leaves.
        assert!(connection_int(db, "PRAGMA page_count")? <= 110);
        assert_eq!(&*w8_query_str(db, "PRAGMA integrity_check")?, "ok");
        Ok(())
    }
}

#[test]
fn mutation_ascending_runs_flush_before_conflicts_overflow_savepoint_undo_and_a_late_error()
-> TestResult {
    let tmp = TempDir::with_prefix("w4-append")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*mt_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY,v INT NOT NULL,s TEXT)"
        )?,
        ""
    );
    let mut batch = Str::lit("INSERT INTO t VALUES");
    for i in 1u64..1201 {
        if i != 1 {
            batch.push_str(",");
        }
        batch.push_str(&Str::from(format!("({i},{i},'a''longish string')")));
    }
    assert!(matches!(
        mt_fails(dir, &Str::from(format!("{batch},(1199,0,'duplicate')")))?,
        Error::Constraint
    ));
    assert_eq!(&*mt_run(dir, "SELECT count(*) FROM t")?, "0\n");
    let wide = bytes_to_str(&tt_text(3, 9000))?;
    let sql = Str::from(format!(
        "BEGIN; {batch}; SAVEPOINT s; INSERT OR REPLACE INTO t VALUES(1201,1,'one'),(1201,2,'two'),(NULL,3,'{wide}'),(7,4,'four'),(NULL,5,'five'); SELECT count(*),sum(v) FROM t; SELECT id,length(s) FROM t WHERE id=1202; ROLLBACK TO s; RELEASE s; COMMIT"
    ));
    assert_eq!(&*mt_run(dir, &sql)?, "1203\t720607\n1202\t9000\n");
    assert_eq!(
        &*mt_run(
            dir,
            "INSERT OR IGNORE INTO t VALUES(1201,1,'x'),(1201,0,'dup'),(NULL,2,'y'); SELECT count(*),sum(v) FROM t; SELECT s FROM t WHERE id=1200"
        )?,
        "1202\t720603\na'longish string\n"
    );
    Ok(())
}

#[test]
fn mutation_sum_changes_storage_shape_and_falls_back_at_integer_overflow() -> TestResult {
    let tmp = TempDir::with_prefix("w4-sum")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let sql = "CREATE TABLE t(s TEXT,v INT); INSERT INTO t VALUES('abcde',-123),('abcde',54),('abcd',1000),('abcd',-256),('abcdef',NULL),('abcdef',1),('abcde',1.5),('abcde',2); SELECT sum(v),count(*) FROM t";
    assert_eq!(&*mt_run(dir, sql)?, "679.5\t8\n");
    assert_eq!(
        &*mt_run(
            dir,
            "DELETE FROM t; INSERT INTO t VALUES('abcde',9223372036854775807),('abcde',9223372036854775807)"
        )?,
        ""
    );
    assert!(matches!(
        mt_fails(dir, "SELECT sum(v) FROM t")?,
        Error::IntegerOverflow
    ));
    Ok(())
}

#[test]
fn mutation_statement_rollback_isolates_a_failed_row_in_begin_and_auto() -> TestResult {
    let tmp = TempDir::with_prefix("w3-stmt")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*mt_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY, k TEXT UNIQUE, n INT CHECK(n>=0))"
        )?,
        ""
    );
    let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
    let mut s_scope = Scoped::new(s, close_session);
    let s = &mut *s_scope;
    let mut out = Output::memory();
    let result: Result<_, AnyError> = (|| {
        let _ = execute_one(s, "BEGIN", false, &mut out)?;
        let _ = execute_one(s, "INSERT INTO t VALUES(1,'a',3)", false, &mut out)?;
        let bad_insert = execute_one(
            s,
            "INSERT INTO t VALUES(2,'b',4),(3,'a',5)",
            false,
            &mut out,
        );
        assert!(matches!(bad_insert, Err(Error::Constraint)));
        assert!(in_transaction(&s.pager));
        let _ = execute_one(
            s,
            "INSERT INTO t VALUES(2,'c',6),(3,'d',7)",
            false,
            &mut out,
        )?;
        let bad_update = execute_one(s, "UPDATE t SET k='x'", false, &mut out);
        assert!(matches!(bad_update, Err(Error::Constraint)));
        assert!(in_transaction(&s.pager));
        let _ = execute_one(s, "COMMIT", false, &mut out)?;
        out.buf.clear();
        let _ = execute_one(s, "SELECT id,k,n FROM t ORDER BY id", false, &mut out)?;
        assert_eq!(&*bytes_to_str(&out.buf)?, "1\ta\t3\n2\tc\t6\n3\td\t7\n");
        let auto_bad = execute_one(
            s,
            "INSERT INTO t VALUES(4,'e',8),(5,'a',9)",
            false,
            &mut out,
        );
        assert!(matches!(auto_bad, Err(Error::Constraint)));
        assert!(!in_transaction(&s.pager));
        out.buf.clear();
        let _ = execute_one(s, "SELECT count(*),max(id) FROM t", false, &mut out)?;
        assert_eq!(&*bytes_to_str(&out.buf)?, "3\t3\n");
        let compile_bad = match 'try_1: {
            let _ = match execute_one(s, "INSERT INTO t VALUES(4,'e',8", false, &mut out) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Sql(_)),
        };
        assert!(compile_bad);
        assert!(!in_transaction(&s.pager));
        let _ = execute_one(s, "INSERT INTO t VALUES(4,'e',8)", false, &mut out)?;
        let _ = execute_one(s, "BEGIN", false, &mut out)?;
        let _ = execute_one(s, "INSERT INTO t VALUES(5,'f',9)", false, &mut out)?;
        let _ = execute_one(s, "COMMIT", false, &mut out)?;
        out.buf.clear();
        let _ = execute_one(s, "SELECT id,k FROM t ORDER BY id", false, &mut out)?;
        assert_eq!(&*bytes_to_str(&out.buf)?, "1\ta\n2\tc\n3\td\n4\te\n5\tf\n");
        Ok(())
    })();
    out.release();
    result
}

#[test]
fn mutation_failed_insert_returning_leaves_caller_output_untouched_in_begin_and_auto() -> TestResult
{
    let tmp = TempDir::with_prefix("w3-retstage")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*mt_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY, k TEXT UNIQUE, n INT CHECK(n>=0)); INSERT INTO t VALUES(1,'a',3)"
        )?,
        ""
    );
    let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
    let mut s_scope = Scoped::new(s, close_session);
    let s = &mut *s_scope;
    let mut out = Output::memory();
    let result: Result<_, AnyError> = (|| {
        let _ = execute_one(s, "BEGIN", false, &mut out)?;
        let _ = execute_one(s, "SELECT 1", false, &mut out)?;
        assert_eq!(&*bytes_to_str(&out.buf)?, "1\n");
        let bad = execute_one(
            s,
            "INSERT INTO t VALUES(2,'b',4),(3,'a',5) RETURNING id",
            false,
            &mut out,
        );
        assert!(matches!(bad, Err(Error::Constraint)));
        assert_eq!(&*bytes_to_str(&out.buf)?, "1\n");
        let ok = execute_one(
            s,
            "INSERT INTO t VALUES(2,'b',4) RETURNING id,k",
            false,
            &mut out,
        )?;
        assert!(ok.rows == 1 && ok.peak_rows == 1);
        assert_eq!(&*bytes_to_str(&out.buf)?, "1\n2\tb\n");
        let _ = execute_one(s, "COMMIT", false, &mut out)?;
        out.buf.clear();
        let auto_bad = execute_one(
            s,
            "INSERT INTO t VALUES(3,'c',5),(4,'a',6) RETURNING id",
            false,
            &mut out,
        );
        assert!(matches!(auto_bad, Err(Error::Constraint)));
        assert_eq!(&*bytes_to_str(&out.buf)?, "");
        assert!(!in_transaction(&s.pager));
        let _ = execute_one(s, "SELECT id,k FROM t ORDER BY id", false, &mut out)?;
        assert_eq!(&*bytes_to_str(&out.buf)?, "1\ta\n2\tb\n");
        Ok(())
    })();
    out.release();
    result
}

#[test]
fn mutation_successful_returning_spill_survives_statement_staging() -> TestResult {
    let tmp = TempDir::with_prefix("w3-retspill")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let wide = bytes_to_str(&tt_text(0, 68000))?;
    let sql = Str::from(format!(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, s TEXT); INSERT INTO t VALUES(1,'{wide}'),(2,'{wide}') RETURNING id,s"
    ));
    assert_eq!(
        &*mt_run(dir, &sql)?,
        &*Str::from(format!("1\t{wide}\n2\t{wide}\n"))
    );
    assert_eq!(
        &*mt_run(dir, "SELECT count(*),sum(length(s)) FROM t")?,
        "2\t136000\n"
    );
    Ok(())
}

#[test]
fn mutation_returning_over_the_caller_budget_aborts_before_commit() -> TestResult {
    let tmp = TempDir::with_prefix("w3-retbudget")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*mt_run(dir, "CREATE TABLE t(id INTEGER PRIMARY KEY, k TEXT)")?,
        ""
    );
    let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
    let mut s_scope = Scoped::new(s, close_session);
    let s = &mut *s_scope;
    let mut out = Output::memory();
    let result: Result<_, AnyError> = (|| {
        // Leave less room than one RETURNING row, so only the staged bytes
        // decide whether the statement may commit.
        let full: u64 = MAX_RETAINED - 16;
        out.buf.resize(full as usize, 0);
        let _ = execute_one(s, "BEGIN", false, &mut out)?;
        let inside = execute_one(
            s,
            "INSERT INTO t VALUES(1,'0123456789012345678901234567890123') RETURNING k",
            false,
            &mut out,
        );
        assert!(matches!(inside, Err(Error::ResourceLimit)));
        assert!(in_transaction(&s.pager));
        assert_eq!(out.buf.len() as u64, full);
        let _ = execute_one(s, "COMMIT", false, &mut out)?;
        let auto = execute_one(
            s,
            "INSERT INTO t VALUES(2,'0123456789012345678901234567890123') RETURNING k",
            false,
            &mut out,
        );
        assert!(matches!(auto, Err(Error::ResourceLimit)));
        assert!(!in_transaction(&s.pager));
        assert_eq!(out.buf.len() as u64, full);
        out.buf.clear();
        let _ = execute_one(s, "SELECT count(*),max(id) FROM t", false, &mut out)?;
        assert_eq!(&*bytes_to_str(&out.buf)?, "0\t\n");
        Ok(())
    })();
    out.release();
    result
}

#[test]
fn mutation_returning_replays_adjacent_identical_spill_blocks() -> TestResult {
    let tmp = TempDir::with_prefix("w3-retrep")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    // One row plus its newline is exactly FLUSH_AT, so four equal rows
    // stage as one spilled block with a repeat span, not four reads.
    let wide = bytes_to_str(&tt_text(0, 65535))?;
    let sql = Str::from(format!(
        "CREATE TABLE t(s TEXT); INSERT INTO t VALUES('{wide}'),('{wide}'),('{wide}'),('{wide}') RETURNING s"
    ));
    assert_eq!(
        &*mt_run(dir, &sql)?,
        &*Str::from(format!("{wide}\n{wide}\n{wide}\n{wide}\n"))
    );
    assert_eq!(
        &*mt_run(dir, "SELECT count(*),sum(length(s)) FROM t")?,
        "4\t262140\n"
    );
    Ok(())
}

pub fn mt_exec(s: &mut Session, sql: &str) -> Result<Str, Error> {
    let mut out = Output::memory();
    let result: Result<_, Error> = (|| {
        let _ = execute_one(s, sql, false, &mut out)?;
        Ok(bytes_to_str(&out.buf).unwrap_or_default().to_text())
    })();
    out.release();
    result
}

pub fn mt_cov_exact(s: &Session, index_slot: u64) -> bool {
    let Some(cat) = &s.catalog else {
        return false;
    };
    index_slot < s.facts.coverage.len() as u64
        && coverage_matches(
            s.facts.coverage[index_slot as usize],
            cat.epoch,
            s.pager.mutation,
        )
}

#[test]
fn mutation_unique_certification_stays_exact_across_5000_inserts_upserts_autoinc_and_savepoints()
-> TestResult {
    let tmp = TempDir::with_prefix("w3-mcert-tx")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*mt_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY, k TEXT UNIQUE, v INT); CREATE TABLE a(id INTEGER PRIMARY KEY AUTOINCREMENT, k TEXT UNIQUE)"
        )?,
        ""
    );
    let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
    let mut s_scope = Scoped::new(s, close_session);
    let s = &mut *s_scope;
    let _ = mt_exec(s, "BEGIN")?;
    for i in 0i64..5000 {
        let _ = mt_exec(
            s,
            &Str::from(format!("INSERT INTO t VALUES({i}, 'k{i}', {i})")),
        )?;
        if i == 0 || i == 1 || i == 4999 {
            assert!(mt_cov_exact(s, 0));
        }
    }
    // NULL duplicates remain permitted and keep the certificate exact.
    let _ = mt_exec(s, "INSERT INTO t VALUES(90001, NULL, 1)")?;
    let _ = mt_exec(s, "INSERT INTO t VALUES(90002, NULL, 2)")?;
    assert!(mt_cov_exact(s, 0));
    // Duplicate UNIQUE rejects and stales the certificate until the next write re-certifies.
    assert!(matches!(
        mt_exec(s, "INSERT INTO t VALUES(90003, 'k42', 0)"),
        Err(Error::Constraint)
    ));
    assert!(!mt_cov_exact(s, 0));
    let _ = mt_exec(s, "INSERT INTO t VALUES(90003, 'fresh', 3)")?;
    assert!(mt_cov_exact(s, 0));
    // SAVEPOINT + ROLLBACK TO stales the certificate; re-insert re-certifies; RELEASE keeps it.
    let _ = mt_exec(s, "SAVEPOINT sp")?;
    let _ = mt_exec(s, "INSERT INTO t VALUES(90004, 'rolled', 4)")?;
    assert!(mt_cov_exact(s, 0));
    let _ = mt_exec(s, "ROLLBACK TO sp")?;
    assert!(!mt_cov_exact(s, 0));
    let _ = mt_exec(s, "INSERT INTO t VALUES(90004, 'rolled', 40)")?;
    assert!(mt_cov_exact(s, 0));
    let _ = mt_exec(s, "RELEASE sp")?;
    assert!(mt_cov_exact(s, 0));
    // 5000 UPSERTs (half conflict DO UPDATE, half insert) stay certified.
    for i in 2500i64..7500 {
        let _ = mt_exec(
            s,
            &Str::from(format!(
                "INSERT INTO t VALUES(100000 + {i}, 'k{i}', {i}) ON CONFLICT(k) DO UPDATE SET v = excluded.v + 1"
            )),
        )?;
    }
    assert!(mt_cov_exact(s, 0));
    let _ = mt_exec(
        s,
        "INSERT INTO t VALUES(200000, 'k0', 999) ON CONFLICT(k) DO NOTHING",
    )?;
    assert!(mt_cov_exact(s, 0));
    // AUTOINCREMENT updates sqlite_sequence without dropping secondary certification.
    for i in 0i64..200 {
        let _ = mt_exec(s, &Str::from(format!("INSERT INTO a(k) VALUES('a{i}')")))?;
    }
    assert!(mt_cov_exact(s, 1));
    // COMMIT rekeys exact certificates cleanly across the epoch bump.
    let _ = mt_exec(s, "COMMIT")?;
    assert!(mt_cov_exact(s, 0));
    assert!(mt_cov_exact(s, 1));
    assert_eq!(&*mt_exec(s, "SELECT count(*) FROM t")?, "7504\n");
    assert_eq!(&*mt_exec(s, "SELECT v FROM t WHERE k='k2500'")?, "2501\n");
    assert_eq!(&*mt_exec(s, "SELECT v FROM t WHERE k='k0'")?, "0\n");
    assert_eq!(&*mt_exec(s, "SELECT v FROM t WHERE k='rolled'")?, "40\n");
    assert_eq!(&*mt_exec(s, "SELECT count(*) FROM a")?, "200\n");
    Ok(())
}

#[test]
fn mutation_unique_certification_rekeys_across_wal_autocommit_and_invalidates_on_rollback_external_write_or_corruption()
-> TestResult {
    let tmp = TempDir::with_prefix("w3-mcert-wal")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*mt_run(
            dir,
            "PRAGMA journal_mode=WAL; CREATE TABLE t(id INTEGER PRIMARY KEY, k INT UNIQUE); CREATE TABLE p(id INTEGER PRIMARY KEY, k INT, active INT); CREATE UNIQUE INDEX ip ON p(k) WHERE active = 1; CREATE TABLE src(k TEXT); CREATE TABLE dst(id INTEGER PRIMARY KEY, k TEXT UNIQUE); CREATE TRIGGER tr AFTER INSERT ON src BEGIN INSERT INTO dst(k) VALUES(NEW.k); END"
        )?,
        "wal\n"
    );
    // Reopen as SharedWriter and verify autocommit keeps coverage exact without full scans.
    let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
    let mut s_scope = Scoped::new(s, close_session);
    let s = &mut *s_scope;
    for i in 1i64..250 {
        let _ = mt_exec(s, &Str::from(format!("INSERT INTO t VALUES({i}, {i})")))?;
        assert!(mt_cov_exact(s, 0));
    }
    let req_before = s.pager.requests;
    for i in 250i64..300 {
        let _ = mt_exec(s, &Str::from(format!("INSERT INTO t VALUES({i}, {i})")))?;
    }
    assert!(s.pager.requests - req_before < 4000);
    // Partial UNIQUE index: duplicates allowed when predicate is false, rejected when true.
    let _ = mt_exec(s, "INSERT INTO p VALUES(1, 10, 0), (2, 10, 0), (3, 10, 1)")?;
    assert!(matches!(
        mt_exec(s, "INSERT INTO p VALUES(4, 10, 1)"),
        Err(Error::Constraint)
    ));
    assert!(matches!(
        mt_exec(s, "UPDATE p SET active = 1 WHERE id = 1"),
        Err(Error::Constraint)
    ));
    let _ = mt_exec(s, "UPDATE p SET active = 0 WHERE id = 3")?;
    let _ = mt_exec(s, "UPDATE p SET active = 1 WHERE id = 1")?;
    assert_eq!(&*mt_exec(s, "SELECT count(*) FROM p")?, "3\n");
    // Trigger-driven inserts certify on the first write and reject duplicates.
    let _ = mt_exec(s, "INSERT INTO src VALUES('x1')")?;
    assert!(mt_cov_exact(s, 2));
    let _ = mt_exec(s, "INSERT INTO src VALUES('x2')")?;
    assert!(mt_cov_exact(s, 2));
    assert!(matches!(
        mt_exec(s, "INSERT INTO src VALUES('x1')"),
        Err(Error::Constraint)
    ));
    assert_eq!(&*mt_exec(s, "SELECT count(*) FROM dst")?, "2\n");
    // ROLLBACK keeps a committed certificate, and drops one proved only inside the transaction.
    let _ = mt_exec(s, "INSERT INTO t VALUES(300, 300)")?;
    assert!(mt_cov_exact(s, 0));
    let _ = mt_exec(s, "BEGIN")?;
    let _ = mt_exec(s, "INSERT INTO t VALUES(301, 301)")?;
    let _ = mt_exec(s, "ROLLBACK")?;
    assert!(mt_cov_exact(s, 0));
    s.facts.coverage.clear();
    let _ = mt_exec(s, "BEGIN")?;
    let _ = mt_exec(s, "INSERT INTO t VALUES(301, 301)")?;
    assert!(mt_cov_exact(s, 0));
    let _ = mt_exec(s, "ROLLBACK")?;
    assert!(!mt_cov_exact(s, 0));
    // External writer commit forces reload and catches a colliding insert.
    let _ = mt_exec(s, "INSERT INTO t VALUES(301, 301)")?;
    assert!(mt_cov_exact(s, 0));
    {
        let s2 = write_session(&Str::from(format!("{dir}/db")), dir)?;
        let mut s2_scope = Scoped::new(s2, close_session);
        let s2 = &mut *s2_scope;
        let _ = mt_exec(s2, "INSERT INTO t VALUES(302, 302)")?;
    }
    assert!(matches!(
        mt_exec(s, "INSERT INTO t VALUES(303, 302)"),
        Err(Error::Constraint)
    ));
    assert_eq!(&*mt_exec(s, "SELECT count(*) FROM t")?, "302\n");
    // External corruption (missing entry) is rejected on even a non-colliding insert.
    let _ = mt_exec(s, "INSERT INTO t VALUES(303, 303)")?;
    assert!(mt_cov_exact(s, 0));
    mt_break(dir, 10, 10, None)?;
    assert!(matches!(
        mt_exec(s, "INSERT INTO t VALUES(999, 999)"),
        Err(Error::Corrupt)
    ));
    // Fresh reopen against a misdirected/forged entry also fails Corrupt.
    mt_break(dir, 20, 20, Some((20, 9999)))?;
    assert!(matches!(
        mt_fails(dir, "INSERT INTO t VALUES(998, 998)")?,
        Error::Corrupt
    ));
    Ok(())
}

#[test]
fn mutation_bare_vacuum_and_vacuum_main_compact_and_clear_coverage() -> TestResult {
    let tmp = TempDir::with_prefix("w3-mvac")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*mt_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY, k INT UNIQUE, pad TEXT)"
        )?,
        ""
    );
    let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
    let mut s_scope = Scoped::new(s, close_session);
    let s = &mut *s_scope;
    let _ = mt_exec(s, "BEGIN")?;
    for i in 1i64..400 {
        let _ = mt_exec(
            s,
            &Str::from(format!(
                "INSERT INTO t VALUES({i}, {i}, '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef')"
            )),
        )?;
    }
    let _ = mt_exec(s, "COMMIT")?;
    assert!(mt_cov_exact(s, 0));
    let _ = mt_exec(s, "DELETE FROM t WHERE id > 10")?;
    assert!(mt_exec(s, "PRAGMA freelist_count")? != "0\n");
    // Bare VACUUM compacts and clears coverage evidence.
    let _ = mt_exec(s, "VACUUM")?;
    assert_eq!(s.facts.coverage.len() as u64, 0);
    assert_eq!(&*mt_exec(s, "PRAGMA freelist_count")?, "0\n");
    assert_eq!(&*mt_exec(s, "SELECT count(*) FROM t")?, "10\n");
    // Semicolon form and explicit MAIN form both succeed.
    assert_eq!(&*mt_run(dir, "VACUUM;")?, "");
    assert_eq!(&*mt_run(dir, "VACUUM main;")?, "");
    // Invalid targets and inside-transaction VACUUM remain rejected.
    assert!(matches!(
        mt_fails(dir, "VACUUM INTO 'x'")?,
        Error::Unsupported
    ));
    assert!(matches!(
        mt_fails(dir, "VACUUM main INTO 'x'")?,
        Error::Unsupported
    ));
    assert!(matches!(mt_fails(dir, "VACUUM temp")?, Error::Unsupported));
    assert!(matches!(mt_fails(dir, "VACUUM foo")?, Error::Unsupported));
    assert!(matches!(mt_fails(dir, "VACUUM main foo")?, Error::Sql(_)));
    assert!(matches!(
        mt_fails(dir, "BEGIN; VACUUM;")?,
        Error::Transaction
    ));
    Ok(())
}

pub fn mt_nibble(c: u8) -> u8 {
    if c >= b'0' && c <= b'9' {
        c - b'0'
    } else if c >= b'a' && c <= b'f' {
        c - b'a' + 10
    } else {
        c - b'A' + 10
    }
}

pub fn mt_hex(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity((b.len() as u64 / 2) as usize);
    let mut i: u64 = 0;
    while i + 1 < b.len() as u64 {
        out.push((mt_nibble(b[i as usize]) << 4) | mt_nibble(b[(i + 1) as usize]));
        i += 2;
    }
    out
}

pub fn mt_patch(db: &mut Vec<u8>, off: u64, hex: &str) {
    let bytes = mt_hex(hex);
    for i in 0..bytes.len() as u64 {
        db[(off + i) as usize] = bytes[i as usize];
    }
}

pub fn mt_set_p3_idx(db: &mut Vec<u8>, rec_hex: &str) {
    let rec = mt_hex(rec_hex);
    for i in 1024u64..1536 {
        db[i as usize] = 0;
    }
    let cell_len = 1 + rec.len() as u64;
    let off = 512 - cell_len;
    db[1024] = 0x0a;
    db[1027] = 0;
    db[1028] = 1;
    db[1029] = (off >> 8) as u8;
    db[1030] = (off & 0xff) as u8;
    db[1032] = (off >> 8) as u8;
    db[1033] = (off & 0xff) as u8;
    db[(1024 + off) as usize] = rec.len() as u64 as u8;
    for i in 0..rec.len() as u64 {
        db[(1024 + off + 1 + i) as usize] = rec[i as usize];
    }
}

// Verbatim SQLite 3.55.0 (page_size=512):
// CREATE TABLE t(k INT, r REAL AS(k) STORED UNIQUE); INSERT INTO t(k) VALUES(2);
pub fn mt_stock_stored_real_db() -> Vec<u8> {
    let mut db = zero_image(1536);
    mt_patch(
        &mut db,
        0,
        "53514c69746520666f726d617420330002000101004020200000000200000003",
    );
    mt_patch(&mut db, 43, "0100000004");
    mt_patch(&mut db, 59, "01");
    mt_patch(&mut db, 95, "02002e9d980d01f80002019400019401d5");
    mt_patch(
        &mut db,
        404,
        "3f0106170f0f016f7461626c65747402435245415445205441424c452074286b20494e542c2072205245414c204153286b292053544f52454420554e495155452921020617350f0100696e64657873716c6974655f6175746f696e6465785f745f31740300000008000000000d0000000101f90001f9",
    );
    mt_patch(&mut db, 1017, "050103010102020a0000000101fb0001fb");
    mt_patch(&mut db, 1531, "0403010902");
    db
}

// Verbatim SQLite 3.55.0 (page_size=512):
// CREATE TABLE t(k INT); INSERT INTO t VALUES(1);
// ALTER TABLE t ADD COLUMN r REAL DEFAULT 2; CREATE UNIQUE INDEX ix ON t(r);
pub fn mt_stock_alter_real_db() -> Vec<u8> {
    let mut db = zero_image(1536);
    mt_patch(
        &mut db,
        0,
        "53514c69746520666f726d617420330002000101004020200000000400000003",
    );
    mt_patch(&mut db, 43, "0300000004");
    mt_patch(&mut db, 59, "01");
    mt_patch(&mut db, 95, "04002e9d980d00000002019a0001c9019a");
    mt_patch(
        &mut db,
        410,
        "2d020617110f0149696e6465786978740343524541544520554e4951554520494e444558206978204f4e2074287229350106170f0f015b7461626c65747402435245415445205441424c452074286b20494e542c2072205245414c2044454641554c542032290d0000000101fc0001fc",
    );
    mt_patch(&mut db, 1020, "020102090a0000000101fb0001fb");
    mt_patch(&mut db, 1531, "0403010902");
    db
}

pub fn mt_set_ix_raw(dir: &str, old_vals: &[OwnedVal], new_hex: &str) -> Result<(), Error> {
    let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
    let mut s_scope = Scoped::new(s, close_session);
    let s = &mut *s_scope;
    begin(&mut s.pager, Transaction::Auto)?;
    let Some(cat) = &s.catalog else {
        return Err(Error::Corrupt);
    };
    let ix = &cat.trees[cat.tables[0].secondaries[0].raw as usize];
    let mut old_buf = Bytes::new();
    put_record(old_vals, 0, &[], &mut old_buf)?;
    let terms = ix.order.len() as u64 as u32;
    change_cell(
        &mut s.pager,
        ix,
        Change::Remove(Key::Record(&old_buf, terms)),
        &mut s.tree,
    )?;
    let raw = mt_hex(new_hex);
    change_cell(
        &mut s.pager,
        ix,
        Change::Add(Key::Record(&raw, terms), &raw),
        &mut s.tree,
    )?;
    commit_session(s)
}

pub fn mt_entry_eq_hex(
    t: &Table,
    ix: &TreeSpec,
    exp_hex: &str,
    act_hex: &str,
) -> Result<bool, Error> {
    let e = mt_hex(exp_hex);
    let a = mt_hex(act_hex);
    let mut d = decode_new();
    mu_certify_entry_eq(t, ix, &e, &a, &mut d.left, &mut d.right)
}

#[test]
fn mutation_stock_sqlite_3_55_0_compact_real_index_certification_accepts_valid_and_rejects_corrupt()
-> TestResult {
    let tmp = TempDir::with_prefix("w3-mreal")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    // 1. STORED generated REAL UNIQUE with stock SQLite 3.55.0 compact record 03010902.
    fs::write(&Str::from(format!("{dir}/db")), &mt_stock_stored_real_db())?;
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    assert_eq!(&*mt_run(dir, "INSERT INTO t(k) VALUES(3)")?, "");
    assert!(matches!(
        mt_fails(dir, "INSERT INTO t(k) VALUES(2)")?,
        Error::Constraint
    ));
    assert_eq!(&*mt_run(dir, "INSERT OR IGNORE INTO t(k) VALUES(2)")?, "");
    assert_eq!(
        &*mt_run(dir, "SELECT k, r, typeof(r) FROM t ORDER BY k")?,
        "2\t2.0\treal\n3\t3.0\treal\n"
    );
    // 2. Pre-ALTER short row with REAL DEFAULT 2 and stock SQLite 3.55.0 index record 03010902.
    fs::write(&Str::from(format!("{dir}/db")), &mt_stock_alter_real_db())?;
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    assert_eq!(&*mt_run(dir, "INSERT INTO t(k, r) VALUES(2, 3)")?, "");
    assert!(matches!(
        mt_fails(dir, "INSERT INTO t(k) VALUES(3)")?,
        Error::Constraint
    ));
    assert!(matches!(
        mt_fails(dir, "INSERT INTO t(k, r) VALUES(3, 2)")?,
        Error::Constraint
    ));
    assert!(matches!(
        mt_fails(dir, "INSERT INTO t(k, r) VALUES(3, 2.0)")?,
        Error::Constraint
    ));
    assert_eq!(
        &*mt_run(dir, "SELECT k, r, typeof(r) FROM t ORDER BY k")?,
        "1\t2.0\treal\n2\t3.0\treal\n"
    );
    // 3. Corrupt index entries on the stock STORED fixture still fail Error.Corrupt.
    // wrong int value (3 vs 2)
    // text '2' vs real 2.0
    // NULL vs real 2.0
    // 2.5 vs 2.0
    // wrong rowid (2 vs 1)
    // non-minimal int64 width for 2
    // overlong header-length varint
    // overlong serial-type varint
    // trailing junk byte
    for &bad in [
        "03010903",
        "030f0932",
        "030009",
        "0307094004000000000000",
        "0301010202",
        "0306090000000000000002",
        "8004010902",
        "0480010902",
        "03010902ff",
    ]
    .iter()
    {
        let mut db = mt_stock_stored_real_db();
        mt_set_p3_idx(&mut db, bad);
        fs::write(&Str::from(format!("{dir}/db")), &db)?;
        assert!(matches!(
            mt_fails(dir, "INSERT INTO t(k) VALUES(3)")?,
            Error::Corrupt
        ));
    }
    // Same wrong-value check on the stock ALTER fixture.
    let mut adb = mt_stock_alter_real_db();
    mt_set_p3_idx(&mut adb, "03010903");
    fs::write(&Str::from(format!("{dir}/db")), &adb)?;
    assert!(matches!(
        mt_fails(dir, "INSERT INTO t(k, r) VALUES(2, 3)")?,
        Error::Corrupt
    ));
    // 4. Compact 0/1/-1/2^47-1/2^53/-2^63 alongside -0.0 and 2.5 and sort order.
    let t2 = TempDir::with_prefix("w3-mreal-vals")?;
    let mut t2_scope = Scoped::new(t2, TempDir::close_quiet);
    let t2 = &mut *t2_scope;
    let d2 = t2.path();
    assert_eq!(
        &*mt_run(
            d2,
            "CREATE TABLE t(k INT, r REAL AS(k) STORED UNIQUE); INSERT INTO t(k) VALUES(0),(1),(-1),(2),(140737488355327),(9007199254740992),(-9223372036854775808)"
        )?,
        ""
    );
    mt_set_ix_raw(d2, &[OwnedVal::Real(0.0), OwnedVal::Int(1)], "030809")?;
    mt_set_ix_raw(d2, &[OwnedVal::Real(1.0), OwnedVal::Int(2)], "03090102")?;
    mt_set_ix_raw(d2, &[OwnedVal::Real(-1.0), OwnedVal::Int(3)], "030101ff03")?;
    mt_set_ix_raw(d2, &[OwnedVal::Real(2.0), OwnedVal::Int(4)], "0301010204")?;
    mt_set_ix_raw(
        d2,
        &[OwnedVal::Real(140737488355327.0), OwnedVal::Int(5)],
        "0305017fffffffffff05",
    )?;
    mt_set_ix_raw(
        d2,
        &[OwnedVal::Real(9007199254740992.0), OwnedVal::Int(6)],
        "030601002000000000000006",
    )?;
    mt_set_ix_raw(
        d2,
        &[OwnedVal::Real(-9223372036854775808.0), OwnedVal::Int(7)],
        "030601800000000000000007",
    )?;
    assert_eq!(&*mt_run(d2, "INSERT INTO t(k) VALUES(3)")?, "");
    assert!(matches!(
        mt_fails(d2, "INSERT INTO t(k) VALUES(0)")?,
        Error::Constraint
    ));
    assert!(matches!(
        mt_fails(d2, "INSERT INTO t(k) VALUES(1)")?,
        Error::Constraint
    ));
    assert!(matches!(
        mt_fails(d2, "INSERT INTO t(k) VALUES(-1)")?,
        Error::Constraint
    ));
    assert!(matches!(
        mt_fails(d2, "INSERT INTO t(k) VALUES(9007199254740992)")?,
        Error::Constraint
    ));
    assert!(matches!(
        mt_fails(d2, "INSERT INTO t(k) VALUES(-9223372036854775808)")?,
        Error::Constraint
    ));
    assert_eq!(&*mt_run(d2, "SELECT count(*) FROM t")?, "8\n");
    // 5. Mixed -0.0 / 2.5 / NULL / TEXT / BLOB + compact ints certify and preserve order.
    let t3 = TempDir::with_prefix("w3-mreal-mix")?;
    let mut t3_scope = Scoped::new(t3, TempDir::close_quiet);
    let t3 = &mut *t3_scope;
    let d3 = t3.path();
    assert_eq!(
        &*mt_run(
            d3,
            "CREATE TABLE t(r REAL UNIQUE); INSERT INTO t VALUES(NULL),(1.5),(2),(2.5),(-0.0),('a'),(x'01')"
        )?,
        ""
    );
    mt_set_ix_raw(d3, &[OwnedVal::Real(2.0), OwnedVal::Int(3)], "0301010203")?;
    assert_eq!(&*mt_run(d3, "INSERT INTO t VALUES(3)")?, "");
    assert!(matches!(
        mt_fails(d3, "INSERT INTO t VALUES(0)")?,
        Error::Constraint
    ));
    assert!(matches!(
        mt_fails(d3, "INSERT INTO t VALUES(2.0)")?,
        Error::Constraint
    ));
    assert_eq!(&*mt_run(d3, "SELECT count(*) FROM t")?, "8\n");
    // 6. Direct mu_certify_entry_eq boundary checks across affinities, signs and locators.
    let t4 = TempDir::with_prefix("w3-mreal-unit")?;
    let mut t4_scope = Scoped::new(t4, TempDir::close_quiet);
    let t4 = &mut *t4_scope;
    let d4 = t4.path();
    assert_eq!(
        &*mt_run(
            d4,
            "CREATE TABLE tr(r REAL UNIQUE); CREATE TABLE ti(r INTEGER UNIQUE); CREATE TABLE tn(r NUMERIC UNIQUE); CREATE TABLE tt(r TEXT UNIQUE); CREATE TABLE tb(r BLOB UNIQUE); CREATE TABLE tx(r UNIQUE); CREATE TABLE tw(id INT PRIMARY KEY, r REAL UNIQUE) WITHOUT ROWID"
        )?,
        ""
    );
    let s = write_session(&Str::from(format!("{d4}/db")), d4)?;
    let mut s_scope = Scoped::new(s, close_session);
    let s = &mut *s_scope;
    let Some(cat) = &s.catalog else {
        return Err(Error::Corrupt.into());
    };
    let tr = &cat.schema.tables[0];
    let ir = &cat.trees[cat.tables[0].secondaries[0].raw as usize];
    // Accepted canonical REAL <-> Int equivalences (both directions).
    assert!(mt_entry_eq_hex(
        tr,
        ir,
        "0307094000000000000000",
        "03010902"
    )?);
    assert!(mt_entry_eq_hex(
        tr,
        ir,
        "03010902",
        "0307094000000000000000"
    )?);
    assert!(mt_entry_eq_hex(tr, ir, "0307090000000000000000", "030809")?);
    assert!(mt_entry_eq_hex(tr, ir, "0307093ff0000000000000", "030909")?);
    assert!(mt_entry_eq_hex(
        tr,
        ir,
        "030709bff0000000000000",
        "030109ff"
    )?);
    assert!(mt_entry_eq_hex(
        tr,
        ir,
        "0307094340000000000000",
        "0306090020000000000000"
    )?);
    assert!(mt_entry_eq_hex(
        tr,
        ir,
        "030709c3e0000000000000",
        "0306098000000000000000"
    )?);
    // Rejected: -0.0, 2^53+1, i64::MAX, NaN, +Inf, non-minimal ints, malformed records, rowid.
    assert!(!mt_entry_eq_hex(
        tr,
        ir,
        "0307098000000000000000",
        "030809"
    )?);
    assert!(!mt_entry_eq_hex(
        tr,
        ir,
        "030809",
        "0307098000000000000000"
    )?);
    assert!(!mt_entry_eq_hex(
        tr,
        ir,
        "0307098000000000000000",
        "0307090000000000000000"
    )?);
    assert!(!mt_entry_eq_hex(
        tr,
        ir,
        "0307094340000000000000",
        "0306090020000000000001"
    )?);
    assert!(!mt_entry_eq_hex(
        tr,
        ir,
        "0306090020000000000001",
        "0307094340000000000000"
    )?);
    assert!(!mt_entry_eq_hex(
        tr,
        ir,
        "03070943e0000000000000",
        "0306097fffffffffffffff"
    )?);
    assert!(!mt_entry_eq_hex(
        tr,
        ir,
        "030809",
        "0307097ff8000000000000"
    )?);
    assert!(!mt_entry_eq_hex(
        tr,
        ir,
        "030009",
        "0307097ff8000000000000"
    )?);
    assert!(!mt_entry_eq_hex(
        tr,
        ir,
        "030809",
        "0307097ff0000000000000"
    )?);
    assert!(!mt_entry_eq_hex(
        tr,
        ir,
        "0307094000000000000000",
        "0306090000000000000002"
    )?);
    assert!(!mt_entry_eq_hex(
        tr,
        ir,
        "0307090000000000000000",
        "03010900"
    )?);
    assert!(!mt_entry_eq_hex(
        tr,
        ir,
        "0307093ff0000000000000",
        "03010901"
    )?);
    assert!(!mt_entry_eq_hex(
        tr,
        ir,
        "0307094000000000000000",
        "03010903"
    )?);
    assert!(!mt_entry_eq_hex(
        tr,
        ir,
        "0307094004000000000000",
        "03010902"
    )?);
    assert!(!mt_entry_eq_hex(
        tr,
        ir,
        "0307094000000000000000",
        "030f0932"
    )?);
    assert!(!mt_entry_eq_hex(
        tr,
        ir,
        "0307090000000000000000",
        "030009"
    )?);
    assert!(!mt_entry_eq_hex(
        tr,
        ir,
        "0307094000000000000000",
        "0301010202"
    )?);
    assert!(!mt_entry_eq_hex(
        tr,
        ir,
        "03010902",
        "030107023ff0000000000000"
    )?);
    assert!(!mt_entry_eq_hex(
        tr,
        ir,
        "0307094000000000000000",
        "8004010902"
    )?);
    assert!(!mt_entry_eq_hex(
        tr,
        ir,
        "0307094000000000000000",
        "0480010902"
    )?);
    assert!(!mt_entry_eq_hex(
        tr,
        ir,
        "0307094000000000000000",
        "03010902ff"
    )?);
    assert!(!mt_entry_eq_hex(
        tr,
        ir,
        "0307094000000000000000",
        "030109"
    )?);
    assert!(!mt_entry_eq_hex(
        tr,
        ir,
        "0307094000000000000000",
        "030a09"
    )?);
    assert!(!mt_entry_eq_hex(
        tr,
        ir,
        "0307094000000000000000",
        "0401090802"
    )?);
    assert!(!mt_entry_eq_hex(
        tr,
        ir,
        "0307094000000000000000",
        "020102"
    )?);
    // Non-REAL affinities reject Int(2) <-> Real(2.0) in both directions.
    for ti in 1u64..6 {
        let tab = &cat.schema.tables[ti as usize];
        let idx = &cat.trees[cat.tables[ti as usize].secondaries[0].raw as usize];
        assert!(!mt_entry_eq_hex(
            tab,
            idx,
            "03010902",
            "0307094000000000000000"
        )?);
        assert!(!mt_entry_eq_hex(
            tab,
            idx,
            "0307094000000000000000",
            "03010902"
        )?);
    }
    // WITHOUT ROWID: REAL column accepts compact int; non-REAL INT PK locator does not.
    let tw = &cat.schema.tables[6];
    let iw = &cat.trees[cat.tables[6].secondaries[0].raw as usize];
    assert!(mt_entry_eq_hex(
        tw,
        iw,
        "0307094000000000000000",
        "03010902"
    )?);
    assert!(!mt_entry_eq_hex(
        tw,
        iw,
        "0307094000000000000000",
        "03070740000000000000003ff0000000000000"
    )?);
    Ok(())
}

// Verbatim SQLite 3.55.0 (page_size=512):
// CREATE TABLE t(k INT, i INT AS(k) STORED UNIQUE); INSERT INTO t(k) VALUES(2);
pub fn mt_stock_stored_int_db() -> Vec<u8> {
    let mut db = zero_image(1536);
    mt_patch(
        &mut db,
        0,
        "53514c69746520666f726d617420330002000101004020200000000200000003",
    );
    mt_patch(&mut db, 43, "0100000004");
    mt_patch(&mut db, 59, "01");
    mt_patch(&mut db, 95, "02002e9d980d01f80002019500019501d5");
    mt_patch(
        &mut db,
        405,
        "3e0106170f0f016d7461626c65747402435245415445205441424c452074286b20494e542c206920494e54204153286b292053544f52454420554e495155452921020617350f0100696e64657873716c6974655f6175746f696e6465785f745f31740300000008000000000d0000000101f90001f9",
    );
    mt_patch(&mut db, 1017, "050103010102020a0000000101fb0001fb");
    mt_patch(&mut db, 1531, "0403010902");
    db
}

// Verbatim SQLite 3.55.0 (page_size=512):
// CREATE TABLE t(k TEXT, r NUMERIC AS(k) STORED UNIQUE); INSERT INTO t(k) VALUES('-9223372036854775808.0');
pub fn mt_stock_stored_num_min_db() -> Vec<u8> {
    let mut db = zero_image(1536);
    mt_patch(
        &mut db,
        0,
        "53514c69746520666f726d617420330002000101004020200000000200000003",
    );
    mt_patch(&mut db, 43, "0100000004");
    mt_patch(&mut db, 59, "01");
    mt_patch(&mut db, 95, "02002e9d980d01f80002019000019001d5");
    mt_patch(
        &mut db,
        400,
        "430106170f0f01777461626c65747402435245415445205441424c452074286b20544558542c2072204e554d45524943204153286b292053544f52454420554e495155452921020617350f0100696e64657873716c6974655f6175746f696e6465785f745f31740300000008000000000d0000000101dd0001dd",
    );
    mt_patch(
        &mut db,
        989,
        "21010339062d393232333337323033363835343737353830382e3080000000000000000a0000000101f40001f4",
    );
    mt_patch(&mut db, 1524, "0b03060980");
    db
}

// Verbatim SQLite 3.55.0 (page_size=512):
// CREATE TABLE t(k TEXT, r INTEGER AS(k) STORED UNIQUE); INSERT INTO t(k) VALUES('-9223372036854775808.0');
pub fn mt_stock_stored_int_min_db() -> Vec<u8> {
    let mut db = zero_image(1536);
    mt_patch(
        &mut db,
        0,
        "53514c69746520666f726d617420330002000101004020200000000200000003",
    );
    mt_patch(&mut db, 43, "0100000004");
    mt_patch(&mut db, 59, "01");
    mt_patch(&mut db, 95, "02002e9d980d01f80002019000019001d5");
    mt_patch(
        &mut db,
        400,
        "430106170f0f01777461626c65747402435245415445205441424c452074286b20544558542c207220494e5445474552204153286b292053544f52454420554e495155452921020617350f0100696e64657873716c6974655f6175746f696e6465785f745f31740300000008000000000d0000000101dd0001dd",
    );
    mt_patch(
        &mut db,
        989,
        "21010339062d393232333337323033363835343737353830382e3080000000000000000a0000000101f40001f4",
    );
    mt_patch(&mut db, 1524, "0b03060980");
    db
}

// Verbatim SQLite 3.55.0 (page_size=512):
// CREATE TABLE t(k INT, v INT AS(k + 1) VIRTUAL UNIQUE); INSERT INTO t(k) VALUES(2);
pub fn mt_stock_virtual_int_db() -> Vec<u8> {
    let mut db = zero_image(1536);
    mt_patch(
        &mut db,
        0,
        "53514c69746520666f726d617420330002000101004020200000000200000003",
    );
    mt_patch(&mut db, 43, "0100000004");
    mt_patch(&mut db, 59, "01");
    mt_patch(&mut db, 95, "02002e9d980d01f80002019000019001d5");
    mt_patch(
        &mut db,
        400,
        "430106170f0f01777461626c65747402435245415445205441424c452074286b20494e542c207620494e54204153286b202b203129205649525455414c20554e495155452921020617350f0100696e64657873716c6974655f6175746f696e6465785f745f31740300000008000000000d0000000101fb0001fb",
    );
    mt_patch(&mut db, 1019, "03010201020a0000000101fb0001fb");
    mt_patch(&mut db, 1531, "0403010903");
    db
}

// Verbatim SQLite 3.55.0 (page_size=512):
// CREATE TABLE t(k INT, s INT AS(k) STORED, v INT AS(s + 10) VIRTUAL UNIQUE); INSERT INTO t(k) VALUES(2);
pub fn mt_stock_stored_virtual_db() -> Vec<u8> {
    let mut db = zero_image(1536);
    mt_patch(
        &mut db,
        0,
        "53514c69746520666f726d617420330002000101004020200000000200000003",
    );
    mt_patch(&mut db, 43, "0100000004");
    mt_patch(&mut db, 59, "01");
    mt_patch(&mut db, 95, "02002e9d980d01f80002017a00017a01d5");
    mt_patch(
        &mut db,
        378,
        "590107170f0f0181217461626c65747402435245415445205441424c452074286b20494e542c207320494e54204153286b292053544f5245442c207620494e542041532873202b20313029205649525455414c20554e495155452921020617350f0100696e64657873716c6974655f6175746f696e6465785f745f31740300000008000000000d0000000101f90001f9",
    );
    mt_patch(&mut db, 1017, "050103010102020a0000000101fb0001fb");
    mt_patch(&mut db, 1531, "040301090c");
    db
}

pub fn mt_try_certify(dir: &str) -> Result<bool, Error> {
    let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
    let mut s_scope = Scoped::new(s, close_session);
    let s = &mut *s_scope;
    let Some(cat) = &s.catalog else {
        return Err(Error::Corrupt);
    };
    let tid = TableId { raw: 0 };
    let ix = &cat.trees[cat.tables[0].secondaries[0].raw as usize];
    let TreeKind::Secondary(id) = ix.kind else {
        return Err(Error::Corrupt);
    };
    let ok = match 'try_2: {
        match mu_batch(
            &mut s.pager,
            cat,
            tid,
            IndexSet::All,
            &mut s.facts,
            &mut s.tree,
        ) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok(true)
    } {
        Ok(v) => v,
        Err(Error::Corrupt) => false,
        Err(e) => return Err(e),
    };
    assert!(mt_cov_exact(s, id.raw as u64) == ok);
    Ok(ok)
}

#[test]
fn mutation_certification_preserves_physical_stored_columns_and_evaluates_virtual_columns()
-> TestResult {
    let tmp = TempDir::with_prefix("w3-mstored")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    // 1. Stale STORED REAL (table physical r=3.0, index r=2.0) is rejected without Exact coverage.
    let mut sr_bad = mt_stock_stored_real_db();
    sr_bad[1023] = 0x03;
    fs::write(&Str::from(format!("{dir}/db")), &sr_bad)?;
    assert!(!mt_try_certify(dir)?);
    assert!(mt_run(dir, "PRAGMA integrity_check")? != "ok\n");
    assert!(matches!(
        mt_fails(dir, "INSERT INTO t(k) VALUES(3)")?,
        Error::Corrupt
    ));
    assert!(matches!(
        mt_fails(dir, "INSERT INTO t(k) VALUES(2)")?,
        Error::Corrupt
    ));
    // REINDEX indexes the physical STORED value (3), matching SQLite 3.55.0.
    assert_eq!(&*mt_run(dir, "REINDEX")?, "");
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    assert!(matches!(
        mt_fails(dir, "INSERT INTO t(k) VALUES(3)")?,
        Error::Constraint
    ));
    assert_eq!(&*mt_run(dir, "INSERT INTO t(k) VALUES(2)")?, "");
    assert_eq!(
        &*mt_run(dir, "SELECT k, r FROM t ORDER BY rowid")?,
        "2\t3.0\n2\t2.0\n"
    );
    // Consistent physical STORED REAL (table r=3.0, index r=3.0) certifies.
    let mut sr_same = mt_stock_stored_real_db();
    sr_same[1023] = 0x03;
    sr_same[1535] = 0x03;
    fs::write(&Str::from(format!("{dir}/db")), &sr_same)?;
    assert!(mt_try_certify(dir)?);
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    assert!(matches!(
        mt_fails(dir, "INSERT INTO t(k) VALUES(3)")?,
        Error::Constraint
    ));
    assert_eq!(&*mt_run(dir, "INSERT INTO t(k) VALUES(2)")?, "");
    // 2. Valid unflipped STORED REAL (byte 1023 == 0x02) still certifies.
    fs::write(&Str::from(format!("{dir}/db")), &mt_stock_stored_real_db())?;
    assert!(mt_try_certify(dir)?);
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    assert_eq!(&*mt_run(dir, "INSERT INTO t(k) VALUES(3)")?, "");
    assert!(matches!(
        mt_fails(dir, "INSERT INTO t(k) VALUES(2)")?,
        Error::Constraint
    ));
    // 3. STORED INTEGER: valid certifies; stale physical i=3 vs index i=2 fails Corrupt.
    fs::write(&Str::from(format!("{dir}/db")), &mt_stock_stored_int_db())?;
    assert!(mt_try_certify(dir)?);
    assert_eq!(&*mt_run(dir, "INSERT INTO t(k) VALUES(3)")?, "");
    assert!(matches!(
        mt_fails(dir, "INSERT INTO t(k) VALUES(2)")?,
        Error::Constraint
    ));
    let mut si_bad = mt_stock_stored_int_db();
    si_bad[1023] = 0x03;
    fs::write(&Str::from(format!("{dir}/db")), &si_bad)?;
    assert!(!mt_try_certify(dir)?);
    assert!(mt_run(dir, "PRAGMA integrity_check")? != "ok\n");
    assert!(matches!(
        mt_fails(dir, "INSERT INTO t(k) VALUES(3)")?,
        Error::Corrupt
    ));
    assert!(matches!(
        mt_fails(dir, "INSERT INTO t(k) VALUES(2)")?,
        Error::Corrupt
    ));
    // 4. Valid SQLite 3.55.0 NUMERIC and INTEGER STORED '-9223372036854775808.0' (stored as integer).
    for variant in 0u64..2 {
        let db = if variant == 0 {
            mt_stock_stored_num_min_db()
        } else {
            mt_stock_stored_int_min_db()
        };
        fs::write(&Str::from(format!("{dir}/db")), &db)?;
        assert!(mt_try_certify(dir)?);
        assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
        assert_eq!(&*mt_run(dir, "INSERT INTO t(k) VALUES('1')")?, "");
        assert!(matches!(
            mt_fails(dir, "INSERT INTO t(k) VALUES('-9223372036854775808.0')")?,
            Error::Constraint
        ));
        assert_eq!(
            &*mt_run(dir, "SELECT k, r, typeof(r) FROM t ORDER BY rowid")?,
            "-9223372036854775808.0\t-9223372036854775808\tinteger\n1\t1\tinteger\n"
        );
        assert_eq!(&*mt_run(dir, "REINDEX")?, "");
        assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    }
    let mut sn_bad = mt_stock_stored_num_min_db();
    sn_bad[1023] = 0x01;
    fs::write(&Str::from(format!("{dir}/db")), &sn_bad)?;
    assert!(!mt_try_certify(dir)?);
    assert!(matches!(
        mt_fails(dir, "INSERT INTO t(k) VALUES('1')")?,
        Error::Corrupt
    ));
    // 5. VIRTUAL generated UNIQUE column: matching certifies; stale index fails Corrupt.
    fs::write(&Str::from(format!("{dir}/db")), &mt_stock_virtual_int_db())?;
    assert!(mt_try_certify(dir)?);
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    assert_eq!(&*mt_run(dir, "INSERT INTO t(k) VALUES(3)")?, "");
    assert!(matches!(
        mt_fails(dir, "INSERT INTO t(k) VALUES(2)")?,
        Error::Constraint
    ));
    let mut vi_bad = mt_stock_virtual_int_db();
    vi_bad[1535] = 0x04;
    fs::write(&Str::from(format!("{dir}/db")), &vi_bad)?;
    assert!(!mt_try_certify(dir)?);
    assert!(mt_run(dir, "PRAGMA integrity_check")? != "ok\n");
    assert!(matches!(
        mt_fails(dir, "INSERT INTO t(k) VALUES(3)")?,
        Error::Corrupt
    ));
    // 6. VIRTUAL depending on STORED reads the physical STORED value.
    fs::write(
        &Str::from(format!("{dir}/db")),
        &mt_stock_stored_virtual_db(),
    )?;
    assert!(mt_try_certify(dir)?);
    assert_eq!(&*mt_run(dir, "INSERT INTO t(k) VALUES(3)")?, "");
    let mut sv_bad = mt_stock_stored_virtual_db();
    sv_bad[1023] = 0x05;
    fs::write(&Str::from(format!("{dir}/db")), &sv_bad)?;
    assert!(!mt_try_certify(dir)?);
    assert!(matches!(
        mt_fails(dir, "INSERT INTO t(k) VALUES(3)")?,
        Error::Corrupt
    ));
    let mut sv_ok = mt_stock_stored_virtual_db();
    sv_ok[1023] = 0x05;
    sv_ok[1535] = 0x0f;
    fs::write(&Str::from(format!("{dir}/db")), &sv_ok)?;
    assert!(mt_try_certify(dir)?);
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    assert!(matches!(
        mt_fails(dir, "INSERT INTO t(k) VALUES(5)")?,
        Error::Constraint
    ));
    assert_eq!(&*mt_run(dir, "INSERT INTO t(k) VALUES(2)")?, "");
    Ok(())
}

// Verbatim SQLite 3.55.0 (page_size=512):
// CREATE TABLE t(k TEXT, r NUMERIC AS(k) STORED, a INT, v TEXT AS(typeof(r)) VIRTUAL UNIQUE);
// INSERT INTO t(k, a) VALUES ('-9223372036854775808.0', 0); REINDEX;
pub fn mt_stock_stored_typeof_virtual_db() -> Vec<u8> {
    let mut db = zero_image(1536);
    mt_patch(
        &mut db,
        0,
        "53514c69746520666f726d617420330002000101004020200000000300000003",
    );
    mt_patch(&mut db, 43, "0100000004");
    mt_patch(&mut db, 59, "01");
    mt_patch(&mut db, 95, "03002e9d980d01f80002016a00016a01d5");
    mt_patch(
        &mut db,
        362,
        "690107170f0f0181417461626c65747402435245415445205441424c452074286b20544558542c2072204e554d45524943204153286b292053544f5245442c206120494e542c2076205445585420415328747970656f6628722929205649525455414c20554e495155452921020617350f0100696e64657873716c6974655f6175746f696e6465785f745f31740300000008000000000d0000000101dc0001dc",
    );
    mt_patch(
        &mut db,
        988,
        "2201043906082d393232333337323033363835343737353830382e3080",
    );
    mt_patch(&mut db, 1024, "0a0000000101f50001f5");
    mt_patch(&mut db, 1525, "0a031b09696e7465676572");
    db
}

// Verbatim SQLite 3.55.0 (page_size=512):
// CREATE TABLE t(k TEXT, r NUMERIC AS(k) STORED, a INT, b INT, v TEXT AS(typeof(r)) VIRTUAL);
// CREATE UNIQUE INDEX ix_v ON t(b) WHERE v = 'real';
// INSERT INTO t(k, a, b) VALUES ('-9223372036854775808.0', 0, 7); REINDEX;
pub fn mt_stock_stored_typeof_partial_db() -> Vec<u8> {
    let mut db = zero_image(1536);
    mt_patch(
        &mut db,
        0,
        "53514c69746520666f726d617420330002000101004020200000000400000003",
    );
    mt_patch(&mut db, 43, "0200000004");
    mt_patch(&mut db, 59, "01");
    mt_patch(&mut db, 95, "04002e9d980d0000000201510001950151");
    mt_patch(
        &mut db,
        337,
        "42020617150f016f696e64657869785f76740343524541544520554e4951554520494e4445582069785f76204f4e20742862292057484552452076203d20277265616c27690107170f0f0181417461626c65747402435245415445205441424c452074286b20544558542c2072204e554d45524943204153286b292053544f5245442c206120494e542c206220494e542c2076205445585420415328747970656f6628722929205649525455414c290d0000000101da0001da",
    );
    mt_patch(
        &mut db,
        986,
        "240105390608012d393232333337323033363835343737353830382e3080",
    );
    mt_patch(&mut db, 1023, "070a0000000002000001fb");
    mt_patch(&mut db, 1531, "0403010907");
    db
}

// Verbatim SQLite 3.55.0 (page_size=512):
// CREATE TABLE t(id INTEGER PRIMARY KEY, k TEXT, r NUMERIC AS(k) STORED, a INT, v TEXT AS(typeof(r)) VIRTUAL UNIQUE);
// INSERT INTO t(id, k, a) VALUES (1, '-9223372036854775808.0', 0); REINDEX;
pub fn mt_stock_stored_typeof_upsert_db() -> Vec<u8> {
    let mut db = zero_image(1536);
    mt_patch(
        &mut db,
        0,
        "53514c69746520666f726d617420330002000101004020200000000300000003",
    );
    mt_patch(&mut db, 43, "0100000004");
    mt_patch(&mut db, 59, "01");
    mt_patch(&mut db, 95, "03002e9d980d01f80002015100015101d5");
    mt_patch(
        &mut db,
        337,
        "81010107170f0f0181717461626c65747402435245415445205441424c45207428696420494e5445474552205052494d415259204b45592c206b20544558542c2072204e554d45524943204153286b292053544f5245442c206120494e542c2076205445585420415328747970656f6628722929205649525455414c20554e495155452921020617350f0100696e64657873716c6974655f6175746f696e6465785f745f31740300000008000000000d0000000101db0001db",
    );
    mt_patch(
        &mut db,
        987,
        "230105003906082d393232333337323033363835343737353830382e3080",
    );
    mt_patch(&mut db, 1024, "0a0000000101f50001f5");
    mt_patch(&mut db, 1525, "0a031b09696e7465676572");
    db
}

#[test]
fn mutation_unrelated_update_maintains_indexes_and_coverage_on_recomputed_generated_columns()
-> TestResult {
    let tmp = TempDir::with_prefix("w3-mgen-upd")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    // 1. UPDATE on unrelated column a recomputes STORED r from INTEGER to REAL,
    //    flipping VIRTUAL v from 'integer' to 'real'. The UNIQUE index on v stays
    //    in sync and rejects a subsequent '1.5' insert in the same transaction.
    fs::write(
        &Str::from(format!("{dir}/db")),
        &mt_stock_stored_typeof_virtual_db(),
    )?;
    {
        let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        {
            let Some(cat) = &s.catalog else {
                return Err(Error::Corrupt.into());
            };
            assert_eq!(
                &*ss_t_indexes(
                    cat,
                    &compile("UPDATE t SET a = 1 WHERE rowid = 1", cat, &[])?
                ),
                "sqlite_autoindex_t_1;"
            );
        }
        let _ = mt_exec(s, "BEGIN")?;
        let _ = mt_exec(s, "INSERT INTO t(k, a) VALUES ('x', 0)")?;
        assert!(mt_cov_exact(s, 0));
        let _ = mt_exec(s, "UPDATE t SET a = 1 WHERE rowid = 1")?;
        assert!(mt_cov_exact(s, 0));
        assert!(matches!(
            mt_exec(s, "INSERT INTO t(k, a) VALUES ('1.5', 0)"),
            Err(Error::Constraint)
        ));
        let _ = mt_exec(s, "COMMIT")?;
    }
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    assert_eq!(
        &*mt_run(dir, "SELECT rowid, typeof(r), v, a FROM t ORDER BY rowid")?,
        "1\treal\treal\t1\n2\ttext\ttext\t0\n"
    );
    assert_eq!(
        &*mt_run(dir, "SELECT count(*) FROM t WHERE v = 'real'")?,
        "1\n"
    );
    // 2. Inserting '1.5' before UPDATE catches the UNIQUE conflict during UPDATE.
    fs::write(
        &Str::from(format!("{dir}/db")),
        &mt_stock_stored_typeof_virtual_db(),
    )?;
    {
        let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        let _ = mt_exec(s, "BEGIN")?;
        let _ = mt_exec(s, "INSERT INTO t(k, a) VALUES ('1.5', 0)")?;
        assert!(mt_cov_exact(s, 0));
        assert!(matches!(
            mt_exec(s, "UPDATE t SET a = 1 WHERE rowid = 1"),
            Err(Error::Constraint)
        ));
        let _ = mt_exec(s, "COMMIT")?;
    }
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    assert_eq!(
        &*mt_run(dir, "SELECT rowid, typeof(r), v, a FROM t ORDER BY rowid")?,
        "1\tinteger\tinteger\t0\n2\treal\treal\t0\n"
    );
    assert_eq!(
        &*mt_run(dir, "SELECT count(*) FROM t WHERE v = 'real'")?,
        "1\n"
    );
    // 3. Partial UNIQUE index whose WHERE predicate reads generated v (indexing b)
    //    is maintained on unrelated UPDATE; an index on plain b stays skipped.
    fs::write(
        &Str::from(format!("{dir}/db")),
        &mt_stock_stored_typeof_partial_db(),
    )?;
    {
        let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        let _ = mt_exec(s, "CREATE INDEX ib ON t(b)")?;
        {
            let Some(cat) = &s.catalog else {
                return Err(Error::Corrupt.into());
            };
            assert_eq!(
                &*ss_t_indexes(
                    cat,
                    &compile("UPDATE t SET a = 1 WHERE rowid = 1", cat, &[])?
                ),
                "ix_v;"
            );
        }
        let _ = mt_exec(s, "BEGIN")?;
        let _ = mt_exec(s, "INSERT INTO t(k, a, b) VALUES ('x', 0, 7)")?;
        assert!(mt_cov_exact(s, 0));
        let _ = mt_exec(s, "UPDATE t SET a = 1 WHERE rowid = 1")?;
        assert!(mt_cov_exact(s, 0));
        assert!(matches!(
            mt_exec(s, "INSERT INTO t(k, a, b) VALUES ('1.5', 0, 7)"),
            Err(Error::Constraint)
        ));
        let _ = mt_exec(s, "COMMIT")?;
    }
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    assert_eq!(
        &*mt_run(dir, "SELECT count(*) FROM t WHERE v = 'real' AND b = 7")?,
        "1\n"
    );
    // Partial UNIQUE conflict already present before UPDATE.
    fs::write(
        &Str::from(format!("{dir}/db")),
        &mt_stock_stored_typeof_partial_db(),
    )?;
    {
        let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        let _ = mt_exec(s, "BEGIN")?;
        let _ = mt_exec(s, "INSERT INTO t(k, a, b) VALUES ('1.5', 0, 7)")?;
        assert!(mt_cov_exact(s, 0));
        assert!(matches!(
            mt_exec(s, "UPDATE t SET a = 1 WHERE rowid = 1"),
            Err(Error::Constraint)
        ));
        let _ = mt_exec(s, "COMMIT")?;
    }
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    assert_eq!(
        &*mt_run(
            dir,
            "SELECT rowid, typeof(r), v, a, b FROM t ORDER BY rowid"
        )?,
        "1\tinteger\tinteger\t0\t7\n2\treal\treal\t0\t7\n"
    );
    // 4. UPSERT DO UPDATE SET a = 1 keeps v's UNIQUE index in sync in both orders.
    fs::write(
        &Str::from(format!("{dir}/db")),
        &mt_stock_stored_typeof_upsert_db(),
    )?;
    {
        let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        let _ = mt_exec(s, "BEGIN")?;
        let _ = mt_exec(s, "INSERT INTO t(id, k, a) VALUES (2, 'x', 0)")?;
        assert!(mt_cov_exact(s, 0));
        let _ = mt_exec(
            s,
            "INSERT INTO t(id, k, a) VALUES (1, 'z', 9) ON CONFLICT(id) DO UPDATE SET a = 1",
        )?;
        assert!(mt_cov_exact(s, 0));
        assert!(matches!(
            mt_exec(s, "INSERT INTO t(id, k, a) VALUES (3, '1.5', 0)"),
            Err(Error::Constraint)
        ));
        let _ = mt_exec(s, "COMMIT")?;
    }
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    assert_eq!(
        &*mt_run(dir, "SELECT id, typeof(r), v, a FROM t ORDER BY id")?,
        "1\treal\treal\t1\n2\ttext\ttext\t0\n"
    );
    fs::write(
        &Str::from(format!("{dir}/db")),
        &mt_stock_stored_typeof_upsert_db(),
    )?;
    {
        let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        let _ = mt_exec(s, "BEGIN")?;
        let _ = mt_exec(s, "INSERT INTO t(id, k, a) VALUES (2, '1.5', 0)")?;
        assert!(mt_cov_exact(s, 0));
        assert!(matches!(
            mt_exec(
                s,
                "INSERT INTO t(id, k, a) VALUES (1, 'z', 9) ON CONFLICT(id) DO UPDATE SET a = 1"
            ),
            Err(Error::Constraint)
        ));
        let _ = mt_exec(s, "COMMIT")?;
    }
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    assert_eq!(
        &*mt_run(dir, "SELECT id, typeof(r), v, a FROM t ORDER BY id")?,
        "1\tinteger\tinteger\t0\n2\treal\treal\t0\n"
    );
    Ok(())
}

pub fn mt_dml_proof(s: &mut Session, sql: &str) -> Result<SearchProof, Error> {
    let Some(cat) = &s.catalog else {
        return Err(Error::Corrupt);
    };
    let prog = compile(sql, cat, &[])?;
    let m = match &prog.body {
        ProgramBody::Delete(x) => x,
        ProgramBody::Update(x) => x,
        _ => return Err(Error::Corrupt),
    };
    bind_slots(&prog, sql, &[], &mut s.exec)?;
    let result: Result<_, Error> =
        (|| targets(&mut s.pager, cat, &m, &s.facts, &mut s.exec, &mut s.work))();
    reset_work(&mut s.pager.work, &mut s.work);
    result
}

pub fn mt_check_pred_parity(
    dir: &str,
    seed: &str,
    where_sql: &str,
    update_set: &str,
) -> Result<(), Error> {
    let _ = mt_run(dir, "DROP TABLE IF EXISTS ti; DROP TABLE IF EXISTS tu")?;
    let _ = mt_run(
        dir,
        "CREATE TABLE ti(id INTEGER PRIMARY KEY, b INTEGER, u INT, c TEXT); CREATE INDEX ib ON ti(b); CREATE TABLE tu(id INTEGER PRIMARY KEY, b INTEGER, u INT, c TEXT)",
    )?;
    let _ = mt_run(
        dir,
        &Str::from(format!(
            "INSERT INTO ti VALUES {seed}; INSERT INTO tu VALUES {seed}"
        )),
    )?;
    {
        let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        let _ = mt_exec(s, "BEGIN")?;
        let _ = mt_exec(
            s,
            &Str::from(format!("UPDATE ti SET {update_set} WHERE {where_sql}")),
        )?;
        let _ = mt_exec(
            s,
            &Str::from(format!("UPDATE tu SET {update_set} WHERE {where_sql}")),
        )?;
        let _ = mt_exec(s, "COMMIT")?;
    }
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    let got_u = mt_run(dir, "SELECT id, typeof(b), b, u, c FROM ti ORDER BY id")?;
    let exp_u = mt_run(dir, "SELECT id, typeof(b), b, u, c FROM tu ORDER BY id")?;
    assert_eq!(&*got_u, &*exp_u);
    let _ = mt_run(
        dir,
        &Str::from(format!(
            "DELETE FROM ti; DELETE FROM tu; INSERT INTO ti VALUES {seed}; INSERT INTO tu VALUES {seed}"
        )),
    )?;
    {
        let sd = write_session(&Str::from(format!("{dir}/db")), dir)?;
        let mut sd_scope = Scoped::new(sd, close_session);
        let sd = &mut *sd_scope;
        let _ = mt_exec(sd, "BEGIN")?;
        let _ = mt_exec(sd, &Str::from(format!("DELETE FROM ti WHERE {where_sql}")))?;
        let _ = mt_exec(sd, &Str::from(format!("DELETE FROM tu WHERE {where_sql}")))?;
        let _ = mt_exec(sd, "COMMIT")?;
    }
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    let got_d = mt_run(dir, "SELECT id, typeof(b), b, u, c FROM ti ORDER BY id")?;
    let exp_d = mt_run(dir, "SELECT id, typeof(b), b, u, c FROM tu ORDER BY id")?;
    assert_eq!(&*got_d, &*exp_d);
    Ok(())
}

#[test]
fn mutation_indexed_range_operators_residuals_not_between_and_or_fallback() -> TestResult {
    let tmp = TempDir::with_prefix("mt-rng-ops")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let seed = "(1,5,1,'xa'),(2,10,0,'xb'),(3,10,1,'ya'),(4,15,1,'xc'),(5,20,1,'xd'),(6,20,0,'yb'),(7,25,1,'xe'),(8,NULL,1,'xf')";
    let preds = [
        "b BETWEEN 10 AND 20",
        "b >= 10 AND b <= 20",
        "b > 10 AND b < 20",
        "b >= 10 AND b < 20",
        "b > 10 AND b <= 20",
        "b >= 15",
        "b > 15",
        "b <= 15",
        "b < 15",
        "10 <= b AND 20 >= b",
        "b = 15 AND u = 1",
        "b >= 10 AND b > 10 AND b <= 20 AND b < 20",
        "b > 10 AND b >= 10 AND b < 20 AND b <= 20",
        "b NOT BETWEEN 10 AND 20",
        "u = 1 AND b BETWEEN 10 AND 20",
        "b BETWEEN 10 AND 20 AND c LIKE 'x%'",
        "b BETWEEN 10 AND 20 OR u = 0",
        "b BETWEEN 10 AND NULL",
        "b BETWEEN NULL AND 20",
        "b BETWEEN NULL AND NULL",
    ];
    for &pred in preds.iter() {
        mt_check_pred_parity(dir, seed, pred, "c='hit'")?;
    }
    Ok(())
}

#[test]
fn mutation_indexed_range_empty_int64_bounds_and_mixed_storage_classes() -> TestResult {
    let tmp = TempDir::with_prefix("mt-rng-mix")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    // Empty table and contradictory ranges.
    let _ = mt_run(
        dir,
        "CREATE TABLE e(id INTEGER PRIMARY KEY, b INTEGER, c TEXT); CREATE INDEX ie ON e(b); UPDATE e SET c='x' WHERE b BETWEEN 10 AND 20; DELETE FROM e WHERE b >= 0",
    )?;
    assert_eq!(&*mt_run(dir, "SELECT count(*) FROM e")?, "0\n");
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    let seed = "(1,NULL,0,'n'),(2,-1e30,0,'m'),(3,-9223372036854775808,0,'i'),(4,5,0,'a'),(5,10,0,'b'),(6,10.5,0,'c'),(7,15,0,'d'),(8,19.5,0,'e'),(9,20,0,'f'),(10,9223372036854775807,0,'j'),(11,1e30,0,'p'),(12,'abc',0,'t'),(13,x'01',0,'z')";
    let preds = [
        "b BETWEEN 20 AND 10",
        "b > 10 AND b < 10",
        "b > 10 AND b <= 10",
        "b >= 10 AND b < 10",
        "b = 10 AND b = 20",
        "b BETWEEN 100 AND 200",
        "b <= 20",
        "b >= 10",
        "b BETWEEN 10 AND 20",
        "b > 10 AND b < 20",
        "b >= -9223372036854775808",
        "b > -9223372036854775808",
        "b <= -9223372036854775808",
        "b < -9223372036854775808",
        "b >= 9223372036854775807",
        "b > 9223372036854775807",
        "b <= 9223372036854775807",
        "b < 9223372036854775807",
        "b BETWEEN -9223372036854775808 AND 9223372036854775807",
    ];
    for &pred in preds.iter() {
        mt_check_pred_parity(dir, seed, pred, "c='hit'")?;
    }
    // Verify explicit SQLite storage-class results on mixed types (including serial-7 10.0/20.0).
    let _ = mt_run(
        dir,
        "DROP TABLE IF EXISTS ti; CREATE TABLE ti(id INTEGER PRIMARY KEY, b INTEGER, c TEXT); CREATE INDEX ib ON ti(b); INSERT INTO ti VALUES(1,NULL,''),(2,-1e30,''),(3,5,''),(4,10,''),(5,10.5,''),(6,15,''),(7,20,''),(8,1e30,''),(9,'abc',''),(10,x'01','')",
    )?;
    {
        let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        begin(&mut s.pager, Transaction::Explicit)?;
        {
            let Some(cat) = &s.catalog else {
                return Err(Error::Corrupt.into());
            };
            let ti = TableId {
                raw: cat.schema.table_index("ti").unwrap_or(999) as u32,
            };
            let set = IndexSet::Selected(&cat.tables[ti.raw as usize].secondaries);
            for &pair in [(4i64, 10i64, 10.0f64), (7i64, 20i64, 20.0f64)].iter() {
                let (rid, iv, rv) = pair;
                let before = WriteRow {
                    id: rid,
                    vals: vec![
                        OwnedVal::Int(rid),
                        OwnedVal::Int(iv),
                        OwnedVal::Text(Vec::new()),
                    ],
                };
                let after = WriteRow {
                    id: rid,
                    vals: vec![
                        OwnedVal::Int(rid),
                        OwnedVal::Real(rv),
                        OwnedVal::Text(Vec::new()),
                    ],
                };
                let edit = RowChange::Update(before, after);
                assert!(matches!(
                    check_change(
                        &mut s.pager,
                        cat,
                        ti,
                        set,
                        &s.facts,
                        &edit,
                        Conflict::Abort,
                        &mut s.work
                    )?,
                    Decision::Apply
                ));
                apply_change(
                    &mut s.pager,
                    cat,
                    ti,
                    set,
                    &mut s.facts,
                    edit,
                    &mut s.work,
                    &mut s.tree,
                )?;
                reset_work(&mut s.pager.work, &mut s.work);
            }
        }
        commit_session(s)?;
    }
    assert_eq!(
        &*mt_run(
            dir,
            "SELECT typeof(b) FROM ti WHERE id IN (4,7) ORDER BY id"
        )?,
        "real\nreal\n"
    );
    assert_eq!(
        &*mt_run(dir, "UPDATE ti SET c='le' WHERE b <= 20 RETURNING id")?,
        "2\n3\n4\n5\n6\n7\n"
    );
    assert_eq!(
        &*mt_run(dir, "UPDATE ti SET c='ge' WHERE b >= 10 RETURNING id")?,
        "4\n5\n6\n7\n8\n9\n10\n"
    );
    assert_eq!(
        &*mt_run(
            dir,
            "UPDATE ti SET c='bw' WHERE b BETWEEN 10 AND 20 RETURNING id"
        )?,
        "4\n5\n6\n7\n"
    );
    assert_eq!(
        &*mt_run(
            dir,
            "UPDATE ti SET c='gt' WHERE b > 10 AND b < 20 RETURNING id"
        )?,
        "5\n6\n"
    );
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    Ok(())
}

#[test]
fn mutation_indexed_range_duplicates_self_update_without_rowid_composite_skipped_indexes_triggers_and_fk()
-> TestResult {
    let tmp = TempDir::with_prefix("mt-rng-feat")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    // Duplicates (10 rows at b=15), self-update of indexed column (no Halloween), single-value range, rowid shift.
    let _ = mt_run(
        dir,
        "CREATE TABLE d(id INTEGER PRIMARY KEY, b INTEGER, c TEXT); CREATE INDEX idb ON d(b); INSERT INTO d VALUES(1,10,'a'),(2,15,'a'),(3,15,'a'),(4,15,'a'),(5,15,'a'),(6,15,'a'),(7,15,'a'),(8,15,'a'),(9,15,'a'),(10,15,'a'),(11,15,'a'),(12,25,'a')",
    )?;
    assert_eq!(
        &*mt_run(
            dir,
            "UPDATE d SET b = b + 1 WHERE b BETWEEN 15 AND 15 RETURNING id"
        )?,
        "2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n"
    );
    assert_eq!(
        &*mt_run(dir, "SELECT count(*) FROM d WHERE b = 16")?,
        "10\n"
    );
    assert_eq!(
        &*mt_run(
            dir,
            "UPDATE d SET b = 20 WHERE b BETWEEN 10 AND 20; SELECT count(*) FROM d WHERE b = 20"
        )?,
        "11\n"
    );
    assert_eq!(
        &*mt_run(
            dir,
            "UPDATE d SET id = id + 100 WHERE b BETWEEN 20 AND 25 RETURNING id"
        )?,
        "101\n102\n103\n104\n105\n106\n107\n108\n109\n110\n111\n112\n"
    );
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    // WITHOUT ROWID with DESC PK and composite secondary index.
    let _ = mt_run(
        dir,
        "CREATE TABLE w(k TEXT COLLATE NOCASE, n INT, b INTEGER, v INT, PRIMARY KEY(k DESC, n)) WITHOUT ROWID; CREATE INDEX iwb ON w(b, v); INSERT INTO w VALUES('a',1,10,5),('c',2,15,1),('B',3,20,3),('d',4,30,9)",
    )?;
    assert_eq!(
        &*mt_run(
            dir,
            "UPDATE w SET v = v + 10 WHERE b BETWEEN 10 AND 20 RETURNING k, n, v"
        )?,
        "c\t2\t11\nB\t3\t13\na\t1\t15\n"
    );
    assert_eq!(
        &*mt_run(
            dir,
            "DELETE FROM w WHERE b >= 15 AND b <= 20 RETURNING k, n"
        )?,
        "c\t2\nB\t3\n"
    );
    assert_eq!(
        &*mt_run(dir, "SELECT k, n FROM w ORDER BY k DESC, n")?,
        "d\t4\na\t1\n"
    );
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    // Composite index on rowid table (RETURNING stays in primary rowid order).
    let _ = mt_run(
        dir,
        "CREATE TABLE cp(id INTEGER PRIMARY KEY, b INTEGER, c INT); CREATE INDEX icp ON cp(b, c); INSERT INTO cp VALUES(3,10,1),(1,20,2),(2,15,3)",
    )?;
    assert_eq!(
        &*mt_run(
            dir,
            "UPDATE cp SET c = c + 1 WHERE b BETWEEN 10 AND 20 RETURNING id"
        )?,
        "1\n2\n3\n"
    );
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    // Skipped indexes (DESC, partial, NOCASE) and COLLATE BINARY.
    let _ = mt_run(
        dir,
        "CREATE TABLE sd(id INTEGER PRIMARY KEY, b INTEGER, c INT); CREATE INDEX isd ON sd(b DESC); INSERT INTO sd VALUES(1,10,0),(2,15,1),(3,20,0)",
    )?;
    assert_eq!(
        &*mt_run(
            dir,
            "UPDATE sd SET c = 9 WHERE b BETWEEN 10 AND 20 RETURNING id"
        )?,
        "1\n2\n3\n"
    );
    let _ = mt_run(
        dir,
        "CREATE TABLE sp(id INTEGER PRIMARY KEY, b INTEGER, c INT); CREATE INDEX isp ON sp(b) WHERE c > 0; INSERT INTO sp VALUES(1,10,0),(2,15,1),(3,20,0)",
    )?;
    assert_eq!(
        &*mt_run(
            dir,
            "UPDATE sp SET c = 9 WHERE b BETWEEN 10 AND 20 RETURNING id"
        )?,
        "1\n2\n3\n"
    );
    let _ = mt_run(
        dir,
        "CREATE TABLE sn(id INTEGER PRIMARY KEY, b INTEGER COLLATE NOCASE, c INT); CREATE INDEX isn ON sn(b COLLATE NOCASE); INSERT INTO sn VALUES(1,10,0),(2,15,1),(3,20,0)",
    )?;
    assert_eq!(
        &*mt_run(
            dir,
            "UPDATE sn SET c = 9 WHERE b BETWEEN 10 AND 20 RETURNING id"
        )?,
        "1\n2\n3\n"
    );
    let _ = mt_run(
        dir,
        "CREATE TABLE sb(id INTEGER PRIMARY KEY, b INTEGER COLLATE BINARY, c INT); CREATE INDEX isb ON sb(b COLLATE BINARY); INSERT INTO sb VALUES(1,10,0),(2,15,1),(3,20,0)",
    )?;
    assert_eq!(
        &*mt_run(
            dir,
            "UPDATE sb SET c = 9 WHERE b COLLATE BINARY BETWEEN 10 AND 20 RETURNING id"
        )?,
        "1\n2\n3\n"
    );
    assert_eq!(
        &*mt_run(
            dir,
            "UPDATE sb SET c = 8 WHERE b COLLATE NOCASE BETWEEN 10 AND 20 RETURNING id"
        )?,
        "1\n2\n3\n"
    );
    // BEFORE/AFTER triggers and FK ON DELETE CASCADE.
    let _ = mt_run(
        dir,
        "CREATE TABLE log(seq INTEGER PRIMARY KEY AUTOINCREMENT, msg TEXT); CREATE TABLE par(id INTEGER PRIMARY KEY, b INTEGER, v INT); CREATE INDEX ipb ON par(b); CREATE TABLE ch(id INTEGER PRIMARY KEY, pid INT REFERENCES par(id) ON DELETE CASCADE); CREATE TRIGGER t_bu BEFORE UPDATE ON par BEGIN INSERT INTO log(msg) VALUES('bu:' || OLD.id); END; CREATE TRIGGER t_au AFTER UPDATE ON par BEGIN INSERT INTO log(msg) VALUES('au:' || NEW.id); END; CREATE TRIGGER t_bd BEFORE DELETE ON par BEGIN INSERT INTO log(msg) VALUES('bd:' || OLD.id); END; CREATE TRIGGER t_ad AFTER DELETE ON par BEGIN INSERT INTO log(msg) VALUES('ad:' || OLD.id); END; INSERT INTO par VALUES(3,10,1),(1,20,2),(2,15,3),(4,50,4); INSERT INTO ch VALUES(10,1),(11,2),(12,3),(13,4)",
    )?;
    assert_eq!(
        &*mt_run(
            dir,
            "PRAGMA foreign_keys = ON; UPDATE par SET v = v + 1 WHERE b BETWEEN 10 AND 20; DELETE FROM par WHERE b >= 10 AND b < 20; SELECT count(*), min(id) FROM ch; SELECT msg FROM log ORDER BY seq"
        )?,
        "2\t10\nbu:1\nau:1\nbu:2\nau:2\nbu:3\nau:3\nbd:2\nad:2\nbd:3\nad:3\n"
    );
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    Ok(())
}

#[test]
fn mutation_indexed_range_prepared_parameters_and_bound_types() -> TestResult {
    let tmp = TempDir::with_prefix("mt-rng-prm")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    {
        let db = Database::open_writer(&Str::from(format!("{dir}/db")), dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, b INTEGER, c TEXT); CREATE INDEX tb ON t(b); INSERT INTO t VALUES(1,NULL,''),(2,5,''),(3,10,''),(4,10.5,''),(5,15,''),(6,19.5,''),(7,20,''),(8,25,''),(9,'abc','')")?;
        let mut up = db.prepare("UPDATE t SET c = ?1 WHERE b BETWEEN ?2 AND ?3")?;
        let run = 'try_3: {
            match up.bind(1, &OwnedVal::Text(vec![105, 49])) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            match up.bind(2, &OwnedVal::Int(10)) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            match up.bind(3, &OwnedVal::Int(20)) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            assert!(
                (match fd_step(&mut up, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(db.changes(), 5);
            assert!(mt_cov_exact(&db.session, 0));
            // Real bounds.
            match up.bind(1, &OwnedVal::Text(vec![102, 49])) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            match up.bind(2, &OwnedVal::Real(10.5)) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            match up.bind(3, &OwnedVal::Real(19.5)) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            assert!(
                (match fd_step(&mut up, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(db.changes(), 3);
            assert!(mt_cov_exact(&db.session, 0));
            // Null bound matches nothing.
            match up.bind(1, &OwnedVal::Text(vec![110, 49])) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            match up.bind(2, &OwnedVal::Int(10)) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            match up.bind(3, &OwnedVal::Null) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            assert!(
                (match fd_step(&mut up, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(db.changes(), 0);
            // Numeric text bounds follow INTEGER affinity (12..18 -> id 5).
            match up.bind(1, &OwnedVal::Text(vec![116, 49])) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            match up.bind(2, &OwnedVal::Text(vec![49, 50])) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            match up.bind(3, &OwnedVal::Text(vec![49, 56])) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            assert!(
                (match fd_step(&mut up, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(db.changes(), 1);
            // Non-numeric text bound 'abc' sorts above all numbers (ids 8 and 9).
            match up.bind(1, &OwnedVal::Text(vec![116, 50])) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            match up.bind(2, &OwnedVal::Int(25)) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            match up.bind(3, &OwnedVal::Text(vec![97, 98, 99])) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            assert!(
                (match fd_step(&mut up, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(db.changes(), 2);
            Ok(())
        };
        checked_finish(up, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        let mut del = db.prepare("DELETE FROM t WHERE b >= ?1 AND b < ?2")?;
        let run2 = 'try_4: {
            match del.bind(1, &OwnedVal::Int(10)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match del.bind(2, &OwnedVal::Int(20)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            assert!(
                (match fd_step(&mut del, db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(db.changes(), 4);
            assert!(mt_cov_exact(&db.session, 0));
            Ok(())
        };
        checked_finish(del, db)?;
        if let Err(e) = run2 {
            return Err(e.into());
        }
    }
    assert_eq!(
        &*mt_run(dir, "SELECT id, c FROM t ORDER BY id")?,
        "1\t\n2\t\n7\ti1\n8\tt2\n9\tt2\n"
    );
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    Ok(())
}

#[test]
fn mutation_indexed_range_proof_gate_coverage_lifecycle_and_corrupt_index_rejection() -> TestResult
{
    let tmp = TempDir::with_prefix("mt-rng-gate")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let _ = mt_run(
        dir,
        "CREATE TABLE t(id INTEGER PRIMARY KEY, a INTEGER, b INTEGER, u INT, c TEXT); CREATE INDEX ia ON t(a); CREATE INDEX ib ON t(b); CREATE INDEX ib_desc ON t(b DESC); CREATE INDEX ib_part ON t(b) WHERE u > 0; CREATE TABLE sn(id INTEGER PRIMARY KEY, b INTEGER COLLATE NOCASE); CREATE INDEX isn ON sn(b COLLATE NOCASE); INSERT INTO t VALUES(1,1,10,1,'x'),(2,2,15,0,'x'),(3,3,20,1,'x'),(4,4,99,1,'x'); INSERT INTO sn VALUES(1,10),(2,20)",
    )?;
    {
        let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        // Fail-closed before certification: range stays Primary, bare equality stays Bounded.
        assert!(matches!(
            mt_dml_proof(s, "DELETE FROM t WHERE b BETWEEN 10 AND 20")?,
            SearchProof::Primary
        ));
        assert!(matches!(
            mt_dml_proof(s, "UPDATE t SET c='y' WHERE b >= 10 AND b <= 20")?,
            SearchProof::Primary
        ));
        assert!(matches!(
            mt_dml_proof(s, "DELETE FROM t WHERE b = 10")?,
            SearchProof::Bounded(_, 1)
        ));
        assert!(!mt_cov_exact(s, 1));
        // Running one range DML certifies ib (slot 1) without certifying ia (slot 0).
        let _ = mt_exec(s, "UPDATE t SET c='z' WHERE b BETWEEN 10 AND 20")?;
        assert!(!mt_cov_exact(s, 0) && mt_cov_exact(s, 1));
        assert!(matches!(
            mt_dml_proof(s, "DELETE FROM t WHERE b BETWEEN 10 AND 20")?,
            SearchProof::Complete(_)
        ));
        assert!(matches!(
            mt_dml_proof(s, "UPDATE t SET c='w' WHERE b >= 10 AND b < 20")?,
            SearchProof::Complete(_)
        ));
        assert!(matches!(
            mt_dml_proof(s, "DELETE FROM t WHERE b >= 10")?,
            SearchProof::Complete(_)
        ));
        assert!(matches!(
            mt_dml_proof(s, "DELETE FROM t WHERE b <= 20")?,
            SearchProof::Complete(_)
        ));
        assert!(matches!(
            mt_dml_proof(s, "DELETE FROM t WHERE u = 1 AND b BETWEEN 10 AND 20")?,
            SearchProof::Complete(_)
        ));
        assert!(matches!(
            mt_dml_proof(s, "DELETE FROM t WHERE b BETWEEN 20 AND 10")?,
            SearchProof::Complete(_)
        ));
        assert!(matches!(
            mt_dml_proof(s, "DELETE FROM t WHERE b = 15 AND u = 0")?,
            SearchProof::Complete(_)
        ));
        // Non-eligible predicates stay Primary; bare equality stays Bounded (and Primary when counts unavailable).
        assert!(matches!(
            mt_dml_proof(s, "DELETE FROM t WHERE b NOT BETWEEN 10 AND 20")?,
            SearchProof::Primary
        ));
        assert!(matches!(
            mt_dml_proof(s, "DELETE FROM t WHERE b BETWEEN 10 AND 20 OR u = 0")?,
            SearchProof::Primary
        ));
        assert!(matches!(
            mt_dml_proof(s, "DELETE FROM t WHERE CAST(b AS TEXT) BETWEEN 10 AND 20")?,
            SearchProof::Primary
        ));
        assert!(matches!(
            mt_dml_proof(s, "DELETE FROM t WHERE b COLLATE NOCASE BETWEEN 10 AND 20")?,
            SearchProof::Primary
        ));
        assert!(matches!(
            mt_dml_proof(s, "DELETE FROM t WHERE b = 10")?,
            SearchProof::Bounded(_, 1)
        ));
        s.facts.current = ClassWork::Unavailable;
        assert!(matches!(
            mt_dml_proof(s, "DELETE FROM t WHERE b = 10")?,
            SearchProof::Primary
        ));
        // Bounded range on b beats one-sided range on a even though ia is listed first.
        let _ = mt_exec(s, "UPDATE t SET c='q' WHERE a >= 0 AND b BETWEEN 10 AND 20")?;
        assert!(!mt_cov_exact(s, 0) && mt_cov_exact(s, 1));
        // Cached single-operand range DML reuses the operand program with the live bound.
        let _ = mt_exec(s, "UPDATE t SET c='c1' WHERE b >= 90")?;
        assert_eq!(
            &*mt_exec(s, "SELECT id, c FROM t ORDER BY id")?,
            "1\tq\n2\tq\n3\tq\n4\tc1\n"
        );
        {
            let Some(cat) = &s.catalog else {
                return Err(Error::Corrupt.into());
            };
            let Some(pid) = cache_match(
                &s.programs,
                "UPDATE t SET c='c1' WHERE b >= 15",
                cat.epoch,
                &[],
            )?
            else {
                return Err(Error::Corrupt.into());
            };
            let Some(prog) = &s.programs.entries[pid.raw as usize] else {
                return Err(Error::Corrupt.into());
            };
            assert!((&prog.key)[0] == SS_OPERAND && prog.holes.len() == 1);
        }
        let _ = mt_exec(s, "UPDATE t SET c='c1' WHERE b >= 15")?;
        assert_eq!(
            &*mt_exec(s, "SELECT id, c FROM t ORDER BY id")?,
            "1\tq\n2\tc1\n3\tc1\n4\tc1\n"
        );
        assert!(mt_cov_exact(s, 1));
        // ROLLBACK keeps pre-BEGIN certification (ib) and drops in-transaction certification (ia).
        assert!(!mt_cov_exact(s, 0) && mt_cov_exact(s, 1));
        let _ = mt_exec(s, "BEGIN")?;
        let _ = mt_exec(s, "UPDATE t SET c='rb' WHERE b BETWEEN 10 AND 20")?;
        let _ = mt_exec(s, "UPDATE t SET c='ra' WHERE a BETWEEN 1 AND 2")?;
        assert!(mt_cov_exact(s, 0) && mt_cov_exact(s, 1));
        let _ = mt_exec(s, "ROLLBACK")?;
        assert!(!mt_cov_exact(s, 0) && mt_cov_exact(s, 1));
        assert!(matches!(
            mt_dml_proof(s, "DELETE FROM t WHERE a BETWEEN 1 AND 2")?,
            SearchProof::Primary
        ));
        assert!(matches!(
            mt_dml_proof(s, "DELETE FROM t WHERE b BETWEEN 10 AND 20")?,
            SearchProof::Complete(_)
        ));
        let _ = mt_exec(s, "UPDATE t SET c='ok' WHERE b BETWEEN 10 AND 20")?;
        assert!(mt_cov_exact(s, 1));
        // NOCASE index stays Primary even after range DML.
        let _ = mt_exec(s, "DELETE FROM sn WHERE b BETWEEN 100 AND 200")?;
        assert!(matches!(
            mt_dml_proof(s, "DELETE FROM sn WHERE b BETWEEN 10 AND 20")?,
            SearchProof::Primary
        ));
    }
    // DESC-only and partial-only tables stay Primary even when their index is certified.
    let _ = mt_run(
        dir,
        "CREATE TABLE only_desc(id INTEGER PRIMARY KEY, b INTEGER); CREATE INDEX iod ON only_desc(b DESC); CREATE TABLE only_part(id INTEGER PRIMARY KEY, b INTEGER, u INT); CREATE INDEX iop ON only_part(b) WHERE u > 0; INSERT INTO only_desc VALUES(1,10); INSERT INTO only_part VALUES(1,10,1)",
    )?;
    {
        let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        begin(&mut s.pager, Transaction::Explicit)?;
        {
            let Some(cat) = &s.catalog else {
                return Err(Error::Corrupt.into());
            };
            let td = TableId {
                raw: cat.schema.table_index("only_desc").unwrap_or(999) as u32,
            };
            let tp = TableId {
                raw: cat.schema.table_index("only_part").unwrap_or(999) as u32,
            };
            mu_certify_index(
                &mut s.pager,
                cat,
                td,
                &cat.trees[cat.tables[td.raw as usize].secondaries[0].raw as usize],
                &mut s.facts,
                &mut s.tree,
            )?;
            mu_certify_index(
                &mut s.pager,
                cat,
                tp,
                &cat.trees[cat.tables[tp.raw as usize].secondaries[0].raw as usize],
                &mut s.facts,
                &mut s.tree,
            )?;
        }
        assert!(matches!(
            mt_dml_proof(s, "DELETE FROM only_desc WHERE b BETWEEN 1 AND 20")?,
            SearchProof::Primary
        ));
        assert!(matches!(
            mt_dml_proof(s, "DELETE FROM only_part WHERE b BETWEEN 1 AND 20")?,
            SearchProof::Primary
        ));
    }
    // Page-request reduction on a 1000-row table after one-time certification.
    let tmp2 = TempDir::with_prefix("mt-rng-io")?;
    let mut tmp2_scope = Scoped::new(tmp2, TempDir::close_quiet);
    let tmp2 = &mut *tmp2_scope;
    let dir2 = tmp2.path();
    let mut bulk = Bytes::new();
    bulk.extend_from_slice(b"PRAGMA page_size=512; CREATE TABLE big(id INTEGER PRIMARY KEY, b INTEGER, pad TEXT); CREATE TABLE big_u(id INTEGER PRIMARY KEY, b INTEGER, pad TEXT); CREATE INDEX ibig ON big(b); INSERT INTO big VALUES");
    for i in 1i64..1001 {
        if i > 1 {
            bulk.push(b',');
        }
        bulk.extend_from_slice(
            Str::from(format!(
                "({i},{i},'0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef')"
            ))
            .as_bytes(),
        );
    }
    bulk.extend_from_slice(b"; INSERT INTO big_u SELECT * FROM big");
    let _ = mt_run(dir2, &bytes_to_str(&bulk)?)?;
    {
        let s = write_session(&Str::from(format!("{dir2}/db")), dir2)?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        let _ = mt_exec(s, "BEGIN")?;
        let _ = mt_exec(s, "UPDATE big SET pad='warm' WHERE b BETWEEN 10 AND 12")?;
        assert!(mt_cov_exact(s, 0));
        let req0 = s.pager.requests;
        let _ = mt_exec(s, "UPDATE big SET pad='hit' WHERE b BETWEEN 500 AND 502")?;
        let idx_reqs = s.pager.requests - req0;
        let req1 = s.pager.requests;
        let _ = mt_exec(s, "UPDATE big_u SET pad='hit' WHERE b BETWEEN 500 AND 502")?;
        let scan_reqs = s.pager.requests - req1;
        // Indexed 3-row UPDATE reads fewer than half the pages of the full-table twin scan.
        assert!(idx_reqs * 2 < scan_reqs);
        let _ = mt_exec(s, "COMMIT")?;
    }
    // Corrupt index rejection: missing inside range, missing outside range, unexpected entry, external break after certify.
    for &mode in [0i64, 1i64, 2i64].iter() {
        let tc = TempDir::with_prefix("mt-rng-cor")?;
        let mut tc_scope = Scoped::new(tc, TempDir::close_quiet);
        let tc = &mut *tc_scope;
        let dc = tc.path();
        let _ = mt_run(
            dc,
            "CREATE TABLE c(id INTEGER PRIMARY KEY, b INTEGER, v INT); CREATE INDEX ic ON c(b); INSERT INTO c VALUES(10,10,1),(15,15,1),(20,20,1),(99,99,1)",
        )?;
        if rollback_dynamic_supported() {
            let s = write_session(&Str::from(format!("{dc}/db")), dc)?;
            let mut s_scope = Scoped::new(s, close_session);
            let s = &mut *s_scope;
            let _ = mt_exec(s, "UPDATE c SET v=2 WHERE b BETWEEN 10 AND 10")?;
            assert!(mt_cov_exact(s, 0));
            if mode == 0 {
                mt_break(dc, 15, 15, None)?;
            } else if mode == 1 {
                mt_break(dc, 99, 99, None)?;
            } else {
                mt_break(dc, 20, 20, Some((15, 20)))?;
            }
            assert!(matches!(
                mt_exec(s, "UPDATE c SET v=9 WHERE b BETWEEN 10 AND 20"),
                Err(Error::Corrupt)
            ));
        } else {
            let _ = mt_run(dc, "UPDATE c SET v=2 WHERE b BETWEEN 10 AND 10")?;
            if mode == 0 {
                mt_break(dc, 15, 15, None)?;
            } else if mode == 1 {
                mt_break(dc, 99, 99, None)?;
            } else {
                mt_break(dc, 20, 20, Some((15, 20)))?;
            }
        }
        assert!(matches!(
            mt_fails(dc, "DELETE FROM c WHERE b BETWEEN 10 AND 20 RETURNING id")?,
            Error::Corrupt
        ));
        assert_eq!(ss_t_out(dc)?, 0);
        assert_eq!(
            &*mt_run(dc, "SELECT id, v FROM c ORDER BY id")?,
            "10\t2\n15\t1\n20\t1\n99\t1\n"
        );
    }
    Ok(())
}

#[test]
fn mutation_indexed_range_handles_writer_admitted_numeric_text_primary_narrowing_and_float_edges()
-> TestResult {
    let tmp = TempDir::with_prefix("mt-rng-r2")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    // Writer-admitted numeric TEXT ("12") in a non-STRICT INTEGER column:
    // upper-bounded queries fall back to Primary and still mutate row 3;
    // lower-only queries and BLOB-only indexes stay Complete.
    let _ = mt_run(
        dir,
        "CREATE TABLE ti(id INTEGER PRIMARY KEY, b INTEGER, c TEXT); CREATE INDEX ib ON ti(b); INSERT INTO ti VALUES(1,5,''),(2,10,''),(3,12,''),(4,15,''),(5,25,'')",
    )?;
    {
        let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        begin(&mut s.pager, Transaction::Explicit)?;
        {
            let Some(cat) = &s.catalog else {
                return Err(Error::Corrupt.into());
            };
            let ti = TableId {
                raw: cat.schema.table_index("ti").unwrap_or(999) as u32,
            };
            let set = IndexSet::Selected(&cat.tables[ti.raw as usize].secondaries);
            let before = WriteRow {
                id: 3,
                vals: vec![
                    OwnedVal::Int(3),
                    OwnedVal::Int(12),
                    OwnedVal::Text(Vec::new()),
                ],
            };
            let after = WriteRow {
                id: 3,
                vals: vec![
                    OwnedVal::Int(3),
                    OwnedVal::Text(vec![49, 50]),
                    OwnedVal::Text(Vec::new()),
                ],
            };
            let edit = RowChange::Update(before, after);
            assert!(matches!(
                check_change(
                    &mut s.pager,
                    cat,
                    ti,
                    set,
                    &s.facts,
                    &edit,
                    Conflict::Abort,
                    &mut s.work
                )?,
                Decision::Apply
            ));
            apply_change(
                &mut s.pager,
                cat,
                ti,
                set,
                &mut s.facts,
                edit,
                &mut s.work,
                &mut s.tree,
            )?;
            reset_work(&mut s.pager.work, &mut s.work);
        }
        commit_session(s)?;
    }
    assert_eq!(
        &*mt_run(dir, "SELECT typeof(b), b FROM ti WHERE id = 3")?,
        "text\t12\n"
    );
    {
        let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        assert_eq!(
            &*mt_exec(
                s,
                "UPDATE ti SET c = 'hit' WHERE b BETWEEN 10 AND 20 RETURNING id"
            )?,
            "2\n3\n4\n"
        );
        assert!(mt_cov_exact(s, 0));
        assert!(matches!(
            mt_dml_proof(s, "DELETE FROM ti WHERE b <= 20")?,
            SearchProof::Primary
        ));
        assert!(matches!(
            mt_dml_proof(s, "DELETE FROM ti WHERE b BETWEEN 10 AND 20")?,
            SearchProof::Primary
        ));
        assert!(matches!(
            mt_dml_proof(s, "DELETE FROM ti WHERE b >= 10")?,
            SearchProof::Complete(_)
        ));
        assert_eq!(
            &*mt_exec(s, "DELETE FROM ti WHERE b <= 20 RETURNING id")?,
            "1\n2\n3\n4\n"
        );
        let _ = mt_exec(s, "INSERT INTO ti VALUES(6, x'01', '')")?;
        assert!(matches!(
            mt_dml_proof(s, "DELETE FROM ti WHERE b <= 30")?,
            SearchProof::Complete(_)
        ));
        assert_eq!(
            &*mt_exec(s, "DELETE FROM ti WHERE b <= 30 RETURNING id")?,
            "5\n"
        );
    }
    assert_eq!(
        &*mt_run(dir, "SELECT id, typeof(b) FROM ti ORDER BY id")?,
        "6\tblob\n"
    );
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    // Primary narrowing wins over secondary range scans so excluded rows never trigger fallible residuals.
    let _ = mt_run(
        dir,
        "CREATE TABLE p(id INTEGER PRIMARY KEY, b INTEGER, v INTEGER); CREATE INDEX ipb ON p(b); INSERT INTO p VALUES(1,10,1),(2,15,-9223372036854775808)",
    )?;
    {
        let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        let p_slot = 1u64;
        assert_eq!(
            &*mt_exec(
                s,
                "DELETE FROM p WHERE abs(v) > 0 AND id = 1 AND b BETWEEN 10 AND 20 RETURNING id"
            )?,
            "1\n"
        );
        assert!(!mt_cov_exact(s, p_slot));
        let _ = mt_exec(s, "INSERT INTO p VALUES(1,10,1)")?;
        assert_eq!(
            &*mt_exec(
                s,
                "UPDATE p SET v = 2 WHERE abs(v) > 0 AND id <= 1 AND b BETWEEN 10 AND 20 RETURNING id"
            )?,
            "1\n"
        );
        let _ = mt_exec(s, "UPDATE p SET v = v WHERE b BETWEEN 99 AND 100")?;
        assert!(mt_cov_exact(s, p_slot));
        assert!(matches!(
            mt_dml_proof(s, "DELETE FROM p WHERE id <= 1 AND b BETWEEN 10 AND 20")?,
            SearchProof::Primary
        ));
        assert_eq!(
            &*mt_exec(
                s,
                "DELETE FROM p WHERE abs(v) > 0 AND id <= 1 AND b BETWEEN 10 AND 20 RETURNING id"
            )?,
            "1\n"
        );
    }
    assert_eq!(&*mt_run(dir, "SELECT id FROM p ORDER BY id")?, "2\n");
    let _ = mt_run(
        dir,
        "CREATE TABLE pw(k INTEGER PRIMARY KEY, b INTEGER, v INTEGER) WITHOUT ROWID; CREATE INDEX ipwb ON pw(b); INSERT INTO pw VALUES(1,10,1),(2,15,-9223372036854775808)",
    )?;
    {
        let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        let pw_slot = 2u64;
        assert_eq!(
            &*mt_exec(
                s,
                "DELETE FROM pw WHERE abs(v) > 0 AND k = 1 AND b BETWEEN 10 AND 20 RETURNING k"
            )?,
            "1\n"
        );
        assert!(!mt_cov_exact(s, pw_slot));
        let _ = mt_exec(s, "INSERT INTO pw VALUES(1,10,1)")?;
        let _ = mt_exec(s, "UPDATE pw SET v = v WHERE b BETWEEN 99 AND 100")?;
        assert!(mt_cov_exact(s, pw_slot));
        assert!(matches!(
            mt_dml_proof(s, "DELETE FROM pw WHERE k = 1 AND b BETWEEN 10 AND 20")?,
            SearchProof::Primary
        ));
        assert_eq!(
            &*mt_exec(
                s,
                "DELETE FROM pw WHERE abs(v) > 0 AND k = 1 AND b BETWEEN 10 AND 20 RETURNING k"
            )?,
            "1\n"
        );
    }
    assert_eq!(&*mt_run(dir, "SELECT k FROM pw ORDER BY k")?, "2\n");
    // Float edge values: NaN (stored as NULL), -0.0, +/-Inf, +/-2^63, and adjacent-integer gap (10.5).
    let fseed = "(1,1e999-1e999,0,'nan'),(2,-1e999,0,'ninf'),(3,-9223372036854775808,0,'min'),(4,-0.0,0,'nz'),(5,0,0,'z'),(6,10,0,'t'),(7,10.5,0,'h'),(8,11,0,'e'),(9,9223372036854775807,0,'max'),(10,9223372036854775808.0,0,'p2'),(11,1e999,0,'pinf')";
    let fpreds = [
        "b > 10 AND b < 11",
        "b BETWEEN 0 AND 0",
        "b < -9223372036854775808",
        "b <= -9223372036854775808",
        "b > 9223372036854775807",
        "b <= 9223372036854775807",
    ];
    for &pred in fpreds.iter() {
        mt_check_pred_parity(dir, fseed, pred, "c='hit'")?;
    }
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    Ok(())
}

pub fn mt_insert_raw(dir: &str, table: &str, row: WriteRow) -> Result<(), Error> {
    let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
    let mut s_scope = Scoped::new(s, close_session);
    let s = &mut *s_scope;
    begin(&mut s.pager, Transaction::Explicit)?;
    {
        let Some(cat) = &s.catalog else {
            return Err(Error::Corrupt);
        };
        let ti = TableId {
            raw: cat.schema.table_index(table).unwrap_or(999) as u32,
        };
        let set = IndexSet::Selected(&cat.tables[ti.raw as usize].secondaries);
        let edit = RowChange::Insert(row);
        assert!(matches!(
            check_change(
                &mut s.pager,
                cat,
                ti,
                set,
                &s.facts,
                &edit,
                Conflict::Abort,
                &mut s.work
            )?,
            Decision::Apply
        ));
        apply_change(
            &mut s.pager,
            cat,
            ti,
            set,
            &mut s.facts,
            edit,
            &mut s.work,
            &mut s.tree,
        )?;
        reset_work(&mut s.pager.work, &mut s.work);
    }
    commit_session(s)
}

#[test]
fn mutation_without_rowid_primary_key_lookup_guards_affinity_coerced_storage() -> TestResult {
    let tmp = TempDir::with_prefix("mt-wr-pk-aff")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    // Exact R2 repro: stored numeric TEXT "12" in INTEGER PRIMARY KEY WITHOUT ROWID
    // alongside a secondary index on b and an overflow-inducing residual on k = 99.
    let _ = mt_run(
        dir,
        "CREATE TABLE pw(k INTEGER PRIMARY KEY, b INTEGER, v INTEGER) WITHOUT ROWID; CREATE INDEX ib ON pw(b); INSERT INTO pw VALUES(99,15,-9223372036854775808)",
    )?;
    mt_insert_raw(
        dir,
        "pw",
        WriteRow {
            id: 0,
            vals: vec![
                OwnedVal::Text(vec![49, 50]),
                OwnedVal::Int(15),
                OwnedVal::Int(1),
            ],
        },
    )?;
    assert_eq!(
        &*mt_run(dir, "SELECT typeof(k), k FROM pw ORDER BY k")?,
        "integer\t99\ntext\t12\n"
    );
    {
        let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        assert_eq!(
            &*mt_exec(
                s,
                "DELETE FROM pw WHERE abs(v) > 0 AND k = 12 AND b BETWEEN 10 AND 20 RETURNING typeof(k), k"
            )?,
            "text\t12\n"
        );
        assert!(!mt_cov_exact(s, 0));
    }
    assert_eq!(&*mt_run(dir, "SELECT k FROM pw ORDER BY k")?, "99\n");
    // Same after certifying secondary index ib, including UPDATE and coexisting INT 12 + TEXT "12".
    mt_insert_raw(
        dir,
        "pw",
        WriteRow {
            id: 0,
            vals: vec![
                OwnedVal::Text(vec![49, 50]),
                OwnedVal::Int(15),
                OwnedVal::Int(1),
            ],
        },
    )?;
    {
        let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        let _ = mt_exec(s, "UPDATE pw SET v = v WHERE b BETWEEN 200 AND 300")?;
        assert!(mt_cov_exact(s, 0));
        assert!(matches!(
            mt_dml_proof(s, "DELETE FROM pw WHERE k = 12 AND b BETWEEN 10 AND 20")?,
            SearchProof::Primary
        ));
        assert_eq!(
            &*mt_exec(
                s,
                "UPDATE pw SET v = 7 WHERE abs(v) > 0 AND k = 12 AND b BETWEEN 10 AND 20 RETURNING typeof(k), k, v"
            )?,
            "text\t12\t7\n"
        );
        assert_eq!(
            &*mt_exec(
                s,
                "DELETE FROM pw WHERE abs(v) > 0 AND k = 12 AND b BETWEEN 10 AND 20 RETURNING typeof(k), k, v"
            )?,
            "text\t12\t7\n"
        );
    }
    assert_eq!(&*mt_run(dir, "SELECT k FROM pw ORDER BY k")?, "99\n");
    let _ = mt_run(dir, "INSERT INTO pw VALUES(12,15,1)")?;
    mt_insert_raw(
        dir,
        "pw",
        WriteRow {
            id: 0,
            vals: vec![
                OwnedVal::Text(vec![49, 50]),
                OwnedVal::Int(15),
                OwnedVal::Int(2),
            ],
        },
    )?;
    {
        let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        let _ = mt_exec(s, "UPDATE pw SET v = v WHERE b BETWEEN 200 AND 300")?;
        assert!(mt_cov_exact(s, 0));
        assert_eq!(
            &*mt_exec(
                s,
                "DELETE FROM pw WHERE abs(v) > 0 AND k = 12 AND b BETWEEN 10 AND 20 RETURNING typeof(k), k, v"
            )?,
            "integer\t12\t1\ntext\t12\t2\n"
        );
    }
    assert_eq!(&*mt_run(dir, "SELECT k FROM pw ORDER BY k")?, "99\n");
    // NUMERIC affinity primary key behaves identically for stored numeric TEXT.
    let _ = mt_run(
        dir,
        "CREATE TABLE pwn(k NUMERIC PRIMARY KEY, b INTEGER, v INTEGER) WITHOUT ROWID; INSERT INTO pwn VALUES(99,15,-9223372036854775808)",
    )?;
    mt_insert_raw(
        dir,
        "pwn",
        WriteRow {
            id: 0,
            vals: vec![
                OwnedVal::Text(vec![49, 50]),
                OwnedVal::Int(15),
                OwnedVal::Int(1),
            ],
        },
    )?;
    assert_eq!(
        &*mt_run(
            dir,
            "DELETE FROM pwn WHERE abs(v) > 0 AND k = 12 RETURNING typeof(k), k"
        )?,
        "text\t12\n"
    );
    assert_eq!(&*mt_run(dir, "SELECT k FROM pwn ORDER BY k")?, "99\n");
    // DESC primary key fails closed to the affinity-checked PK scan.
    let _ = mt_run(
        dir,
        "CREATE TABLE pwd(k INTEGER, b INTEGER, v INTEGER, PRIMARY KEY(k DESC)) WITHOUT ROWID; CREATE INDEX ibd ON pwd(b); INSERT INTO pwd VALUES(12,15,2),(99,15,-9223372036854775808)",
    )?;
    mt_insert_raw(
        dir,
        "pwd",
        WriteRow {
            id: 0,
            vals: vec![
                OwnedVal::Text(vec![49, 50]),
                OwnedVal::Int(15),
                OwnedVal::Int(1),
            ],
        },
    )?;
    assert_eq!(
        &*mt_run(
            dir,
            "DELETE FROM pwd WHERE abs(v) > 0 AND k = 12 AND b BETWEEN 10 AND 20 RETURNING typeof(k), k, v"
        )?,
        "text\t12\t1\ninteger\t12\t2\n"
    );
    assert_eq!(&*mt_run(dir, "SELECT k FROM pwd ORDER BY k")?, "99\n");
    // Composite non-leading PK (a, k) where a is column 2 and k is column 1.
    let _ = mt_run(
        dir,
        "CREATE TABLE pwc(pad TEXT, k INTEGER, a TEXT, v INTEGER, PRIMARY KEY(a, k)) WITHOUT ROWID; INSERT INTO pwc VALUES('p3',99,'x',-9223372036854775808),('p4',12,'y',-9223372036854775808)",
    )?;
    mt_insert_raw(
        dir,
        "pwc",
        WriteRow {
            id: 0,
            vals: vec![
                OwnedVal::Text(vec![112, 49]),
                OwnedVal::Text(vec![49, 50]),
                OwnedVal::Text(vec![120]),
                OwnedVal::Int(1),
            ],
        },
    )?;
    mt_insert_raw(
        dir,
        "pwc",
        WriteRow {
            id: 0,
            vals: vec![
                OwnedVal::Text(vec![112, 50]),
                OwnedVal::Text(vec![49, 50]),
                OwnedVal::Text(vec![121]),
                OwnedVal::Int(-9223372036854775807 - 1),
            ],
        },
    )?;
    assert_eq!(
        &*mt_run(
            dir,
            "DELETE FROM pwc WHERE abs(v) > 0 AND a = 'x' AND k = 12 RETURNING pad, typeof(k), k"
        )?,
        "p1\ttext\t12\n"
    );
    let _ = mt_run(dir, "INSERT INTO pwc VALUES('p5',12,'x',3)")?;
    assert_eq!(
        &*mt_run(
            dir,
            "DELETE FROM pwc WHERE abs(v) > 0 AND a = 'x' AND k = 12 RETURNING pad, typeof(k), k"
        )?,
        "p5\tinteger\t12\n"
    );
    assert_eq!(
        &*mt_run(dir, "SELECT pad, a, typeof(k), k FROM pwc ORDER BY a, k")?,
        "p3\tx\tinteger\t99\np4\ty\tinteger\t12\np2\ty\ttext\t12\n"
    );
    let _ = mt_run(dir, "DELETE FROM pwc WHERE pad = 'p2'")?;
    // Non-numeric TEXT "abc" in INTEGER PK neither matches k = 12 nor evaluates abs(i64::MIN).
    let _ = mt_run(
        dir,
        "CREATE TABLE pwa(k INTEGER PRIMARY KEY, v INTEGER) WITHOUT ROWID; INSERT INTO pwa VALUES('abc',-9223372036854775808),(12,1)",
    )?;
    assert_eq!(
        &*mt_run(
            dir,
            "DELETE FROM pwa WHERE abs(v) > 0 AND k = 12 RETURNING typeof(k), k"
        )?,
        "integer\t12\n"
    );
    assert_eq!(
        &*mt_run(
            dir,
            "DELETE FROM pwa WHERE abs(v) > 0 AND k = 12 RETURNING k"
        )?,
        ""
    );
    assert_eq!(
        &*mt_run(dir, "SELECT typeof(k), k FROM pwa ORDER BY k")?,
        "text\tabc\n"
    );
    // Stored REAL 12.0 in INTEGER PK is matched cleanly by mu_find without triggering overflow on 99.
    let _ = mt_run(
        dir,
        "CREATE TABLE pwr(k INTEGER PRIMARY KEY, v INTEGER) WITHOUT ROWID; INSERT INTO pwr VALUES(99,-9223372036854775808)",
    )?;
    mt_insert_raw(
        dir,
        "pwr",
        WriteRow {
            id: 0,
            vals: vec![OwnedVal::Real(12.0), OwnedVal::Int(1)],
        },
    )?;
    assert_eq!(
        &*mt_run(dir, "SELECT typeof(k), k FROM pwr ORDER BY k")?,
        "real\t12.0\ninteger\t99\n"
    );
    assert_eq!(
        &*mt_run(
            dir,
            "DELETE FROM pwr WHERE abs(v) > 0 AND k = 12 RETURNING typeof(k), k"
        )?,
        "real\t12.0\n"
    );
    assert_eq!(&*mt_run(dir, "SELECT k FROM pwr ORDER BY k")?, "99\n");
    // Stored INT 12 in TEXT PK matches k = '12' under TEXT comparison affinity without overflowing other rows.
    let _ = mt_run(
        dir,
        "CREATE TABLE pwt(k TEXT PRIMARY KEY, b INTEGER, v INTEGER) WITHOUT ROWID; CREATE INDEX ibt ON pwt(b); INSERT INTO pwt VALUES('99',15,-9223372036854775808),('abc',15,-9223372036854775808)",
    )?;
    mt_insert_raw(
        dir,
        "pwt",
        WriteRow {
            id: 0,
            vals: vec![OwnedVal::Int(12), OwnedVal::Int(15), OwnedVal::Int(1)],
        },
    )?;
    assert_eq!(
        &*mt_run(
            dir,
            "DELETE FROM pwt WHERE abs(v) > 0 AND k = '12' AND b BETWEEN 10 AND 20 RETURNING typeof(k), k"
        )?,
        "integer\t12\n"
    );
    assert_eq!(
        &*mt_run(
            dir,
            "DELETE FROM pwt WHERE abs(v) > 0 AND k = 'zzz' RETURNING k"
        )?,
        ""
    );
    assert_eq!(
        &*mt_run(dir, "SELECT typeof(k), k FROM pwt ORDER BY k")?,
        "text\t99\ntext\tabc\n"
    );
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    Ok(())
}

#[test]
fn mutation_without_rowid_single_descent_hint_across_splits_conflicts_indexes_triggers_collations_and_overflow()
-> TestResult {
    let mut snap1 = Str::new();
    let mut snap0 = Str::new();
    for &fp in [1i64, 0i64].iter() {
        let tmp = TempDir::with_prefix("w9-wr-hint")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let setup = Str::from(format!(
            "PRAGMA page_size=512; PRAGMA cache_size=4; PRAGMA journal_mode=WAL; PRAGMA bsqlite_fast_paths={fp}; CREATE TABLE wr(k TEXT PRIMARY KEY, u INT UNIQUE, g INT, pad TEXT) WITHOUT ROWID; CREATE INDEX ix_wr_g ON wr(g);"
        ));
        let _ = mt_run(dir, &setup)?;
        {
            let db = Database::open_writer(&Str::from(format!("{dir}/db")), dir)?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec(&Str::from(format!(
                "PRAGMA cache_size=4; PRAGMA bsqlite_fast_paths={fp}; BEGIN"
            )))?;
            let mut st = db.prepare("INSERT INTO wr(k, u, g, pad) VALUES(?1, ?2, ?3, ?4)")?;
            let run = 'try_5: {
                for step in 0i64..320 {
                    let id = (step * 97 + 13) % 320;
                    let mut pad_b = Bytes::new();
                    for _ in 0u64..48 {
                        pad_b.push(b'p');
                    }
                    let mut key_b = Bytes::new();
                    key_b.extend_from_slice("k_".as_bytes());
                    if id < 100 {
                        key_b.push(b'0');
                    }
                    if id < 10 {
                        key_b.push(b'0');
                    }
                    push_i64_text(&mut key_b, id);
                    match st.bind(1, &OwnedVal::Text(key_b)) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    match st.bind(2, &OwnedVal::Int(id * 3 + 1)) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    match st.bind(3, &OwnedVal::Int(id % 17)) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    match st.bind(4, &OwnedVal::Text(pad_b)) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    assert!(
                        (match st.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        }) == StepResult::Done
                    );
                    match st.reset(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                }
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = run {
                return Err(e.into());
            }
            // Duplicate PK and secondary unique conflicts under ABORT, IGNORE, REPLACE, FAIL, ROLLBACK.
            assert!(matches!(
                db.exec("INSERT INTO wr VALUES('k_010', 9999, 1, 'dup')"),
                Err(Error::Constraint)
            ));
            assert!(matches!(
                db.exec("INSERT INTO wr VALUES('k_new', 31, 1, 'dup')"),
                Err(Error::Constraint)
            ));
            let _ = db.exec(
                "INSERT OR IGNORE INTO wr VALUES('k_010', 9999, 1, 'ign'), ('k_320', 961, 2, 'ok')",
            )?;
            assert_eq!(
                connection_int(db, "SELECT count(*) FROM wr WHERE k = 'k_320'")?,
                1
            );
            let _ = db.exec("INSERT OR REPLACE INTO wr VALUES('k_010', 9999, 5, 'rep')")?;
            assert_eq!(
                connection_int(db, "SELECT u FROM wr WHERE k = 'k_010'")?,
                9999
            );
            assert!(matches!(db.exec("INSERT OR FAIL INTO wr VALUES('k_321', 964, 3, 'ok'), ('k_010', 9998, 4, 'boom')"), Err(Error::Constraint)));
            assert_eq!(
                connection_int(db, "SELECT count(*) FROM wr WHERE k = 'k_321'")?,
                1
            );
            let _ = db.exec("COMMIT")?;
            // INSERT OR ROLLBACK unwinds the enclosing transaction.
            let _ = db.exec("BEGIN; INSERT INTO wr VALUES('k_rb', 8888, 9, 'tmp')")?;
            assert!(matches!(
                db.exec("INSERT OR ROLLBACK INTO wr VALUES('k_010', 7777, 1, 'rb')"),
                Err(Error::Constraint)
            ));
            assert_eq!(
                connection_int(db, "SELECT count(*) FROM wr WHERE k = 'k_rb'")?,
                0
            );
            // RETURNING after hint capture (invalidates primary_ready buffer reuse safely).
            let _ = db.exec("INSERT INTO wr VALUES('k_ret', 10001, 6, 'ret') RETURNING k, u")?;
            assert_eq!(
                connection_int(db, "SELECT u FROM wr WHERE k = 'k_ret'")?,
                10001
            );
            // Overflow payload (> 4096 B).
            let mut big = Bytes::new();
            for _ in 0u64..5000 {
                big.push(b'Z');
            }
            let mut sb = db.prepare("INSERT INTO wr VALUES('k_big', 10002, 7, ?1)")?;
            let br = 'try_6: {
                match sb.bind(1, &OwnedVal::Text(big)) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                assert!(
                    (match sb.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    }) == StepResult::Done
                );
                Ok(())
            };
            checked_finish(sb, db)?;
            if let Err(e) = br {
                return Err(e.into());
            }
            assert_eq!(
                connection_int(db, "SELECT length(pad) FROM wr WHERE k = 'k_big'")?,
                5000
            );
            // Composite non-leading PK with NOCASE, RTRIM, DESC.
            let _ = db.exec("CREATE TABLE wrc(pad TEXT, b TEXT COLLATE RTRIM, a TEXT COLLATE NOCASE, v INT, PRIMARY KEY(a DESC, b)) WITHOUT ROWID")?;
            let _ = db.exec("INSERT INTO wrc VALUES('p1','x ','Beta',1),('p2','x','alpha',2),('p3','y','ALPHA',3)")?;
            assert!(matches!(
                db.exec("INSERT INTO wrc VALUES('p4','x   ','ALPHA',4)"),
                Err(Error::Constraint)
            ));
            let _ = db.exec("INSERT OR IGNORE INTO wrc VALUES('p4','x   ','ALPHA',4)")?;
            let _ = db.exec("INSERT OR REPLACE INTO wrc VALUES('p5','x','beta',9)")?;
            // BEFORE/AFTER INSERT triggers mutating the same WITHOUT ROWID table.
            let _ = db.exec("CREATE TABLE wrt(k INT PRIMARY KEY, v INT) WITHOUT ROWID")?;
            let _ = db.exec("CREATE TRIGGER tr_bi BEFORE INSERT ON wrt WHEN NEW.k > 0 AND NEW.k < 10 BEGIN INSERT INTO wrt VALUES(NEW.k + 100, NEW.v); DELETE FROM wrt WHERE k = NEW.k + 200; END")?;
            let _ = db.exec("CREATE TRIGGER tr_ai AFTER INSERT ON wrt WHEN NEW.k > 0 AND NEW.k < 10 BEGIN UPDATE wrt SET v = v + 1 WHERE k = NEW.k + 100; END")?;
            let _ = db.exec("INSERT INTO wrt VALUES(201, 7),(1, 10),(2, 20)")?;
            assert_eq!(
                connection_int(db, "SELECT count(*) FROM wrt WHERE k = 201")?,
                0
            );
            assert_eq!(connection_int(db, "SELECT v FROM wrt WHERE k = 101")?, 11);
            assert_eq!(connection_int(db, "SELECT v FROM wrt WHERE k = 102")?, 21);
        }
        assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
        let dump = mt_run(
            dir,
            "SELECT count(*), sum(u), sum(length(pad)) FROM wr; SELECT count(*) FROM wr INDEXED BY ix_wr_g WHERE g >= 0; SELECT a, b, v FROM wrc ORDER BY a DESC, b; SELECT k, v FROM wrt ORDER BY k",
        )?;
        if fp == 1 {
            snap1 = dump;
        } else {
            snap0 = dump;
        }
    }
    assert_eq!(&*snap1, &*snap0);
    Ok(())
}

#[test]
fn mutation_ddl_preserves_table_class_counts_across_create_table_and_create_index() -> TestResult {
    let tmp = TempDir::with_prefix("w3-mddl")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let _ = mt_run(dir, "CREATE TABLE seed(x)")?;
    {
        let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        let _ = mt_exec(s, "CREATE TABLE t(id INTEGER PRIMARY KEY, k INT, s TEXT)")?;
        let _ = mt_exec(s, "CREATE INDEX idx_k ON t(k)")?;
        let _ = mt_exec(s, "BEGIN")?;
        let _ = mt_exec(s, "INSERT INTO t VALUES(1,10,'a'),(2,20,'b'),(3,30,'c')")?;
        let _ = mt_exec(s, "COMMIT")?;
        assert!(matches!(
            mt_proof(s, "DELETE FROM t WHERE k=10")?,
            SearchProof::Bounded(_, 1)
        ));
        assert!(matches!(
            mt_proof(s, "DELETE FROM t WHERE k=99")?,
            SearchProof::Bounded(_, 0)
        ));
        // CREATE TABLE re-keys existing classes and counts the new table's empty tree.
        let _ = mt_exec(s, "CREATE TABLE u(id INTEGER PRIMARY KEY, x INT)")?;
        let _ = mt_exec(s, "CREATE INDEX iu ON u(x)")?;
        assert!(matches!(
            mt_proof(s, "DELETE FROM t WHERE k=10")?,
            SearchProof::Bounded(_, 1)
        ));
        let _ = mt_exec(s, "INSERT INTO u VALUES(1,7),(2,8)")?;
        assert!(matches!(
            mt_proof(s, "DELETE FROM u WHERE x=8")?,
            SearchProof::Bounded(_, 1)
        ));
        // Fail-closed: an unavailable working set is never resurrected by DDL.
        s.facts.current = ClassWork::Unavailable;
        let _ = mt_exec(s, "CREATE TABLE v(id INTEGER PRIMARY KEY, y INT)")?;
        assert!(matches!(
            mt_proof(s, "DELETE FROM t WHERE k=10")?,
            SearchProof::Primary
        ));
    }
    // CREATE INDEX on a populated table preserves the counts proved at open.
    let _ = mt_run(
        dir,
        "CREATE TABLE p(id INTEGER PRIMARY KEY, k INT, s TEXT); INSERT INTO p VALUES(1,10,'a'),(2,20,'b'),(3,30,'c')",
    )?;
    {
        let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        let _ = mt_exec(s, "CREATE INDEX ip ON p(k)")?;
        assert!(matches!(
            mt_proof(s, "DELETE FROM p WHERE k=10")?,
            SearchProof::Bounded(_, 1)
        ));
    }
    // SAVEPOINT rollback of a DDL edit still drops working evidence.
    let _ = mt_run(
        dir,
        "CREATE TABLE r(id INTEGER PRIMARY KEY, k INT, s TEXT); CREATE INDEX ir ON r(k); INSERT INTO r VALUES(1,10,'a'),(2,20,'b')",
    )?;
    {
        let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        assert!(matches!(
            mt_proof(s, "DELETE FROM r WHERE k=10")?,
            SearchProof::Bounded(_, 1)
        ));
        let _ = mt_exec(s, "BEGIN")?;
        let _ = mt_exec(s, "SAVEPOINT sp")?;
        let _ = mt_exec(s, "CREATE INDEX ix2 ON r(s)")?;
        assert!(matches!(
            mt_proof(s, "DELETE FROM r WHERE k=10")?,
            SearchProof::Bounded(_, 1)
        ));
        let _ = mt_exec(s, "ROLLBACK TO sp")?;
        assert!(matches!(s.facts.current, ClassWork::Unavailable));
        fresh_catalog(s)?;
        assert!(matches!(
            mt_proof(s, "DELETE FROM r WHERE k=10")?,
            SearchProof::Primary
        ));
        let _ = mt_exec(s, "COMMIT")?;
        fresh_catalog(s)?;
        assert!(matches!(
            mt_proof(s, "DELETE FROM r WHERE k=10")?,
            SearchProof::Primary
        ));
    }
    // DROP + CREATE of the same table name never inherits stale counts:
    // autocommit DROP clears committed evidence and CREATE recounts the fresh empty table;
    // inside a transaction DROP leaves current evidence Unavailable across CREATE.
    {
        let s = write_session(&Str::from(format!("{dir}/db")), dir)?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        assert!(matches!(
            mt_proof(s, "DELETE FROM r WHERE k=10")?,
            SearchProof::Bounded(_, 1)
        ));
        let _ = mt_exec(s, "DROP TABLE r")?;
        let _ = mt_exec(s, "CREATE TABLE r(id INTEGER PRIMARY KEY, k INT, s TEXT)")?;
        let _ = mt_exec(s, "CREATE INDEX ir2 ON r(k)")?;
        let _ = mt_exec(s, "INSERT INTO r VALUES(1,10,'a'),(2,10,'b')")?;
        assert!(matches!(
            mt_proof(s, "DELETE FROM r WHERE k=10")?,
            SearchProof::Bounded(_, 2)
        ));
        let _ = mt_exec(s, "BEGIN")?;
        let _ = mt_exec(s, "DROP TABLE r")?;
        let _ = mt_exec(s, "CREATE TABLE r(id INTEGER PRIMARY KEY, k INT, s TEXT)")?;
        let _ = mt_exec(s, "CREATE INDEX ir3 ON r(k)")?;
        assert!(matches!(s.facts.current, ClassWork::Unavailable));
        let _ = mt_exec(s, "INSERT INTO r VALUES(1,10,'a'),(2,10,'b')")?;
        assert!(matches!(
            mt_proof(s, "DELETE FROM r WHERE k=10")?,
            SearchProof::Primary
        ));
        let _ = mt_exec(s, "COMMIT")?;
        Ok(())
    }
}

#[test]
fn mutation_mu_edit_remove_certified_and_mu_require_accept_compact_integral_real_secondary_entries()
-> TestResult {
    let tmp = TempDir::with_prefix("bsq-a2-mreal")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    // 1. UPDATE and DELETE on stock SQLite 3.55.0 STORED REAL fixture (compact 03010902 for 2.0, rowid 1).
    fs::write(&Str::from(format!("{dir}/db")), &mt_stock_stored_real_db())?;
    assert_eq!(&*mt_run(dir, "UPDATE t SET k = 5 WHERE k = 2")?, "");
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    assert_eq!(
        &*mt_run(dir, "SELECT k, r, typeof(r) FROM t")?,
        "5\t5.0\treal\n"
    );
    fs::write(&Str::from(format!("{dir}/db")), &mt_stock_stored_real_db())?;
    assert_eq!(&*mt_run(dir, "DELETE FROM t WHERE k = 2")?, "");
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    assert_eq!(&*mt_run(dir, "SELECT count(*) FROM t")?, "0\n");
    // 2. UPDATE and DELETE on stock SQLite 3.55.0 pre-ALTER short row with REAL DEFAULT 2.
    fs::write(&Str::from(format!("{dir}/db")), &mt_stock_alter_real_db())?;
    assert_eq!(&*mt_run(dir, "UPDATE t SET r = 4.0 WHERE k = 1")?, "");
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    assert_eq!(
        &*mt_run(dir, "SELECT k, r, typeof(r) FROM t")?,
        "1\t4.0\treal\n"
    );
    fs::write(&Str::from(format!("{dir}/db")), &mt_stock_alter_real_db())?;
    assert_eq!(&*mt_run(dir, "DELETE FROM t WHERE k = 1")?, "");
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    assert_eq!(&*mt_run(dir, "SELECT count(*) FROM t")?, "0\n");
    // 3. Composite index (k INT, r REAL): fresh session without class_bound hits
    //    mu_eq_cmp -> inconclusive mu_range -> mu_primary(..., Some(ix)) -> mu_require.
    let t2 = TempDir::with_prefix("bsq-a2-mreq")?;
    let mut t2_scope = Scoped::new(t2, TempDir::close_quiet);
    let t2 = &mut *t2_scope;
    let d2 = t2.path();
    assert_eq!(
        &*mt_run(
            d2,
            "CREATE TABLE t(k INT, r REAL, v INT); CREATE INDEX ix ON t(k, r); INSERT INTO t VALUES(2, 1.0, 10),(2, 0.0, 20),(3, -1.0, 30);"
        )?,
        ""
    );
    mt_set_ix_raw(
        d2,
        &[OwnedVal::Int(2), OwnedVal::Real(1.0), OwnedVal::Int(1)],
        "0401090902",
    )?;
    mt_set_ix_raw(
        d2,
        &[OwnedVal::Int(2), OwnedVal::Real(0.0), OwnedVal::Int(2)],
        "040108010202",
    )?;
    mt_set_ix_raw(
        d2,
        &[OwnedVal::Int(3), OwnedVal::Real(-1.0), OwnedVal::Int(3)],
        "0401010103ff03",
    )?;
    {
        let s = write_session(&Str::from(format!("{d2}/db")), d2)?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        s.facts.current = ClassWork::Unavailable;
        s.facts.committed = Vec::new();
        assert!(matches!(
            mt_proof(s, "DELETE FROM t WHERE k = 2")?,
            SearchProof::Primary
        ));
        let _ = mt_exec(s, "UPDATE t SET v = 99 WHERE k = 2")?;
        let _ = mt_exec(s, "DELETE FROM t WHERE k = 2")?;
        let _ = mt_exec(s, "DELETE FROM t WHERE k = 3")?;
    }
    assert_eq!(&*mt_run(d2, "PRAGMA integrity_check")?, "ok\n");
    assert_eq!(&*mt_run(d2, "SELECT count(*) FROM t")?, "0\n");
    // 4. Corrupt secondary entries still fail Corrupt without deleting.
    // non-minimal int64 width for 2
    // trailing junk byte
    for &bad in ["0306090000000000000002", "03010902ff"].iter() {
        let mut db = mt_stock_stored_real_db();
        mt_set_p3_idx(&mut db, bad);
        fs::write(&Str::from(format!("{dir}/db")), &db)?;
        assert!(matches!(
            mt_fails(dir, "DELETE FROM t WHERE k = 2")?,
            Error::Corrupt
        ));
    }
    // -0.0 in table vs compact 0 in index must fail Corrupt in mu_require and remove_certified.
    let t3 = TempDir::with_prefix("bsq-a2-negz")?;
    let mut t3_scope = Scoped::new(t3, TempDir::close_quiet);
    let t3 = &mut *t3_scope;
    let d3 = t3.path();
    assert_eq!(
        &*mt_run(
            d3,
            "CREATE TABLE t(k INT, r REAL); CREATE INDEX ix ON t(k, r); INSERT INTO t VALUES(1, -0.0);"
        )?,
        ""
    );
    mt_set_ix_raw(
        d3,
        &[OwnedVal::Int(1), OwnedVal::Real(-0.0), OwnedVal::Int(1)],
        "04090809",
    )?;
    assert!(matches!(
        mt_fails(d3, "DELETE FROM t WHERE k = 1")?,
        Error::Corrupt
    ));
    assert!(matches!(mt_fails(d3, "DELETE FROM t")?, Error::Corrupt));
    // Non-REAL affinity column (INTEGER) with IEEE-754 REAL entry in index must fail Corrupt.
    let t4 = TempDir::with_prefix("bsq-a2-intaff")?;
    let mut t4_scope = Scoped::new(t4, TempDir::close_quiet);
    let t4 = &mut *t4_scope;
    let d4 = t4.path();
    assert_eq!(
        &*mt_run(
            d4,
            "CREATE TABLE t(k INT, r INTEGER); CREATE INDEX ix ON t(k, r); INSERT INTO t VALUES(1, 1);"
        )?,
        ""
    );
    mt_set_ix_raw(
        d4,
        &[OwnedVal::Int(1), OwnedVal::Int(1), OwnedVal::Int(1)],
        "040907093ff0000000000000",
    )?;
    assert!(matches!(
        mt_fails(d4, "DELETE FROM t WHERE k = 1")?,
        Error::Corrupt
    ));
    assert!(matches!(mt_fails(d4, "DELETE FROM t")?, Error::Corrupt));
    Ok(())
}

#[test]
fn make_attempt_saturates_i64_total_changes_and_clamps_u64_counts() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db-make-attempt-sat", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let mut work = statement_work();
        db.session.pager.sql.total_changes = i64::MAX - 1;
        db.session.pager.sql.last_insert_rowid = 17;
        work.nested_total = 0;
        work.affected = 1;
        work.has_insert = true;
        work.last_rowid = 99;
        let a = make_attempt(&db.session.pager, &work);
        assert!(
            a.changes == 1
                && a.aborted_total == i64::MAX - 1
                && a.total_changes == i64::MAX
                && a.last_insert_rowid == 99
        );
        work.nested_total = 2;
        work.affected = 5;
        work.has_insert = false;
        let b = make_attempt(&db.session.pager, &work);
        assert!(
            b.changes == 5
                && b.aborted_total == i64::MAX
                && b.total_changes == i64::MAX
                && b.last_insert_rowid == 17
        );
        db.session.pager.sql.total_changes = 10;
        work.nested_total = u64::MAX;
        work.affected = i64::MAX as u64 + 1;
        let c = make_attempt(&db.session.pager, &work);
        assert!(
            c.changes == i64::MAX && c.aborted_total == i64::MAX && c.total_changes == i64::MAX
        );
        db.session.pager.sql.total_changes = 0;
        work.nested_total = 0;
        work.affected = u64::MAX;
        let d = make_attempt(&db.session.pager, &work);
        assert!(d.changes == i64::MAX && d.aborted_total == 0 && d.total_changes == i64::MAX);
        Ok(())
    }
}

#[test]
fn mutation_insert_value_fast_path_matches_value_expr_for_signed_numbers_booleans_and_blobs()
-> TestResult {
    // Directly confirm IEEE -0.0 preserves its sign bit (text formatting drops the minus sign).
    let raw_nz = *b"(-0.0)";
    let st_nz = lex_at(&raw_nz, 1);
    let mut nx_nz = lex_at(&raw_nz, tok_after(st_nz));
    let mut row_nz = WriteRow {
        id: 0,
        vals: Vec::new(),
    };
    let v_nz = insert_value(
        &raw_nz,
        st_nz,
        &mut nx_nz,
        Target::Rowid,
        &mut row_nz,
        SqlState {
            rng: 0,
            changes: 0,
            total_changes: 0,
            last_insert_rowid: 0,
            now_ns: 0,
            now_set: false,
            zone_offset_s: 0,
            schema: false,
        },
    )?;
    assert!(
        matches!(&v_nz, OwnedVal::Real(f) if (*f).to_bits() == (1u64 << 63) && tok_punct(&raw_nz, nx_nz, b')'))
    );
    let raw_of = *b"(-9223372036854775809)";
    let st_of = lex_at(&raw_of, 1);
    let mut nx_of = lex_at(&raw_of, tok_after(st_of));
    assert!(matches!(
        insert_value(
            &raw_of,
            st_of,
            &mut nx_of,
            Target::Rowid,
            &mut row_nz,
            SqlState {
                rng: 0,
                changes: 0,
                total_changes: 0,
                last_insert_rowid: 0,
                now_ns: 0,
                now_set: false,
                zone_offset_s: 0,
                schema: false
            }
        )?,
        OwnedVal::Real(_)
    ));
    {
        let tmp = TempDir::with_prefix("bsq-ins-lit")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        assert_eq!(
            &*mt_run(
                dir,
                "CREATE TABLE t(a INT, b REAL, c INT, d BLOB); INSERT INTO t VALUES(-0, -0.0, TRUE, X'deadbeef'), (+42, +1.5, FALSE, x''), (-9223372036854775808, - 2.5, true, X'00ff'), (-9223372036854775809, -1e2, false, x'01');"
            )?,
            ""
        );
        assert_eq!(
            &*mt_run(
                dir,
                "SELECT a, typeof(a), b, typeof(b), c, hex(d) FROM t ORDER BY rowid;"
            )?,
            "0\tinteger\t0.0\treal\t1\tDEADBEEF\n42\tinteger\t1.5\treal\t0\t\n-9223372036854775808\tinteger\t-2.5\treal\t1\t00FF\n-9223372036854775808\tinteger\t-100.0\treal\t0\t01\n"
        );
        assert!(matches!(
            mt_fails(dir, "INSERT INTO t VALUES(-0x8000000000000000, 0, 0, X'');")?,
            Error::Sql(_)
        ));
        assert!(matches!(
            mt_fails(dir, "INSERT INTO t VALUES(1, 0, 0, X'abc');")?,
            Error::Sql(_)
        ));
        Ok(())
    }
}

#[test]
fn mutation_partial_key_delete_and_update_use_composite_without_rowid_pk_and_composite_secondary_index_prefixes_835()
-> TestResult {
    let tmp = TempDir::with_prefix("mt-partial-key-835")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    // 1. 3-column WITHOUT ROWID PK (a, b, c) with 1-col and 2-col partial prefix DELETE/UPDATE,
    //    RETURNING, NULL non-PK values, residual predicates, and BEFORE/AFTER DELETE triggers.
    let _ = mt_run(dir, "    CREATE TABLE log835(seq INTEGER PRIMARY KEY AUTOINCREMENT, msg TEXT);
    CREATE TABLE wr3(
        a INTEGER NOT NULL,
        b TEXT COLLATE NOCASE NOT NULL,
        c INTEGER NOT NULL,
        val INT,
        PRIMARY KEY (a, b, c)
    ) WITHOUT ROWID;
    CREATE TRIGGER tr_wr3_bd BEFORE DELETE ON wr3 BEGIN INSERT INTO log835(msg) VALUES('bd:' || OLD.a || ':' || OLD.c); END;
    CREATE TRIGGER tr_wr3_ad AFTER DELETE ON wr3 BEGIN INSERT INTO log835(msg) VALUES('ad:' || OLD.a || ':' || OLD.c); END;
    INSERT INTO wr3 VALUES
        (1, 'Alpha', 10, 100),
        (1, 'alpha', 20, NULL),
        (1, 'Beta',  30, 300),
        (2, 'Alpha', 10, 400),
        (3, 'Gamma', 10, 500);")?;
    assert_eq!(
        &*mt_run(
            dir,
            "UPDATE wr3 SET val = 999 WHERE a = 1 AND b = 'ALPHA' AND val IS NULL RETURNING a, b, c, val"
        )?,
        "1\talpha\t20\t999\n"
    );
    assert_eq!(
        &*mt_run(
            dir,
            "DELETE FROM wr3 WHERE a = 1 AND b = 'alpha' RETURNING c"
        )?,
        "10\n20\n"
    );
    assert_eq!(
        &*mt_run(dir, "DELETE FROM wr3 WHERE a = 1 RETURNING b, c")?,
        "Beta\t30\n"
    );
    assert_eq!(
        &*mt_run(dir, "SELECT a, b, c, val FROM wr3 ORDER BY a, b, c")?,
        "2\tAlpha\t10\t400\n3\tGamma\t10\t500\n"
    );
    assert_eq!(
        &*mt_run(dir, "SELECT msg FROM log835 ORDER BY seq")?,
        "bd:1:10\nad:1:10\nbd:1:20\nad:1:20\nbd:1:30\nad:1:30\n"
    );
    assert_eq!(&*mt_run(dir, "PRAGMA integrity_check")?, "ok\n");
    // 2. Page-request O(log N) proof on a 1000-row page_size=512 WITHOUT ROWID table vs unindexed twin,
    //    plus rowid table with composite secondary index (a, b) and 14-bit class_bound bucket collision (1 vs 16385).
    let tmp2 = TempDir::with_prefix("mt-pk-reqs-835")?;
    let mut tmp2_scope = Scoped::new(tmp2, TempDir::close_quiet);
    let tmp2 = &mut *tmp2_scope;
    let dir2 = tmp2.path();
    let db = Database::open_rw(&Str::from(format!("{dir2}/p.db")))?;
    let mut db_scope = Scoped::new(db, Database::close);
    let db = &mut *db_scope;
    let _ = db.exec("    PRAGMA page_size = 512;
    CREATE TABLE wr_idx(parent_id INTEGER NOT NULL, pos INTEGER NOT NULL, pad TEXT NOT NULL, PRIMARY KEY(parent_id, pos)) STRICT, WITHOUT ROWID;
    CREATE INDEX wr_idx_pid ON wr_idx(parent_id);
    CREATE TABLE wr_unidx(id INTEGER PRIMARY KEY, parent_id INTEGER NOT NULL, pos INTEGER NOT NULL, pad TEXT NOT NULL) STRICT;
    CREATE TABLE rw_comp(id INTEGER PRIMARY KEY, a INTEGER NOT NULL, b INTEGER NOT NULL, pad TEXT NOT NULL) STRICT;
    CREATE INDEX rw_comp_ab ON rw_comp(a, b);
    BEGIN;")?;
    let pad64 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    for i in 1i64..1001 {
        let key_a = if i == 1000 { 16385i64 } else { i };
        let _ = db.exec_params(
            "INSERT INTO wr_idx VALUES (?, 0, ?), (?, 1, ?)",
            &[
                OwnedVal::Int(key_a),
                OwnedVal::Text(pad64.as_bytes().to_vec()),
                OwnedVal::Int(key_a),
                OwnedVal::Text(pad64.as_bytes().to_vec()),
            ],
        )?;
        let _ = db.exec_params(
            "INSERT INTO wr_unidx VALUES (?, ?, 0, ?)",
            &[
                OwnedVal::Int(i),
                OwnedVal::Int(key_a),
                OwnedVal::Text(pad64.as_bytes().to_vec()),
            ],
        )?;
        let _ = db.exec_params(
            "INSERT INTO rw_comp VALUES (?, ?, 0, ?), (?, ?, 1, ?)",
            &[
                OwnedVal::Int(i * 2 - 1),
                OwnedVal::Int(key_a),
                OwnedVal::Text(pad64.as_bytes().to_vec()),
                OwnedVal::Int(i * 2),
                OwnedVal::Int(key_a),
                OwnedVal::Text(pad64.as_bytes().to_vec()),
            ],
        )?;
    }
    let _ = db.exec("COMMIT")?;
    let r0 = db.session.pager.requests;
    let _ = db.exec_params(
        "DELETE FROM wr_idx WHERE parent_id = ?",
        &[OwnedVal::Int(16385)],
    )?;
    let wr_prefix_reqs = db.session.pager.requests - r0;
    assert_eq!(db.changes(), 2);
    let r1 = db.session.pager.requests;
    let _ = db.exec_params(
        "DELETE FROM wr_unidx WHERE parent_id = ?",
        &[OwnedVal::Int(16385)],
    )?;
    let unidx_scan_reqs = db.session.pager.requests - r1;
    assert_eq!(db.changes(), 1);
    assert!(wr_prefix_reqs * 4 < unidx_scan_reqs);
    // 16385 & 16383 == 1 & 16383 (bucket collision in class_bound): first DELETE certifies rw_comp_ab once,
    // and subsequent 1-col and 2-col composite prefix DELETEs execute in O(log N) page requests.
    let _ = db.exec_params("DELETE FROM rw_comp WHERE a = ?", &[OwnedVal::Int(16385)])?;
    assert_eq!(db.changes(), 2);
    let r2 = db.session.pager.requests;
    let _ = db.exec_params("DELETE FROM rw_comp WHERE a = ?", &[OwnedVal::Int(500)])?;
    let rw_1col_reqs = db.session.pager.requests - r2;
    assert_eq!(db.changes(), 2);
    let r3 = db.session.pager.requests;
    let _ = db.exec_params(
        "DELETE FROM rw_comp WHERE a = ? AND b = ?",
        &[OwnedVal::Int(501), OwnedVal::Int(1)],
    )?;
    let rw_2col_reqs = db.session.pager.requests - r3;
    assert_eq!(db.changes(), 1);
    assert!(rw_1col_reqs * 4 < unidx_scan_reqs);
    assert!(rw_2col_reqs * 4 < unidx_scan_reqs);
    assert_eq!(
        connection_int(db, "SELECT count(*) FROM rw_comp WHERE a = 501")?,
        1
    );
    Ok(())
}

#[test]
fn mutation_two_column_indexed_update_and_delete_seek_both_columns_across_trusted_untrusted_fast_dml_and_subquery_paths_902()
-> TestResult {
    let tmp = TempDir::with_prefix("mt-2col-dml-902")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    // 1. 2,000-row page_size=512 table where ALL rows share f = 1 (distinct m = 0..2000),
    //    proving two-column equality seeks BOTH (f, m) rather than scanning all f = 1 rows,
    //    including on the very first untrusted open_rw UPDATE/DELETE and deferred subquery DML.
    {
        let seed = Database::open_rw(&Str::from(format!("{dir}/dml.db")))?;
        let mut seed_scope = Scoped::new(seed, Database::close);
        let seed = &mut *seed_scope;
        let _ = seed.exec("    PRAGMA page_size = 512;
    PRAGMA journal_mode = WAL;
    CREATE TABLE b(id INTEGER PRIMARY KEY, f INTEGER NOT NULL, m INTEGER NOT NULL, v INTEGER NOT NULL, pad TEXT NOT NULL) STRICT;
    CREATE UNIQUE INDEX b_fm ON b(f, m);
    CREATE TABLE b_unidx(id INTEGER PRIMARY KEY, f INTEGER NOT NULL, m INTEGER NOT NULL, v INTEGER NOT NULL, pad TEXT NOT NULL) STRICT;
    BEGIN;")?;
        let pad64 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        for i in 0i64..2000 {
            let _ = seed.exec_params(
                "INSERT INTO b VALUES (?, 1, ?, ?, ?)",
                &[
                    OwnedVal::Int(i + 1),
                    OwnedVal::Int(i),
                    OwnedVal::Int(i * 10),
                    OwnedVal::Text(pad64.as_bytes().to_vec()),
                ],
            )?;
            let _ = seed.exec_params(
                "INSERT INTO b_unidx VALUES (?, 1, ?, ?, ?)",
                &[
                    OwnedVal::Int(i + 1),
                    OwnedVal::Int(i),
                    OwnedVal::Int(i * 10),
                    OwnedVal::Text(pad64.as_bytes().to_vec()),
                ],
            )?;
        }
        let _ = seed.exec("COMMIT")?;
    }
    // Fresh untrusted open_rw: first literal UPDATE (bypassing FastUpdateScan), parameterized UPDATE,
    // literal DELETE, miss DELETE, and deferred subquery UPDATE/DELETE all run in O(log N) page requests.
    {
        let udb = Database::open_rw(&Str::from(format!("{dir}/dml.db")))?;
        let mut udb_scope = Scoped::new(udb, Database::close);
        let udb = &mut *udb_scope;
        let _ = udb.exec("BEGIN IMMEDIATE")?;
        let u_ref0 = udb.session.pager.requests;
        let _ = udb.exec("UPDATE b_unidx SET v = 99 WHERE f = 1 AND m = 1950")?;
        let unidx_upd_reqs = udb.session.pager.requests - u_ref0;
        assert_eq!(udb.changes(), 1);
        let u0 = udb.session.pager.requests;
        let _ = udb.exec("UPDATE b SET v = 99 WHERE f = 1 AND m = 1950")?;
        let first_untrusted_upd_reqs = udb.session.pager.requests - u0;
        assert_eq!(udb.changes(), 1);
        assert!(first_untrusted_upd_reqs * 6 < unidx_upd_reqs);
        let u1 = udb.session.pager.requests;
        let _ = udb.exec_params(
            "UPDATE b SET v = ? WHERE f = ? AND m = ?",
            &[OwnedVal::Int(88), OwnedVal::Int(1), OwnedVal::Int(1951)],
        )?;
        let param_upd_reqs = udb.session.pager.requests - u1;
        assert_eq!(udb.changes(), 1);
        assert!(param_upd_reqs * 6 < unidx_upd_reqs);
        let u2 = udb.session.pager.requests;
        let _ = udb.exec("DELETE FROM b WHERE f = 1 AND m = 1952")?;
        let del_hit_reqs = udb.session.pager.requests - u2;
        assert_eq!(udb.changes(), 1);
        assert!(del_hit_reqs * 6 < unidx_upd_reqs);
        let u3 = udb.session.pager.requests;
        let _ = udb.exec("DELETE FROM b WHERE f = 1 AND m = 1952")?;
        let del_miss_reqs = udb.session.pager.requests - u3;
        assert_eq!(udb.changes(), 0);
        assert!(del_miss_reqs * 6 < unidx_upd_reqs);
        let _ = udb.exec("COMMIT")?;
    }
    // Trusted open_rw_trusted: literal UPDATE, DELETE, and deferred subquery UPDATE/DELETE all seek (f, m) directly.
    {
        let tdb = Database::open_rw_trusted(&Str::from(format!("{dir}/dml.db")))?;
        let mut tdb_scope = Scoped::new(tdb, Database::close);
        let tdb = &mut *tdb_scope;
        let _ = tdb.exec("BEGIN IMMEDIATE")?;
        let t_ref0 = tdb.session.pager.requests;
        let _ = tdb.exec("DELETE FROM b_unidx WHERE f = 1 AND m = 1960")?;
        let unidx_del_reqs = tdb.session.pager.requests - t_ref0;
        assert_eq!(tdb.changes(), 1);
        let t0 = tdb.session.pager.requests;
        let _ = tdb.exec("UPDATE b SET v = 777 WHERE f = 1 AND m = 1960")?;
        let tr_upd_reqs = tdb.session.pager.requests - t0;
        assert!(tdb.changes() == 1 && tr_upd_reqs * 6 < unidx_del_reqs);
        let t1 = tdb.session.pager.requests;
        let _ = tdb.exec("UPDATE b SET v = (SELECT 555) WHERE f = 1 AND m = 1961")?;
        let tr_subq_upd_reqs = tdb.session.pager.requests - t1;
        assert!(tdb.changes() == 1 && tr_subq_upd_reqs * 6 < unidx_del_reqs);
        let t2 = tdb.session.pager.requests;
        let _ = tdb.exec("DELETE FROM b WHERE f = 1 AND m = 1962 AND EXISTS (SELECT 1)")?;
        let tr_subq_del_reqs = tdb.session.pager.requests - t2;
        assert!(tdb.changes() == 1 && tr_subq_del_reqs * 6 < unidx_del_reqs);
        let _ = tdb.exec("COMMIT")?;
        assert_eq!(
            connection_int(tdb, "SELECT v FROM b WHERE f = 1 AND m = 1950")?,
            99
        );
        assert_eq!(
            connection_int(tdb, "SELECT v FROM b WHERE f = 1 AND m = 1951")?,
            88
        );
        assert_eq!(
            connection_int(tdb, "SELECT v FROM b WHERE f = 1 AND m = 1960")?,
            777
        );
        assert_eq!(
            connection_int(tdb, "SELECT v FROM b WHERE f = 1 AND m = 1961")?,
            555
        );
        assert_eq!(connection_int(tdb, "SELECT count(*) FROM b")?, 1998);
    }
    // 2. SQLite parity edge cases: NULLs, NOCASE/BINARY collations, mixed affinities, BEFORE/AFTER triggers, and RETURNING.
    let tmp2 = TempDir::with_prefix("mt-2col-edge-902")?;
    let mut tmp2_scope = Scoped::new(tmp2, TempDir::close_quiet);
    let tmp2 = &mut *tmp2_scope;
    let dir2 = tmp2.path();
    let _ = mt_run(dir2, "    CREATE TABLE log902(seq INTEGER PRIMARY KEY AUTOINCREMENT, tag TEXT);
    CREATE TABLE b2(id INTEGER PRIMARY KEY, f INTEGER, m INTEGER, s TEXT COLLATE NOCASE, v INT);
    CREATE INDEX b2_fm ON b2(f, m);
    CREATE INDEX b2_fs ON b2(f, s COLLATE NOCASE);
    CREATE TRIGGER tr_b2_bu BEFORE UPDATE ON b2 BEGIN INSERT INTO log902(tag) VALUES('bu:' || OLD.id || '->' || NEW.v); END;
    CREATE TRIGGER tr_b2_ad AFTER DELETE ON b2 BEGIN INSERT INTO log902(tag) VALUES('ad:' || OLD.id); END;
    INSERT INTO b2 VALUES
        (1, 1,    NULL, 'Alpha', 10),
        (2, 1,    100,  'alpha', 20),
        (3, 1,    200,  'BETA',  30),
        (4, NULL, 100,  'alpha', 40);")?;
    assert_eq!(
        &*mt_run(
            dir2,
            "UPDATE b2 SET v = 99 WHERE f = 1 AND m = 100 RETURNING id, v"
        )?,
        "2\t99\n"
    );
    assert_eq!(
        &*mt_run(
            dir2,
            "UPDATE b2 SET v = 88 WHERE f = 1 AND s = 'ALPHA' RETURNING id, v"
        )?,
        "1\t88\n2\t88\n"
    );
    assert_eq!(
        &*mt_run(dir2, "DELETE FROM b2 WHERE f = 1 AND m = NULL RETURNING id")?,
        ""
    );
    assert_eq!(
        &*mt_run(dir2, "DELETE FROM b2 WHERE f = 1 AND m = 200 RETURNING id")?,
        "3\n"
    );
    assert_eq!(
        &*mt_run(
            dir2,
            "SELECT id, quote(f), quote(m), s, v FROM b2 ORDER BY id"
        )?,
        "1\t1\tNULL\tAlpha\t88\n2\t1\t100\talpha\t88\n4\tNULL\t100\talpha\t40\n"
    );
    assert_eq!(
        &*mt_run(dir2, "SELECT tag FROM log902 ORDER BY seq")?,
        "bu:2->99\nbu:1->88\nbu:2->88\nad:3\n"
    );
    // Mixed storage class in non-STRICT INTEGER column: stored numeric TEXT '100' compares equal to 100
    // under INTEGER comparison affinity (so mu_tree_prefix_has_mixed_affinity falls back safely to catch
    // both row 2 and row 5), while non-numeric TEXT 'abc' in row 6 stays untouched.
    mt_insert_raw(
        dir2,
        "b2",
        WriteRow {
            id: 5,
            vals: vec![
                OwnedVal::Int(5),
                OwnedVal::Int(1),
                OwnedVal::Text(vec![49, 48, 48]),
                OwnedVal::Text(vec![120]),
                OwnedVal::Int(50),
            ],
        },
    )?;
    mt_insert_raw(
        dir2,
        "b2",
        WriteRow {
            id: 6,
            vals: vec![
                OwnedVal::Int(6),
                OwnedVal::Int(1),
                OwnedVal::Text(vec![97, 98, 99]),
                OwnedVal::Text(vec![120]),
                OwnedVal::Int(60),
            ],
        },
    )?;
    assert_eq!(
        &*mt_run(
            dir2,
            "UPDATE b2 SET v = 77 WHERE f = 1 AND m = 100 RETURNING id, typeof(m), v"
        )?,
        "2\tinteger\t77\n5\ttext\t77\n"
    );
    assert_eq!(
        &*mt_run(
            dir2,
            "DELETE FROM b2 WHERE f = 1 AND m = '100' RETURNING id, typeof(m)"
        )?,
        "2\tinteger\n5\ttext\n"
    );
    assert_eq!(
        &*mt_run(dir2, "SELECT id, typeof(m), m, v FROM b2 WHERE id = 6")?,
        "6\ttext\tabc\t60\n"
    );
    assert_eq!(&*mt_run(dir2, "PRAGMA integrity_check")?, "ok\n");
    Ok(())
}

#[test]
fn mutation_update_as_alias_scoping_prepared_paths_subqueries_returning_and_negative_controls_1161()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "    CREATE TABLE items (id INTEGER PRIMARY KEY, x INTEGER, y INTEGER);
    INSERT INTO items VALUES (1, 10, 100), (2, 20, 200), (3, 30, 300);
    CREATE INDEX items_x ON items(x);
    CREATE TABLE other (k INTEGER, v INTEGER);
    INSERT INTO other VALUES (1, 111), (3, 333);
    CREATE TABLE log (msg TEXT);
    CREATE TRIGGER tr_upd AFTER UPDATE OF x ON items BEGIN
        INSERT INTO log VALUES (OLD.id || ':' || OLD.x || '->' || NEW.x);
    END;
    CREATE TABLE wr (k TEXT PRIMARY KEY, v INTEGER) WITHOUT ROWID;
    INSERT INTO wr VALUES ('a', 1), ('b', 2);
    CREATE TABLE plain (a INTEGER, b INTEGER);
    INSERT INTO plain VALUES (1, 10), (2, 20);
    CREATE TABLE empty_t (id INTEGER PRIMARY KEY, x INTEGER);",
        )?;
        // Issue #1161 minimal repro + qualified WHERE/RHS, bare RHS, swap, case-insensitivity, quoted aliases, main.table, rowid aliases, WITHOUT ROWID, OR IGNORE, operand cache reuse.
        let _ = db.exec("UPDATE items AS i SET x = 25 WHERE i.id = 1")?;
        let _ = db.exec("UPDATE items AS i SET x = i.x + 5 WHERE I.id = 1")?;
        let _ = db.exec("UPDATE items AS i SET x = i.y, y = i.x WHERE i.id = 2")?;
        let _ = db.exec("UPDATE items AS \"my i\" SET x = \"my i\".x + 1 WHERE \"my i\".id = 3")?;
        let _ = db.exec("UPDATE items AS `bt` SET y = `bt`.y + 2 WHERE `bt`.id = 3")?;
        let _ = db.exec("UPDATE items AS [br] SET y = [br].y + 3 WHERE [br].id = 3")?;
        let _ = db.exec("UPDATE items AS \"SET\" SET y = \"SET\".y + 4 WHERE \"SET\".id = 3")?;
        let _ = db.exec("UPDATE main.items AS m SET y = m.y + 10 WHERE m.id = 1")?;
        let _ = db.exec("UPDATE items AS items SET y = items.y + 1 WHERE items.id = 1")?;
        // Operand-skeleton cache hit across distinct trailing integer literals (no bleed across rows).
        let _ = db.exec("UPDATE items AS c SET y = c.y + 0 WHERE c.id = 1")?;
        let _ = db.exec("UPDATE items AS c SET y = c.y + 0 WHERE c.id = 2")?;
        // Rowid pseudo-columns via alias.
        let _ = db.exec("UPDATE plain AS p SET b = p.b + p.rowid WHERE p._rowid_ = 1")?;
        assert_eq!(connection_int(db, "SELECT b FROM plain WHERE a = 1")?, 11);
        assert_eq!(connection_int(db, "SELECT b FROM plain WHERE a = 2")?, 20);
        // WITHOUT ROWID table with alias.
        let _ = db.exec("UPDATE wr AS w SET v = w.v + 10 WHERE w.k = 'a'")?;
        assert_eq!(connection_int(db, "SELECT v FROM wr WHERE k = 'a'")?, 11);
        assert_eq!(connection_int(db, "SELECT v FROM wr WHERE k = 'b'")?, 2);
        assert!(matches!(
            db.exec("UPDATE wr AS w SET v = 99 WHERE wr.k = 'a'"),
            Err(Error::NotFound)
        ));
        assert_eq!(connection_int(db, "SELECT v FROM wr WHERE k = 'a'")?, 11);
        // Verify exact items state and trigger firing (no accidental table-wide mutation).
        assert_eq!(
            connection_int(db, "SELECT x * 1000 + y FROM items WHERE id = 1")?,
            30111
        );
        assert_eq!(
            connection_int(db, "SELECT x * 1000 + y FROM items WHERE id = 2")?,
            200020
        );
        assert_eq!(
            connection_int(db, "SELECT x * 1000 + y FROM items WHERE id = 3")?,
            31309
        );
        assert_eq!(connection_int(db, "SELECT count(*) FROM log")?, 4);
        // Negative controls: original table name, unknown qualifier, LHS qualification, bare alias, reserved keyword alias, missing/non-ident alias, DELETE AS, FROM clause.
        for &bad_nf in ["UPDATE items AS i SET x = 999 WHERE items.id = 1", "UPDATE items AS i SET x = items.x + 1 WHERE i.id = 1", "UPDATE items AS i SET x = 999 WHERE items.rowid = 1", "UPDATE items AS i SET x = 999 WHERE j.id = 1", "UPDATE items AS i SET x = j.x + 1 WHERE i.id = 1", "UPDATE items AS i SET x = 999 WHERE i.true = 1", "UPDATE items AS i SET x = 999 WHERE main.items.id = 1", "UPDATE items AS i SET x = main.items.x + 1 WHERE i.id = 1", "UPDATE items AS i SET x = 999 WHERE main.items.rowid = 1", "UPDATE items AS j SET y = 999 WHERE c.id = 1", "UPDATE items AS i SET x = 999 WHERE EXISTS (SELECT 1 FROM other o WHERE o.k = items.id)", "UPDATE items AS i SET x = 999 WHERE EXISTS (SELECT 1 FROM other o WHERE o.k = j.id)", "UPDATE items AS i SET x = 999 WHERE EXISTS (SELECT 1 FROM other o WHERE o.k = main.items.id)", "UPDATE items AS i SET x = (SELECT o.v FROM other o WHERE o.k = items.id) WHERE i.id = 1", "UPDATE items AS i SET x = 999 WHERE i.id = 1 RETURNING i.id", "UPDATE items AS i SET x = 999 WHERE i.id = 1 RETURNING i.*", "UPDATE items AS i SET x = 999 WHERE i.id = 1 RETURNING j.id", "UPDATE items AS i SET x = 999 WHERE i.id = 1 RETURNING main.items.id", "UPDATE items AS i SET x = 999 WHERE i.id = 1 RETURNING main.i.id", "UPDATE empty_t AS e SET x = 1 WHERE EXISTS (SELECT 1 FROM other o WHERE o.k = empty_t.id)", "UPDATE items AS i SET x = 999 WHERE i.id = 1 AND i.x = 30 AND EXISTS (SELECT 1 FROM other o WHERE o.k = items.id)"].iter() {
assert!(matches!(db.exec(bad_nf), Err(Error::NotFound)));
}
        for &bad_sql in ["UPDATE items i SET x = 999 WHERE i.id = 1", "UPDATE items AS SET x = 999 WHERE id = 1", "UPDATE items AS set SET x = 999 WHERE set.id = 1", "UPDATE items AS select SET x = 999 WHERE select.id = 1", "UPDATE items AS where SET x = 999 WHERE where.id = 1", "UPDATE items AS as SET x = 999 WHERE as.id = 1", "UPDATE items AS 123 SET x = 999 WHERE id = 1", "UPDATE items AS (i) SET x = 999 WHERE id = 1", "UPDATE items AS", "UPDATE items AS i", "UPDATE items AS i, other SET x = 999", "UPDATE items AS i SET i.x = 999 WHERE i.id = 1", "UPDATE items AS i SET items.x = 999 WHERE i.id = 1", "UPDATE items AS x SET x.x = 999 WHERE x.id = 1", "UPDATE items SET items.x = 999 WHERE id = 1", "UPDATE items SET main.items.x = 999 WHERE id = 1", "UPDATE items AS i SET x = 999 FROM other WHERE i.id = other.k", "DELETE FROM items AS i WHERE i.id = 1", "CREATE TRIGGER tr_bad AFTER INSERT ON items BEGIN UPDATE plain AS p SET b = 1 WHERE p.a = NEW.id; END"].iter() {
assert!(matches!(db.exec(bad_sql), Err(Error::Sql(_))));
}
        // None of the failing statements mutated a single row.
        assert_eq!(
            connection_int(db, "SELECT x * 1000 + y FROM items WHERE id = 1")?,
            30111
        );
        assert_eq!(
            connection_int(db, "SELECT x * 1000 + y FROM items WHERE id = 2")?,
            200020
        );
        assert_eq!(
            connection_int(db, "SELECT x * 1000 + y FROM items WHERE id = 3")?,
            31309
        );
        assert_eq!(connection_int(db, "SELECT count(*) FROM items")?, 3);
        // Exact syntax error offset for qualified LHS (matches SQLite `near "."`).
        assert!(matches!(
            db.exec("UPDATE items AS i SET i.x = 999 WHERE i.id = 1"),
            Err(Error::Sql(23))
        ));
        // RETURNING binds against the original table name (matching SQLite 3.51 and INSERT AS).
        let ret =
            db.returning("UPDATE items AS i SET y = i.y + 1 WHERE i.id = 1 RETURNING id, items.y")?;
        assert!(ret.len() == 1 && ret.outcome.changes == 1);
        assert!(matches!(ret.cell(0, 0), Some(v0) if v0.as_i64() == Some(1)));
        assert!(matches!(ret.cell(0, 1), Some(v1) if v1.as_i64() == Some(112)));
        assert!(ret.columns[0].name == "id" && ret.columns[1].name == "y");
        let ret_star =
            db.returning("UPDATE items AS i SET y = i.y + 1 WHERE i.id = 2 RETURNING *")?;
        assert!(ret_star.len() == 1 && ret_star.outcome.changes == 1);
        assert!(matches!(ret_star.cell(0, 0), Some(s0) if s0.as_i64() == Some(2)));
        assert!(matches!(ret_star.cell(0, 2), Some(s2) if s2.as_i64() == Some(21)));
        // Nested / correlated and uncorrelated subqueries with alias scoping and shadowing.
        let _ = db.exec("UPDATE items AS i SET y = (SELECT o.v FROM other o WHERE o.k = i.id) WHERE EXISTS (SELECT 1 FROM other o2 WHERE o2.k = i.id)")?;
        assert_eq!(connection_int(db, "SELECT y FROM items WHERE id = 1")?, 111);
        assert_eq!(connection_int(db, "SELECT y FROM items WHERE id = 2")?, 21);
        assert_eq!(connection_int(db, "SELECT y FROM items WHERE id = 3")?, 333);
        // Self-reference inside subquery: inner `items` refers to inner table, `i` refers to outer alias.
        let _ = db.exec("UPDATE items AS i SET y = 500 WHERE EXISTS (SELECT 1 FROM items WHERE items.id = i.id AND items.x = 30)")?;
        assert_eq!(connection_int(db, "SELECT y FROM items WHERE id = 1")?, 500);
        assert_eq!(connection_int(db, "SELECT y FROM items WHERE id = 2")?, 21);
        // Inner alias `i` shadows outer `i` (and still sees outer `id` when unqualified).
        let _ = db.exec(
            "UPDATE items AS i SET y = (SELECT i.y FROM items AS i WHERE i.id = 3) WHERE i.id = 2",
        )?;
        assert_eq!(connection_int(db, "SELECT y FROM items WHERE id = 2")?, 333);
        // Uncorrelated subquery + indexed outer predicate with alias.
        let _ = db.exec("UPDATE items AS i SET y = 600 WHERE i.x = 30 AND i.id IN (SELECT k FROM other WHERE v = 111)")?;
        assert_eq!(connection_int(db, "SELECT y FROM items WHERE id = 1")?, 600);
        // Nested derived-table subquery correlating with outer alias + empty table valid correlated subquery.
        let _ = db.exec("UPDATE items AS i SET y = 700 WHERE EXISTS (SELECT 1 FROM (SELECT k FROM other WHERE v = 333) AS s WHERE s.k = i.id)")?;
        assert_eq!(connection_int(db, "SELECT y FROM items WHERE id = 3")?, 700);
        // Pre-existing unsupported nested correlated WHERE-EXISTS stays Error.Unsupported (no mutation).
        assert!(matches!(db.exec("UPDATE items AS i SET y = 999 WHERE EXISTS (SELECT 1 FROM other o WHERE o.v = 333 AND EXISTS (SELECT 1 FROM other o2 WHERE o2.k = i.id AND o2.k = o.k))"), Err(Error::Unsupported)));
        assert_eq!(connection_int(db, "SELECT y FROM items WHERE id = 3")?, 700);
        let _ = db.exec(
            "UPDATE empty_t AS e SET x = 1 WHERE EXISTS (SELECT 1 FROM other o WHERE o.k = e.id)",
        )?;
        // Prepared UPDATE paths: FastUpdate, FastUpdateScan, FastUpdateChecked, deferred subquery with params, and unaliased UPDATE.
        let _ = db.exec("CREATE TABLE fp (id INTEGER PRIMARY KEY, x INTEGER); INSERT INTO fp VALUES (1, 10), (2, 20), (3, 30)")?;
        let mut st_pt = db.prepare("UPDATE fp AS f SET x = f.x + ?1 WHERE f.id = ?2")?;
        let r_pt = 'try_7: {
            match st_pt.bind(1, &OwnedVal::Int(5)) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            match st_pt.bind(2, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            assert!(
                (match st_pt.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                }) == StepResult::Done
            );
            match st_pt.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            match st_pt.bind(1, &OwnedVal::Int(7)) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            match st_pt.bind(2, &OwnedVal::Int(3)) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            assert!(
                (match st_pt.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(st_pt, db)?;
        if let Err(e) = r_pt {
            return Err(e.into());
        }
        assert_eq!(connection_int(db, "SELECT x FROM fp WHERE id = 1")?, 10);
        assert_eq!(connection_int(db, "SELECT x FROM fp WHERE id = 2")?, 25);
        assert_eq!(connection_int(db, "SELECT x FROM fp WHERE id = 3")?, 37);
        // Prepared scan update + RETURNING with original table qualifier.
        let mut st_scan =
            db.prepare("UPDATE fp AS f SET x = ?1 WHERE f.id >= ?2 RETURNING fp.id, x")?;
        let r_scan = 'try_8: {
            match st_scan.bind(1, &OwnedVal::Int(99)) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            match st_scan.bind(2, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            assert!(
                (match st_scan.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st_scan, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    }) == 2
                    && (match test_integer(&st_scan, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    }) == 99
            );
            assert!(
                (match st_scan.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st_scan, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    }) == 3
                    && (match test_integer(&st_scan, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    }) == 99
            );
            assert!(
                (match st_scan.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(st_scan, db)?;
        if let Err(e) = r_scan {
            return Err(e.into());
        }
        assert_eq!(connection_int(db, "SELECT x FROM fp WHERE id = 1")?, 10);
        // Prepared deferred UPDATE with alias and parameters (verifies execute_dml preserves alias).
        let mut st_sub = db.prepare("UPDATE items AS i SET y = ?1 WHERE EXISTS (SELECT 1 FROM other o WHERE o.k = i.id AND o.v = ?2)")?;
        let r_sub = 'try_9: {
            match st_sub.bind(1, &OwnedVal::Int(888)) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            match st_sub.bind(2, &OwnedVal::Int(111)) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            assert!(
                (match st_sub.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                }) == StepResult::Done
            );
            match st_sub.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            match st_sub.bind(1, &OwnedVal::Int(999)) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            match st_sub.bind(2, &OwnedVal::Int(333)) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            assert!(
                (match st_sub.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(st_sub, db)?;
        if let Err(e) = r_sub {
            return Err(e.into());
        }
        assert_eq!(connection_int(db, "SELECT y FROM items WHERE id = 1")?, 888);
        assert_eq!(connection_int(db, "SELECT y FROM items WHERE id = 2")?, 333);
        assert_eq!(connection_int(db, "SELECT y FROM items WHERE id = 3")?, 999);
        // Prepared FastUpdateChecked (CHECK constraint + secondary index, alias preserved).
        let _ = db.exec("CREATE TABLE chk (id INTEGER PRIMARY KEY, x INTEGER CHECK(x >= 0)); CREATE INDEX chk_x ON chk(x); INSERT INTO chk VALUES (1, 5), (2, 10)")?;
        let mut st_chk = db.prepare("UPDATE chk AS c SET x = c.x + ?1 WHERE c.id = ?2")?;
        let r_chk = 'try_10: {
            match st_chk.bind(1, &OwnedVal::Int(3)) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            match st_chk.bind(2, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            assert!(
                (match st_chk.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                }) == StepResult::Done
            );
            match st_chk.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            match st_chk.bind(1, &OwnedVal::Int(-100)) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            match st_chk.bind(2, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            assert!(matches!(st_chk.step(db), Err(Error::Constraint)));
            Ok(())
        };
        match Statement::finish(st_chk, db) {
            StatementEnd::Failed(Error::Constraint) | StatementEnd::Closed => {}
            StatementEnd::Failed(e) => return Err(e.into()),
            StatementEnd::WrongOwner(still_live) => {
                release_statement(still_live);
                return Err(Error::Usage.into());
            }
        }
        if let Err(e) = r_chk {
            return Err(e.into());
        }
        assert_eq!(connection_int(db, "SELECT x FROM chk WHERE id = 1")?, 8);
        assert_eq!(connection_int(db, "SELECT x FROM chk WHERE id = 2")?, 10);
        // Prepared negative controls rejected at prepare time.
        assert!(matches!(
            prepare_error(db, "UPDATE fp AS f SET x = ?1 WHERE fp.id = ?2"),
            Some(Error::NotFound)
        ));
        assert!(matches!(
            prepare_error(db, "UPDATE fp AS f SET f.x = ?1 WHERE f.id = ?2"),
            Some(Error::Sql(..))
        ));
        assert!(matches!(
            prepare_error(
                db,
                "UPDATE fp AS f SET x = ?1 WHERE EXISTS (SELECT 1 FROM other o WHERE o.k = fp.id)"
            ),
            Some(Error::NotFound)
        ));
        assert!(matches!(
            prepare_error(
                db,
                "UPDATE fp AS f SET x = ?1 WHERE f.id = ?2 RETURNING f.id"
            ),
            Some(Error::NotFound)
        ));
        // Unaliased path with qualified table name preserved.
        let _ = db.exec("UPDATE fp SET x = fp.x + 2 WHERE fp.id = 1")?;
        assert_eq!(connection_int(db, "SELECT x FROM fp WHERE id = 1")?, 12);
        // OR IGNORE with alias, named params, transactional bulk scan, and fast_paths = false parity.
        let _ = db.exec("CREATE TABLE uq (id INTEGER PRIMARY KEY, u INTEGER UNIQUE); INSERT INTO uq VALUES (1, 1), (2, 2)")?;
        let _ = db.exec("UPDATE OR IGNORE uq AS q SET u = 2 WHERE q.id = 1")?;
        assert_eq!(connection_int(db, "SELECT u FROM uq WHERE id = 1")?, 1);
        assert_eq!(connection_int(db, "SELECT u FROM uq WHERE id = 2")?, 2);
        let _ = db.exec("BEGIN; UPDATE fp AS f SET x = 42 WHERE f.id >= 2; COMMIT")?;
        assert_eq!(connection_int(db, "SELECT x FROM fp WHERE id = 1")?, 12);
        assert_eq!(connection_int(db, "SELECT x FROM fp WHERE id = 2")?, 42);
        assert_eq!(connection_int(db, "SELECT x FROM fp WHERE id = 3")?, 42);
        let mut st_named = db.prepare("UPDATE fp AS f SET x = :v WHERE f.id = @id")?;
        let r_named = 'try_11: {
            assert_eq!(st_named.parameter_count(), 2);
            match st_named.bind(1, &OwnedVal::Int(55)) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            match st_named.bind(2, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            assert!(
                (match st_named.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(st_named, db)?;
        if let Err(e) = r_named {
            return Err(e.into());
        }
        assert_eq!(connection_int(db, "SELECT x FROM fp WHERE id = 2")?, 55);
        db.session.pager.fast_paths = false;
        let _ = db.exec("UPDATE fp AS f SET x = f.x + 1 WHERE f.id = 2")?;
        assert_eq!(connection_int(db, "SELECT x FROM fp WHERE id = 2")?, 56);
        db.session.pager.fast_paths = true;
        // Correlated subquery shadowing with inner `other AS i` and WITHOUT ROWID correlated subquery + main.<alias> in subquery.
        let _ = db.exec("UPDATE wr AS w SET v = 22 WHERE EXISTS (SELECT 1 FROM wr WHERE wr.k = w.k AND wr.v = 11)")?;
        assert_eq!(connection_int(db, "SELECT v FROM wr WHERE k = 'a'")?, 22);
        assert_eq!(connection_int(db, "SELECT v FROM wr WHERE k = 'b'")?, 2);
        let _ = db.exec("CREATE TABLE sc (id INTEGER PRIMARY KEY, x INTEGER); INSERT INTO sc VALUES (1, 10), (2, 20)")?;
        let _ = db.exec("UPDATE sc AS i SET x = 30 WHERE EXISTS (SELECT 1 FROM other AS i WHERE i.k = id AND i.v = 111)")?;
        assert_eq!(connection_int(db, "SELECT x FROM sc WHERE id = 1")?, 30);
        assert_eq!(connection_int(db, "SELECT x FROM sc WHERE id = 2")?, 20);
        let _ = db.exec(
            "UPDATE sc AS i SET x = 40 WHERE EXISTS (SELECT 1 FROM other AS i WHERE i.id = 2)",
        )?;
        assert_eq!(connection_int(db, "SELECT x FROM sc WHERE id = 1")?, 30);
        assert_eq!(connection_int(db, "SELECT x FROM sc WHERE id = 2")?, 40);
        let _ = db.exec("UPDATE sc AS i SET x = 50 WHERE EXISTS (SELECT 1 FROM other AS o WHERE o.k = main.i.id)")?;
        assert_eq!(connection_int(db, "SELECT x FROM sc WHERE id = 1")?, 50);
        assert_eq!(connection_int(db, "SELECT x FROM sc WHERE id = 2")?, 40);
        Ok(())
    }
}

#[test]
fn mutation_update_as_alias_issue_1161_open_rw_repro_on_scratch_db() -> TestResult {
    let tmp = TempDir::with_prefix("mt-1161")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let db = Database::open_rw(&Str::from(format!("{dir}/t.db")))?;
    let mut db_scope = Scoped::new(db, Database::close);
    let db = &mut *db_scope;
    let _ = db.exec("CREATE TABLE IF NOT EXISTS items (id INTEGER PRIMARY KEY, x INTEGER)")?;
    let _ = db.exec("INSERT OR REPLACE INTO items VALUES (1, 10), (2, 10)")?;
    let _ = db.exec("UPDATE items AS i SET x = 20 WHERE i.id = 1")?;
    assert_eq!(connection_int(db, "SELECT x FROM items WHERE id = 1")?, 20);
    assert_eq!(connection_int(db, "SELECT x FROM items WHERE id = 2")?, 10);
    Ok(())
}

#[test]
fn mu_account_avoids_histogram_cloning_across_autocommit_dml_aborts_transactions_and_savepoints()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/mt_1787_delta.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, a INTEGER, b INTEGER, v TEXT CHECK(v != 'bad'), u INTEGER UNIQUE)")?;
        let _ = db.exec("CREATE TABLE unt(id INTEGER PRIMARY KEY, note TEXT)")?;
        let t = TableId { raw: 0 };
        let ca = ColumnId { raw: 1 };
        let cb = ColumnId { raw: 2 };
        // 1. Autocommit INSERT/UPDATE/DELETE with mixed TEXT/INT/NULL keep exact committed counts.
        let _ = db.exec("INSERT INTO t VALUES (1, 10, 20, 'ok', 100)")?;
        let _ = db.exec("INSERT INTO t VALUES (2, 10, NULL, 'ok', 200)")?;
        let _ = db.exec("INSERT INTO t VALUES (3, -1, 16384, 'ok', 300)")?;
        assert!(matches!(db.session.facts.current, ClassWork::Same));
        assert!(class_bound(&db.session.facts, t, ca, 10) == Some(2));
        assert!(class_bound(&db.session.facts, t, ca, -1) == Some(1));
        assert!(class_bound(&db.session.facts, t, cb, 20) == Some(1));
        assert!(class_bound(&db.session.facts, t, cb, 0) == Some(1));
        // Autocommit UPDATE changing both tracked columns and autocommit DELETE.
        let _ = db.exec("UPDATE t SET a = 30, b = 40 WHERE id = 1")?;
        assert!(matches!(db.session.facts.current, ClassWork::Same));
        assert!(class_bound(&db.session.facts, t, ca, 10) == Some(1));
        assert!(class_bound(&db.session.facts, t, ca, 30) == Some(1));
        assert!(class_bound(&db.session.facts, t, cb, 20) == Some(0));
        assert!(class_bound(&db.session.facts, t, cb, 40) == Some(1));
        let _ = db.exec("DELETE FROM t WHERE id = 3")?;
        assert!(matches!(db.session.facts.current, ClassWork::Same));
        assert!(class_bound(&db.session.facts, t, ca, -1) == Some(0));
        assert!(class_bound(&db.session.facts, t, cb, 0) == Some(0));
        // 2. Aborted autocommit (CHECK, UNIQUE, RAISE(ABORT)) leaves committed histograms untouched.
        assert!(matches!(
            db.exec("INSERT INTO t VALUES (4, 77, 88, 'bad', 400)"),
            Err(_)
        ));
        assert!(matches!(db.session.facts.current, ClassWork::Same));
        assert!(class_bound(&db.session.facts, t, ca, 77) == Some(0));
        assert!(class_bound(&db.session.facts, t, cb, 88) == Some(0));
        assert!(matches!(
            db.exec("INSERT INTO t VALUES (4, 77, 88, 'ok', 100)"),
            Err(_)
        ));
        assert!(matches!(db.session.facts.current, ClassWork::Same));
        assert!(class_bound(&db.session.facts, t, ca, 77) == Some(0));
        assert!(class_bound(&db.session.facts, t, cb, 88) == Some(0));
        assert!(matches!(
            db.exec("UPDATE t SET a = 99, u = 200 WHERE id = 1"),
            Err(_)
        ));
        assert!(matches!(db.session.facts.current, ClassWork::Same));
        assert!(class_bound(&db.session.facts, t, ca, 30) == Some(1));
        assert!(class_bound(&db.session.facts, t, ca, 99) == Some(0));
        // 3. Explicit BEGIN: single-row INSERT, 2-col UPDATE, same-bucket UPDATE cancellation,
        //    NULL/untracked no-ops, and DELETE stay in .Delta/.Same (never clone into .Active!).
        let _ = db.exec("BEGIN")?;
        let _ = db.exec("INSERT INTO unt VALUES (1, 'no tracked cols')")?;
        assert!(matches!(db.session.facts.current, ClassWork::Same));
        let _ = db.exec("INSERT INTO t VALUES (10, NULL, NULL, 'nulls', 1000)")?;
        assert!(matches!(db.session.facts.current, ClassWork::Same));
        // Same-bucket UPDATE (30 -> 30 + 16384, same 14-bit bucket) cancels -1 and +1 back to .Same!
        let _ = db.exec("UPDATE t SET a = 16414 WHERE id = 1")?;
        assert!(matches!(db.session.facts.current, ClassWork::Same));
        assert!(class_bound(&db.session.facts, t, ca, 30) == Some(1));
        let _ = db.exec("INSERT INTO t VALUES (11, 55, 66, 'delta', 1100)")?;
        assert!(matches!(db.session.facts.current, ClassWork::Delta(_)));
        assert!(class_bound(&db.session.facts, t, ca, 55) == Some(1));
        assert!(class_bound(&db.session.facts, t, cb, 66) == Some(1));
        // Deleting the just-inserted row cancels both pending delta entries back to .Same!
        let _ = db.exec("DELETE FROM t WHERE id = 11")?;
        assert!(matches!(db.session.facts.current, ClassWork::Same));
        assert!(class_bound(&db.session.facts, t, ca, 55) == Some(0));
        assert!(class_bound(&db.session.facts, t, cb, 66) == Some(0));
        // Updating both tracked columns on an existing row fits in CLASS_DELTA_CAP == 4 without cloning!
        let _ = db.exec("UPDATE t SET a = 31, b = 41 WHERE id = 1")?;
        assert!(matches!(db.session.facts.current, ClassWork::Delta(_)));
        assert!(class_bound(&db.session.facts, t, ca, 30) == Some(0));
        assert!(class_bound(&db.session.facts, t, ca, 31) == Some(1));
        assert!(class_bound(&db.session.facts, t, cb, 40) == Some(0));
        assert!(class_bound(&db.session.facts, t, cb, 41) == Some(1));
        // ROLLBACK discards .Delta cleanly without touching committed histograms.
        let _ = db.exec("ROLLBACK")?;
        assert!(matches!(db.session.facts.current, ClassWork::Same));
        assert!(class_bound(&db.session.facts, t, ca, 30) == Some(1));
        assert!(class_bound(&db.session.facts, t, ca, 31) == Some(0));
        assert!(class_bound(&db.session.facts, t, cb, 40) == Some(1));
        assert!(class_bound(&db.session.facts, t, cb, 41) == Some(0));
        // 4. Explicit BEGIN with COMMIT applies .Delta in place.
        let _ = db.exec("BEGIN; UPDATE t SET a = 32, b = 42 WHERE id = 1; COMMIT")?;
        assert!(matches!(db.session.facts.current, ClassWork::Same));
        assert!(class_bound(&db.session.facts, t, ca, 30) == Some(0));
        assert!(class_bound(&db.session.facts, t, ca, 32) == Some(1));
        assert!(class_bound(&db.session.facts, t, cb, 40) == Some(0));
        assert!(class_bound(&db.session.facts, t, cb, 42) == Some(1));
        // 5. Standalone SAVEPOINT + RELEASE commits .Delta without cloning;
        //    nested SAVEPOINT + RELEASE preserves exact counts; ROLLBACK TO invalidates safely.
        let _ = db.exec("SAVEPOINT sp_outer")?;
        let _ = db.exec("INSERT INTO t VALUES (20, 123, 456, 'sp', 2000)")?;
        assert!(matches!(db.session.facts.current, ClassWork::Delta(_)));
        let _ = db.exec("SAVEPOINT sp_inner")?;
        let _ = db.exec("UPDATE t SET a = 124 WHERE id = 20")?;
        assert!(matches!(db.session.facts.current, ClassWork::Delta(_)));
        assert!(class_bound(&db.session.facts, t, ca, 123) == Some(0));
        assert!(class_bound(&db.session.facts, t, ca, 124) == Some(1));
        assert!(class_bound(&db.session.facts, t, cb, 456) == Some(1));
        let _ = db.exec("RELEASE sp_inner")?;
        assert!(matches!(db.session.facts.current, ClassWork::Delta(_)));
        let _ = db.exec("RELEASE sp_outer")?;
        assert!(matches!(db.session.facts.current, ClassWork::Same));
        assert!(class_bound(&db.session.facts, t, ca, 124) == Some(1));
        assert!(class_bound(&db.session.facts, t, cb, 456) == Some(1));
        // Nested SAVEPOINT with ROLLBACK TO s2 -> RELEASE s1 -> ROLLBACK restores exact committed counts.
        let _ = db.exec("BEGIN")?;
        let _ = db.exec("SAVEPOINT s1")?;
        let _ = db.exec("INSERT INTO t VALUES (21, 500, 600, 's1', 2100)")?;
        assert!(matches!(db.session.facts.current, ClassWork::Delta(_)));
        let _ = db.exec("SAVEPOINT s2")?;
        let _ = db.exec("INSERT INTO t VALUES (22, 501, 601, 's2', 2200)")?;
        let _ = db.exec("ROLLBACK TO s2")?;
        assert!(matches!(db.session.facts.current, ClassWork::Unavailable));
        let _ = db.exec("RELEASE s1")?;
        assert!(matches!(db.session.facts.current, ClassWork::Unavailable));
        let _ = db.exec("ROLLBACK")?;
        assert!(matches!(db.session.facts.current, ClassWork::Same));
        assert!(class_bound(&db.session.facts, t, ca, 124) == Some(1));
        assert!(class_bound(&db.session.facts, t, ca, 500) == Some(0));
        assert!(class_bound(&db.session.facts, t, ca, 501) == Some(0));
        // 6. Negative .Delta preserved accurately across CREATE TABLE DDL in same transaction.
        let _ = db.exec("BEGIN")?;
        let _ = db.exec("DELETE FROM t WHERE id = 20")?;
        assert!(matches!(db.session.facts.current, ClassWork::Delta(_)));
        let _ = db.exec("CREATE TABLE t_extra(id INTEGER PRIMARY KEY, z INTEGER)")?;
        let _ = db.exec("COMMIT")?;
        assert!(matches!(db.session.facts.current, ClassWork::Same));
        assert!(class_bound(&db.session.facts, t, ca, 124) == Some(0));
        assert!(class_bound(&db.session.facts, t, cb, 456) == Some(0));
        // 7. Delta overflow on a 2-col row materializes cleanly with zero double-counting,
        //    and non-integer write retires ONLY that column while preserving sibling counts.
        let _ = db.exec("BEGIN")?;
        let _ = db.exec("INSERT INTO t VALUES (30, 701, 801, 'r1', 3000)")?;
        let _ = db.exec("INSERT INTO t VALUES (31, 702, 802, 'r2', 3100)")?;
        assert!(matches!(db.session.facts.current, ClassWork::Delta(_)));
        let _ = db.exec("INSERT INTO t VALUES (32, 703, 803, 'r3', 3200)")?;
        assert!(matches!(db.session.facts.current, ClassWork::Active(_)));
        assert!(class_bound(&db.session.facts, t, ca, 701) == Some(1));
        assert!(class_bound(&db.session.facts, t, ca, 702) == Some(1));
        assert!(class_bound(&db.session.facts, t, ca, 703) == Some(1));
        assert!(class_bound(&db.session.facts, t, cb, 801) == Some(1));
        assert!(class_bound(&db.session.facts, t, cb, 802) == Some(1));
        assert!(class_bound(&db.session.facts, t, cb, 803) == Some(1));
        let _ = db.exec("COMMIT")?;
        assert!(matches!(db.session.facts.current, ClassWork::Same));
        assert!(class_bound(&db.session.facts, t, ca, 703) == Some(1));
        assert!(class_bound(&db.session.facts, t, cb, 803) == Some(1));
        // Retiring column b via TEXT keeps column a exact.
        let _ = db.exec("INSERT INTO t VALUES (33, 704, 'not-an-int', 'r4', 3300)")?;
        assert!(matches!(db.session.facts.current, ClassWork::Same));
        assert!(class_bound(&db.session.facts, t, ca, 704) == Some(1));
        assert!(matches!(class_bound(&db.session.facts, t, cb, 803), None));
        // 8. Trigger RAISE(ABORT) discards a live pending .Delta from row 1; RAISE(FAIL) commits the accepted prefix.
        let mut setup = Database::open_writer("/mt_1787_trig.db", "")?;
        let r_setup = 'try_12: {
            let _ = match setup.exec("CREATE TABLE tr(id INTEGER PRIMARY KEY, a INTEGER, v TEXT)") {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
            let _ = match setup.exec("CREATE TRIGGER tr_abort BEFORE INSERT ON tr WHEN NEW.a = 901 BEGIN SELECT RAISE(ABORT, 'nope'); END") { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
            let _ = match setup.exec("CREATE TRIGGER tr_fail BEFORE INSERT ON tr WHEN NEW.a = 902 BEGIN SELECT RAISE(FAIL, 'stop'); END") { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
            Ok(())
        };
        Database::close(setup);
        if let Err(e) = r_setup {
            return Err(e.into());
        }
        let db_tr = Database::open_writer("/mt_1787_trig.db", "")?;
        let mut db_tr_scope = Scoped::new(db_tr, Database::close);
        let db_tr = &mut *db_tr_scope;
        let tr_t = TableId { raw: 0 };
        let tr_a = ColumnId { raw: 1 };
        assert_eq!(db_tr.session.facts.committed.len() as u64, 1);
        assert!(matches!(
            db_tr.exec("INSERT INTO tr VALUES (1, 899, 'pending'), (2, 901, 'aborted')"),
            Err(_)
        ));
        assert!(matches!(db_tr.session.facts.current, ClassWork::Same));
        assert!(class_bound(&db_tr.session.facts, tr_t, tr_a, 899) == Some(0));
        assert!(class_bound(&db_tr.session.facts, tr_t, tr_a, 901) == Some(0));
        assert!(matches!(
            db_tr.exec("INSERT INTO tr VALUES (1, 900, 'kept'), (2, 902, 'stopped')"),
            Err(_)
        ));
        assert!(matches!(db_tr.session.facts.current, ClassWork::Same));
        assert!(class_bound(&db_tr.session.facts, tr_t, tr_a, 900) == Some(1));
        assert!(class_bound(&db_tr.session.facts, tr_t, tr_a, 902) == Some(0));
        Ok(())
    }
}

#[test]
fn multi_table_dml_keeps_single_row_writes_in_delta_and_matches_full_admitted_histograms()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/mt_1787_multitable.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        for i in 0u64..16 {
            let _ = db.exec(&Str::from(format!(
                "CREATE TABLE m_{i}(id INTEGER PRIMARY KEY, k1 INTEGER, k2 INTEGER, v TEXT)"
            )))?;
        }
        assert_eq!(db.session.facts.committed.len() as u64, 32);
        // Run 200 autocommit INSERTs + 50 UPDATEs + 50 DELETEs against m_0 while 30 other
        // class histograms exist; verify exact parity with fresh admission.
        for i in 1i64..201 {
            let _ = db.exec_params(
                "INSERT INTO m_0(k1, k2, v) VALUES(?1, ?2, ?3)",
                &[
                    OwnedVal::Int(i % 17),
                    OwnedVal::Int(i * 3),
                    OwnedVal::Text(vec![112, 97, 121]),
                ],
            )?;
        }
        for i in 1i64..51 {
            let _ = db.exec_params(
                "UPDATE m_0 SET k1 = ?1, k2 = ?2 WHERE id = ?3",
                &[
                    OwnedVal::Int((i + 5) % 17),
                    OwnedVal::Int(i * 5),
                    OwnedVal::Int(i),
                ],
            )?;
        }
        for i in 1i64..51 {
            let _ = db.exec_params("DELETE FROM m_0 WHERE id = ?1", &[OwnedVal::Int(i)])?;
        }
        // Inside an explicit BEGIN, a single INSERT/UPDATE/DELETE against m_0 stays .Delta (never clones 32 histograms!).
        let _ = db.exec("BEGIN")?;
        let _ = db.exec_params(
            "INSERT INTO m_0(k1, k2, v) VALUES(?1, ?2, ?3)",
            &[
                OwnedVal::Int(1000),
                OwnedVal::Int(2000),
                OwnedVal::Text(vec![120]),
            ],
        )?;
        assert!(matches!(db.session.facts.current, ClassWork::Delta(_)));
        let _ = db.exec("ROLLBACK")?;
        let _ = db.exec("BEGIN")?;
        let _ = db.exec_params(
            "UPDATE m_0 SET k1 = ?1, k2 = ?2 WHERE id = ?3",
            &[OwnedVal::Int(1001), OwnedVal::Int(2001), OwnedVal::Int(60)],
        )?;
        assert!(matches!(db.session.facts.current, ClassWork::Delta(_)));
        let _ = db.exec("ROLLBACK")?;
        let _ = db.exec("BEGIN")?;
        let _ = db.exec_params("DELETE FROM m_0 WHERE id = ?1", &[OwnedVal::Int(60)])?;
        assert!(matches!(db.session.facts.current, ClassWork::Delta(_)));
        let _ = db.exec("ROLLBACK")?;
        // Verify bit-for-bit parity across all 32 committed class histograms and all CLASS_BUCKETS buckets.
        let p = test_pager("/mt_1787_multitable.db", 8)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let mut fresh = empty_evidence();
        let _ = admit_writer(p, &mut fresh)?;
        assert_eq!(
            db.session.facts.committed.len() as u64,
            fresh.committed.len() as u64
        );
        for ci in 0u64..fresh.committed.len() as u64 {
            let a = &db.session.facts.committed[ci as usize];
            let b = &fresh.committed[ci as usize];
            assert!(a.table == b.table && a.column.raw == b.column.raw);
            match (&a.state, &b.state) {
                (ClassCounts::Zero, ClassCounts::Zero) => {}
                (ClassCounts::Ready(ca), ClassCounts::Ready(cb)) => {
                    assert!(ca.len() as u64 == CLASS_BUCKETS && cb.len() as u64 == CLASS_BUCKETS);
                    for slot in 0u64..CLASS_BUCKETS {
                        assert_eq!(ca[slot as usize], cb[slot as usize]);
                    }
                }
                _ => {
                    assert!(false);
                }
            }
        }
        Ok(())
    }
}

#[test]
fn expression_defaults_issue_1824_open_rw_reopen_and_unrelated_table_writes() -> TestResult {
    let tmp = TempDir::with_prefix("mt-1824")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let path = Str::from(format!("{dir}/expr.db"));
    {
        let db = Database::open_rw(&path)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE items(id INTEGER PRIMARY KEY, added INTEGER DEFAULT (unixepoch())); CREATE TABLE notes(id INTEGER PRIMARY KEY, body TEXT)")?;
    }
    // Reopen with open_rw: existing DB with DEFAULT (unixepoch()) must stay writable.
    {
        let db = Database::open_rw(&path)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        db.set_clock_wall_ns(1700000000 * 1_000_000_000);
        let _ = db.exec("INSERT INTO notes VALUES (1, 'unrelated table')")?;
        let _ = db.exec("INSERT INTO items(id) VALUES (1)")?;
        let _ = db.exec("INSERT INTO items DEFAULT VALUES")?;
        let _ = db.exec("INSERT INTO items(id, added) VALUES (10, 42)")?;
        // Prepared INSERT marks uses_clock for clock-dependent expression defaults
        // and picks up clock updates across reset + reuse.
        let mut st = db.prepare("INSERT INTO items(id) VALUES (?)")?;
        assert!(st.plan.uses_clock);
        let run = 'try_13: {
            db.set_clock_wall_ns(1700000123 * 1_000_000_000);
            match st.bind(1, &OwnedVal::Int(20)) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            };
            db.set_clock_wall_ns(1700000456 * 1_000_000_000);
            match st.bind(1, &OwnedVal::Int(21)) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        // Non-clock expression default does not mark uses_clock.
        let _ = db.exec("CREATE TABLE pure_expr(id INTEGER PRIMARY KEY, n INT DEFAULT (1 + 2))")?;
        let st_const = db.prepare("INSERT INTO pure_expr(id) VALUES (?)")?;
        assert!(!st_const.plan.uses_clock);
        checked_finish(st_const, db)?;
        assert_eq!(
            connection_int(db, "SELECT added FROM items WHERE id = 1")?,
            1700000000
        );
        assert_eq!(
            connection_int(db, "SELECT added FROM items WHERE id = 2")?,
            1700000000
        );
        assert_eq!(
            connection_int(db, "SELECT added FROM items WHERE id = 10")?,
            42
        );
        assert_eq!(
            connection_int(db, "SELECT added FROM items WHERE id = 20")?,
            1700000123
        );
        assert_eq!(
            connection_int(db, "SELECT added FROM items WHERE id = 21")?,
            1700000456
        );
        assert_eq!(connection_int(db, "SELECT count(*) FROM notes")?, 1);
        let _ = db.exec("UPDATE items SET added = 99 WHERE id = 10")?;
        let _ = db.exec("DELETE FROM items WHERE id = 2")?;
        assert_eq!(
            connection_int(db, "SELECT added FROM items WHERE id = 10")?,
            99
        );
        assert_eq!(connection_int(db, "SELECT count(*) FROM items")?, 4);
    }
    // Reopen read-only and verify PRAGMA table_info exposes stripped dflt_value.
    {
        let ro = Database::open(&path)?;
        let mut ro_scope = Scoped::new(ro, Database::close);
        let ro = &mut *ro_scope;
        let ti = ro.query("PRAGMA table_info(items)")?;
        assert_eq!(ti.rows.len() as u64, 2);
        assert!(
            matches!(&ti.rows[1].vals[4], OwnedVal::Text(b) if bytes_to_str(b).unwrap_or_default() == "unixepoch()")
        );
        Ok(())
    }
}

#[test]
fn expression_defaults_evaluate_per_row_with_affinity_strict_upsert_replace_triggers_and_fk()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let mut db = Database::open_writer("/db-expr-dflt-all", "")?;
        db.set_random_seed([0x21; 32])?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        db.set_clock_wall_ns(1700000000 * 1_000_000_000);
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, sum_v INTEGER DEFAULT (1 + 2), lo TEXT DEFAULT (lower('HI')), dt TEXT DEFAULT (datetime('now')), st TEXT DEFAULT (strftime('%s', 'now')), ct TEXT DEFAULT (CURRENT_TIMESTAMP), tok TEXT DEFAULT (lower(hex(randomblob(8)))), txt_num TEXT DEFAULT (1 + 2), int_str INTEGER DEFAULT ('4' || '2'), real_num REAL DEFAULT (1 + 2), neg_v INTEGER DEFAULT (-(1 + 2)), neg_s INTEGER DEFAULT (-'5'))")?;
        let _ = db.exec("INSERT INTO t(id) VALUES (1), (2)")?;
        assert_eq!(connection_int(db, "SELECT sum_v FROM t WHERE id = 1")?, 3);
        assert_eq!(
            connection_int(db, "SELECT int_str FROM t WHERE id = 1")?,
            42
        );
        assert_eq!(connection_int(db, "SELECT neg_v FROM t WHERE id = 1")?, -3);
        assert_eq!(connection_int(db, "SELECT neg_s FROM t WHERE id = 1")?, -5);
        assert_eq!(
            connection_int(
                db,
                "SELECT typeof(txt_num) = 'text' AND txt_num = '3' AND typeof(real_num) = 'real' AND lo = 'hi' AND dt = '2023-11-14 22:13:20' AND st = '1700000000' AND ct = '2023-11-14 22:13:20' AND length(tok) = 16 FROM t WHERE id = 1"
            )?,
            1
        );
        assert_eq!(
            connection_int(
                db,
                "SELECT (SELECT tok FROM t WHERE id = 1) != (SELECT tok FROM t WHERE id = 2)"
            )?,
            1
        );
        let _ = db.exec(
            "CREATE TABLE rep(id INTEGER PRIMARY KEY, x INTEGER NOT NULL DEFAULT (10 + 5))",
        )?;
        let _ = db.exec("INSERT OR REPLACE INTO rep VALUES (1, NULL)")?;
        assert_eq!(connection_int(db, "SELECT x FROM rep WHERE id = 1")?, 15);
        let _ = db.exec("CREATE TABLE gc(a INT DEFAULT (2 + 3) CHECK (a = 5), b INT GENERATED ALWAYS AS (a * 10) STORED)")?;
        let _ = db.exec("INSERT INTO gc DEFAULT VALUES")?;
        assert_eq!(connection_int(db, "SELECT a * 100 + b FROM gc")?, 550);
        let _ = db.exec("CREATE TABLE s_ok(a INT DEFAULT (1 + 2), b TEXT DEFAULT (1 + 2)) STRICT; INSERT INTO s_ok DEFAULT VALUES")?;
        assert_eq!(
            connection_int(
                db,
                "SELECT typeof(a) = 'integer' AND a = 3 AND typeof(b) = 'text' AND b = '3' FROM s_ok"
            )?,
            1
        );
        let _ = db.exec("CREATE TABLE s_bad(a INT DEFAULT ('not_an_int')) STRICT")?;
        assert!(matches!(
            db.exec("INSERT INTO s_bad DEFAULT VALUES"),
            Err(Error::Constraint)
        ));
        let _ = db.exec("CREATE TABLE wr(k TEXT PRIMARY KEY DEFAULT ('k' || '1'), v INT DEFAULT (2 * 3)) WITHOUT ROWID; INSERT INTO wr DEFAULT VALUES")?;
        assert_eq!(connection_int(db, "SELECT k = 'k1' AND v = 6 FROM wr")?, 1);
        let _ = db.exec("CREATE TABLE up(id INT PRIMARY KEY, v INT DEFAULT (10 + 20)); INSERT INTO up(id) VALUES (1); INSERT INTO up(id) VALUES (1) ON CONFLICT(id) DO UPDATE SET v = excluded.v + 1")?;
        assert_eq!(connection_int(db, "SELECT v FROM up WHERE id = 1")?, 31);
        let _ = db.exec("CREATE TABLE ipk(id INTEGER PRIMARY KEY DEFAULT (100 + 23), v TEXT); INSERT INTO ipk(v) VALUES ('a')")?;
        assert_eq!(connection_int(db, "SELECT id FROM ipk")?, 1);
        let _ = db.exec("CREATE TABLE audit(id INTEGER PRIMARY KEY, src INT, ts INT DEFAULT (unixepoch()), tag TEXT DEFAULT ('t' || '1')); CREATE TABLE src(id INTEGER PRIMARY KEY); CREATE TRIGGER tr AFTER INSERT ON src BEGIN INSERT INTO audit(src) VALUES (new.id); END; INSERT INTO src VALUES (7)")?;
        assert_eq!(
            connection_int(
                db,
                "SELECT src = 7 AND ts = 1700000000 AND tag = 't1' FROM audit"
            )?,
            1
        );
        let _ = db.exec("PRAGMA foreign_keys = ON; CREATE TABLE p(id INT PRIMARY KEY); INSERT INTO p VALUES (1), (3); CREATE TABLE c(id INT PRIMARY KEY, pid INT DEFAULT (1 + 2) REFERENCES p(id) ON DELETE SET DEFAULT); INSERT INTO c VALUES (10, 1); DELETE FROM p WHERE id = 1")?;
        assert_eq!(connection_int(db, "SELECT pid FROM c WHERE id = 10")?, 3);
        Ok(())
    }
}

pub fn patch_exact_bytes(image: &mut Vec<u8>, needle: &[u8], replacement: &[u8]) -> bool {
    assert_eq!(needle.len() as u64, replacement.len() as u64);
    if needle.is_empty() || image.len() < needle.len() {
        return false;
    }
    let limit = image.len() as u64 - needle.len() as u64 + 1;
    for i in 0..limit {
        let hit = 'find_14: {
            for j in 0..needle.len() as u64 {
                if image[(i + j) as usize] != needle[j as usize] {
                    break 'find_14 false;
                }
            }
            true
        };
        if hit {
            for j in 0..needle.len() as u64 {
                image[(i + j) as usize] = replacement[j as usize];
            }
            return true;
        }
    }
    false
}

#[test]
fn open_rw_defers_0_arg_1_arg_and_2_arg_unsupported_expression_defaults_per_column() -> TestResult {
    let tmp = TempDir::with_prefix("mt-1903-udf")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let path = Str::from(format!("{dir}/udf.db"));
    {
        let db = Database::open_rw(&path)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE notes(id INTEGER PRIMARY KEY, body TEXT); CREATE TABLE t0(id INTEGER PRIMARY KEY, tok TEXT DEFAULT ('__UDF0__')); CREATE TABLE t1(id INTEGER PRIMARY KEY, tok TEXT DEFAULT ('__UDF1____')); CREATE TABLE t2(id INTEGER PRIMARY KEY, tok TEXT DEFAULT ('__UDF2______')); CREATE TABLE t3(id INTEGER PRIMARY KEY, tok TEXT DEFAULT ('__SQLITE_SRC_ID___')); CREATE TABLE t4(id INTEGER PRIMARY KEY, tok TEXT DEFAULT ('__JSONB_OBJ_CALL____')); CREATE TABLE t5(id INTEGER PRIMARY KEY, tok INT DEFAULT ('__AGG___')); CREATE TABLE t6(id INTEGER PRIMARY KEY, tok INT DEFAULT ('__ARITY_____')); CREATE TABLE t7(id INTEGER PRIMARY KEY, tok TEXT DEFAULT ('__STRFTIME__')); CREATE TABLE t8(id INTEGER PRIMARY KEY, tok TEXT DEFAULT ('__CAST__')); CREATE TABLE fk_child(id INTEGER PRIMARY KEY, nid INT REFERENCES notes(id), tok TEXT DEFAULT ('__FK_UDF__')); CREATE TABLE pk_udf(id TEXT PRIMARY KEY DEFAULT ('__PK_UDF__'), v INT)")?;
    }
    // Replace same-length placeholders in sqlite_schema with unevaluable SQLite-accepted defaults.
    let mut raw = fs::read(&path)?;
    assert!(patch_exact_bytes(
        &mut raw,
        b"('__UDF0__')",
        b"(uuid()    )"
    ));
    assert!(patch_exact_bytes(
        &mut raw,
        b"('__UDF1____')",
        b"(my_udf(1)   )"
    ));
    assert!(patch_exact_bytes(
        &mut raw,
        b"('__UDF2______')",
        b"(my_udf(1, 2)  )"
    ));
    assert!(patch_exact_bytes(
        &mut raw,
        b"('__SQLITE_SRC_ID___')",
        b"(sqlite_source_id()  )"
    ));
    assert!(patch_exact_bytes(
        &mut raw,
        b"('__JSONB_OBJ_CALL____')",
        b"(jsonb_object('a', 1)  )"
    ));
    assert!(patch_exact_bytes(
        &mut raw,
        b"('__AGG___')",
        b"(count(*)  )"
    ));
    assert!(patch_exact_bytes(
        &mut raw,
        b"('__ARITY_____')",
        b"(length(1, 2)  )"
    ));
    assert!(patch_exact_bytes(
        &mut raw,
        b"('__STRFTIME__')",
        b"(strftime()    )"
    ));
    assert!(patch_exact_bytes(
        &mut raw,
        b"('__CAST__')",
        b"(\"cast\"(1) )"
    ));
    assert!(patch_exact_bytes(
        &mut raw,
        b"('__FK_UDF__')",
        b"(uuid()      )"
    ));
    assert!(patch_exact_bytes(
        &mut raw,
        b"('__PK_UDF__')",
        b"(uuid()      )"
    ));
    fs::write(&path, &raw)?;
    let db = Database::open_rw(&path)?;
    let mut db_scope = Scoped::new(db, Database::close);
    let db = &mut *db_scope;
    let _ = db.exec("INSERT INTO notes VALUES (1, 'unrelated works')")?;
    assert_eq!(connection_int(db, "SELECT count(*) FROM notes")?, 1);
    // PRAGMA table_info preserves pk=1 on TEXT PRIMARY KEY tables with deferred defaults.
    let ti_pk = db.query("PRAGMA table_info(pk_udf)")?;
    assert!(ti_pk.rows.len() == 2 && matches!(ti_pk.rows[0].vals[5], OwnedVal::Int(1)));
    // FK child table with deferred default does not block open_rw or explicit inserts.
    let _ = db.exec("INSERT INTO fk_child(id, nid, tok) VALUES (1, 1, 'explicit')")?;
    assert!(matches!(
        db.exec("INSERT INTO fk_child(id, nid) VALUES (2, 1)"),
        Err(Error::Unsupported)
    ));
    for &tbl in ["t0", "t1", "t2", "t3", "t4", "t5", "t6", "t7", "t8"].iter() {
        let _ = db.exec(&Str::from(format!(
            "INSERT INTO {tbl}(id, tok) VALUES (1, 'explicit')"
        )))?;
        let _ = db.exec(&Str::from(format!(
            "UPDATE {tbl} SET tok = 'updated' WHERE id = 1"
        )))?;
        assert!(matches!(
            db.exec(&Str::from(format!("INSERT INTO {tbl}(id) VALUES (2)"))),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec(&Str::from(format!("INSERT INTO {tbl} DEFAULT VALUES"))),
            Err(Error::Unsupported)
        ));
        assert_eq!(
            connection_int(db, &Str::from(format!("SELECT count(*) FROM {tbl}")))?,
            1
        );
        let _ = db.exec(&Str::from(format!("DELETE FROM {tbl} WHERE id = 1")))?;
        assert_eq!(
            connection_int(db, &Str::from(format!("SELECT count(*) FROM {tbl}")))?,
            0
        );
    }
    // ALTER TABLE (ADD COLUMN and unrelated RENAME TABLE / RENAME COLUMN) works alongside deferred defaults.
    let _ = db.exec("ALTER TABLE t0 ADD COLUMN extra INT DEFAULT 7")?;
    let _ = db.exec("INSERT INTO t0(id, tok) VALUES (1, 'ok')")?;
    assert_eq!(connection_int(db, "SELECT extra FROM t0 WHERE id = 1")?, 7);
    let _ = db.exec("ALTER TABLE notes RENAME COLUMN body TO txt")?;
    let _ = db.exec("ALTER TABLE notes RENAME TO notes2")?;
    assert_eq!(
        connection_int(
            db,
            "SELECT count(*) FROM notes2 WHERE txt = 'unrelated works'"
        )?,
        1
    );
    // Malformed stored DEFAULT (1 + ) fails open_rw with Corrupt rather than silently admitting.
    let bad_path = Str::from(format!("{dir}/malformed.db"));
    {
        let bdb = Database::open_rw(&bad_path)?;
        let mut bdb_scope = Scoped::new(bdb, Database::close);
        let bdb = &mut *bdb_scope;
        let _ = bdb.exec("CREATE TABLE bad(id INTEGER PRIMARY KEY, x INT DEFAULT ('__BAD__'))")?;
    }
    let mut braw = fs::read(&bad_path)?;
    assert!(patch_exact_bytes(&mut braw, b"('__BAD__')", b"(1 +      )"));
    fs::write(&bad_path, &braw)?;
    match Database::open_rw(&bad_path) {
        Ok(bdb) => {
            Database::close(bdb);
            assert!(false);
            Ok(())
        }
        Err(e) => {
            {
                assert!(matches!(e, Error::Corrupt));
            };
            Ok(())
        }
    }
}

#[test]
fn multi_column_expression_defaults_enforce_max_buffered_record_across_insert_replace_and_triggers()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db-expr-dflt-budget", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        // Two 35 MB defaults exceed MAX_BUFFERED_RECORD (64 MiB) and must fail fast
        // without evaluating further columns.
        let _ = db.exec("CREATE TABLE big(id INTEGER PRIMARY KEY, a BLOB DEFAULT (zeroblob(35000000)), b BLOB DEFAULT (zeroblob(35000000)), c BLOB DEFAULT (zeroblob(35000000)))")?;
        assert!(matches!(
            db.exec("INSERT INTO big(id) VALUES (1)"),
            Err(Error::ResourceLimit)
        ));
        assert!(matches!(
            db.exec("INSERT INTO big DEFAULT VALUES"),
            Err(Error::ResourceLimit)
        ));
        let mut st = db.prepare("INSERT INTO big(id) VALUES (?)")?;
        let run = 'try_15: {
            match st.bind(1, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(e),
            };
            Ok(match st.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(e),
            })
        };
        match Statement::finish(st, db) {
            StatementEnd::Closed | StatementEnd::Failed(Error::ResourceLimit) => {}
            StatementEnd::Failed(e) => return Err(e.into()),
            StatementEnd::WrongOwner(still_live) => {
                release_statement(still_live);
                return Err(Error::Usage.into());
            }
        }
        assert!(matches!(run, Err(Error::ResourceLimit)));
        assert_eq!(connection_int(db, "SELECT count(*) FROM big")?, 0);
        // Trigger INSERT into multi-column large-default table fails fast with ResourceLimit.
        let _ = db.exec("CREATE TABLE src(id INTEGER PRIMARY KEY); CREATE TRIGGER tr_big AFTER INSERT ON src BEGIN INSERT INTO big(id) VALUES (new.id); END")?;
        assert!(matches!(
            db.exec("INSERT INTO src VALUES (1)"),
            Err(Error::ResourceLimit)
        ));
        assert_eq!(connection_int(db, "SELECT count(*) FROM src")?, 0);
        // REPLACE with NOT NULL large defaults on an event/trigger table checks prepare_effect budget.
        let _ = db.exec("CREATE TABLE rep_big(id INTEGER PRIMARY KEY, a BLOB NOT NULL DEFAULT (zeroblob(35000000)), b BLOB NOT NULL DEFAULT (zeroblob(35000000))); CREATE TABLE log(x INT); CREATE TRIGGER tr_rep AFTER INSERT ON rep_big BEGIN INSERT INTO log VALUES (new.id); END")?;
        assert!(matches!(
            db.exec("INSERT OR REPLACE INTO rep_big VALUES (1, NULL, NULL)"),
            Err(Error::ResourceLimit)
        ));
        assert_eq!(connection_int(db, "SELECT count(*) FROM rep_big")?, 0);
        // Script-mode INSERT OR REPLACE into a triggered table WITHOUT expression defaults
        // still permits explicit 64-128 MiB rows (prepare_effect budget stays scoped).
        let _ = db.exec("CREATE TABLE rep_lit(id INTEGER PRIMARY KEY, a BLOB, b BLOB, x INT NOT NULL DEFAULT 7); CREATE TABLE log_lit(id INT); CREATE TRIGGER tr_lit AFTER INSERT ON rep_lit BEGIN INSERT INTO log_lit VALUES (new.id); END")?;
        let _ = db.exec("INSERT OR REPLACE INTO rep_lit VALUES (1, zeroblob(35000000), zeroblob(35000000), NULL)")?;
        assert_eq!(connection_int(db, "SELECT x FROM rep_lit WHERE id = 1")?, 7);
        assert_eq!(connection_int(db, "SELECT count(*) FROM log_lit")?, 1);
        // Script-mode secondary index multiplication and STORED generated column after
        // expression defaults also enforce MAX_BUFFERED_RECORD via write_budget.
        let _ = db.exec("CREATE TABLE big_ix(id INTEGER PRIMARY KEY, a BLOB DEFAULT (zeroblob(35000000))); CREATE INDEX ix_big ON big_ix(a, a)")?;
        assert!(matches!(
            db.exec("INSERT INTO big_ix DEFAULT VALUES"),
            Err(Error::ResourceLimit)
        ));
        assert_eq!(connection_int(db, "SELECT count(*) FROM big_ix")?, 0);
        let _ = db.exec("CREATE TABLE big_gen(id INTEGER PRIMARY KEY, a BLOB DEFAULT (zeroblob(35000000)), b BLOB GENERATED ALWAYS AS (a) STORED)")?;
        assert!(matches!(
            db.exec("INSERT INTO big_gen DEFAULT VALUES"),
            Err(Error::ResourceLimit)
        ));
        assert_eq!(connection_int(db, "SELECT count(*) FROM big_gen")?, 0);
        // REPLACE skips obsolete provisional generated columns (and provisional index
        // records on them) before substituting NOT NULL defaults and recomputing.
        let _ = db.exec("CREATE TABLE rep_gen(id INTEGER PRIMARY KEY, a BLOB NOT NULL DEFAULT (zeroblob(35000000)), b BLOB GENERATED ALWAYS AS (CASE WHEN a IS NULL THEN zeroblob(35000000) ELSE zeroblob(1) END) STORED); CREATE INDEX ix_rg ON rep_gen(b, b); CREATE TABLE log2(x INT); CREATE TRIGGER tr_rg AFTER INSERT ON rep_gen BEGIN INSERT INTO log2 VALUES (new.id); END")?;
        let _ = db.exec("INSERT OR REPLACE INTO rep_gen(id, a) VALUES (1, NULL)")?;
        assert_eq!(
            connection_int(db, "SELECT length(a) + length(b) FROM rep_gen WHERE id = 1")?,
            35000001
        );
        let mut st_upd = db.prepare("UPDATE OR REPLACE rep_gen SET a = NULL WHERE id = 1")?;
        let run_upd = 'try_16: {
            assert!(
                (match st_upd.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_16 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(st_upd, db)?;
        if let Err(e) = run_upd {
            return Err(e.into());
        }
        assert_eq!(
            connection_int(db, "SELECT length(a) + length(b) FROM rep_gen WHERE id = 1")?,
            35000001
        );
        // UPSERT DO UPDATE and FK ON DELETE SET DEFAULT clear obsolete generated columns before recomputing.
        let _ = db.exec("CREATE TABLE up_gen(id INTEGER PRIMARY KEY, a BLOB DEFAULT (zeroblob(35000000)), b BLOB GENERATED ALWAYS AS (CASE WHEN length(a) = 1 THEN zeroblob(35000000) ELSE zeroblob(1) END) STORED)")?;
        let _ = db.exec("INSERT INTO up_gen(id, a) VALUES (1, zeroblob(1))")?;
        let _ = db.exec(
            "INSERT INTO up_gen(id) VALUES (1) ON CONFLICT(id) DO UPDATE SET a = excluded.a",
        )?;
        assert_eq!(
            connection_int(db, "SELECT length(a) + length(b) FROM up_gen WHERE id = 1")?,
            35000001
        );
        let _ = db.exec("PRAGMA foreign_keys = ON; CREATE TABLE fp(id BLOB PRIMARY KEY); INSERT INTO fp VALUES (zeroblob(1)), (zeroblob(35000000)); CREATE TABLE fc(id INTEGER PRIMARY KEY, pid BLOB DEFAULT (zeroblob(35000000)) REFERENCES fp(id) ON DELETE SET DEFAULT, b BLOB GENERATED ALWAYS AS (CASE WHEN length(pid) = 1 THEN zeroblob(35000000) ELSE zeroblob(1) END) STORED); INSERT INTO fc(id, pid) VALUES (1, zeroblob(1))")?;
        let _ = db.exec("DELETE FROM fp WHERE length(id) = 1")?;
        assert_eq!(
            connection_int(db, "SELECT length(pid) + length(b) FROM fc WHERE id = 1")?,
            35000001
        );
        // Positive control: small zeroblob defaults succeed.
        let _ = db.exec("CREATE TABLE small_blob(id INTEGER PRIMARY KEY, a BLOB DEFAULT (zeroblob(1024)), b BLOB DEFAULT (zeroblob(1024))); INSERT INTO small_blob(id) VALUES (1)")?;
        assert_eq!(
            connection_int(
                db,
                "SELECT length(a) + length(b) FROM small_blob WHERE id = 1"
            )?,
            2048
        );
        Ok(())
    }
}

#[test]
fn short_physical_rows_missing_an_expression_default_column_fail_closed_with_unsupported()
-> TestResult {
    let tmp = TempDir::with_prefix("mt-1903-short")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let path = Str::from(format!("{dir}/short.db"));
    {
        let db = Database::open_rw(&path)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE s(id INTEGER PRIMARY KEY); INSERT INTO s VALUES (1); ALTER TABLE s ADD COLUMN x INT DEFAULT (55555)")?;
    }
    let mut raw = fs::read(&path)?;
    assert!(patch_exact_bytes(
        &mut raw,
        b"DEFAULT (55555)",
        b"DEFAULT (1 + 2)"
    ));
    fs::write(&path, &raw)?;
    // Read-only queries on the short row must fail Unsupported, never fabricate NULL.
    {
        let ro = Database::open(&path)?;
        let mut ro_scope = Scoped::new(ro, Database::close);
        let ro = &mut *ro_scope;
        assert!(matches!(
            ro.query("SELECT x FROM s"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            ro.query("SELECT id, x FROM s ORDER BY x LIMIT 1"),
            Err(Error::Unsupported)
        ));
    }
    // Full writer admission rejects the short row missing an expression-default column.
    match Database::open_rw(&path) {
        Ok(db) => {
            Database::close(db);
            assert!(false);
            Ok(())
        }
        Err(e) => {
            {
                assert!(matches!(e, Error::Unsupported));
            };
            Ok(())
        }
    }
}

#[test]
fn delete_and_update_seek_on_constant_computed_keys_and_keep_volatile_or_non_constant_keys_on_scan()
-> TestResult {
    {
        let _fs = MemRoot::new();

        {
            let db = Database::open_writer("/computed_key.db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("PRAGMA page_size=512; CREATE TABLE d(k TEXT PRIMARY KEY, v TEXT); CREATE TABLE wr(a TEXT, b INTEGER, v TEXT, PRIMARY KEY(a, b)) WITHOUT ROWID; CREATE TABLE di(id INTEGER PRIMARY KEY, n INTEGER, v TEXT); CREATE INDEX ix_di_n ON di(n); CREATE TABLE nc(k TEXT PRIMARY KEY COLLATE NOCASE, v TEXT); BEGIN;")?;
            for i in 0u64..400 {
                let _ = db.exec(&Str::from(format!("INSERT INTO d VALUES('k{i}', 'v');")))?;
                let _ = db.exec(&Str::from(format!(
                    "INSERT INTO wr VALUES('p{i}', {i}, 'v');"
                )))?;
                let _ = db.exec(&Str::from(format!("INSERT INTO di VALUES({i}, {i}, 'v');")))?;
            }
            let _ = db.exec("INSERT INTO nc VALUES('k1', 'v'), ('k2', 'v'); COMMIT;")?;
        }
        // Trusted writer seeks directly on TEXT PRIMARY KEY, WITHOUT ROWID PK, IPK, and INTEGER secondary index.
        {
            let mut db = Database::open_writer_trusted("/computed_key.db", "")?;
            db.set_random_seed([0x22; 32])?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("BEGIN;")?;
            let r_scan0 = db.session.pager.requests;
            let _ = db.exec("UPDATE d SET v = 'noop' WHERE k = 'k' || v;")?;
            let scan_reqs = db.session.pager.requests - r_scan0;
            assert!(scan_reqs > 400);
            let r_upd0 = db.session.pager.requests;
            let _ = db.exec("UPDATE d SET v = 'w' WHERE k = 'k' || '20';")?;
            let upd_reqs = db.session.pager.requests - r_upd0;
            assert!(upd_reqs * 4 < scan_reqs);
            let r_del0 = db.session.pager.requests;
            let _ = db.exec("DELETE FROM d WHERE 'k' || '21' = k;")?;
            let del_reqs = db.session.pager.requests - r_del0;
            assert!(del_reqs * 4 < scan_reqs);
            let _ = db.exec("DELETE FROM d WHERE k = 'k' || '2' || '2';")?;
            let _ = db.exec("UPDATE d SET v = 'w' WHERE k = 'k' || 23;")?;
            assert_eq!(
                connection_int(db, "SELECT count(*) FROM d WHERE v = 'w'")?,
                2
            );
            assert_eq!(
                connection_int(db, "SELECT count(*) FROM d WHERE k IN ('k21', 'k22')")?,
                0
            );
            let r_wr0 = db.session.pager.requests;
            let _ = db.exec("UPDATE wr SET v = 'w' WHERE a = 'p' || '12' AND b = 10 + 2;")?;
            let _ = db.exec("DELETE FROM wr WHERE a = 'p' || '13' AND b = 10 + 3;")?;
            let wr_reqs = db.session.pager.requests - r_wr0;
            assert!(wr_reqs * 4 < scan_reqs);
            assert_eq!(
                connection_int(db, "SELECT count(*) FROM wr WHERE v = 'w'")?,
                1
            );
            assert_eq!(
                connection_int(db, "SELECT count(*) FROM wr WHERE a = 'p13'")?,
                0
            );
            let r_ipk0 = db.session.pager.requests;
            let _ = db.exec("UPDATE di SET v = 'w' WHERE id = 100 + 20;")?;
            let _ = db.exec("DELETE FROM di WHERE id = 100 + 21;")?;
            let ipk_reqs = db.session.pager.requests - r_ipk0;
            assert!(ipk_reqs * 4 < scan_reqs);
            assert_eq!(
                connection_int(db, "SELECT count(*) FROM di WHERE id = 120 AND v = 'w'")?,
                1
            );
            assert_eq!(
                connection_int(db, "SELECT count(*) FROM di WHERE id = 121")?,
                0
            );
            // Verify proof: constant computed key uses index; volatile, column-ref, NULL, and mismatched collation stay on primary scan.
            assert!(matches!(
                mt_proof(&mut db.session, "DELETE FROM d WHERE k = 'k' || '50'")?,
                SearchProof::Bounded(..)
            ));
            assert!(matches!(
                mt_proof(&mut db.session, "DELETE FROM d WHERE k = 'k' || v")?,
                SearchProof::Primary
            ));
            assert!(matches!(
                mt_proof(&mut db.session, "DELETE FROM d WHERE k = 'k' || random()")?,
                SearchProof::Primary
            ));
            assert!(matches!(
                mt_proof(&mut db.session, "DELETE FROM d WHERE k = 'k' || NULL")?,
                SearchProof::Primary
            ));
            assert!(matches!(
                mt_proof(
                    &mut db.session,
                    "DELETE FROM d WHERE k = 'K' || '50' COLLATE NOCASE"
                )?,
                SearchProof::Primary
            ));
            assert!(matches!(
                mt_proof(&mut db.session, "DELETE FROM nc WHERE k = 'K' || '1'")?,
                SearchProof::Bounded(..)
            ));
            assert!(matches!(
                mt_proof(&mut db.session, "DELETE FROM di WHERE n = 100 + 50")?,
                SearchProof::Bounded(..)
            ));
            assert!(matches!(
                mt_proof(&mut db.session, "DELETE FROM di WHERE n = random()")?,
                SearchProof::Primary
            ));
            let _ = db.exec("COMMIT;")?;
        }
        // Untrusted writer certifies once and seeks on subsequent computed-key DML (TEXT and INTEGER).
        {
            let db = Database::open_writer("/computed_key.db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("BEGIN;")?;
            let _ = db.exec("DELETE FROM d WHERE k = 'k' || '60';")?;
            let r_u0 = db.session.pager.requests;
            let _ = db.exec("DELETE FROM d WHERE k = 'k' || '61';")?;
            let _ = db.exec("UPDATE d SET v = 'u' WHERE k = 'k' || '62';")?;
            let u_reqs = db.session.pager.requests - r_u0;
            assert!(u_reqs < 200);
            let _ = db.exec("DELETE FROM di WHERE n = 100 + 60;")?;
            let r_n0 = db.session.pager.requests;
            let _ = db.exec("DELETE FROM di WHERE n = 100 + 61;")?;
            let n_reqs = db.session.pager.requests - r_n0;
            assert!(n_reqs < 200);
            assert_eq!(
                connection_int(db, "SELECT count(*) FROM d WHERE k IN ('k60', 'k61')")?,
                0
            );
            assert_eq!(
                connection_int(db, "SELECT count(*) FROM d WHERE k = 'k62' AND v = 'u'")?,
                1
            );
            assert_eq!(
                connection_int(db, "SELECT count(*) FROM di WHERE n IN (160, 161)")?,
                0
            );
            let _ = db.exec("COMMIT;")?;
        }
        // NULL, type affinity, collation, overflow, column-ref, and subquery parity with SQLite.
        {
            let db = Database::open_writer("/computed_parity.db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("CREATE TABLE dt(k TEXT PRIMARY KEY, v TEXT); INSERT INTO dt VALUES ('12', 'a'), ('13', 'b'), ('k1', '1'), ('k2', 'x'), ('k3', 'y');")?;
            let _ = db.exec("DELETE FROM dt WHERE k = CAST('12' AS INTEGER);")?;
            assert_eq!(
                connection_int(db, "SELECT count(*) FROM dt WHERE k = '12'")?,
                0
            );
            let _ = db.exec("DELETE FROM dt WHERE k = 10 + 3;")?;
            assert_eq!(
                connection_int(db, "SELECT count(*) FROM dt WHERE k = '13'")?,
                0
            );
            let _ = db.exec("DELETE FROM dt WHERE k = 'k' || NULL;")?;
            let _ = db.exec("UPDATE dt SET v = 'bad' WHERE k = NULL || '1';")?;
            assert_eq!(connection_int(db, "SELECT count(*) FROM dt")?, 3);
            assert_eq!(
                connection_int(db, "SELECT count(*) FROM dt WHERE v = 'bad'")?,
                0
            );
            let _ = db.exec("UPDATE dt SET v = 'hit' WHERE k = 'k' || v;")?;
            assert_eq!(
                connection_int(db, "SELECT count(*) FROM dt WHERE k = 'k1' AND v = 'hit'")?,
                1
            );
            assert_eq!(
                connection_int(db, "SELECT count(*) FROM dt WHERE k = 'k2' AND v = 'x'")?,
                1
            );
            let _ = db.exec("DELETE FROM dt WHERE k = 'K' || '2' COLLATE NOCASE;")?;
            assert_eq!(
                connection_int(db, "SELECT count(*) FROM dt WHERE k = 'k2'")?,
                0
            );
            let _ = db.exec("DELETE FROM dt WHERE k = 'k' || (SELECT '3');")?;
            assert_eq!(
                connection_int(db, "SELECT count(*) FROM dt WHERE k = 'k3'")?,
                0
            );
            let _ = db.exec("CREATE TABLE di(id INTEGER PRIMARY KEY, n INTEGER, r REAL); CREATE INDEX ix_n ON di(n); CREATE INDEX ix_r ON di(r); INSERT INTO di VALUES (1, 12, 3.0), (9223372036854775807, 99, 4.0);")?;
            let _ = db.exec("DELETE FROM di WHERE n = '1' || '2';")?;
            assert_eq!(
                connection_int(db, "SELECT count(*) FROM di WHERE id = 1")?,
                0
            );
            let _ = db.exec("DELETE FROM di WHERE id = 9223372036854775807 + 1;")?;
            assert_eq!(
                connection_int(db, "SELECT count(*) FROM di WHERE id = 9223372036854775807")?,
                1
            );
            let _ = db.exec("DELETE FROM di WHERE id = 1 + NULL;")?;
            assert_eq!(connection_int(db, "SELECT count(*) FROM di")?, 1);
            let _ = db.exec("DELETE FROM di WHERE r = 2 + 2;")?;
            assert_eq!(connection_int(db, "SELECT count(*) FROM di")?, 0);
            Ok(())
        }
    }
}

#[test]
fn mutation_main_qualified_alias_and_table_refs_match_sqlite_across_dml_and_returning() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/mut_main_alias.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE items(id INTEGER PRIMARY KEY, x INT); INSERT INTO items VALUES (1, 10), (2, 20), (3, 30);")?;
        let _ = db.exec("CREATE TABLE other(k INT); INSERT INTO other VALUES (1);")?;
        let _ = db
            .exec("CREATE TABLE plain(a INT, b INT); INSERT INTO plain VALUES (1, 10), (2, 20);")?;
        let _ = db.exec("CREATE TABLE wr(k TEXT PRIMARY KEY, v INT) WITHOUT ROWID; INSERT INTO wr VALUES ('a', 1), ('b', 2);")?;
        // Direct UPDATE (aliased and unaliased), case-insensitive MAIN/alias, rowid pseudo-columns, WITHOUT ROWID, and DELETE.
        let _ = db.exec("UPDATE items AS i SET x = main.i.x + 2 WHERE main.i.id = 1")?;
        let _ = db.exec("UPDATE main.items AS i SET x = MAIN.I.x + 3 WHERE MAIN.I.id = 1")?;
        let _ = db.exec("UPDATE items SET x = main.items.x + 1 WHERE main.items.id = 2")?;
        assert_eq!(connection_int(db, "SELECT x FROM items WHERE id = 1")?, 15);
        assert_eq!(connection_int(db, "SELECT x FROM items WHERE id = 2")?, 21);
        let _ =
            db.exec("UPDATE plain AS p SET b = main.p.b + main.p.rowid WHERE main.p._rowid_ = 1")?;
        assert_eq!(connection_int(db, "SELECT b FROM plain WHERE a = 1")?, 11);
        assert_eq!(connection_int(db, "SELECT b FROM plain WHERE a = 2")?, 20);
        let _ = db.exec("UPDATE wr AS w SET v = main.w.v + 5 WHERE main.w.k = 'a'")?;
        assert_eq!(connection_int(db, "SELECT v FROM wr WHERE k = 'a'")?, 6);
        assert_eq!(connection_int(db, "SELECT v FROM wr WHERE k = 'b'")?, 2);
        // Deferred subquery path (bind_write_resolved) on direct WHERE and inside EXISTS.
        let _ = db.exec("UPDATE items AS i SET x = main.i.x + 5 WHERE main.i.id = 1 AND EXISTS (SELECT 1 FROM other AS o WHERE o.k = main.i.id)")?;
        assert_eq!(connection_int(db, "SELECT x FROM items WHERE id = 1")?, 20);
        let _ = db.exec("DELETE FROM items WHERE main.items.id = 3")?;
        let _ = db.exec("DELETE FROM items WHERE main.items.id = 1 AND EXISTS (SELECT 1 FROM other AS o WHERE o.k = main.items.id)")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM items")?, 1);
        assert_eq!(connection_int(db, "SELECT id FROM items")?, 2);
        // Trigger UPDATE/DELETE allow main.<table> on the target while rejecting main.NEW.
        let _ = db.exec("CREATE TABLE ev(k INT); CREATE TABLE dst(id INT, x INT); INSERT INTO dst VALUES (1, 10), (2, 20);")?;
        let _ = db.exec("CREATE TRIGGER tr_u AFTER INSERT ON ev BEGIN UPDATE dst SET x = main.dst.x + 1 WHERE main.dst.id = NEW.k; END;")?;
        let _ = db.exec("INSERT INTO ev VALUES (1);")?;
        assert_eq!(connection_int(db, "SELECT x FROM dst WHERE id = 1")?, 11);
        let _ = db.exec("CREATE TRIGGER tr_d AFTER DELETE ON ev BEGIN DELETE FROM dst WHERE main.dst.id = OLD.k; END;")?;
        let _ = db.exec("DELETE FROM ev WHERE k = 1;")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM dst")?, 1);
        let _ = db.exec("CREATE TRIGGER tr_bad AFTER INSERT ON ev BEGIN UPDATE dst SET x = main.NEW.k WHERE id = 2; END;")?;
        assert!(matches!(
            db.exec("INSERT INTO ev VALUES (2);"),
            Err(Error::NotFound)
        ));
        let _ = db.exec("DROP TRIGGER tr_bad;")?;
        // Unaliased INSERT/UPDATE/DELETE RETURNING rejects main.<table>.
        for &bad_nf in [
            "INSERT INTO items VALUES (4, 40) RETURNING main.items.id",
            "UPDATE items SET x = 99 WHERE id = 2 RETURNING main.items.id",
            "DELETE FROM items WHERE id = 2 RETURNING main.items.id",
        ]
        .iter()
        {
            assert!(matches!(db.exec(bad_nf), Err(Error::NotFound)));
        }
        assert_eq!(connection_int(db, "SELECT x FROM items WHERE id = 2")?, 21);
        // View targets with INSTEAD OF triggers: unaliased and same-name alias accept main.<view> in SET/WHERE;
        // distinctly aliased view UPDATEs remain `.NoMain` so mixed or WHERE `main.` refs stay rejected.
        let _ = db.exec("CREATE TABLE vbase(id INTEGER PRIMARY KEY, x INT); INSERT INTO vbase VALUES (1, 10), (2, 20);")?;
        let _ = db.exec("CREATE VIEW vv AS SELECT id, x FROM vbase;")?;
        let _ = db.exec("CREATE TRIGGER tvu INSTEAD OF UPDATE ON vv BEGIN UPDATE vbase SET x = NEW.x WHERE id = OLD.id; END;")?;
        let _ = db.exec("CREATE TRIGGER tvd INSTEAD OF DELETE ON vv BEGIN DELETE FROM vbase WHERE id = OLD.id; END;")?;
        let _ = db.exec("UPDATE vv SET x = main.vv.x + 1 WHERE main.vv.id = 1")?;
        assert_eq!(connection_int(db, "SELECT x FROM vbase WHERE id = 1")?, 11);
        let _ = db.exec("UPDATE vv AS VV SET x = main.VV.x + 2 WHERE main.vv.id = 1")?;
        assert_eq!(connection_int(db, "SELECT x FROM vbase WHERE id = 1")?, 13);
        for &bad_view in [
            "UPDATE vv AS v SET x = main.v.x + 3 WHERE id = 1",
            "UPDATE vv AS v SET x = main.v.x + 3 WHERE v.id = 2",
            "UPDATE vv AS v SET x = 99 WHERE main.v.id = 2",
            "UPDATE vv AS v SET x = 99 WHERE main.vv.id = 2",
            "UPDATE vv AS v SET x = 99 WHERE vv.id = 2",
            "UPDATE vv AS v SET x = main.vv.x + 1 WHERE id = 2",
            "UPDATE vv AS v SET x = 99 WHERE id = 2 RETURNING main.v.id",
            "UPDATE vv AS v SET x = 99 WHERE id = 2 RETURNING main.vv.id",
            "UPDATE vv SET x = 99 WHERE id = 2 RETURNING main.vv.id",
        ]
        .iter()
        {
            assert!(matches!(db.exec(bad_view), Err(Error::NotFound)));
        }
        assert_eq!(connection_int(db, "SELECT x FROM vbase WHERE id = 1")?, 13);
        assert_eq!(connection_int(db, "SELECT x FROM vbase WHERE id = 2")?, 20);
        // Two-part `<alias>.<col>` in discarded WHERE operands remains accepted (matching SQLite 3.55.0).
        let _ = db.exec("UPDATE vv AS v SET x = x + 1 WHERE (0 AND v.id = 2) OR id = 1")?;
        assert_eq!(connection_int(db, "SELECT x FROM vbase WHERE id = 1")?, 14);
        assert_eq!(connection_int(db, "SELECT x FROM vbase WHERE id = 2")?, 20);
        let _ = db.exec("UPDATE vv AS v SET x = x + 1 WHERE v.id NOT IN ()")?;
        assert_eq!(connection_int(db, "SELECT x FROM vbase WHERE id = 1")?, 15);
        assert_eq!(connection_int(db, "SELECT x FROM vbase WHERE id = 2")?, 21);
        let _ = db.exec("DELETE FROM vv WHERE main.vv.id = 2")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM vbase")?, 1);
        // Trigger UPDATE on a view target also accepts main.<view>.
        let _ = db.exec("CREATE TRIGGER tr_vu AFTER INSERT ON ev BEGIN UPDATE vv SET x = main.vv.x + 4 WHERE main.vv.id = NEW.k; END;")?;
        let _ = db.exec("INSERT INTO ev VALUES (1);")?;
        assert_eq!(connection_int(db, "SELECT x FROM vbase WHERE id = 1")?, 19);
        // FTS5 virtual table DELETE accepts main.<fts> and rejects unknown main.<other>.
        let _ = db.exec(
            "CREATE VIRTUAL TABLE ft USING fts5(body); INSERT INTO ft VALUES ('alpha'), ('beta');",
        )?;
        let _ = db.exec("DELETE FROM ft WHERE main.ft.body = 'alpha'")?;
        assert!(matches!(
            db.exec("DELETE FROM ft WHERE main.other.body = 'beta'"),
            Err(Error::NotFound)
        ));
        assert_eq!(connection_int(db, "SELECT count(*) FROM ft")?, 1);
        // Three-part references reject unquoted DDL_NAME_WORDS (leaving rows unchanged) and accept quoted forms.
        let _ = db.exec("CREATE TABLE rq(id INT, \"from\" INT, \"cast\" INT, \"raise\" INT, x INT); INSERT INTO rq VALUES (1, 7, 9, 13, 11);")?;
        let _ =
            db.exec("CREATE TABLE \"from\"(id INT, x INT); INSERT INTO \"from\" VALUES (1, 20);")?;
        for &bad_kw in [
            "UPDATE rq AS p SET x = main.p.from",
            "UPDATE rq AS p SET x = main.p.FROM",
            "UPDATE rq AS p SET x = main.p.null",
            "DELETE FROM rq WHERE main.rq.from = 7",
            "UPDATE rq AS \"from\" SET x = main.from.x",
            "UPDATE \"from\" SET x = main.from.x",
            "UPDATE rq AS p SET x = main.p.x WHERE 0 AND main.p.from = 7",
            "UPDATE rq AS p SET x = from.p.x",
            "UPDATE rq AS p SET x = cast.p.x",
            "UPDATE rq AS p SET x = CAST.p.x",
            "UPDATE rq AS p SET x = raise.p.x",
            "UPDATE rq AS p SET x = RAISE.p.x",
            "DELETE FROM rq WHERE raise.rq.x = 1",
            "UPDATE rq AS p SET x = foo.from.x",
            "UPDATE rq AS p SET x = foo.p.from",
            "UPDATE rq AS p SET x = main.from.*",
            "UPDATE rq AS p SET x = main.p.x WHERE id = 1 RETURNING main.p.from",
            "UPDATE rq AS p SET x = (SELECT main.rq.from)",
        ]
        .iter()
        {
            assert!(matches!(db.exec(bad_kw), Err(Error::Sql(..))));
        }
        for &bad_q in [
            "SELECT main.rq.from FROM rq",
            "SELECT cast.rq.x FROM rq",
            "SELECT CAST.rq.x FROM rq",
            "SELECT raise.rq.x FROM rq",
            "SELECT RAISE.rq.x FROM rq",
            "SELECT current_date.rq.x FROM rq",
            "SELECT current_time.rq.x FROM rq",
            "SELECT current_timestamp.rq.x FROM rq",
        ]
        .iter()
        {
            assert!(matches!(db.query(bad_q), Err(Error::Sql(..))));
        }
        for &nf_q in [
            "SELECT \"cast\".rq.x FROM rq",
            "SELECT \"raise\".rq.x FROM rq",
            "SELECT [cast].rq.x FROM rq",
            "SELECT `raise`.rq.x FROM rq",
            "SELECT main.cast.raise FROM rq",
        ]
        .iter()
        {
            assert!(matches!(db.query(nf_q), Err(Error::NotFound)));
        }
        assert!(matches!(
            db.exec("UPDATE rq AS p SET x = foo.p.x"),
            Err(Error::NotFound)
        ));
        assert!(matches!(
            db.exec("UPDATE rq AS p SET x = \"cast\".p.x"),
            Err(Error::NotFound)
        ));
        assert!(matches!(
            db.exec("UPDATE rq AS p SET x = \"raise\".p.x"),
            Err(Error::NotFound)
        ));
        assert_eq!(
            connection_int(db, "SELECT main.cast.raise FROM rq AS cast")?,
            13
        );
        assert_eq!(
            connection_int(db, "SELECT main.raise.cast FROM rq AS raise")?,
            9
        );
        assert_eq!(connection_int(db, "SELECT x FROM rq WHERE id = 1")?, 11);
        assert_eq!(
            connection_int(db, "SELECT x FROM \"from\" WHERE id = 1")?,
            20
        );
        let _ = db.exec("UPDATE rq AS p SET x = main.p.\"from\" WHERE main.p.id = 1")?;
        assert_eq!(connection_int(db, "SELECT x FROM rq WHERE id = 1")?, 7);
        let _ = db.exec("UPDATE rq AS p SET x = main.p.[from] + main.p.`from`")?;
        assert_eq!(connection_int(db, "SELECT x FROM rq WHERE id = 1")?, 14);
        let _ = db.exec("UPDATE rq AS p SET x = main.p.cast")?;
        assert_eq!(connection_int(db, "SELECT x FROM rq WHERE id = 1")?, 9);
        let _ = db.exec("UPDATE rq AS cast SET x = main.cast.raise")?;
        assert_eq!(connection_int(db, "SELECT x FROM rq WHERE id = 1")?, 13);
        let _ = db.exec("UPDATE rq AS \"from\" SET x = \"main\".\"from\".\"from\" + 3 WHERE main.\"from\".id = 1")?;
        assert_eq!(connection_int(db, "SELECT x FROM rq WHERE id = 1")?, 10);
        let _ = db.exec("DELETE FROM rq WHERE main.rq.\"from\" = 7")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM rq")?, 0);
        let _ =
            db.exec("UPDATE \"from\" SET x = main.\"from\".x + 5 WHERE main.\"from\".id = 1")?;
        assert_eq!(
            connection_int(db, "SELECT x FROM \"from\" WHERE id = 1")?,
            25
        );
        let _ = db.exec("DELETE FROM \"from\" WHERE main.\"from\".x = 25")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM \"from\"")?, 0);
        Ok(())
    }
}

#[test]
fn rollback_keeps_committed_index_coverage_and_drops_uncommitted_coverage() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/rb_cov.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE items(key TEXT PRIMARY KEY, n INTEGER NOT NULL, body BLOB NOT NULL); CREATE INDEX ix_n ON items(n); BEGIN")?;
        for i in 0u64..600 {
            let _ = db.exec(&Str::from(format!(
                "INSERT INTO items VALUES('k{i}', {i}, zeroblob(400))"
            )))?;
        }
        let _ = db.exec("COMMIT")?;
        // Clear coverage to compare a cold-certification write against post-ROLLBACK writes.
        db.session.facts.coverage.clear();
        let f0 = db.session.pager.requests;
        let _ = db.exec("UPDATE items SET n = 1001 WHERE key = 'k1'")?;
        let first_reqs = db.session.pager.requests - f0;
        assert!(mt_cov_exact(&db.session, 0) && !mt_cov_exact(&db.session, 1));
        let _ = db.exec("BEGIN IMMEDIATE; UPDATE items SET n = 1002 WHERE key = 'k1'; COMMIT")?;
        let c0 = db.session.pager.requests;
        let _ = db.exec("UPDATE items SET n = 1003 WHERE key = 'k1'")?;
        let commit_reqs = db.session.pager.requests - c0;
        // Rollback after a write preserves committed PK coverage and skips re-scanning.
        let _ = db.exec("BEGIN IMMEDIATE; UPDATE items SET n = 9999 WHERE key = 'k1'; ROLLBACK")?;
        assert!(mt_cov_exact(&db.session, 0) && !mt_cov_exact(&db.session, 1));
        let w0 = db.session.pager.requests;
        let _ = db.exec("UPDATE items SET n = 1004 WHERE key = 'k1'")?;
        let rb_reqs = db.session.pager.requests - w0;
        assert!(rb_reqs * 4 < first_reqs);
        assert!(rb_reqs <= commit_reqs + 8);
        // Rollback of an empty write transaction also preserves committed PK coverage.
        let _ = db.exec("BEGIN IMMEDIATE; ROLLBACK")?;
        assert!(mt_cov_exact(&db.session, 0));
        let e0 = db.session.pager.requests;
        let _ = db.exec("UPDATE items SET n = 1005 WHERE key = 'k1'")?;
        let empty_rb_reqs = db.session.pager.requests - e0;
        assert!(empty_rb_reqs * 4 < first_reqs);
        // Savepoint rollback followed by full rollback restores the committed PK coverage.
        let _ = db.exec("BEGIN IMMEDIATE; SAVEPOINT sp; UPDATE items SET n = 8888 WHERE key = 'k1'; ROLLBACK TO sp; ROLLBACK")?;
        assert!(mt_cov_exact(&db.session, 0));
        // Coverage certified only inside a rolled-back transaction is dropped.
        let _ = db.exec("BEGIN IMMEDIATE; UPDATE items SET n = n WHERE n BETWEEN 10 AND 12")?;
        assert!(mt_cov_exact(&db.session, 0) && mt_cov_exact(&db.session, 1));
        let _ = db.exec("ROLLBACK")?;
        assert!(mt_cov_exact(&db.session, 0) && !mt_cov_exact(&db.session, 1));
        // Schema-changing rollback drops coverage conservatively; next write re-certifies.
        let _ = db.exec("BEGIN IMMEDIATE; CREATE INDEX ix_tmp ON items(n); ROLLBACK")?;
        assert!(!mt_cov_exact(&db.session, 0));
        let _ = db.exec("UPDATE items SET n = 1006 WHERE key = 'k1'")?;
        assert!(mt_cov_exact(&db.session, 0));
        assert_eq!(
            connection_int(db, "SELECT n FROM items WHERE key = 'k1'")?,
            1006
        );
        Ok(())
    }
}
