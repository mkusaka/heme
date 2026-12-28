use super::*;

pub fn tw_format_rows(rs: &RowSet) -> Str {
    let mut text = Bytes::new();
    for r in 0..rs.rows.len() as u64 {
        for c in 0..rs.rows[r as usize].vals.len() as u64 {
            if c > 0 {
                text.push(b'\t');
            }
            fs_cell(&rs.rows[r as usize].vals[c as usize], &mut text);
        }
        text.push(b'\n');
    }
    bytes_to_str(&text).unwrap_or_else(|_| Str::lit("<bad>"))
}

pub fn tw_query_tsv(db: &mut Database, sql: &str) -> Result<(Str, Plan), Error> {
    let rs = db.query(sql)?;
    let plan = rs.outcome.plan;
    Ok((tw_format_rows(&rs), plan))
}

pub fn tw_query_params_tsv(
    db: &mut Database,
    sql: &str,
    params: &[OwnedVal],
) -> Result<(Str, Plan), Error> {
    let rs = db.query_params(sql, params)?;
    let plan = rs.outcome.plan;
    Ok((tw_format_rows(&rs), plan))
}

pub fn tw_integrity_ok(db: &mut Database) -> Result<bool, Error> {
    Ok(fs_prepared(db, "PRAGMA integrity_check", &[])? == "ok\n")
}

pub fn tw_open_err(path: &str, scratch: &str) -> Option<Error> {
    match Database::open_writer_trusted(path, scratch) {
        Ok(db) => {
            Database::close(db);
            None
        }
        Err(e) => Some(e),
    }
}

pub fn tw_exec_res(
    db: &mut Database,
    sql: &str,
) -> (Option<i64>, Option<Error>, Option<ConstraintKind>) {
    let (ok, err) = match db.exec(sql) {
        Ok(o) => (Some(o.changes), None),
        Err(e) => (None, Some(e)),
    };
    (ok, err, db.last_constraint_kind())
}

pub fn tw_same_res(
    a: (Option<i64>, Option<Error>, Option<ConstraintKind>),
    b: (Option<i64>, Option<Error>, Option<ConstraintKind>),
) -> bool {
    a.0 == b.0 && a.1 == b.1 && a.2 == b.2
}

pub fn tw_index_root(path: &str, name: &str) -> Result<u32, Error> {
    let p = Pager::open(path)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let s = load_schema(p)?;
    for ix in s.indexes.iter() {
        if name_eq(&ix.name, name) {
            return Ok(ix.root);
        }
    }
    Err(Error::NotFound)
}

pub fn tw_put_empty_idx_interior(img: &mut Vec<u8>, pgno: u32, right_child: u32) {
    let base: u64 = (pgno as u64 - 1) * 512;
    for i in 0u64..12 {
        img[(base + i) as usize] = 0;
    }
    img[base as usize] = PAGE_INTERIOR_INDEX;
    h_put_be16(img, base + 5, 512);
    h_put_be32(img, base + 8, right_child);
}

