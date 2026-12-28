use super::*;

pub fn pt_read_threads(db: &mut Database, sql: &str) -> Result<(String, i64), Error> {
    let mut st = db.prepare(sql)?;
    let res = 'try_1: {
        if st.column_count() != 1 {
            break 'try_1 Err(Error::Corrupt);
        }
        let label = bytes_to_str(match st.column_name(0) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        })
        .unwrap_or_default()
        .to_string();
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
        Ok(match &v {
            OwnedVal::Int(n) => (label, *n),
            _ => break 'try_1 Err(Error::Corrupt),
        })
    };
    checked_finish(st, db)?;
    match res {
        Ok(v) => Ok(v),
        Err(e) => Err(e),
    }
}

#[test]
fn pragma_threads_returns_zero_without_reading_or_writing_pages() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/pragma_threads.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY); INSERT INTO t VALUES(1);")?;
        let valid: [String; 17] = [
            "PRAGMA threads".to_string(),
            "PRAGMA threads;".to_string(),
            "PRAGMA threads=0".to_string(),
            "PRAGMA threads=4".to_string(),
            "PRAGMA threads=-1".to_string(),
            "PRAGMA threads=+2".to_string(),
            "PRAGMA threads(2)".to_string(),
            "PRAGMA threads(-1)".to_string(),
            "PRAGMA threads(abc)".to_string(),
            "PRAGMA main.threads".to_string(),
            "PRAGMA main.threads=2".to_string(),
            "PRAGMA threads=abc".to_string(),
            "PRAGMA threads='4'".to_string(),
            "PRAGMA threads=1.5".to_string(),
            "PRAGMA threads=ON".to_string(),
            "PRAGMA threads=OFF".to_string(),
            "PRAGMA threads=99999999999999999999".to_string(),
        ];
        for sql in valid.iter() {
            let pair = pt_read_threads(db, sql)?;
            assert_eq!(&*pair.0, "threads");
            assert_eq!(pair.1, 0);
        }
        let bad_sql: [String; 7] = [
            "PRAGMA threads=NULL".to_string(),
            "PRAGMA threads=+abc".to_string(),
            "PRAGMA threads=1_0".to_string(),
            "PRAGMA threads=1 2".to_string(),
            "PRAGMA threads=".to_string(),
            "PRAGMA threads=()".to_string(),
            "PRAGMA threads(1,2)".to_string(),
        ];
        for sql in bad_sql.iter() {
            assert!(matches!(db.exec(sql), Err(Error::Sql(..))));
        }
        assert!(matches!(
            db.exec("PRAGMA nope.threads"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("PRAGMA temp.threads"),
            Err(Error::Unsupported)
        ));
        // Pre-prepared PRAGMA steps cleanly while a SELECT cursor is active.
        let mut pt = db.prepare("PRAGMA threads=0")?;
        let active = 'try_2: {
            let mut sel = match db.prepare("SELECT id FROM t") {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            let inner = 'try_3: {
                if (match sel.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }) != StepResult::Row
                {
                    break 'try_3 Err(Error::Corrupt);
                }
                if (match pt.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }) != StepResult::Row
                {
                    break 'try_3 Err(Error::Corrupt);
                }
                let v = (match pt.column(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                })
                .clone();
                if (match pt.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }) != StepResult::Done
                {
                    break 'try_3 Err(Error::Corrupt);
                }
                Ok(match v {
                    OwnedVal::Int(n) => n,
                    _ => break 'try_3 Err(Error::Corrupt),
                })
            };
            match checked_finish(sel, db) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(match inner {
                Ok(n) => n,
                Err(e) => break 'try_2 Err(e),
            })
        };
        checked_finish(pt, db)?;
        match active {
            Ok(n) => {
                {
                    assert_eq!(n, 0);
                };
                Ok(())
            }
            Err(e) => Err(e.into()),
        }
    }
}

#[test]
fn pragma_threads_works_on_a_read_only_connection_and_leaves_pager_epochs_unchanged() -> TestResult
{
    let tmp = TempDir::with_prefix("pragma-threads")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(id INTEGER PRIMARY KEY); INSERT INTO t VALUES(1)"
        )?,
        ""
    );
    let ro = Database::open(&format!("{dir}/db"))?;
    let mut ro_scope = Scoped::new(ro, Database::close);
    let ro = &mut *ro_scope;
    let pair = pt_read_threads(ro, "PRAGMA threads=0")?;
    assert!(pair.0 == "threads" && pair.1 == 0);
    let s = write_session(&format!("{dir}/db"), dir)?;
    let mut s_scope = Scoped::new(s, close_session);
    let s = &mut *s_scope;
    let mut out = Output::memory();
    let result: Result<_, AnyError> = (|| {
        let before_req = s.pager.requests;
        let before_mut = s.pager.mutation;
        let before_epoch = s.pager.schema_epoch;
        let _ = execute_one(s, "PRAGMA threads=4", true, &mut out)?;
        assert_eq!(&*bytes_to_str(&out.buf)?, "threads\n0\n");
        assert_eq!(s.pager.requests, before_req);
        assert!(s.pager.mutation == before_mut);
        assert!(s.pager.schema_epoch == before_epoch);
        Ok(())
    })();
    out.release();
    result
}