#[test]
fn trusted_writer_open_modes_persistence_admission_skip_and_header_admit_guards() -> TestResult {
    {
        let _fs = MemRoot::new();

        // Default untrusted constructors keep trusted = false everywhere.
        let ev0 = empty_evidence();
        assert!(!ev0.trusted);
        {
            let dw = Database::open_writer("/tw_def_w.db", "")?;
            let mut dw_scope = Scoped::new(dw, Database::close);
            let dw = &mut *dw_scope;
            assert!(!dw.session.trusted && !dw.session.facts.trusted);
            let _ = dw.exec(
                "CREATE TABLE x(id INTEGER PRIMARY KEY, v TEXT); INSERT INTO x VALUES(1, 'hi');",
            )?;
        }
        {
            let dr = Database::open("/tw_def_w.db")?;
            let mut dr_scope = Scoped::new(dr, Database::close);
            let dr = &mut *dr_scope;
            assert!(!dr.session.trusted && !dr.session.facts.trusted);
        }
        {
            let drw = Database::open_rw("/tw_def_rw.db")?;
            let mut drw_scope = Scoped::new(drw, Database::close);
            let drw = &mut *drw_scope;
            assert!(!drw.session.trusted && !drw.session.facts.trusted);
        }
        {
            let ws = write_session("/tw_def_w.db", "")?;
            let mut ws_scope = Scoped::new(ws, close_session);
            let ws = &mut *ws_scope;
            assert!(!ws.trusted && !ws.facts.trusted);
        }
        // Fresh DB via open_writer_trusted persists across close and standard open.
        {
            let db = Database::open_writer_trusted("/tw_fresh.db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert!(db.session.trusted && db.session.facts.trusted);
            let _ = db.exec(
                "CREATE TABLE items(id INTEGER PRIMARY KEY, k TEXT, n INT);
                 CREATE INDEX ix_k ON items(k);
                 INSERT INTO items VALUES (1, 'alpha', 10), (2, 'beta', 20);",
            )?;
            assert!(tw_integrity_ok(db)?);
        }
        {
            let ro = Database::open("/tw_fresh.db")?;
            let mut ro_scope = Scoped::new(ro, Database::close);
            let ro = &mut *ro_scope;
            assert_eq!(
                &*tw_query_tsv(ro, "SELECT id, k, n FROM items ORDER BY id")?.0,
                "1\talpha\t10\n2\tbeta\t20\n"
            );
            assert!(tw_integrity_ok(ro)?);
        }
        // Reopen existing DB via open_writer_trusted skips the full admission walk.
        fs::write("/tw_basic.db", &test_bytes(&FIXTURE_BASIC))?;
        let untrusted_reqs: u64 = {
            let u = Database::open_writer("/tw_basic.db", "")?;
            let mut u_scope = Scoped::new(u, Database::close);
            let u = &mut *u_scope;
            assert!(!u.session.trusted && u.session.pager.observed.claims > 0);
            u.session.pager.requests
        };
        {
            let t = Database::open_writer_trusted("/tw_basic.db", "")?;
            let mut t_scope = Scoped::new(t, Database::close);
            let t = &mut *t_scope;
            assert!(t.session.trusted && t.session.facts.trusted);
            assert!(matches!(t.session.pager.proof, Proof::Closed(..)));
            assert_eq!(t.session.pager.observed.claims, 0);
            assert!(t.session.pager.requests < untrusted_reqs);
        }
        // Existing DB update persists to standard reader.
        {
            let db = Database::open_writer_trusted("/tw_fresh.db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert!(db.session.trusted && db.session.facts.trusted);
            let _ = db.exec("UPDATE items SET n = 99 WHERE k = 'beta'; INSERT INTO items VALUES (3, 'gamma', 30);")?;
            assert!(tw_integrity_ok(db)?);
        }
        {
            let ro = Database::open("/tw_fresh.db")?;
            let mut ro_scope = Scoped::new(ro, Database::close);
            let ro = &mut *ro_scope;
            assert_eq!(
                &*tw_query_tsv(ro, "SELECT id, k, n FROM items ORDER BY id")?.0,
                "1\talpha\t10\n2\tbeta\t99\n3\tgamma\t30\n"
            );
        }
        // Multi-table WAL DB opens, commits, and reopens cleanly.
        {
            let seed = Database::open_writer("/tw_wal.db", "/")?;
            let mut seed_scope = Scoped::new(seed, Database::close);
            let seed = &mut *seed_scope;
            let _ = seed.exec(
                "PRAGMA journal_mode=WAL;
                 CREATE TABLE a(id INTEGER PRIMARY KEY, k TEXT);
                 CREATE INDEX ix_a ON a(k);
                 CREATE TABLE b(id INTEGER PRIMARY KEY, ref_k TEXT, v INT);
                 CREATE INDEX ix_b ON b(ref_k);
                 INSERT INTO a VALUES (1, 's1');
                 INSERT INTO b VALUES (10, 's1', 5);",
            )?;
        }
        {
            let tw = Database::open_writer_trusted("/tw_wal.db", "/")?;
            let mut tw_scope = Scoped::new(tw, Database::close);
            let tw = &mut *tw_scope;
            assert!(tw.session.trusted && tw.session.facts.trusted);
            let _ = tw.exec(
                "BEGIN;
                 INSERT INTO a VALUES (2, 's2');
                 UPDATE b SET v = 42 WHERE ref_k = 's1';
                 COMMIT;",
            )?;
            assert_eq!(connection_int(tw, "SELECT count(*) FROM a")?, 2);
            assert_eq!(
                connection_int(tw, "SELECT v FROM b WHERE ref_k = 's1'")?,
                42
            );
            assert!(tw_integrity_ok(tw)?);
        }
        {
            let ro = Database::open("/tw_wal.db")?;
            let mut ro_scope = Scoped::new(ro, Database::close);
            let ro = &mut *ro_scope;
            assert_eq!(
                &*tw_query_tsv(ro, "SELECT id, k FROM a ORDER BY id")?.0,
                "1\ts1\n2\ts2\n"
            );
            assert_eq!(
                &*tw_query_tsv(ro, "SELECT id, ref_k, v FROM b ORDER BY id")?.0,
                "10\ts1\t42\n"
            );
            assert!(tw_integrity_ok(ro)?);
        }
        // Refresh after a peer writer commits preserves trusted mode and releases locks.
        if shared_wal_supported() {
            let a = Database::open_writer_trusted("/tw_wal.db", "/")?;
            let mut a_scope = Scoped::new(a, Database::close);
            let a = &mut *a_scope;
            let b = Database::open_writer("/tw_wal.db", "/")?;
            let mut b_scope = Scoped::new(b, Database::close);
            let b = &mut *b_scope;
            let _ = b.exec("INSERT INTO a VALUES (3, 's3');")?;
            assert_eq!(connection_int(a, "SELECT count(*) FROM a")?, 3);
            assert!(a.session.trusted && a.session.facts.trusted);
            assert!(!a.session.pager.read_lock_held && !a.session.pager.tx_write_lock);
        }
        if rollback_dynamic_supported() {
            let a = Database::open_writer_trusted("/tw_fresh.db", "/")?;
            let mut a_scope = Scoped::new(a, Database::close);
            let a = &mut *a_scope;
            let b = Database::open_writer("/tw_fresh.db", "/")?;
            let mut b_scope = Scoped::new(b, Database::close);
            let b = &mut *b_scope;
            let _ = b.exec("INSERT INTO items VALUES (4, 'delta', 40);")?;
            assert_eq!(connection_int(a, "SELECT count(*) FROM items")?, 4);
            assert!(a.session.trusted && a.session.facts.trusted);
            assert!(matches!(a.session.pager.main_lock, MainLock::None));
        }
        // Path, scratch, header, page-size, version, and unsupported-header checks.
        assert!(tw_open_err("/tw_fresh.db", "bad\x00scratch") == Some(Error::Usage));
        let ws_nul = match write_session_trusted("/tw_fresh.db", "bad\x00scratch") {
            Ok(s) => {
                close_session(s);
                None
            }
            Err(e) => Some(e),
        };
        assert!(ws_nul == Some(Error::Usage));
        assert!(tw_open_err("/tw_bad\x00.db", "") == Some(Error::Io));
        let base = fs::read("/tw_fresh.db")?;
        let mut bad_magic = base.clone();
        bad_magic[0] = 0x58;
        fs::write("/tw_bad_magic.db", &bad_magic)?;
        assert!(tw_open_err("/tw_bad_magic.db", "") == Some(Error::InvalidHeader));
        let mut bad_ps = base.clone();
        bad_ps[16] = 0;
        bad_ps[17] = 3;
        fs::write("/tw_bad_ps.db", &bad_ps)?;
        assert!(tw_open_err("/tw_bad_ps.db", "") == Some(Error::InvalidHeader));
        let mut bad_ver = base.clone();
        bad_ver[18] = 1;
        bad_ver[19] = 2;
        fs::write("/tw_bad_ver.db", &bad_ver)?;
        assert!(tw_open_err("/tw_bad_ver.db", "") == Some(Error::InvalidHeader));
        let mut bad_lr = base.clone();
        h_put_be32(&mut bad_lr, 52, 2);
        fs::write("/tw_bad_lr.db", &bad_lr)?;
        assert!(tw_open_err("/tw_bad_lr.db", "") == Some(Error::Unsupported));
        let mut bad_inc = base.clone();
        h_put_be32(&mut bad_inc, 64, 1);
        fs::write("/tw_bad_inc.db", &bad_inc)?;
        assert!(tw_open_err("/tw_bad_inc.db", "") == Some(Error::Unsupported));
        // Direct admit_writer_trusted precondition checks leave facts.trusted false on failure.
        let p = test_pager("/tw_basic.db", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let mut facts = empty_evidence();
        p.lease.access = Access::Reader;
        assert!(matches!(
            admit_writer_trusted(p, &mut facts),
            Err(Error::Corrupt)
        ));
        assert!(!facts.trusted && matches!(p.proof, Proof::Needed));
        p.lease.access = Access::Exclusive;
        p.phase = Phase::Opening;
        assert!(matches!(
            admit_writer_trusted(p, &mut facts),
            Err(Error::Corrupt)
        ));
        assert!(!facts.trusted && matches!(p.proof, Proof::Needed));
        p.phase = Phase::Snapshot;
        p.edits.heads.count = 1;
        assert!(matches!(
            admit_writer_trusted(p, &mut facts),
            Err(Error::Corrupt)
        ));
        assert!(!facts.trusted && matches!(p.proof, Proof::Needed));
        p.edits.heads.count = 0;
        let orig_wv = p.snap.head.header.write_version;
        p.snap.head.header.write_version = if orig_wv == 1 { 2 } else { 1 };
        assert!(matches!(
            admit_writer_trusted(p, &mut facts),
            Err(Error::Unsupported)
        ));
        assert!(!facts.trusted && matches!(p.proof, Proof::Needed));
        p.snap.head.header.write_version = orig_wv;
        admit_writer_trusted(p, &mut facts)?;
        assert!(facts.trusted && matches!(p.proof, Proof::Closed(..)));
        assert!(matches!(
            admit_writer_trusted(p, &mut facts),
            Err(Error::Corrupt)
        ));
        Ok(())
    }
}

#[test]
fn trusted_writer_count_parity_vs_open_writer_and_fast_path_gating() -> TestResult {
    {
        let _fs = MemRoot::new();

        let schema = "PRAGMA page_size=512;
             CREATE TABLE ce(id INTEGER PRIMARY KEY, k INT);
             CREATE INDEX ix_ce ON ce(k);
             CREATE TABLE c(id INTEGER PRIMARY KEY, k INT, u INT, z INT, s TEXT COLLATE NOCASE, t TEXT, a INT, b INT);
             CREATE INDEX ix_ck ON c(k);
             CREATE INDEX ix_cdesc ON c(k DESC);
             CREATE INDEX ix_cs ON c(s);
             CREATE INDEX ix_ct ON c(t);
             CREATE INDEX ix_cab ON c(a, b);
             CREATE INDEX ix_cpart ON c(u) WHERE u > 0;
             INSERT INTO c VALUES
                 (1, 10, 5, 7, 'Alice', '10', 1, 1),
                 (2, 10, 5, 8, 'alice', '010', 1, 2),
                 (3, 20, 0, 7, 'ALICE', '20', 1, 3),
                 (4, NULL, -1, 9, 'bob', '30', 1, 4),
                 (5, NULL, NULL, NULL, 'Carol', NULL, 1, 5),
                 (6, 10, 2, 8, 'dave', '40', 2, 1);
             CREATE TABLE cmulti(id INTEGER PRIMARY KEY, k INT, pad TEXT);
             CREATE INDEX ix_cm ON cmulti(k);";
        let mut ins_m = Str::lit("INSERT INTO cmulti VALUES");
        for i in 1i64..201 {
            if i > 1 {
                ins_m.push_str(",");
            }
            let k = i % 7;
            ins_m.push_str(&Str::from(format!("({i},{k},'pppppppppppppppppppp')")));
        }
        {
            let seed = Database::open_writer("/tw_cnt_seed.db", "")?;
            let mut seed_scope = Scoped::new(seed, Database::close);
            let seed = &mut *seed_scope;
            let _ = seed.exec(schema)?;
            let _ = seed.exec(&ins_m)?;
        }
        let img = fs::read("/tw_cnt_seed.db")?;
        fs::write("/tw_cnt_u.db", &img)?;
        fs::write("/tw_cnt_t.db", &img)?;
        let dbu = Database::open_writer("/tw_cnt_u.db", "")?;
        let mut dbu_scope = Scoped::new(dbu, Database::close);
        let dbu = &mut *dbu_scope;
        let dbt = Database::open_writer_trusted("/tw_cnt_t.db", "")?;
        let mut dbt_scope = Scoped::new(dbt, Database::close);
        let dbt = &mut *dbt_scope;
        let queries = [
            "SELECT count(*) FROM ce",
            "SELECT count(*) FROM ce WHERE k = 1",
            "SELECT count(*) FROM c",
            "SELECT count(*) FROM c NOT INDEXED",
            "SELECT count(*) FROM c WHERE k = 10",
            "SELECT count(*) FROM c WHERE k = 999",
            "SELECT count(*) FROM c INDEXED BY ix_cdesc WHERE k = 10",
            "SELECT count(*) FROM c WHERE z = 7",
            "SELECT count(*) FROM c NOT INDEXED WHERE k = 10",
            "SELECT count(*) FROM c WHERE k = NULL",
            "SELECT count(*) FROM c WHERE k IS NULL",
            "SELECT count(*) FROM c WHERE k = '10'",
            "SELECT count(*) FROM c WHERE k = 10.0",
            "SELECT count(*) FROM c WHERE k = 'nope'",
            "SELECT count(*) FROM c WHERE s = 'alice'",
            "SELECT count(*) FROM c WHERE s = 'ALICE' COLLATE BINARY",
            "SELECT count(*) FROM c WHERE t = 10",
            "SELECT count(*) FROM c WHERE u = 5",
            "SELECT count(*) FROM c WHERE u = -1",
            "SELECT count(*) FROM c WHERE a = 1",
            "SELECT count(*) FROM c WHERE a = 1 AND b = 3",
            "SELECT count(*) FROM c WHERE a = 1 AND b > 2",
            "SELECT count(*) FROM c WHERE a = 1 AND u = 5",
            "SELECT count(*) FROM c WHERE k = 10 HAVING count(*) > 99",
            "SELECT count(*) FROM c WHERE k = 10 HAVING count(*) >= 3",
            "SELECT a, count(*) FROM c WHERE k = 10 GROUP BY a ORDER BY a",
            "SELECT DISTINCT count(*) FROM c WHERE k = 10",
            "SELECT count(*) FROM c WHERE k = 10 LIMIT 0",
            "SELECT count(*) FROM c WHERE k = 10 LIMIT 1",
            "SELECT count(*) FROM c WHERE k = 10 LIMIT 1 OFFSET 1",
            "SELECT count(*) FILTER (WHERE b > 2) FROM c WHERE a = 1",
            "SELECT count(*) + 1 FROM c WHERE k = 10",
            "SELECT count(k) FROM c WHERE a = 1",
            "SELECT count(*) FROM c WHERE k = 10 ORDER BY 1",
            "SELECT count(*) FROM cmulti",
            "SELECT count(*) FROM cmulti WHERE k = 3",
        ];
        for &fp in [1u64, 0u64].iter() {
            let _ = dbu.exec(&Str::from(format!("PRAGMA bsqlite_fast_paths = {fp}")))?;
            let _ = dbt.exec(&Str::from(format!("PRAGMA bsqlite_fast_paths = {fp}")))?;
            for &sql in queries.iter() {
                let (wu, _) = tw_query_tsv(dbu, sql)?;
                let (wt, _) = tw_query_tsv(dbt, sql)?;
                assert_eq!(&*wt, &*wu);
            }
            assert_eq!(
                &*tw_query_params_tsv(
                    dbu,
                    "SELECT count(*) FROM c WHERE k = ?1",
                    &[OwnedVal::Null]
                )?
                .0,
                "0\n"
            );
            assert_eq!(
                &*tw_query_params_tsv(
                    dbt,
                    "SELECT count(*) FROM c WHERE k = ?1",
                    &[OwnedVal::Null]
                )?
                .0,
                "0\n"
            );
            assert_eq!(
                &*tw_query_params_tsv(
                    dbt,
                    "SELECT count(*) FROM c WHERE k = ?1",
                    &[OwnedVal::Int(10)]
                )?
                .0,
                &*tw_query_params_tsv(
                    dbu,
                    "SELECT count(*) FROM c WHERE k = ?1",
                    &[OwnedVal::Int(10)]
                )?
                .0
            );
            assert_eq!(
                &*tw_query_params_tsv(
                    dbt,
                    "SELECT count(*) FROM c WHERE k = ?1",
                    &[OwnedVal::Int(999)]
                )?
                .0,
                &*tw_query_params_tsv(
                    dbu,
                    "SELECT count(*) FROM c WHERE k = ?1",
                    &[OwnedVal::Int(999)]
                )?
                .0
            );
        }
        // Verify trusted fast_paths = 1 hits Plan.CountStar while untrusted does not, and
        // clauses ineligible for is_count_star_eq stay off Plan.CountStar.
        let _ = dbu.exec("PRAGMA bsqlite_fast_paths = 1")?;
        let _ = dbt.exec("PRAGMA bsqlite_fast_paths = 1")?;
        let (_, plan_u) = tw_query_tsv(dbu, "SELECT count(*) FROM c WHERE k = 10")?;
        let (_, plan_t) = tw_query_tsv(dbt, "SELECT count(*) FROM c WHERE k = 10")?;
        assert!(!matches!(plan_u, Plan::CountStar) && matches!(plan_t, Plan::CountStar));
        let (_, plan_comp) = tw_query_tsv(dbt, "SELECT count(*) FROM c WHERE a = 1 AND b = 3")?;
        assert!(matches!(plan_comp, Plan::CountStar));
        let mut out_t = Output::memory();
        let done_t = execute_one(
            &mut dbt.session,
            "SELECT count(*) FROM c WHERE k = 10",
            false,
            &mut out_t,
        )?;
        assert!(
            matches!(done_t.plan, Plan::CountStar)
                && bytes_to_str(&out_t.buf).unwrap_or_default() == "3\n"
        );
        let rejected = [
            "SELECT count(*) FROM c NOT INDEXED WHERE k = 10",
            "SELECT count(*) FROM c WHERE k = NULL",
            "SELECT count(*) FROM c WHERE u = 5",
            "SELECT count(*) FROM c WHERE a = 1 AND b > 2",
            "SELECT count(*) FROM c WHERE a = 1 AND u = 5",
            "SELECT count(*) FROM c WHERE k = 10 HAVING count(*) >= 3",
            "SELECT DISTINCT count(*) FROM c WHERE k = 10",
            "SELECT count(*) FROM c WHERE k = 10 LIMIT 1",
            "SELECT count(*) FROM c WHERE k = 10 LIMIT 1 OFFSET 1",
            "SELECT count(*) FILTER (WHERE b > 2) FROM c WHERE a = 1",
            "SELECT count(*) + 1 FROM c WHERE k = 10",
            "SELECT count(k) FROM c WHERE a = 1",
            "SELECT count(*) FROM c WHERE k = 10 ORDER BY 1",
        ];
        for &sql in rejected.iter() {
            let (_, pt) = tw_query_tsv(dbt, sql)?;
            assert!(!matches!(pt, Plan::CountStar));
        }
        Ok(())
    }
}

#[test]
fn trusted_writer_count_index_cells_and_count_index_eq_bounds_and_error_checks() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut img_cyc = numbered_pages(8)?;
        tw_put_empty_idx_interior(&mut img_cyc, 2, 2);
        tw_put_empty_idx_interior(&mut img_cyc, 3, 4);
        tw_put_empty_idx_interior(&mut img_cyc, 4, 3);
        let tbl_off: u64 = 4 * 512;
        for i in 0u64..8 {
            img_cyc[(tbl_off + i) as usize] = 0;
        }
        img_cyc[tbl_off as usize] = PAGE_LEAF_TABLE;
        h_put_be16(&mut img_cyc, tbl_off + 5, 512);
        tw_put_empty_idx_interior(&mut img_cyc, 6, 99);
        fs::write("/tw_cyc.db", &img_cyc)?;
        {
            let p = test_pager("/tw_cyc.db", 4)?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            for &bad_root in [0u32, 1u32, 2u32, 3u32, 5u32].iter() {
                assert!(matches!(
                    count_index_cells(p, bad_root),
                    Err(Error::Corrupt)
                ));
            }
            assert!(matches!(count_index_cells(p, 99), Err(Error::Truncated)));
            assert!(matches!(count_index_cells(p, 6), Err(Error::Truncated)));
        }
        let mut img_deep = numbered_pages(40)?;
        for pg in 2u32..35 {
            tw_put_empty_idx_interior(&mut img_deep, pg, pg + 1);
        }
        let leaf_off: u64 = 34 * 512;
        for i in 0u64..8 {
            img_deep[(leaf_off + i) as usize] = 0;
        }
        img_deep[leaf_off as usize] = PAGE_LEAF_INDEX;
        h_put_be16(&mut img_deep, leaf_off + 5, 512);
        fs::write("/tw_deep.db", &img_deep)?;
        {
            let p = test_pager("/tw_deep.db", 4)?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            assert!(matches!(count_index_cells(p, 2), Err(Error::Corrupt)));
        }
        {
            let w = Database::open_writer("/tw_eq.db", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("PRAGMA page_size=512; CREATE TABLE s(id INTEGER PRIMARY KEY, k TEXT); CREATE INDEX ixs ON s(k); INSERT INTO s VALUES (1, 'aaa'), (2, 'bbb');")?;
        }
        let s_root = tw_index_root("/tw_eq.db", "ixs")?;
        {
            let p = test_pager("/tw_eq.db", 4)?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            let sp = CompositeSpec {
                eq_count: 0,
                has_range: true,
                like_byte: 0x61,
                eq_keys: [EMPTY_INDEX_KEY; 4],
                eq_affs: [Affinity::None; 4],
                eq_vals: [BoundVal::Lit(Val::Null); 4],
                range_key: EMPTY_INDEX_KEY,
                range_aff: Affinity::None,
                range_lo: None,
                range_hi: None,
            };
            let like_plan = IndexPlan {
                root: s_root,
                arity: 1,
                access: IndexAccess::Composite(sp),
                tail: IndexTail::Rowid,
                unique_eq: false,
                all_stripped: false,
            };
            assert!(matches!(
                count_index_eq(p, &like_plan, b""),
                Err(Error::Unsupported)
            ));
            let e = Edge {
                value: Val::LitText { off: 0, len: 3 },
                inclusive: true,
            };
            let miss_plan = IndexPlan {
                root: s_root,
                arity: 1,
                access: IndexAccess::Bounded(
                    IndexKey {
                        column: 0,
                        coll: Collation::Binary,
                        desc: false,
                    },
                    Affinity::Text,
                    Bounds {
                        lo: Some(e),
                        hi: Some(e),
                        equal: true,
                    },
                ),
                tail: IndexTail::Rowid,
                unique_eq: false,
                all_stripped: false,
            };
            assert_eq!(count_index_eq(p, &miss_plan, b"zzz")?, 0);
            Ok(())
        }
    }
}

#[test]
fn trusted_writer_dml_parity_across_secondary_indexes_affinity_desc_subqueries_and_constraints()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let schema = "CREATE TABLE t(id INTEGER PRIMARY KEY, u TEXT UNIQUE, k INT, s TEXT COLLATE NOCASE, a INT, b INT, v INT);
             CREATE INDEX ix_k ON t(k);
             CREATE INDEX ix_s ON t(s);
             CREATE INDEX ix_ab ON t(a, b);
             INSERT INTO t VALUES
                 (1, 'u1', 10, 'Alice', 1, 2, 0),
                 (2, 'u2', 10, 'alice', 1, 1, 0),
                 (3, 'u3', 20, 'bob', 2, 5, 0),
                 (4, '123', 20, 'Carol', 2, 9, 0),
                 (5, 'u5', NULL, 'ALICE', 1, 3, 0);
             CREATE TABLE td(id INTEGER PRIMARY KEY, s TEXT, k INT, v INT);
             CREATE INDEX ix_ds ON td(s DESC);
             CREATE INDEX ix_dk ON td(k DESC);
             INSERT INTO td VALUES (1, 'alpha', 1, 0), (2, 'beta', 2, 0), (3, 'beta', 3, 0), (4, 'gamma', 2, 0);
             CREATE TABLE wr(pk INT PRIMARY KEY, k TEXT, v INT) WITHOUT ROWID;
             CREATE INDEX ix_wrk ON wr(k);
             INSERT INTO wr VALUES (1, 'p1', 0), (2, 'p2', 0), (3, 'p1', 0);
             CREATE TABLE ref_ids(x INT);
             INSERT INTO ref_ids VALUES (2), (3), (5), (42);";
        {
            let seed = Database::open_writer("/tw_dml_seed.db", "")?;
            let mut seed_scope = Scoped::new(seed, Database::close);
            let seed = &mut *seed_scope;
            let _ = seed.exec(schema)?;
        }
        let img = fs::read("/tw_dml_seed.db")?;
        fs::write("/tw_dml_u.db", &img)?;
        fs::write("/tw_dml_t.db", &img)?;
        let dbu = Database::open_writer("/tw_dml_u.db", "")?;
        let mut dbu_scope = Scoped::new(dbu, Database::close);
        let dbu = &mut *dbu_scope;
        let dbt = Database::open_writer_trusted("/tw_dml_t.db", "")?;
        let mut dbt_scope = Scoped::new(dbt, Database::close);
        let dbt = &mut *dbt_scope;
        // Trusted DML uses bounded secondary-index seeks on matching equality predicates.
        assert!(matches!(
            mt_dml_proof(&mut dbt.session, "DELETE FROM t WHERE u = 'u2'")?,
            SearchProof::Bounded(_, 1)
        ));
        assert!(matches!(
            mt_dml_proof(&mut dbt.session, "DELETE FROM t WHERE k = 10")?,
            SearchProof::Bounded(_, 2)
        ));
        assert!(matches!(
            mt_dml_proof(&mut dbt.session, "DELETE FROM t WHERE s = 'alice'")?,
            SearchProof::Bounded(_, 3)
        ));
        assert!(matches!(
            mt_dml_proof(&mut dbt.session, "DELETE FROM t WHERE a = 1")?,
            SearchProof::Bounded(_, 3)
        ));
        assert!(matches!(
            mt_dml_proof(&mut dbt.session, "DELETE FROM td WHERE s = 'beta'")?,
            SearchProof::Bounded(_, 2)
        ));
        let steps = [
            "UPDATE t SET v = v + 1 WHERE u = 'u2'",
            "UPDATE t SET v = v + 10 WHERE k = 10",
            "UPDATE t SET v = v + 100 WHERE s = 'ALICE'",
            "UPDATE t SET v = v + 1000 WHERE a = 1",
            "UPDATE t SET v = v + 2 WHERE a = 1 AND b = 2",
            "UPDATE t SET v = v + 3 WHERE k = '10'",
            "UPDATE t SET v = v + 4 WHERE k = 1.5",
            "UPDATE t SET v = v + 5 WHERE k = 20.0",
            "UPDATE t SET v = v + 6 WHERE k = NULL",
            "UPDATE t SET v = v + 7 WHERE k = 'abc'",
            "UPDATE t SET v = v + 8 WHERE u = 123",
            "UPDATE td SET v = v + 5 WHERE s = 'beta'",
            "DELETE FROM td WHERE k = 2",
            "UPDATE wr SET v = 99 WHERE k = 'p1'",
            "UPDATE t SET v = v + 7 WHERE k = 20 AND id IN (SELECT x FROM ref_ids)",
            "DELETE FROM t WHERE a = 2 AND EXISTS (SELECT 1 FROM ref_ids WHERE ref_ids.x = t.b)",
            "UPDATE t SET v = (SELECT max(x) FROM ref_ids) WHERE u = 'u1'",
            "INSERT INTO t VALUES (6, 'u6', 'abc', 'dave', 3, 1, 0)",
            "UPDATE t SET v = v + 1 WHERE k = 10",
            "UPDATE t SET v = v + 9 WHERE k = 'abc'",
            "DELETE FROM t WHERE k = 10",
            "INSERT INTO t VALUES (7, 'u5', 30, 'erin', 3, 2, 0)",
            "UPDATE t SET u = 'u6' WHERE id = 5",
            "INSERT INTO t VALUES (6, 'u9', 30, 'frank', 3, 3, 0)",
            "INSERT INTO t VALUES (8, 'u8', 30, 'grace', 3, 4, 0)",
        ];
        for &sql in steps.iter() {
            let ru = tw_exec_res(dbu, sql);
            let rt = tw_exec_res(dbt, sql);
            assert!(tw_same_res(ru, rt));
        }
        assert_eq!(
            &*tw_query_tsv(dbu, "SELECT id, u, k, s, a, b, v FROM t ORDER BY id")?.0,
            &*tw_query_tsv(dbt, "SELECT id, u, k, s, a, b, v FROM t ORDER BY id")?.0
        );
        assert_eq!(
            &*tw_query_tsv(dbu, "SELECT id, s, k, v FROM td ORDER BY id")?.0,
            &*tw_query_tsv(dbt, "SELECT id, s, k, v FROM td ORDER BY id")?.0
        );
        assert_eq!(
            &*tw_query_tsv(dbu, "SELECT pk, k, v FROM wr ORDER BY pk")?.0,
            &*tw_query_tsv(dbt, "SELECT pk, k, v FROM wr ORDER BY pk")?.0
        );
        // After storing TEXT 'abc' in INT column k, mixed-affinity guard falls back safely to primary.
        assert!(matches!(
            mt_dml_proof(&mut dbt.session, "DELETE FROM t WHERE k = 10")?,
            SearchProof::Primary
        ));
        assert!(matches!(
            mt_dml_proof(&mut dbt.session, "DELETE FROM t WHERE u = 'u8'")?,
            SearchProof::Bounded(_, 1)
        ));
        let u_err = tw_exec_res(dbt, "INSERT INTO t VALUES (9, 'u8', 1, 'x', 1, 1, 0)");
        assert!(u_err.1 == Some(Error::Constraint) && u_err.2 == Some(ConstraintKind::Unique));
        let pk_err = tw_exec_res(dbt, "INSERT INTO t VALUES (8, 'u88', 1, 'x', 1, 1, 0)");
        assert!(
            pk_err.1 == Some(Error::Constraint) && pk_err.2 == Some(ConstraintKind::PrimaryKey)
        );
        assert!(tw_integrity_ok(dbt)?);
        Ok(())
    }
}

#[test]
fn trusted_writer_fk_parity_across_actions_multi_column_self_referencing_and_constraintkind()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let schema = "CREATE TABLE p(id INTEGER PRIMARY KEY, code TEXT UNIQUE);
             CREATE TABLE c_cas(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id) ON DELETE CASCADE ON UPDATE CASCADE, pcode TEXT REFERENCES p(code));
             CREATE INDEX ix_cc_pid ON c_cas(pid);
             CREATE INDEX ix_cc_pc ON c_cas(pcode);
             CREATE TABLE c_null(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id) ON DELETE SET NULL);
             CREATE INDEX ix_cn_pid ON c_null(pid);
             CREATE TABLE c_def(id INTEGER PRIMARY KEY, pid INT DEFAULT 0 REFERENCES p(id) ON DELETE SET DEFAULT);
             CREATE INDEX ix_cd_pid ON c_def(pid);
             CREATE TABLE c_res(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id) ON DELETE RESTRICT);
             CREATE INDEX ix_cr_pid ON c_res(pid);
             CREATE TABLE c_noa(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id) ON DELETE NO ACTION);
             CREATE INDEX ix_cna_pid ON c_noa(pid);
             CREATE TABLE mp(a INT, b INT, PRIMARY KEY(a, b));
             CREATE TABLE mc(id INTEGER PRIMARY KEY, a INT, b INT, FOREIGN KEY(a, b) REFERENCES mp(a, b) ON DELETE CASCADE);
             CREATE INDEX ix_mc_a ON mc(a);
             CREATE TABLE node(id INTEGER PRIMARY KEY, pid INT REFERENCES node(id) ON DELETE CASCADE ON UPDATE CASCADE);
             CREATE INDEX ix_node_pid ON node(pid);
             INSERT INTO p VALUES (0, 'p0'), (1, 'p1'), (2, 'p2'), (3, 'p3'), (4, 'p4'), (5, 'p5');
             INSERT INTO c_cas VALUES (1, 1, 'p0'), (2, 2, 'p0'), (3, 1, NULL);
             INSERT INTO c_null VALUES (1, 1), (2, 2);
             INSERT INTO c_def VALUES (1, 1), (2, 2);
             INSERT INTO c_res VALUES (1, 3);
             INSERT INTO c_noa VALUES (1, 4);
             INSERT INTO mp VALUES (1, 1), (1, 2), (2, 1);
             INSERT INTO mc VALUES (1, 1, 1), (2, 1, 2), (3, 1, NULL), (4, 2, 1);
             INSERT INTO node VALUES (1, NULL), (2, 1), (3, 2), (4, 4);";
        {
            let seed = Database::open_writer("/tw_fk_seed.db", "")?;
            let mut seed_scope = Scoped::new(seed, Database::close);
            let seed = &mut *seed_scope;
            let _ = seed.exec(schema)?;
        }
        let img = fs::read("/tw_fk_seed.db")?;
        fs::write("/tw_fk_u.db", &img)?;
        fs::write("/tw_fk_t.db", &img)?;
        let dbu = Database::open_writer("/tw_fk_u.db", "")?;
        let mut dbu_scope = Scoped::new(dbu, Database::close);
        let dbu = &mut *dbu_scope;
        let dbt = Database::open_writer_trusted("/tw_fk_t.db", "")?;
        let mut dbt_scope = Scoped::new(dbt, Database::close);
        let dbt = &mut *dbt_scope;
        let _ = dbu.exec("PRAGMA foreign_keys = ON")?;
        let _ = dbt.exec("PRAGMA foreign_keys = ON")?;
        let steps = [
            "INSERT INTO c_cas VALUES (9, 5, 'missing_code')",
            "INSERT INTO c_cas VALUES (10, 5, 'p5')",
            "DELETE FROM p WHERE id = 3",
            "DELETE FROM p WHERE id = 4",
            "UPDATE p SET id = 11 WHERE id = 1",
            "DELETE FROM p WHERE id = 2",
            "DELETE FROM mp WHERE a = 1 AND b = 1",
            "UPDATE node SET id = 10 WHERE id = 1",
            "UPDATE node SET id = 40 WHERE id = 4",
            "UPDATE node SET id = 20, pid = 10 WHERE id = 10",
            "DELETE FROM node WHERE id = 40",
            "DELETE FROM node WHERE id = 20",
        ];
        for &sql in steps.iter() {
            let ru = tw_exec_res(dbu, sql);
            let rt = tw_exec_res(dbt, sql);
            assert!(tw_same_res(ru, rt));
        }
        let fk_ins = tw_exec_res(dbt, "INSERT INTO c_cas VALUES (99, 5, 'nope')");
        assert!(
            fk_ins.1 == Some(Error::Constraint) && fk_ins.2 == Some(ConstraintKind::ForeignKey)
        );
        let fk_res = tw_exec_res(dbt, "DELETE FROM p WHERE id = 3");
        assert!(
            fk_res.1 == Some(Error::Constraint) && fk_res.2 == Some(ConstraintKind::ForeignKey)
        );
        let fk_noa = tw_exec_res(dbt, "DELETE FROM p WHERE id = 4");
        assert!(
            fk_noa.1 == Some(Error::Constraint) && fk_noa.2 == Some(ConstraintKind::ForeignKey)
        );
        for &tbl in [
            "SELECT id, code FROM p ORDER BY id",
            "SELECT id, pid, pcode FROM c_cas ORDER BY id",
            "SELECT id, pid FROM c_null ORDER BY id",
            "SELECT id, pid FROM c_def ORDER BY id",
            "SELECT id, a, b FROM mc ORDER BY id",
            "SELECT id, pid FROM node ORDER BY id",
        ]
        .iter()
        {
            assert_eq!(&*tw_query_tsv(dbu, tbl)?.0, &*tw_query_tsv(dbt, tbl)?.0);
        }
        assert!(tw_integrity_ok(dbt)?);
        Ok(())
    }
}