#[test]
fn pragma_integrity_check_validates_primary_trees_and_distinguishes_table_vs_index_corruption()
-> TestResult {
    {
        let _fs = MemRoot::new();

        // 1. Empty virtual database reports ok and leaves no active claims.
        {
            let empty = Database::open_writer("/ic-empty.db", "/")?;
            let mut empty_scope = Scoped::new(empty, Database::close);
            let empty = &mut *empty_scope;
            let mut out = Output::memory();
            let result: Result<_, AnyError> = (|| {
                let _ = execute_one(
                    &mut empty.session,
                    "PRAGMA integrity_check",
                    false,
                    &mut out,
                )?;
                assert_eq!(&*bytes_to_str(&out.buf)?, "ok\n");
                assert!(
                    empty.session.pager.work.bits.chunks.is_empty()
                        && empty.session.pager.work.bits.blocks.is_empty()
                );
                Ok(())
            })();
            out.release();
            result?;
        }
        // 2. Build a 512-byte-page DB with indexless rowid, indexless WITHOUT ROWID, overflow, and indexed tables.
        let path = "/ic-base.db";
        let mut r_plain = 0i64;
        let mut r_wr = 0i64;
        let mut r_ov = 0i64;
        let mut r_both = 0i64;
        let mut r_ix = 0i64;
        {
            let db = Database::open_writer(path, "/")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec(
                "PRAGMA page_size=512;
                 CREATE TABLE plain_r(id INTEGER PRIMARY KEY, v TEXT);
                 INSERT INTO plain_r VALUES(1, 'alpha'), (2, 'beta');
                 CREATE TABLE plain_w(k TEXT PRIMARY KEY, v INT) WITHOUT ROWID;
                 INSERT INTO plain_w VALUES('a', 1), ('b', 2);
                 CREATE TABLE ov_t(id INTEGER PRIMARY KEY, b TEXT);
                 INSERT INTO ov_t VALUES(1, hex(zeroblob(400)));
                 CREATE TABLE both_t(id INTEGER PRIMARY KEY, k INT);
                 CREATE INDEX both_ix ON both_t(k);
                 INSERT INTO both_t VALUES(1, 42);",
            )?;
            let mut out = Output::memory();
            let result: Result<_, AnyError> = (|| {
                let _ = execute_one(&mut db.session, "PRAGMA integrity_check", false, &mut out)?;
                assert_eq!(&*bytes_to_str(&out.buf)?, "ok\n");
                assert!(
                    db.session.pager.work.bits.chunks.is_empty()
                        && db.session.pager.work.bits.blocks.is_empty()
                );
                for pair in [
                    ("plain_r".to_string(), 0u64),
                    ("plain_w".to_string(), 1u64),
                    ("ov_t".to_string(), 2u64),
                    ("both_t".to_string(), 3u64),
                    ("both_ix".to_string(), 4u64),
                ]
                .iter()
                {
                    let mut st = db.prepare(&format!(
                        "SELECT rootpage FROM sqlite_schema WHERE name='{}'",
                        pair.0
                    ))?;
                    let got = 'try_4: {
                        assert!(
                            (match st.step(db) {
                                Ok(v) => v,
                                Err(e) => break 'try_4 Err(e),
                            }) == StepResult::Row
                        );
                        let OwnedVal::Int(rp) = (match st.column(0) {
                            Ok(v) => v,
                            Err(e) => break 'try_4 Err(e),
                        })
                        .clone() else {
                            break 'try_4 Err(Error::Corrupt);
                        };
                        Ok(rp)
                    };
                    checked_finish(st, db)?;
                    let Ok(rp) = got else {
                        return Err(Error::Corrupt.into());
                    };
                    if pair.1 == 0 {
                        r_plain = rp;
                    } else if pair.1 == 1 {
                        r_wr = rp;
                    } else if pair.1 == 2 {
                        r_ov = rp;
                    } else if pair.1 == 3 {
                        r_both = rp;
                    } else {
                        r_ix = rp;
                    }
                }
                Ok(())
            })();
            out.release();
            result?;
        }
        assert!(r_plain >= 2 && r_wr >= 2 && r_ov >= 2 && r_both >= 2 && r_ix >= 2);
        let base = fs::read(path).map_err(|_| Error::Io)?;
        // 3. Clean read-only open reports ok.
        let mut cases: Vec<(String, Vec<u8>, String)> = Vec::new();
        cases.push(("/ic-ok.db".to_string(), base.clone(), "ok\n".to_string()));
        // 4. Corrupt indexless rowid table (page type byte -> 0xff, and reserved fragment byte -> 5).
        let mut c_r_type = base.clone();
        c_r_type[((r_plain - 1) as u64 * 512) as usize] = 0xff;
        cases.push((
            "/ic-r-type.db".to_string(),
            c_r_type,
            "corruption in table plain_r\n".to_string(),
        ));
        let mut c_r_frag = base.clone();
        c_r_frag[((r_plain - 1) as u64 * 512 + 7) as usize] = 5;
        cases.push((
            "/ic-r-frag.db".to_string(),
            c_r_frag,
            "corruption in table plain_r\n".to_string(),
        ));
        // 5. Corrupt indexless rowid cell payload serial type (99 = 43-byte TEXT, exceeds payload).
        let mut c_r_rec = base.clone();
        let rb = (r_plain - 1) as u64 * 512;
        let rcell = ((c_r_rec[(rb + 8) as usize] as u64) << 8) | c_r_rec[(rb + 9) as usize] as u64;
        // TableLeaf cell: [payload_len varint (1B), rowid varint (1B), hdr_len (1B), serial0 (1B), serial1 (1B)]
        c_r_rec[(rb + rcell + 4) as usize] = 99;
        cases.push((
            "/ic-r-rec.db".to_string(),
            c_r_rec,
            "corruption in table plain_r\n".to_string(),
        ));
        // 6. Corrupt indexless WITHOUT ROWID table (fragment byte -> 5).
        let mut c_w = base.clone();
        c_w[((r_wr - 1) as u64 * 512 + 7) as usize] = 5;
        cases.push((
            "/ic-w.db".to_string(),
            c_w,
            "corruption in table plain_w\n".to_string(),
        ));
        // 7. Corrupt overflow chain terminal link on indexless rowid table (0 -> 1).
        let mut c_ov = base.clone();
        let ob = (r_ov - 1) as u64 * 512;
        let ov_pg = ((c_ov[(ob + 508) as usize] as u64) << 24)
            | ((c_ov[(ob + 509) as usize] as u64) << 16)
            | ((c_ov[(ob + 510) as usize] as u64) << 8)
            | c_ov[(ob + 511) as usize] as u64;
        assert!(ov_pg >= 2 && ov_pg * 512 <= c_ov.len() as u64);
        // Corrupt final overflow page's next pointer (walk 1..2 links to reach terminal 0).
        let mut cur_ov = ov_pg;
        for _ in 0u64..8 {
            let nxt = ((c_ov[((cur_ov - 1) * 512) as usize] as u64) << 24)
                | ((c_ov[((cur_ov - 1) * 512 + 1) as usize] as u64) << 16)
                | ((c_ov[((cur_ov - 1) * 512 + 2) as usize] as u64) << 8)
                | c_ov[((cur_ov - 1) * 512 + 3) as usize] as u64;
            if nxt == 0 {
                c_ov[((cur_ov - 1) * 512 + 3) as usize] = 2;
                break;
            }
            cur_ov = nxt;
        }
        cases.push((
            "/ic-ov.db".to_string(),
            c_ov,
            "corruption in table ov_t\n".to_string(),
        ));
        // 8. Corrupt primary of an indexed table reports the table, NOT the index.
        let mut c_bp = base.clone();
        c_bp[((r_both - 1) as u64 * 512 + 7) as usize] = 5;
        cases.push((
            "/ic-bp.db".to_string(),
            c_bp,
            "corruption in table both_t\n".to_string(),
        ));
        // 9. Corrupt secondary index structurally (clean primary) reports the index.
        let mut c_is = base.clone();
        c_is[((r_ix - 1) as u64 * 512 + 7) as usize] = 5;
        cases.push((
            "/ic-is.db".to_string(),
            c_is,
            "corruption in index both_ix\n".to_string(),
        ));
        // 10. Stale secondary index value (structurally valid index, clean primary) reports entry mismatch.
        let mut c_im = base.clone();
        let ib = (r_ix - 1) as u64 * 512;
        let icell = ((c_im[(ib + 8) as usize] as u64) << 8) | c_im[(ib + 9) as usize] as u64;
        let mut flipped = false;
        for j in (ib + icell)..(ib + 512) {
            if c_im[j as usize] == 42 {
                c_im[j as usize] = 43;
                flipped = true;
                break;
            }
        }
        assert!(flipped);
        cases.push((
            "/ic-im.db".to_string(),
            c_im,
            "wrong # of entries in index both_ix\n".to_string(),
        ));
        // 11. Corrupt sqlite_schema (page 1 fragment byte at offset 107).
        let mut c_sc = base.clone();
        c_sc[107] = 5;
        cases.push((
            "/ic-sc.db".to_string(),
            c_sc,
            "corruption in table sqlite_schema\n".to_string(),
        ));
        for entry in cases {
            fs::write(&entry.0, &entry.1).map_err(|_| Error::Io)?;
            let ro = Database::open(&entry.0)?;
            let mut ro_scope = Scoped::new(ro, Database::close);
            let ro = &mut *ro_scope;
            let mut out = Output::memory();
            let result: Result<_, AnyError> = (|| {
                let _ = execute_one(&mut ro.session, "PRAGMA integrity_check", false, &mut out)?;
                let got = bytes_to_str(&out.buf)?;
                assert_eq!(&*got, &*entry.2);
                assert!(
                    ro.session.pager.work.bits.chunks.is_empty()
                        && ro.session.pager.work.bits.blocks.is_empty()
                );
                Ok(())
            })();
            out.release();
            result?;
        }
        // 12. Populated expression index (keys.len == 0) returns Unsupported instead of false corruption,
        // and still unwinds claims accumulated for sqlite_schema and the primary table.
        {
            let ep = "/ic-expr.db";
            {
                let db = Database::open_writer(ep, "/")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                let _ = db.exec(
                    "PRAGMA page_size=512;
                     CREATE TABLE t(id INTEGER PRIMARY KEY, a TEXT);
                     CREATE INDEX ix ON t(a       );
                     INSERT INTO t VALUES(1, 'hello');",
                )?;
            }
            let mut img = fs::read(ep).map_err(|_| Error::Io)?;
            let pat = *b"(a       )";
            let rep = *b"(lower(a))";
            let mut hits = 0u64;
            let mut i = 0u64;
            while (i + pat.len() as u64) <= 512 {
                if &img[i as usize..(i + pat.len() as u64) as usize] == &pat {
                    for k in 0..rep.len() as u64 {
                        img[(i + k) as usize] = rep[k as usize];
                    }
                    hits += 1;
                }
                i += 1;
            }
            assert_eq!(hits, 1);
            let ro = Database::open_memory(&img, Access::Reader)?;
            let mut ro_scope = Scoped::new(ro, Database::close);
            let ro = &mut *ro_scope;
            fresh_catalog(&mut ro.session)?;
            assert!(
                matches!(&ro.session.catalog, Some(cat) if cat.schema.indexes.len() == 1 && cat.schema.indexes[0].layout.keys.is_empty() && cat.schema.indexes[0].layout.arity == 1)
            );
            let mut out = Output::memory();
            let result: Result<_, AnyError> = (|| {
                assert!(matches!(
                    execute_one(&mut ro.session, "PRAGMA integrity_check", false, &mut out),
                    Err(Error::Unsupported)
                ));
                assert!(
                    ro.session.pager.work.bits.chunks.is_empty()
                        && ro.session.pager.work.bits.blocks.is_empty()
                );
                assert!(!matches!(ro.session.pager.phase, Phase::Poisoned));
                Ok(())
            })();
            out.release();
            result?;
        }
        // 13. Populated WITHOUT ROWID table with !cluster.ordered (unknown reverse collation storing 'b' before 'a')
        // returns Unsupported instead of false corruption, and unwinds claims cleanly.
        {
            let wp = "/ic-wr-unord.db";
            {
                let db = Database::open_writer(wp, "/")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                let _ = db.exec(
                    "PRAGMA page_size=512;
                     CREATE TABLE w(k TEXT COLLATE NOCASE PRIMARY KEY DESC, v INT) WITHOUT ROWID;
                     INSERT INTO w VALUES('a', 1), ('b', 2);",
                )?;
            }
            let mut img = fs::read(wp).map_err(|_| Error::Io)?;
            let pat = *b"NOCASE PRIMARY KEY DESC";
            let rep = *b"REVXXX PRIMARY KEY ASC ";
            let mut hits = 0u64;
            let mut i = 0u64;
            while (i + pat.len() as u64) <= 512 {
                if &img[i as usize..(i + pat.len() as u64) as usize] == &pat {
                    for k in 0..rep.len() as u64 {
                        img[(i + k) as usize] = rep[k as usize];
                    }
                    hits += 1;
                }
                i += 1;
            }
            assert_eq!(hits, 1);
            let ro = Database::open_memory(&img, Access::Reader)?;
            let mut ro_scope = Scoped::new(ro, Database::close);
            let ro = &mut *ro_scope;
            fresh_catalog(&mut ro.session)?;
            assert!(
                (if let Some(cat) = &ro.session.catalog
                    && cat.schema.tables.len() == 1
                    && let Some(cl) = &cat.schema.tables[0].cluster
                    && !cl.ordered
                {
                    true
                } else {
                    false
                })
            );
            let mut out = Output::memory();
            let result: Result<_, AnyError> = (|| {
                assert!(matches!(
                    execute_one(&mut ro.session, "PRAGMA integrity_check", false, &mut out),
                    Err(Error::Unsupported)
                ));
                assert!(
                    ro.session.pager.work.bits.chunks.is_empty()
                        && ro.session.pager.work.bits.blocks.is_empty()
                );
                assert!(!matches!(ro.session.pager.phase, Phase::Poisoned));
                Ok(())
            })();
            out.release();
            result
        }
    }
}

#[test]
fn load_schema_marks_autoindexes_unique_and_view_type_override_handles_star_and_aliases()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/pragma-h2b", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t_ai(id INT PRIMARY KEY, u TEXT UNIQUE, k INT);
             CREATE INDEX idx_k ON t_ai(k);
             CREATE UNIQUE INDEX idx_uk ON t_ai(u, k);
             CREATE TABLE tv(a INT, b TEXT, c INT GENERATED ALWAYS AS (a + 1) VIRTUAL, d INT GENERATED ALWAYS AS (a + 2) STORED, e REAL);
             CREATE VIEW v1 AS SELECT * FROM tv;
             CREATE VIEW v2 AS SELECT x.b, x.e FROM tv x;
             CREATE VIEW v3 AS SELECT x.* FROM tv x;
             CREATE VIEW v4 AS SELECT 1 AS k, x.* FROM tv x;")?;
        let sch = load_schema(&mut db.session.pager)?;
        let mut auto_cnt = 0u64;
        let mut saw_k = false;
        let mut saw_uk = false;
        for ix in sch.indexes.iter() {
            if ix.sql.is_empty() {
                assert!(ix.unique);
                auto_cnt += 1;
            } else if ix.name == "idx_k" {
                assert!(!ix.unique);
                saw_k = true;
            } else if ix.name == "idx_uk" {
                assert!(ix.unique);
                saw_uk = true;
            }
        }
        assert!(auto_cnt >= 2 && saw_k && saw_uk);
        let mut out1 = Output::memory();
        let result: Result<_, AnyError> = (|| {
            let _ = execute_one(&mut db.session, "PRAGMA table_info(v1)", false, &mut out1)?;
            assert_eq!(
                &*bytes_to_str(&out1.buf)?,
                "0\ta\tINT\t0\t\t0\n1\tb\tTEXT\t0\t\t0\n2\tc\tINT\t0\t\t0\n3\td\tINT\t0\t\t0\n4\te\tREAL\t0\t\t0\n"
            );
            let mut out2 = Output::memory();
            let result: Result<_, AnyError> = (|| {
                let _ = execute_one(&mut db.session, "PRAGMA table_info(v2)", false, &mut out2)?;
                assert_eq!(
                    &*bytes_to_str(&out2.buf)?,
                    "0\tb\tTEXT\t0\t\t0\n1\te\tREAL\t0\t\t0\n"
                );
                let mut out3 = Output::memory();
                let result: Result<_, AnyError> = (|| {
                    let _ =
                        execute_one(&mut db.session, "PRAGMA table_info(v3)", false, &mut out3)?;
                    assert_eq!(
                        &*bytes_to_str(&out3.buf)?,
                        "0\ta\tINT\t0\t\t0\n1\tb\tTEXT\t0\t\t0\n2\tc\tINT\t0\t\t0\n3\td\tINT\t0\t\t0\n4\te\tREAL\t0\t\t0\n"
                    );
                    let mut out4 = Output::memory();
                    let result: Result<_, AnyError> = (|| {
                        let _ = execute_one(
                            &mut db.session,
                            "PRAGMA table_info(v4)",
                            false,
                            &mut out4,
                        )?;
                        assert_eq!(
                            &*bytes_to_str(&out4.buf)?,
                            "0\tk\t\t0\t\t0\n1\ta\tINT\t0\t\t0\n2\tb\tTEXT\t0\t\t0\n3\tc\tINT\t0\t\t0\n4\td\tINT\t0\t\t0\n5\te\tREAL\t0\t\t0\n"
                        );
                        // Alias shadows the original table name in view_type_override.
                        fresh_catalog(&mut db.session)?;
                        let Some(cat) = &db.session.catalog else {
                            return Err(Error::Corrupt.into());
                        };
                        let shadowed = CommonTable {
                            name: "vs".to_string(),
                            columns: Vec::new(),
                            sql: "SELECT tv.a FROM tv x".to_string(),
                            base: None,
                            definition: String::new(),
                            body_at: 0,
                        };
                        let ov_s = view_type_overrides(cat, &shadowed, 1);
                        assert!(ov_s.len() == 1 && ov_s[0] == "");
                        let aliased = CommonTable {
                            name: "va".to_string(),
                            columns: Vec::new(),
                            sql: "SELECT x.a FROM tv x".to_string(),
                            base: None,
                            definition: String::new(),
                            body_at: 0,
                        };
                        let ov_a = view_type_overrides(cat, &aliased, 1);
                        assert!(ov_a.len() == 1 && ov_a[0] == "INT");
                        let shadowed_star = CommonTable {
                            name: "vss".to_string(),
                            columns: Vec::new(),
                            sql: "SELECT tv.* FROM tv x".to_string(),
                            base: None,
                            definition: String::new(),
                            body_at: 0,
                        };
                        let ov_ss = view_type_overrides(cat, &shadowed_star, 1);
                        assert_eq!(ov_ss.len() as u64, 0);
                        Ok(())
                    })();
                    out4.release();
                    result
                })();
                out3.release();
                result
            })();
            out2.release();
            result
        })();
        out1.release();
        result
    }
}