#[test]
fn trusted_writer_fk_actions_on_unordered_secondary_index_preserve_primary_key_order() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let schema = "CREATE TABLE p(id INTEGER PRIMARY KEY);
             CREATE TABLE c(id INTEGER PRIMARY KEY, pid INTEGER REFERENCES p(id) ON DELETE CASCADE, k INTEGER);
             CREATE INDEX ix_c_pid_k ON c(pid, k);
             CREATE TABLE log(id INTEGER PRIMARY KEY);
             CREATE TRIGGER tr_c_del AFTER DELETE ON c BEGIN
                 DELETE FROM log WHERE id = OLD.id + 1;
                 INSERT INTO log VALUES (OLD.id);
             END;
             INSERT INTO p VALUES (1);
             INSERT INTO c VALUES (1, 1, 2), (2, 1, 1);
             INSERT INTO log VALUES (2);

             CREATE TABLE node(id INTEGER PRIMARY KEY, pid INTEGER REFERENCES node(id) ON UPDATE CASCADE ON DELETE CASCADE, k INTEGER);
             CREATE INDEX ix_node_pid_k ON node(pid, k);
             CREATE TABLE nlog(seq INTEGER PRIMARY KEY, op TEXT, old_id INTEGER, new_id INTEGER, old_pid INTEGER, new_pid INTEGER);
             CREATE TRIGGER tr_node_upd AFTER UPDATE ON node BEGIN
                 INSERT INTO nlog(op, old_id, new_id, old_pid, new_pid) VALUES ('u', OLD.id, NEW.id, OLD.pid, NEW.pid);
             END;
             CREATE TRIGGER tr_node_del AFTER DELETE ON node BEGIN
                 INSERT INTO nlog(op, old_id, new_id, old_pid, new_pid) VALUES ('d', OLD.id, NULL, OLD.pid, NULL);
             END;
             INSERT INTO node VALUES (1, 2, 30), (2, 2, 10), (3, 2, 20), (5, 10, 20), (10, NULL, 99), (15, 10, 10);

             CREATE TABLE wp(id TEXT PRIMARY KEY) WITHOUT ROWID;
             CREATE TABLE wc(id TEXT PRIMARY KEY, pid TEXT REFERENCES wp(id) ON DELETE CASCADE, k INTEGER) WITHOUT ROWID;
             CREATE INDEX ix_wc_pid_k ON wc(pid, k);
             CREATE TABLE wlog(seq INTEGER PRIMARY KEY, id TEXT);
             CREATE TRIGGER tr_wc_del AFTER DELETE ON wc BEGIN
                 INSERT INTO wlog(id) VALUES (OLD.id);
             END;
             INSERT INTO wp VALUES ('p1');
             INSERT INTO wc VALUES ('a', 'p1', 3), ('b', 'p1', 1), ('c', 'p1', 2);";
        {
            let seed = Database::open_writer("/tw_fko_seed.db", "")?;
            let mut seed_scope = Scoped::new(seed, Database::close);
            let seed = &mut *seed_scope;
            let _ = seed.exec(schema)?;
        }
        let img = fs::read("/tw_fko_seed.db")?;
        fs::write("/tw_fko_u.db", &img)?;
        fs::write("/tw_fko_t.db", &img)?;
        let dbu = Database::open_writer("/tw_fko_u.db", "")?;
        let mut dbu_scope = Scoped::new(dbu, Database::close);
        let dbu = &mut *dbu_scope;
        let dbt = Database::open_writer_trusted("/tw_fko_t.db", "")?;
        let mut dbt_scope = Scoped::new(dbt, Database::close);
        let dbt = &mut *dbt_scope;
        let _ = dbu.exec("PRAGMA foreign_keys = ON")?;
        let _ = dbt.exec("PRAGMA foreign_keys = ON")?;
        // Composite index visits (2,1,1) before (1,1,2); primary order visits 1 then 2 so log(2) does not collide.
        let r_del_u = tw_exec_res(dbu, "DELETE FROM p WHERE id = 1");
        let r_del_t = tw_exec_res(dbt, "DELETE FROM p WHERE id = 1");
        assert!(matches!(r_del_u.1, None) && tw_same_res(r_del_u, r_del_t));
        assert_eq!(connection_int(dbt, "SELECT count(*) FROM p")?, 0);
        assert_eq!(connection_int(dbt, "SELECT count(*) FROM c")?, 0);
        assert_eq!(
            &*tw_query_tsv(dbt, "SELECT id FROM log ORDER BY id")?.0,
            "1\n2\n"
        );
        // Self-referencing updates place the moved row at its original locator, and delete skips it.
        for &sql in [
            "UPDATE node SET id = 20 WHERE id = 2",
            "UPDATE node SET id = 4, pid = 10 WHERE id = 10",
            "DELETE FROM node WHERE id = 20",
            "DELETE FROM wp WHERE id = 'p1'",
        ]
        .iter()
        {
            let ru = tw_exec_res(dbu, sql);
            let rt = tw_exec_res(dbt, sql);
            assert!(matches!(ru.1, None) && tw_same_res(ru, rt));
        }
        let nlog_q = "SELECT op, old_id, coalesce(new_id, -1), coalesce(old_pid, -1), coalesce(new_pid, -1) FROM nlog ORDER BY seq";
        let want_nlog = "u\t1\t1\t2\t20\nu\t20\t20\t2\t20\nu\t3\t3\t2\t20\nu\t2\t20\t2\t2\nu\t5\t5\t10\t4\nu\t4\t4\t10\t4\nu\t15\t15\t10\t4\nu\t10\t4\t-1\t10\nd\t1\t-1\t20\t-1\nd\t3\t-1\t20\t-1\nd\t20\t-1\t20\t-1\n";
        assert_eq!(&*tw_query_tsv(dbu, nlog_q)?.0, &*want_nlog);
        assert_eq!(&*tw_query_tsv(dbt, nlog_q)?.0, &*want_nlog);
        assert_eq!(
            &*tw_query_tsv(dbt, "SELECT id, pid FROM node ORDER BY id")?.0,
            "4\t4\n5\t4\n15\t4\n"
        );
        assert_eq!(
            &*tw_query_tsv(dbt, "SELECT id FROM wlog ORDER BY seq")?.0,
            "a\nb\nc\n"
        );
        assert!(tw_integrity_ok(dbt)?);
        Ok(())
    }
}

#[test]
fn trusted_writer_schema_changes_and_vacuum_preserve_trusted_mode_and_index_accuracy() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer_trusted("/tw_ddl.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "CREATE TABLE t(id INTEGER PRIMARY KEY, k INT, name TEXT);
             INSERT INTO t VALUES (1, 10, 'a'), (2, 10, 'b'), (3, 20, 'c');",
        )?;
        let _ = db.exec("CREATE INDEX ix_k ON t(k);")?;
        assert!(db.session.trusted && db.session.facts.trusted);
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 3);
        let (cnt_k, plan_k) = tw_query_tsv(db, "SELECT count(*) FROM t WHERE k = 10")?;
        assert!(cnt_k == "2\n" && matches!(plan_k, Plan::CountStar));
        let _ = db.exec("ALTER TABLE t ADD COLUMN tag TEXT DEFAULT 'x';")?;
        assert!(db.session.trusted && db.session.facts.trusted);
        let _ = db.exec("CREATE INDEX ix_tag ON t(tag); UPDATE t SET tag = 'y' WHERE k = 10;")?;
        assert!(db.session.trusted && db.session.facts.trusted);
        assert_eq!(
            connection_int(db, "SELECT count(*) FROM t WHERE tag = 'y'")?,
            2
        );
        let _ = db.exec("REINDEX ix_k; REINDEX;")?;
        assert!(db.session.trusted && db.session.facts.trusted);
        assert_eq!(
            connection_int(db, "SELECT count(*) FROM t WHERE k = 10")?,
            2
        );
        let _ = db.exec("DROP INDEX ix_k;")?;
        assert!(db.session.trusted && db.session.facts.trusted);
        let _ = db.exec("DELETE FROM t WHERE k = 20;")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 2);
        let _ = db.exec("VACUUM;")?;
        assert!(db.session.trusted && db.session.facts.trusted);
        assert_eq!(
            connection_int(db, "SELECT count(*) FROM t WHERE tag = 'y'")?,
            2
        );
        assert!(tw_integrity_ok(db)?);
        Ok(())
    }
}