pub fn pt_integrity(db: &mut Database) -> Result<String, Error> {
    let mut out = Output::memory();
    let result: Result<_, Error> = (|| {
        let _ = execute_one(&mut db.session, "PRAGMA integrity_check", false, &mut out)?;
        Ok(bytes_to_str(&out.buf).unwrap_or_default().to_string())
    })();
    out.release();
    result
}

pub fn pt_find_unique(haystack: &[u8], needle: &[u8]) -> Option<u64> {
    let mut found: Option<u64> = None;
    let mut j: u64 = 0;
    while (j + needle.len() as u64) <= haystack.len() as u64 {
        if &haystack[j as usize..(j + needle.len() as u64) as usize] == needle {
            if matches!(found, Some(_)) {
                return None;
            }
            found = Some(j);
        }
        j += 1;
    }
    found
}

#[test]
fn pragma_integrity_check_verifies_2049_row_out_of_order_indexes_on_read_only_connections()
-> TestResult {
    {
        let _fs = MemRoot::new();

        // 1. 2048, 2049, and 3000 rows: shuffled non-unique, reversed unique, NULLs, partial.
        for &n in [2048i64, 2049, 3000].iter() {
            let path = format!("/ic-large-{n}.db");
            {
                let db = Database::open_writer(&path, "/")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                let _ = db.exec(
                    "CREATE TABLE fruit(
                         id INTEGER PRIMARY KEY, price INT, u INT, tag TEXT, active INT
                     );
                     CREATE INDEX by_price ON fruit(price);
                     CREATE UNIQUE INDEX by_u ON fruit(u);
                     CREATE INDEX by_tag_desc ON fruit(tag COLLATE NOCASE DESC, price ASC);
                     CREATE INDEX by_active ON fruit(price) WHERE active = 1;",
                )?;
                let _ = db.exec("BEGIN;")?;
                let mut st = db.prepare("INSERT INTO fruit VALUES(?1, ?2, ?3, ?4, ?5)")?;
                let ins = 'try_5: {
                    for i in 1..=n {
                        let price = (i * 7919) % 10007;
                        match st.reset(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        };
                        match st.bind(1, &OwnedVal::Int(i)) {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        };
                        if i % 17 == 0 {
                            match st.bind(2, &OwnedVal::Null) {
                                Ok(v) => v,
                                Err(e) => break 'try_5 Err(e),
                            };
                        } else {
                            match st.bind(2, &OwnedVal::Int(price)) {
                                Ok(v) => v,
                                Err(e) => break 'try_5 Err(e),
                            };
                        }
                        if i % 19 == 0 {
                            match st.bind(3, &OwnedVal::Null) {
                                Ok(v) => v,
                                Err(e) => break 'try_5 Err(e),
                            };
                        } else {
                            match st.bind(3, &OwnedVal::Int(n + 1 - i)) {
                                Ok(v) => v,
                                Err(e) => break 'try_5 Err(e),
                            };
                        }
                        match st.bind(
                            4,
                            &ss_text(
                                &(if i % 2 == 0 {
                                    format!("k{}", n - i)
                                } else {
                                    format!("K{}", n - i)
                                }),
                            ),
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        };
                        match st.bind(5, &OwnedVal::Int(if i % 3 == 0 { 0 } else { 1 })) {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        };
                        assert!(
                            (match st.step(db) {
                                Ok(v) => v,
                                Err(e) => break 'try_5 Err(e),
                            }) == StepResult::Done
                        );
                    }
                    Ok(())
                };
                checked_finish(st, db)?;
                if let Err(e) = ins {
                    return Err(e.into());
                }
                let _ = db.exec("COMMIT;")?;
                assert_eq!(&*pt_integrity(db)?, "ok\n");
                assert_eq!(db.session.pager.work.bits.chunks.len() as u64, 0);
                assert_eq!(db.session.pager.work.bits.blocks.len() as u64, 0);
            }
            // Read-only Database.open verifies without spilling.
            {
                let ro = Database::open(&path)?;
                let mut ro_scope = Scoped::new(ro, Database::close);
                let ro = &mut *ro_scope;
                assert!(matches!(
                    ro.session.pager.work.policy,
                    ScratchPolicy::ReadOnly
                ));
                assert_eq!(&*pt_integrity(ro)?, "ok\n");
                assert_eq!(ro.session.pager.work.bits.chunks.len() as u64, 0);
                assert_eq!(ro.session.pager.work.bits.blocks.len() as u64, 0);
            }
            // Fresh writer verifies with zero sort-spool I/O.
            {
                let w = Database::open_writer(&path, "/")?;
                let mut w_scope = Scoped::new(w, Database::close);
                let w = &mut *w_scope;
                assert_eq!(&*pt_integrity(w)?, "ok\n");
                assert_eq!(w.session.pager.work.spool_top, 0);
                assert!(matches!(w.session.pager.work.spool_file, None));
                assert_eq!(w.session.pager.work.bits.chunks.len() as u64, 0);
                assert_eq!(w.session.pager.work.bits.blocks.len() as u64, 0);
            }
            // Read-only execute_script path (as used by the CLI) succeeds.
            if n == 2049 {
                let out_path = "/ic-script-2049.out";
                let fd = fs::open(out_path, OpenHow::Truncate).map_err(|_| Error::Io)?;
                let raw = fd.raw;
                let res = execute_script(&path, "PRAGMA integrity_check", false, raw);
                close_quiet(Fd { raw });
                let _ = res?;
                let out_bytes = fs::read(out_path).map_err(|_| Error::Io)?;
                assert_eq!(&*bytes_to_str(&out_bytes)?, "ok\n");
            }
        }
        // 2. Large keys exceeding 64 KiB total bytes (< 2048 rows) on a read-only in-memory reader.
        {
            let path = "/ic-wide-keys.db";
            {
                let db = Database::open_writer(path, "/")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                let _ = db.exec(
                    "CREATE TABLE wide(id INTEGER PRIMARY KEY, body TEXT);
                     CREATE INDEX by_body ON wide(body);",
                )?;
                let _ = db.exec("BEGIN;")?;
                let pad = "x".repeat(3000);
                let mut st = db.prepare("INSERT INTO wide VALUES(?1, ?2)")?;
                let ins = 'try_6: {
                    for i in 1i64..=30 {
                        match st.reset(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        };
                        match st.bind(1, &OwnedVal::Int(i)) {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        };
                        match st.bind(2, &ss_text(&format!("{}-{pad}", 31 - i))) {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        };
                        assert!(
                            (match st.step(db) {
                                Ok(v) => v,
                                Err(e) => break 'try_6 Err(e),
                            }) == StepResult::Done
                        );
                    }
                    Ok(())
                };
                checked_finish(st, db)?;
                if let Err(e) = ins {
                    return Err(e.into());
                }
                let _ = db.exec("COMMIT;")?;
            }
            let raw = fs::read(path).map_err(|_| Error::Io)?;
            let ro = Database::open_memory(&raw, Access::Reader)?;
            let mut ro_scope = Scoped::new(ro, Database::close);
            let ro = &mut *ro_scope;
            assert_eq!(&*pt_integrity(ro)?, "ok\n");
        }
        // 3. WITHOUT ROWID table (512-byte pages, colliding NOCASE index on BINARY PK).
        {
            let path = "/ic-wr-2049.db";
            {
                let db = Database::open_writer(path, "/")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                let _ = db.exec(
                    "PRAGMA page_size=512;
                     CREATE TABLE wr(k TEXT COLLATE BINARY PRIMARY KEY, v INT) WITHOUT ROWID;
                     CREATE INDEX wr_v ON wr(v);
                     CREATE INDEX wr_k_nc ON wr(k COLLATE NOCASE);",
                )?;
                let _ = db.exec("BEGIN;")?;
                let mut st = db.prepare("INSERT INTO wr VALUES(?1, ?2)")?;
                let ins = 'try_7: {
                    for i in 1i64..=2049 {
                        match st.reset(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_7 Err(e),
                        };
                        let key = if i % 2 == 0 {
                            format!("a{}", i / 2)
                        } else {
                            format!("A{}", i / 2)
                        };
                        match st.bind(1, &ss_text(&key)) {
                            Ok(v) => v,
                            Err(e) => break 'try_7 Err(e),
                        };
                        match st.bind(2, &OwnedVal::Int((i * 7919) % 10007)) {
                            Ok(v) => v,
                            Err(e) => break 'try_7 Err(e),
                        };
                        assert!(
                            (match st.step(db) {
                                Ok(v) => v,
                                Err(e) => break 'try_7 Err(e),
                            }) == StepResult::Done
                        );
                    }
                    Ok(())
                };
                checked_finish(st, db)?;
                if let Err(e) = ins {
                    return Err(e.into());
                }
                let _ = db.exec("COMMIT;")?;
            }
            let ro = Database::open(path)?;
            let mut ro_scope = Scoped::new(ro, Database::close);
            let ro = &mut *ro_scope;
            assert_eq!(&*pt_integrity(ro)?, "ok\n");
        }
        // 4. Corrupt-index detection on a 2049-row out-of-order index: extra, missing, mismatch.
        {
            let path = "/ic-corrupt-2049.db";
            {
                let db = Database::open_writer(path, "/")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                let _ = db.exec(
                    "CREATE TABLE c(id INTEGER PRIMARY KEY, price INT, tag TEXT, active INT);
                     CREATE INDEX c_price ON c(price);
                     CREATE INDEX c_active ON c(price) WHERE active = 1;",
                )?;
                let _ = db.exec("BEGIN;")?;
                let mut st = db.prepare("INSERT INTO c VALUES(?1, ?2, ?3, ?4)")?;
                let ins = 'try_8: {
                    for i in 1i64..=2049 {
                        match st.reset(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_8 Err(e),
                        };
                        match st.bind(1, &OwnedVal::Int(i)) {
                            Ok(v) => v,
                            Err(e) => break 'try_8 Err(e),
                        };
                        match st.bind(2, &OwnedVal::Int((i * 7919) % 10007)) {
                            Ok(v) => v,
                            Err(e) => break 'try_8 Err(e),
                        };
                        if i == 1000 {
                            match st.bind(3, &ss_text("MARKER_A")) {
                                Ok(v) => v,
                                Err(e) => break 'try_8 Err(e),
                            };
                            match st.bind(4, &OwnedVal::Int(1)) {
                                Ok(v) => v,
                                Err(e) => break 'try_8 Err(e),
                            };
                        } else if i == 1001 {
                            match st.bind(3, &ss_text("MARKER_B")) {
                                Ok(v) => v,
                                Err(e) => break 'try_8 Err(e),
                            };
                            match st.bind(4, &OwnedVal::Int(0)) {
                                Ok(v) => v,
                                Err(e) => break 'try_8 Err(e),
                            };
                        } else {
                            match st.bind(3, &ss_text("ok")) {
                                Ok(v) => v,
                                Err(e) => break 'try_8 Err(e),
                            };
                            match st.bind(4, &OwnedVal::Int(1)) {
                                Ok(v) => v,
                                Err(e) => break 'try_8 Err(e),
                            };
                        }
                        assert!(
                            (match st.step(db) {
                                Ok(v) => v,
                                Err(e) => break 'try_8 Err(e),
                            }) == StepResult::Done
                        );
                    }
                    Ok(())
                };
                checked_finish(st, db)?;
                if let Err(e) = ins {
                    return Err(e.into());
                }
                let _ = db.exec("COMMIT;")?;
            }
            let base = fs::read(path).map_err(|_| Error::Io)?;
            let Some(pos_a) = pt_find_unique(&base, b"MARKER_A") else {
                return Err(Error::Corrupt.into());
            };
            let Some(pos_b) = pt_find_unique(&base, b"MARKER_B") else {
                return Err(Error::Corrupt.into());
            };
            // 4a. Extra index entry: flip row 1000's active from 1 (serial 9) to 0 (serial 8).
            // Table now expects 2047 entries in c_active, while c_active still holds 2048.
            let mut extra = base.clone();
            let mut flipped_a = false;
            for k in 1u64..=12 {
                if extra[(pos_a - k) as usize] == 9 && extra[(pos_a - k - 1) as usize] == 29 {
                    extra[(pos_a - k) as usize] = 8;
                    flipped_a = true;
                    break;
                }
            }
            assert!(flipped_a);
            fs::write("/ic-extra-2049.db", &extra).map_err(|_| Error::Io)?;
            {
                let ro = Database::open("/ic-extra-2049.db")?;
                let mut ro_scope = Scoped::new(ro, Database::close);
                let ro = &mut *ro_scope;
                assert_eq!(
                    &*pt_integrity(ro)?,
                    "wrong # of entries in index c_active\n"
                );
            }
            // 4b. Missing index entry: flip row 1001's active from 0 (serial 8) to 1 (serial 9).
            // Table now expects 2049 entries in c_active, while c_active only holds 2048.
            let mut missing = base.clone();
            let mut flipped_b = false;
            for k in 1u64..=12 {
                if missing[(pos_b - k) as usize] == 8 && missing[(pos_b - k - 1) as usize] == 29 {
                    missing[(pos_b - k) as usize] = 9;
                    flipped_b = true;
                    break;
                }
            }
            assert!(flipped_b);
            fs::write("/ic-missing-2049.db", &missing).map_err(|_| Error::Io)?;
            {
                let ro = Database::open("/ic-missing-2049.db")?;
                let mut ro_scope = Scoped::new(ro, Database::close);
                let ro = &mut *ro_scope;
                assert_eq!(
                    &*pt_integrity(ro)?,
                    "wrong # of entries in index c_active\n"
                );
            }
            // 4c. Mismatched index value (same count 2049): bump row 1000's 2-byte price.
            // Row 1000 has price = (1000 * 7919) % 10007 = 3463 = 0x0d87 (serial 2).
            let mut mismatch = base.clone();
            assert!(
                mismatch[(pos_a - 2) as usize] == 0x0d && mismatch[(pos_a - 1) as usize] == 0x87
            );
            mismatch[(pos_a - 1) as usize] = 0x88;
            fs::write("/ic-mismatch-2049.db", &mismatch).map_err(|_| Error::Io)?;
            {
                let ro = Database::open("/ic-mismatch-2049.db")?;
                let mut ro_scope = Scoped::new(ro, Database::close);
                let ro = &mut *ro_scope;
                let want =
                    "wrong # of entries in index c_price\nwrong # of entries in index c_active\n";
                assert_eq!(&*pt_integrity(ro)?, &*want);
            }
        }
        // 5. WITHOUT ROWID repeated PK column under distinct collations (NOCASE + BINARY).
        {
            let ok_path = "/ic-wr-dup-pk-ok.db";
            {
                let db = Database::open_writer(ok_path, "/")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                let _ = db.exec(
                    "CREATE TABLE dup(
                         a TEXT, b INT,
                         PRIMARY KEY(a COLLATE NOCASE, a COLLATE BINARY)
                     ) WITHOUT ROWID;
                     CREATE INDEX dup_b ON dup(b);
                     INSERT INTO dup VALUES('ABCD', 1), ('abcd', 1), ('WXYZ', 1);",
                )?;
            }
            {
                let ro = Database::open(ok_path)?;
                let mut ro_scope = Scoped::new(ro, Database::close);
                let ro = &mut *ro_scope;
                assert_eq!(&*pt_integrity(ro)?, "ok\n");
            }
            let path = "/ic-wr-dup-pk.db";
            {
                let db = Database::open_writer(path, "/")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                let _ = db.exec(
                    "CREATE TABLE dup(
                         a TEXT, b INT,
                         PRIMARY KEY(a COLLATE NOCASE, a COLLATE BINARY)
                     ) WITHOUT ROWID;
                     CREATE INDEX dup_b ON dup(b);
                     INSERT INTO dup VALUES('ABCD', 1), ('WXYZ', 1);",
                )?;
            }
            let base = fs::read(path).map_err(|_| Error::Io)?;
            // Serial types: 4-byte header (4), 4-byte TEXT (21 = 0x15), int 1 (9).
            let pri_rec: [u8; 12] = [4, 21, 21, 9, b'A', b'B', b'C', b'D', b'A', b'B', b'C', b'D'];
            let sec_rec: [u8; 12] = [4, 9, 21, 21, b'A', b'B', b'C', b'D', b'A', b'B', b'C', b'D'];
            let Some(pri) = pt_find_unique(&base, &pri_rec) else {
                return Err(Error::Corrupt.into());
            };
            let Some(sec) = pt_find_unique(&base, &sec_rec) else {
                return Err(Error::Corrupt.into());
            };
            // Corrupt row 1's second copy of `a` to 'WXYZ' so `ss_row_values` decodes both rows
            // as ['WXYZ', 1] while the primary tree stays ordered ('ABCD' < 'WXYZ').
            let mut bad_pri = base.clone();
            let wxyz: [u8; 4] = [b'W', b'X', b'Y', b'Z'];
            for i in 0u64..4 {
                bad_pri[(pri + 8 + i) as usize] = wxyz[i as usize];
            }
            fs::write("/ic-wr-dup-pk-pri.db", &bad_pri).map_err(|_| Error::Io)?;
            {
                let ro = Database::open("/ic-wr-dup-pk-pri.db")?;
                let mut ro_scope = Scoped::new(ro, Database::close);
                let ro = &mut *ro_scope;
                assert_eq!(&*pt_integrity(ro)?, "wrong # of entries in index dup_b\n");
            }
            // Also swap the missing index entry for a stray ordered entry ('STRY', 'STRY') so
            // index count stays 2 and probing 'WXYZ' twice would falsely report ok without the
            // repeated-PK injectivity check.
            let mut bad_both = bad_pri;
            let stry: [u8; 8] = [b'S', b'T', b'R', b'Y', b'S', b'T', b'R', b'Y'];
            for i in 0u64..8 {
                bad_both[(sec + 4 + i) as usize] = stry[i as usize];
            }
            fs::write("/ic-wr-dup-pk-both.db", &bad_both).map_err(|_| Error::Io)?;
            {
                let ro = Database::open("/ic-wr-dup-pk-both.db")?;
                let mut ro_scope = Scoped::new(ro, Database::close);
                let ro = &mut *ro_scope;
                assert_eq!(&*pt_integrity(ro)?, "wrong # of entries in index dup_b\n");
                Ok(())
            }
        }
    }
}