#[test]
fn trusted_writer_untrusted_open_and_open_writer_never_use_stale_or_short_secondary_index_for_count()
-> TestResult {
    {
        let _fs = MemRoot::new();

        // Stale secondary index: table row 1 changed from 'ztag1' to 'ztag9', index still has 2 'ztag1' entries.
        {
            let w = Database::open_writer("/tw_stale.db", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("CREATE TABLE cs(id INTEGER PRIMARY KEY, k TEXT, tag INT); CREATE INDEX ixcs ON cs(k); INSERT INTO cs VALUES (1, 'ztag1', 77), (2, 'ztag1', 88), (3, 'ztag2', 99);")?;
        }
        let cs_root = jp_table_root("/tw_stale.db", "cs")?;
        let mut cs_img = fs::read("/tw_stale.db")?;
        let mut cs_leaves: Vec<u32> = Vec::new();
        jp_collect_table_leaves(&cs_img, cs_root, &mut cs_leaves)?;
        assert_eq!(
            jp_patch_in_pages(
                &mut cs_img,
                &cs_leaves,
                &[0x7a, 0x74, 0x61, 0x67, 0x31, 77],
                4,
                0x39
            ),
            1
        );
        fs::write("/tw_stale.db", &cs_img)?;
        for &as_writer in [false, true].iter() {
            let h = if as_writer {
                Database::open_writer("/tw_stale.db", "")?
            } else {
                Database::open("/tw_stale.db")?
            };
            let mut h_scope = Scoped::new(h, Database::close);
            let h = &mut *h_scope;
            assert!(!h.session.trusted && !h.session.facts.trusted);
            for &fp in [1u64, 0u64].iter() {
                let _ = h.exec(&Str::from(format!("PRAGMA bsqlite_fast_paths = {fp}")))?;
                assert_eq!(
                    connection_int(h, "SELECT count(*) FROM cs WHERE k = 'ztag1'")?,
                    1
                );
                assert_eq!(connection_int(h, "SELECT count(*) FROM cs")?, 3);
            }
        }
        // Short secondary index: table has 3 rows, index only has 1 entry.
        {
            let w = Database::open_writer("/tw_short.db", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("PRAGMA page_size=512; CREATE TABLE cm(id INTEGER PRIMARY KEY, k INT); CREATE INDEX ixcm ON cm(k); INSERT INTO cm VALUES (1, 10), (2, 20), (3, 30);")?;
        }
        let cm_root = tw_index_root("/tw_short.db", "ixcm")?;
        let cm_base = fs::read("/tw_short.db")?;
        let mut cm_short = cm_base.clone();
        let short_rows: Vec<WriteRow> = vec![WriteRow {
            id: 1,
            vals: vec![OwnedVal::Int(10)],
        }];
        pack_tree(
            &mut cm_short,
            512,
            cm_root,
            PayloadKind::Index,
            &short_rows,
            &Vec::new(),
            &vec![0, -2],
        )?;
        fs::write("/tw_short.db", &cm_short)?;
        for &as_writer in [false, true].iter() {
            let h = if as_writer {
                Database::open_writer("/tw_short.db", "")?
            } else {
                Database::open("/tw_short.db")?
            };
            let mut h_scope = Scoped::new(h, Database::close);
            let h = &mut *h_scope;
            assert!(!h.session.trusted && !h.session.facts.trusted);
            for &fp in [1u64, 0u64].iter() {
                let _ = h.exec(&Str::from(format!("PRAGMA bsqlite_fast_paths = {fp}")))?;
                assert_eq!(connection_int(h, "SELECT count(*) FROM cm")?, 3);
            }
        }
        // Contrast: open_writer_trusted trusts the index when fast_paths = 1 (caller-vouched contract).
        {
            let ts = Database::open_writer_trusted("/tw_short.db", "")?;
            let mut ts_scope = Scoped::new(ts, Database::close);
            let ts = &mut *ts_scope;
            assert_eq!(connection_int(ts, "SELECT count(*) FROM cm")?, 1);
            assert_eq!(
                connection_int(ts, "SELECT count(*) FROM cm NOT INDEXED")?,
                3
            );
        }
        {
            let te = Database::open_writer_trusted("/tw_stale.db", "")?;
            let mut te_scope = Scoped::new(te, Database::close);
            let te = &mut *te_scope;
            let (cnt, plan) = tw_query_tsv(te, "SELECT count(*) FROM cs WHERE k = 'ztag1'")?;
            assert!(cnt == "2\n" && matches!(plan, Plan::CountStar));
            Ok(())
        }
    }
}

pub fn tw_query_unsupported(db: &mut Database, sql: &str, params: &[OwnedVal]) -> bool {
    match db.query_params(sql, params) {
        Ok(_) => false,
        Err(e) => matches!(e, Error::Unsupported),
    }
}

#[test]
fn partial_index_qualified_predicate_update_maintenance_and_implied_indexed_by() -> TestResult {
    {
        let _fs = MemRoot::new();

        for &fk_on in [false, true].iter() {
            let p = if fk_on {
                "/tw_part_fk.db"
            } else {
                "/tw_part_nofk.db"
            };
            {
                let db = Database::open_writer_trusted(p, "")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                let fk_sql = if fk_on {
                    "PRAGMA foreign_keys = ON;"
                } else {
                    "PRAGMA foreign_keys = OFF;"
                };
                let _ = db.exec(&Str::from(format!(
                    "PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; {fk_sql}"
                )))?;
                let _ = db.exec("CREATE TABLE project (id TEXT PRIMARY KEY);")?;
                let _ = db.exec("CREATE TABLE session_v2 (id TEXT PRIMARY KEY, project_id TEXT NOT NULL, time_updated INTEGER NOT NULL, time_suspended INTEGER, revert TEXT, doorbell INTEGER DEFAULT 0 NOT NULL, FOREIGN KEY (project_id) REFERENCES project(id) ON DELETE CASCADE);")?;
                let _ = db.exec("CREATE INDEX IF NOT EXISTS session_v2_doorbell_idx ON session_v2 (id) WHERE `session_v2`.`doorbell` = 1;")?;
                let _ = db.exec("CREATE INDEX IF NOT EXISTS session_v2_time_suspended_idx ON session_v2 (time_suspended) WHERE `session_v2`.`time_suspended` IS NOT NULL;")?;
                let _ = db.exec("INSERT INTO project (id) VALUES ('p1');")?;
                let _ = db.exec("INSERT INTO session_v2 (id, project_id, time_updated, time_suspended, revert, doorbell) VALUES ('s1', 'p1', 10, NULL, NULL, 0), ('s2', 'p1', 10, NULL, NULL, 1), ('s3', 'p1', 10, 99, NULL, 1), ('s4', 'p1', 10, NULL, 'r', 1);")?;
                // UPDATE 0 -> 1 stays visible through both unhinted and INDEXED BY queries,
                // covering both the `.Selected` (FK off) and `.All` (FK on) write paths.
                let _ = db.exec_params(
                    "UPDATE session_v2 SET doorbell = 1, time_updated = time_updated WHERE id = ?",
                    &[OwnedVal::Text("s1".as_bytes().to_vec())],
                )?;
                let ring_hint = "SELECT id FROM session_v2 INDEXED BY session_v2_doorbell_idx WHERE doorbell = 1 AND time_suspended IS NULL AND revert IS NULL ORDER BY id";
                let (h1, hp1) = tw_query_tsv(db, ring_hint)?;
                assert!(h1 == "s1\ns2\n" && matches!(hp1, Plan::IndexScan));
                let (u1, up1) = tw_query_tsv(
                    db,
                    "SELECT id FROM session_v2 WHERE doorbell = 1 AND time_suspended IS NULL AND revert IS NULL ORDER BY id",
                )?;
                assert!(u1 == "s1\ns2\n" && !matches!(up1, Plan::IndexScan));
                // Flipped literal and aliased/qualified column also imply the predicate; IS NOT NULL matches too.
                let (hf, hfp) = tw_query_tsv(
                    db,
                    "SELECT s.id FROM session_v2 AS s INDEXED BY session_v2_doorbell_idx WHERE 1 = s.doorbell AND s.time_suspended IS NULL AND s.revert IS NULL ORDER BY s.id",
                )?;
                assert!(hf == "s1\ns2\n" && matches!(hfp, Plan::IndexScan));
                let (hs, hsp) = tw_query_tsv(
                    db,
                    "SELECT id FROM session_v2 INDEXED BY session_v2_time_suspended_idx WHERE time_suspended IS NOT NULL",
                )?;
                assert!(hs == "s3\n" && matches!(hsp, Plan::IndexScan));
                // Leading key narrowing still works alongside the implied partial predicate.
                let (hk, hkp) = tw_query_tsv(
                    db,
                    "SELECT id FROM session_v2 INDEXED BY session_v2_doorbell_idx WHERE doorbell = 1 AND id = 's1'",
                )?;
                assert!(hk == "s1\n" && matches!(hkp, Plan::IndexEq));
                assert!(tw_integrity_ok(db)?);
                // UPDATE 1 -> 0 removes the entry from the partial index.
                let _ = db.exec_params("UPDATE session_v2 SET doorbell = 0, time_updated = time_updated WHERE id = ? AND doorbell = 1 AND revert IS NULL", &[OwnedVal::Text("s2".as_bytes().to_vec())])?;
                let (h2, _) = tw_query_tsv(db, ring_hint)?;
                assert_eq!(&*h2, "s1\n");
                assert!(tw_integrity_ok(db)?);
            }
            let root = tw_index_root(p, "session_v2_doorbell_idx")?;
            let pg = Pager::open(p)?;
            let mut pg_scope = Scoped::new(pg, Pager::close);
            let pg = &mut *pg_scope;
            // s1, s3, s4 have doorbell = 1 (s2 was flipped back to 0).
            assert_eq!(count_index_cells(pg, root)?, 3);
            let db2 = Database::open_writer(p, "")?;
            let mut db2_scope = Scoped::new(db2, Database::close);
            let db2 = &mut *db2_scope;
            assert!(tw_integrity_ok(db2)?);
            let (h3, hp3) = tw_query_tsv(
                db2,
                "SELECT id FROM session_v2 INDEXED BY session_v2_doorbell_idx WHERE doorbell = 1 ORDER BY id",
            )?;
            assert!(h3 == "s1\ns3\ns4\n" && matches!(hp3, Plan::IndexScan));
        }
        Ok(())
    }
}

#[test]
fn partial_index_indexed_by_reordered_conjuncts_prepared_params_without_rowid_and_fail_closed_gates()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer_trusted("/tw_part_gates.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t (id INTEGER PRIMARY KEY, a INT, b INT, s TEXT COLLATE NOCASE, ts TEXT);
             CREATE INDEX ix_ab ON t (id) WHERE `t`.`a` = 1 AND b = 2;
             CREATE INDEX ix_a ON t (a) WHERE a = 1;
             CREATE INDEX ix_s ON t (id) WHERE s = 'active';
             CREATE INDEX ix_s_ep ON t (id) WHERE ((s = 'active') || 'a') = '1A';
             CREATE INDEX ix_s_ep_nc ON t (id) WHERE ((s COLLATE NOCASE = 'active') || 'a') = '1A';
             CREATE INDEX ix_d ON t (id) WHERE date(ts) = '2026-01-01';
             CREATE INDEX ix_gt ON t (id) WHERE a > 0;
             INSERT INTO t VALUES (1, 1, 2, 'Active', '2026-01-01'), (2, 1, 3, 'active', '2026-01-02'), (3, 0, 2, 'idle', '2026-01-01');
             CREATE TABLE wr (k TEXT PRIMARY KEY, v INT) WITHOUT ROWID;
             CREATE INDEX ix_wr ON wr (v) WHERE v = 1;
             INSERT INTO wr VALUES ('a', 1), ('b', 2);")?;
        // Reordered compound predicate conjuncts match; partial subset or OR fails closed.
        let (ab, abp) = tw_query_tsv(
            db,
            "SELECT id FROM t INDEXED BY ix_ab WHERE b = 2 AND a = 1",
        )?;
        assert!(ab == "1\n" && matches!(abp, Plan::IndexScan));
        assert!(tw_query_unsupported(
            db,
            "SELECT id FROM t INDEXED BY ix_ab",
            &[]
        ));
        assert!(tw_query_unsupported(
            db,
            "SELECT id FROM t INDEXED BY ix_ab WHERE a = 1",
            &[]
        ));
        assert!(tw_query_unsupported(
            db,
            "SELECT id FROM t INDEXED BY ix_a WHERE a = 1 OR b = 2",
            &[]
        ));
        // Arithmetic implication (a = 1 -> a > 0), mismatched literal type, collation override, and Date() fail closed.
        assert!(tw_query_unsupported(
            db,
            "SELECT id FROM t INDEXED BY ix_gt WHERE a = 1",
            &[]
        ));
        assert!(tw_query_unsupported(
            db,
            "SELECT id FROM t INDEXED BY ix_a WHERE a = '1'",
            &[]
        ));
        assert!(tw_query_unsupported(
            db,
            "SELECT id FROM t INDEXED BY ix_s WHERE s = 'active' COLLATE BINARY",
            &[]
        ));
        assert!(tw_query_unsupported(
            db,
            "SELECT id FROM t INDEXED BY ix_s WHERE s COLLATE NOCASE = 'active'",
            &[]
        ));
        let (sm, smp) = tw_query_tsv(
            db,
            "SELECT id FROM t INDEXED BY ix_s WHERE s = 'active' ORDER BY id",
        )?;
        assert!(sm == "1\n2\n" && matches!(smp, Plan::IndexScan));
        // Folded CmpCol must still match retained EP_Collate facts so explicit COLLATE cannot propagate past the fold.
        let (epu, _) = tw_query_tsv(
            db,
            "SELECT id FROM t WHERE ((s COLLATE NOCASE = 'active') || 'a') = '1A' ORDER BY id",
        )?;
        assert_eq!(&*epu, "1\n2\n");
        assert!(tw_query_unsupported(
            db,
            "SELECT id FROM t INDEXED BY ix_s_ep WHERE ((s COLLATE NOCASE = 'active') || 'a') = '1A'",
            &[]
        ));
        assert!(tw_query_unsupported(
            db,
            "SELECT id FROM t INDEXED BY ix_s_ep_nc WHERE ((s = 'active') || 'a') = '1A'",
            &[]
        ));
        let (epm, epmp) = tw_query_tsv(
            db,
            "SELECT id FROM t INDEXED BY ix_s_ep_nc WHERE ((s COLLATE NOCASE = 'active') || 'a') = '1A' ORDER BY id",
        )?;
        assert!(epm == "1\n2\n" && matches!(epmp, Plan::IndexScan));
        assert!(tw_query_unsupported(
            db,
            "SELECT id FROM t INDEXED BY ix_d WHERE date(ts) = '2026-01-01'",
            &[]
        ));
        // Prepared statement rejects parameterized predicate conjunct, accepts constant predicate + parameterized tail.
        assert_eq!(
            &*fs_prepared(
                db,
                "SELECT id FROM t INDEXED BY ix_a WHERE a = 1 AND id = ?",
                &[OwnedVal::Int(1)]
            )?,
            "1\n"
        );
        assert!(
            (match fs_prepared(
                db,
                "SELECT id FROM t INDEXED BY ix_a WHERE a = ?",
                &[OwnedVal::Int(1)]
            ) {
                Ok(_) => false,
                Err(e) => matches!(e, Error::Unsupported),
            })
        );
        // One-shot query_params inlines parameters before planning and never caches the mismatching binding for the same SQL.
        let qp_sql = "SELECT id FROM t INDEXED BY ix_a WHERE a = ? ORDER BY id";
        let (qp1, qpp1) = tw_query_params_tsv(db, qp_sql, &[OwnedVal::Int(1)])?;
        assert!(qp1 == "1\n2\n" && matches!(qpp1, Plan::IndexEq));
        assert!(tw_query_unsupported(db, qp_sql, &[OwnedVal::Int(0)]));
        // COUNT(*) over a partial index stays accurate, including with an unindexed residual filter.
        let (cnt, cntp) = tw_query_tsv(db, "SELECT count(*) FROM t INDEXED BY ix_a WHERE a = 1")?;
        assert!(cnt == "2\n" && matches!(cntp, Plan::IndexEq));
        let (cnt_r, cnt_rp) = tw_query_tsv(
            db,
            "SELECT count(*) FROM t INDEXED BY ix_a WHERE a = 1 AND b = 2",
        )?;
        assert!(cnt_r == "1\n" && matches!(cnt_rp, Plan::IndexEq));
        // WITHOUT ROWID partial index accepts exact implied predicate and rejects missing/mismatched ones.
        let (wro, wrp) = tw_query_tsv(db, "SELECT k FROM wr INDEXED BY ix_wr WHERE v = 1")?;
        assert!(wro == "a\n" && matches!(wrp, Plan::IndexEq));
        assert!(tw_query_unsupported(
            db,
            "SELECT k FROM wr INDEXED BY ix_wr WHERE v = 2",
            &[]
        ));
        // JOIN fails closed instead of using a single-table partial predicate.
        assert!(tw_query_unsupported(
            db,
            "SELECT t.id FROM t INDEXED BY ix_a JOIN wr ON wr.v = t.a WHERE t.a = 1",
            &[]
        ));
        // Empty partial index after flip returns 0 rows cleanly.
        let _ = db.exec("UPDATE wr SET v = 2 WHERE k = 'a';")?;
        let (wre, wrep) = tw_query_tsv(db, "SELECT k FROM wr INDEXED BY ix_wr WHERE v = 1")?;
        assert!(wre == "" && matches!(wrep, Plan::IndexEq));
        assert!(tw_integrity_ok(db)?);
        Ok(())
    }
}
