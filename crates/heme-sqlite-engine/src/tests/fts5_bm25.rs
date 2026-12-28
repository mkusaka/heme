use super::*;

pub fn bm25_query_scores(
    db: &mut Database,
    sql: &str,
    params: &[OwnedVal],
) -> Result<Vec<(i64, f64)>, Error> {
    let mut st = db.prepare(sql)?;
    let mut out: Vec<(i64, f64)> = Vec::new();
    let res = 'try_1: {
        for i in 0..params.len() as u64 {
            match st.bind((i + 1) as u32, &params[i as usize].clone()) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
        }
        loop {
            match match st.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            } {
                StepResult::Row => {
                    let OwnedVal::Int(id) = (match st.column(0) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }) else {
                        break 'try_1 Err(Error::Corrupt);
                    };
                    let OwnedVal::Real(score) = (match st.column(1) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }) else {
                        break 'try_1 Err(Error::Corrupt);
                    };
                    out.push((*id, *score));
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

pub fn bm25_query_single(db: &mut Database, sql: &str) -> Result<OwnedVal, Error> {
    let mut st = db.prepare(sql)?;
    let mut out: OwnedVal = OwnedVal::Null;
    let mut seen = false;
    let res = 'try_2: {
        if (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        }) == StepResult::Row
        {
            out = match match st.column(0) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            } {
                OwnedVal::Null => OwnedVal::Null,
                OwnedVal::Int(n) => OwnedVal::Int(*n),
                OwnedVal::Real(f) => OwnedVal::Real(*f),
                OwnedVal::Text(b) => OwnedVal::Text(own_bytes(b)),
                OwnedVal::Blob(b) => OwnedVal::Blob(own_bytes(b)),
            };
            seen = true;
        }
        Ok(())
    };
    checked_finish(st, db)?;
    if let Err(e) = res {
        return Err(e);
    }
    if !seen {
        return Err(Error::NotFound);
    }
    Ok(out)
}

pub fn bm25_exec_all(db: &mut Database, stmts: &[Str]) -> Result<(), Error> {
    for sql in stmts.iter() {
        fts_t_exec(db, sql)?;
    }
    Ok(())
}

pub fn bm25_close_rel(got: f64, want: f64) -> bool {
    let scale = want.abs();
    if scale == 0.0 {
        return got == 0.0;
    }
    (got - want).abs() <= 1.0e-14 * scale
}

#[test]
fn bm25_matches_sqlite_3_55_0_on_weighted_phrase_prefix_and_repeated_queries() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/bm25_math.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        bm25_exec_all(
            db,
            &[
                Str::lit("CREATE VIRTUAL TABLE fd USING fts5(a, b);"),
                Str::lit(
                    "INSERT INTO fd(rowid, a, b) VALUES (1, 'run run run', 'x'), (2, 'run', 'y z'), (3, 'a', 'b'), (4, 'c', 'd'), (5, 'e', 'f');",
                ),
            ],
        )?;
        let overlap = bm25_query_scores(
            db,
            "SELECT rowid, bm25(fd) FROM fd WHERE fd MATCH '\"run run\"' ORDER BY rowid",
            &[],
        )?;
        assert_eq!(overlap.len() as u64, 1);
        assert_eq!(overlap[0].0, 1);
        assert!(bm25_close_rel(overlap[0].1, -1.3119127956537764));
        let weighted = bm25_query_scores(
            db,
            "SELECT rowid, bm25(fd, 3.0, 0.5) FROM fd WHERE fd MATCH 'run' ORDER BY rowid",
            &[],
        )?;
        assert_eq!(weighted.len() as u64, 2);
        assert!(bm25_close_rel(weighted[0].1, -0.62352738449460199));
        assert!(bm25_close_rel(weighted[1].1, -0.51186733868971757));
        let multi_a = bm25_query_scores(
            db,
            "SELECT rowid, bm25(fd, 3.0, 0.5) FROM fd WHERE fd MATCH 'run x'",
            &[],
        )?;
        assert_eq!(multi_a.len() as u64, 1);
        assert!(bm25_close_rel(multi_a[0].1, -1.1767018819577702));
        let multi_b = bm25_query_scores(
            db,
            "SELECT rowid, bm25(fd, 1.0, 4.0) FROM fd WHERE fd MATCH 'run x'",
            &[],
        )?;
        assert_eq!(multi_b.len() as u64, 1);
        assert!(bm25_close_rel(multi_b[0].1, -2.1747380771566709));
        let default_tail = bm25_query_scores(
            db,
            "SELECT rowid, bm25(fd, 2) FROM fd WHERE fd MATCH 'run x'",
            &[],
        )?;
        assert_eq!(default_tail.len() as u64, 1);
        assert!(bm25_close_rel(default_tail[0].1, -1.4782597795537051));
        let single =
            bm25_query_scores(db, "SELECT rowid, bm25(fd) FROM fd WHERE fd MATCH 'a'", &[])?;
        assert_eq!(single.len() as u64, 1);
        assert!(bm25_close_rel(single[0].1, -1.2131394384520442));
        let col_and = bm25_query_scores(
            db,
            "SELECT rowid, bm25(fd) FROM fd WHERE fd MATCH 'run' AND fd.a MATCH 'run' ORDER BY rowid",
            &[],
        )?;
        assert_eq!(col_and.len() as u64, 2);
        assert!(bm25_close_rel(col_and[0].1, -0.94808925786863929));
        assert!(bm25_close_rel(col_and[1].1, -0.63309907680044009));
        let neg = bm25_query_scores(
            db,
            "SELECT rowid, bm25(fd, -2.0, 1.0) FROM fd WHERE fd MATCH 'run' ORDER BY rowid",
            &[],
        )?;
        assert_eq!(neg.len() as u64, 2);
        assert!(bm25_close_rel(neg[0].1, -1.0292091943707689));
        assert!(bm25_close_rel(neg[1].1, -2.237931620317835));
        // Document frequency is measured before rowid predicates and LIMIT.
        let filtered = bm25_query_scores(
            db,
            "SELECT rowid, bm25(fd, 3.0, 0.5) FROM fd WHERE fd MATCH 'run' AND rowid = 2",
            &[],
        )?;
        assert_eq!(filtered.len() as u64, 1);
        assert!(bm25_close_rel(filtered[0].1, -0.51186733868971757));
        let sliced = bm25_query_scores(
            db,
            "SELECT rowid, bm25(fd, 3.0, 0.5) FROM fd WHERE fd MATCH 'run' ORDER BY rowid DESC LIMIT 1",
            &[],
        )?;
        assert_eq!(sliced.len() as u64, 1);
        assert_eq!(sliced[0].0, 2);
        assert!(bm25_close_rel(sliced[0].1, -0.51186733868971757));
        // Prefix phrases sum every matching token occurrence in the document.
        bm25_exec_all(
            db,
            &[
                Str::lit("CREATE VIRTUAL TABLE fp USING fts5(a, b);"),
                Str::lit(
                    "INSERT INTO fp(rowid, a, b) VALUES (1, 'cat car', 'dog'), (2, 'cat', 'dog'), (3, 'fox', 'hen');",
                ),
            ],
        )?;
        let pref1 = bm25_query_scores(
            db,
            "SELECT rowid, bm25(fp, 1, 1) FROM fp WHERE fp MATCH 'ca*' ORDER BY rowid",
            &[],
        )?;
        assert_eq!(pref1.len() as u64, 2);
        assert!(bm25_close_rel(pref1[0].1, -1.2727272727272728e-6));
        assert!(bm25_close_rel(pref1[1].1, -1.0620689655172414e-6));
        let pref2 = bm25_query_scores(
            db,
            "SELECT rowid, bm25(fp, 2, 1) FROM fp WHERE fp MATCH 'ca*' ORDER BY rowid",
            &[],
        )?;
        assert_eq!(pref2.len() as u64, 2);
        assert!(bm25_close_rel(pref2[0].1, -1.6125654450261781e-6));
        assert!(bm25_close_rel(pref2[1].1, -1.4325581395348839e-6));
        // Repeated MATCH clauses and repeated tokens inside one MATCH both accumulate.
        let dup_and = bm25_query_scores(
            db,
            "SELECT rowid, bm25(fd) FROM fd WHERE fd MATCH 'a' AND fd MATCH 'a' AND fd MATCH 'a'",
            &[],
        )?;
        assert_eq!(dup_and.len() as u64, 1);
        assert!(bm25_close_rel(dup_and[0].1, -3.0 * 1.2131394384520442));
        let dup_tok = bm25_query_scores(
            db,
            "SELECT rowid, bm25(fd) FROM fd WHERE fd MATCH 'a a'",
            &[],
        )?;
        assert_eq!(dup_tok.len() as u64, 1);
        assert!(bm25_close_rel(dup_tok[0].1, -2.0 * 1.2131394384520442));
        Ok(())
    }
}

#[test]
fn bm25_coerces_weights_handles_non_finite_results_and_supports_more_than_eight_columns()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/bm25_weights.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        bm25_exec_all(
            db,
            &[
                Str::lit("CREATE VIRTUAL TABLE f USING fts5(a, b);"),
                Str::lit(
                    "INSERT INTO f(rowid, a, b) VALUES (1, 'cafe', 'x y'), (2, 'z', 'cafe w'), (3, 'p', 'q r');",
                ),
            ],
        )?;
        let coerced = bm25_query_scores(
            db,
            "SELECT rowid, bm25(f, 'abc', X'32') FROM f WHERE f MATCH 'cafe' ORDER BY rowid",
            &[],
        )?;
        assert_eq!(coerced.len() as u64, 2);
        assert_eq!(coerced[0].1.to_bits(), 0);
        assert!(bm25_close_rel(coerced[1].1, -1.375e-6));
        let prefix_num = bm25_query_scores(
            db,
            "SELECT rowid, bm25(f, '  3.5xyz', 1) FROM f WHERE f MATCH 'cafe' AND rowid = 1",
            &[],
        )?;
        assert_eq!(prefix_num.len() as u64, 1);
        assert!(bm25_close_rel(prefix_num[0].1, -1.6382978723404257e-6));
        let null_w = bm25_query_scores(
            db,
            "SELECT rowid, bm25(f, NULL, 1) FROM f WHERE f MATCH 'cafe' AND rowid = 1",
            &[],
        )?;
        assert_eq!(null_w[0].1.to_bits(), 0);
        let neg_zero = bm25_query_scores(
            db,
            "SELECT rowid, bm25(f, -0.0, 1) FROM f WHERE f MATCH 'cafe' AND rowid = 1",
            &[],
        )?;
        assert_eq!(neg_zero[0].1.to_bits(), 0);
        let extra = bm25_query_scores(
            db,
            "SELECT rowid, bm25(f, 1, 2, 3, 4) FROM f WHERE f MATCH 'cafe' ORDER BY rowid",
            &[],
        )?;
        assert!(bm25_close_rel(extra[0].1, -1.0e-6));
        assert!(bm25_close_rel(extra[1].1, -1.375e-6));
        let bound = bm25_query_scores(
            db,
            "SELECT rowid, bm25(f, ?1, ?2) FROM f WHERE f MATCH ?3 AND rowid = 1",
            &[
                OwnedVal::Real(5.0),
                OwnedVal::Real(1.0),
                OwnedVal::Text(own_bytes(b"cafe")),
            ],
        )?;
        assert!(bm25_close_rel(bound[0].1, -1.7741935483870966e-6));
        // Zero denominator yields +Inf; overflowed numerator yields -Inf; Inf/Inf yields NULL.
        let pos_inf = bm25_query_single(
            db,
            "SELECT bm25(f, -1.2) FROM f WHERE f MATCH 'cafe' AND rowid = 1",
        )?;
        assert!(matches!(&pos_inf, OwnedVal::Real(v) if *v == f64::INFINITY));
        let neg_inf = bm25_query_single(
            db,
            "SELECT bm25(f, 1e308, 1) FROM f WHERE f MATCH 'cafe' AND rowid = 1",
        )?;
        assert!(matches!(&neg_inf, OwnedVal::Real(v) if *v == -f64::INFINITY));
        assert!(matches!(
            bm25_query_single(
                db,
                "SELECT bm25(f, 1e999, 1) FROM f WHERE f MATCH 'cafe' AND rowid = 1"
            )?,
            OwnedVal::Null
        ));
        assert!(matches!(
            bm25_query_single(
                db,
                "SELECT bm25(f, -1e999, 1) FROM f WHERE f MATCH 'cafe' AND rowid = 1"
            )?,
            OwnedVal::Null
        ));
        assert!(matches!(
            bm25_query_single(
                db,
                "SELECT bm25(f, '1e999', 1) FROM f WHERE f MATCH 'cafe' AND rowid = 1"
            )?,
            OwnedVal::Null
        ));
        // An infinite weight on a column with zero hits does not poison the score with NaN.
        let unused_inf = bm25_query_scores(
            db,
            "SELECT rowid, bm25(f, 1, 1e999) FROM f WHERE f MATCH 'cafe' AND rowid = 1",
            &[],
        )?;
        assert!(bm25_close_rel(unused_inf[0].1, -1.0e-6));
        // Extra arguments beyond the column count are still evaluated for errors.
        assert!(matches!(
            db.exec("SELECT bm25(f, 1, 2, bm25(1)) FROM f WHERE f MATCH 'cafe'"),
            Err(Error::Sql(_))
        ));
        // Scans without MATCH return 0.0.
        let no_match =
            bm25_query_scores(db, "SELECT rowid, bm25(f, 5, 2) FROM f ORDER BY rowid", &[])?;
        assert_eq!(no_match.len() as u64, 3);
        assert_eq!(no_match[0].1.to_bits(), 0);
        assert_eq!(no_match[2].1.to_bits(), 0);
        // More than eight column weights spill cleanly past the inline array.
        bm25_exec_all(
            db,
            &[
                Str::lit(
                    "CREATE VIRTUAL TABLE fw USING fts5(c0, c1, c2, c3, c4, c5, c6, c7, c8, c9);",
                ),
                Str::lit(
                    "INSERT INTO fw(rowid, c0, c1, c2, c3, c4, c5, c6, c7, c8, c9) VALUES (1, 'k', '', '', '', '', '', '', '', '', ''), (2, '', '', '', '', '', '', '', '', '', 'k');",
                ),
            ],
        )?;
        let wide = bm25_query_scores(
            db,
            "SELECT rowid, bm25(fw, 1, 1, 1, 1, 1, 1, 1, 1, 1, 10) AS s FROM fw WHERE fw MATCH 'k' ORDER BY s, rowid",
            &[],
        )?;
        assert_eq!(wide.len() as u64, 2);
        assert_eq!(wide[0].0, 2);
        assert_eq!(wide[1].0, 1);
        assert!(bm25_close_rel(wide[0].1, -1.9642857142857144e-6));
        assert!(bm25_close_rel(wide[1].1, -1.0e-6));
        // Column-filtered MATCH counts n_hit only in the filtered column (matching SQLite 3.55.0).
        bm25_exec_all(
            db,
            &[
                Str::lit("CREATE VIRTUAL TABLE fc USING fts5(a, b);"),
                Str::lit(
                    "INSERT INTO fc(rowid, a, b) VALUES (1, 'alpha beta', 'gamma'), (2, 'delta', 'alpha'), (3, 'epsilon', 'zeta');",
                ),
            ],
        )?;
        let fc_a = bm25_query_scores(
            db,
            "SELECT rowid, bm25(fc) FROM fc WHERE a MATCH 'alpha' ORDER BY rowid",
            &[],
        )?;
        assert!(fc_a.len() == 1 && fc_a[0].0 == 1);
        assert!(bm25_close_rel(fc_a[0].1, -0.45736712825559644));
        let fc_all = bm25_query_scores(
            db,
            "SELECT rowid, bm25(fc) FROM fc WHERE fc MATCH 'alpha' ORDER BY rowid",
            &[],
        )?;
        assert_eq!(fc_all.len() as u64, 2);
        assert!(bm25_close_rel(fc_all[0].1, -8.953488372093024e-7));
        assert!(bm25_close_rel(fc_all[1].1, -1.0620689655172414e-6));
        // Ascending LIMIT 1 must still keep untruncated n_hit (not the bounded rowid-only shortcut).
        let fc_lim = bm25_query_scores(
            db,
            "SELECT rowid, bm25(fc) FROM fc WHERE fc MATCH 'alpha' ORDER BY rowid LIMIT 1",
            &[],
        )?;
        assert!(fc_lim.len() == 1 && fc_lim[0].0 == 1);
        assert!(bm25_close_rel(fc_lim[0].1, -8.953488372093024e-7));
        Ok(())
    }
}

#[test]
fn bm25_resolves_aliases_joins_derived_tables_external_content_and_invalid_contexts() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/bm25_scope.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        bm25_exec_all(
            db,
            &[
                Str::lit("CREATE VIRTUAL TABLE f USING fts5(a, b);"),
                Str::lit(
                    "INSERT INTO f(rowid, a, b) VALUES (1, 'cafe', 'x y'), (2, 'z', 'cafe w'), (3, 'p', 'q r');",
                ),
                Str::lit("CREATE TABLE weights(id INT, w REAL);"),
                Str::lit("INSERT INTO weights VALUES (1, 5.0), (2, 0.5);"),
                Str::lit("CREATE TABLE empty_t(a INT);"),
                Str::lit("CREATE TABLE ext(id INTEGER PRIMARY KEY, a TEXT);"),
                Str::lit("INSERT INTO ext VALUES (1, 'cafe');"),
                Str::lit(
                    "CREATE VIRTUAL TABLE fe USING fts5(a, content='ext', content_rowid='id');",
                ),
                Str::lit("INSERT INTO fe(rowid, a) VALUES (1, 'cafe');"),
                Str::lit("DELETE FROM ext WHERE id = 1;"),
            ],
        )?;
        // Column labels stay intact and SELECT * hides the auxiliary stats column.
        let st = db.prepare(
            "SELECT *, bm25(f), bm25(f, 2, 1) AS score FROM f WHERE f MATCH 'cafe' LIMIT 1",
        )?;
        let label_res = 'try_3: {
            assert_eq!(st.column_count(), 4);
            assert!(
                match st.column_name(2) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                } == b"bm25(f)"
            );
            assert!(
                match st.column_name(3) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                } == b"score"
            );
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = label_res {
            return Err(e.into());
        }
        // Aliased and schema-qualified references.
        assert!(bm25_close_rel(
            bm25_query_scores(
                db,
                "SELECT rowid, bm25(f) FROM f AS x WHERE x.f MATCH 'cafe' AND rowid = 1",
                &[]
            )?[0]
                .1,
            -1.0e-6
        ));
        assert!(bm25_close_rel(
            bm25_query_scores(
                db,
                "SELECT rowid, bm25(x.f) FROM f AS x WHERE x.f MATCH 'cafe' AND rowid = 1",
                &[]
            )?[0]
                .1,
            -1.0e-6
        ));
        assert!(bm25_close_rel(
            bm25_query_scores(
                db,
                "SELECT rowid, bm25(main.f.f) FROM f WHERE f MATCH 'cafe' AND rowid = 1",
                &[]
            )?[0]
                .1,
            -1.0e-6
        ));
        assert!(matches!(
            db.exec("SELECT bm25(x) FROM f AS x WHERE x.f MATCH 'cafe'"),
            Err(Error::NotFound)
        ));
        assert!(matches!(
            db.exec("SELECT bm25(f.f) FROM f AS x WHERE x.f MATCH 'cafe'"),
            Err(Error::NotFound)
        ));
        assert!(matches!(
            db.exec("SELECT bm25(main.f) FROM f WHERE f MATCH 'cafe'"),
            Err(Error::NotFound)
        ));
        assert!(matches!(
            db.exec("SELECT bm25(a) FROM f WHERE f MATCH 'cafe'"),
            Err(Error::Sql(_))
        ));
        // Ambiguity and shadowing with joins and CTEs.
        assert!(matches!(
            db.exec("SELECT bm25(f) FROM f JOIN (SELECT 1 AS f) t WHERE f.f MATCH 'cafe'"),
            Err(Error::Ambiguous)
        ));
        assert!(matches!(
            db.exec(
                "SELECT bm25(f) FROM f AS a JOIN f AS b ON a.rowid = b.rowid WHERE a.f MATCH 'cafe'"
            ),
            Err(Error::Ambiguous)
        ));
        assert!(matches!(
            db.exec("SELECT bm25(t.f) FROM f JOIN (SELECT 1 AS f) t WHERE f.f MATCH 'cafe'"),
            Err(Error::Sql(_))
        ));
        assert!(bm25_close_rel(bm25_query_scores(db, "SELECT f.rowid, bm25(f.f) FROM f JOIN (SELECT 1 AS f) t WHERE f.f MATCH 'cafe' AND f.rowid = 1", &[])?[0].1, -1.0e-6));
        assert!(bm25_close_rel(bm25_query_scores(db, "WITH c(f) AS (SELECT 1) SELECT main.f.rowid, bm25(main.f.f) FROM main.f JOIN c AS f ON 1 = 1 WHERE main.f.f MATCH 'cafe' AND main.f.rowid = 1", &[])?[0].1, -1.0e-6));
        assert!(bm25_query_scores(db, "WITH weights(f) AS (SELECT 1) SELECT main.f.rowid, bm25(main.f.f) FROM main.f JOIN weights AS f ON 1 = 1 WHERE main.f.rowid = 1", &[])?[0].1 == 0.0);
        assert!(bm25_close_rel(bm25_query_scores(db, "WITH weights(f) AS (SELECT 1) SELECT main.f.rowid, bm25(main.f.f) FROM main.f JOIN weights AS f ON 1 = 1 WHERE main.f.f MATCH 'cafe' AND main.f.rowid = 1", &[])?[0].1, -1.0e-6));
        // Self-join scores distinct rows and MATCH terms independently in one query (SQLite 3.55.0 oracle).
        let sj = db.query("SELECT a.rowid, b.rowid, bm25(a.f, 10, 1), bm25(b.f, 1, 10) FROM f AS a JOIN f AS b ON a.rowid <> b.rowid WHERE a.f MATCH 'cafe' AND b.f MATCH 'x'")?;
        assert_eq!(sj.rows.len() as u64, 1);
        assert!(matches!(sj.rows[0].vals[0], OwnedVal::Int(2)));
        assert!(matches!(sj.rows[0].vals[1], OwnedVal::Int(1)));
        assert!(matches!(&sj.rows[0].vals[2], OwnedVal::Real(sa) if bm25_close_rel(*sa, -1.0e-6)));
        assert!(
            matches!(&sj.rows[0].vals[3], OwnedVal::Real(sb) if bm25_close_rel(*sb, -1.003407475254625))
        );
        // Dynamic joined-column weights, WHERE, DISTINCT, derived table, and UNION ALL.
        let dyn_w = bm25_query_scores(
            db,
            "SELECT f.rowid, bm25(f, w.w, 1.0) FROM f JOIN weights w ON w.id = f.rowid WHERE f MATCH 'cafe' ORDER BY f.rowid",
            &[],
        )?;
        assert!(bm25_close_rel(dyn_w[0].1, -1.7741935483870966e-6));
        assert!(bm25_close_rel(dyn_w[1].1, -1.0e-6));
        assert!(fts_t_rows_eq(
            &fts_t_ids(
                db,
                "SELECT rowid FROM f WHERE f MATCH 'cafe' AND bm25(f, 10, 1) < -1.5e-6",
                &[]
            )?,
            &[1]
        ));
        assert_eq!(
            fts_t_row_count(
                db,
                "SELECT DISTINCT bm25(f, 2, 1) FROM f WHERE f MATCH 'cafe'"
            )?,
            2
        );
        assert_eq!(
            fts_t_row_count(
                db,
                "SELECT * FROM (SELECT rowid, bm25(f, 2, 1) AS sc FROM f WHERE f MATCH 'cafe') ORDER BY sc"
            )?,
            2
        );
        assert_eq!(
            fts_t_row_count(
                db,
                "SELECT bm25(f) FROM f WHERE f MATCH 'cafe' UNION ALL SELECT bm25(f) FROM f WHERE f MATCH 'cafe'"
            )?,
            4
        );
        // LEFT JOIN: matched row succeeds, unmatched row fails, skipped CASE branch succeeds.
        assert!(bm25_close_rel(bm25_query_scores(db, "SELECT t.id, bm25(f) FROM (SELECT 1 AS id) t LEFT JOIN f ON f.rowid = t.id AND f.f MATCH 'cafe'", &[])?[0].1, -1.0e-6));
        assert!(matches!(db.exec("SELECT bm25(f) FROM (SELECT 1 AS id) t LEFT JOIN f ON f.rowid = 99 AND f.f MATCH 'cafe'"), Err(Error::Sql(_))));
        assert!(bm25_query_scores(db, "SELECT t.id, CASE WHEN f.rowid IS NULL THEN 0.0 ELSE bm25(f) END FROM (SELECT 1 AS id) t LEFT JOIN f ON f.rowid = 99 AND f.f MATCH 'cafe'", &[])?[0].1 == 0.0);
        // Unlowered calls fail when evaluated, but yield zero rows on empty inputs or LIMIT 0.
        assert!(matches!(db.exec("SELECT bm25()"), Err(Error::Sql(_))));
        assert!(matches!(db.exec("SELECT bm25(1)"), Err(Error::Sql(_))));
        assert_eq!(fts_t_row_count(db, "SELECT bm25(a) FROM empty_t")?, 0);
        assert_eq!(
            fts_t_row_count(db, "SELECT bm25(1) FROM f WHERE f MATCH 'cafe' LIMIT 0")?,
            0
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT bm25(f) FROM f WHERE f MATCH 'cafe' LIMIT 0")?,
            0
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT bm25(f) FROM f WHERE f MATCH 'nope'")?,
            0
        );
        assert!(matches!(
            db.exec("SELECT rowid, bm25(f) FROM f WHERE f MATCH bm25(1)"),
            Err(Error::Sql(_))
        ));
        // Missing external-content row does not fail bm25() alone, only declared-column reads.
        let ext_ok = bm25_query_scores(
            db,
            "SELECT rowid, bm25(fe) FROM fe WHERE fe MATCH 'cafe'",
            &[],
        )?;
        assert_eq!(ext_ok.len() as u64, 1);
        assert!(bm25_close_rel(ext_ok[0].1, -1.0e-6));
        let ext_case = bm25_query_scores(
            db,
            "SELECT rowid, CASE WHEN 0 THEN a ELSE bm25(fe) END FROM fe WHERE fe MATCH 'cafe'",
            &[],
        )?;
        assert!(bm25_close_rel(ext_case[0].1, -1.0e-6));
        assert!(matches!(
            db.exec("SELECT rowid, a, bm25(fe) FROM fe WHERE fe MATCH 'cafe'"),
            Err(Error::Corrupt)
        ));
        assert!(matches!(
            db.exec("SELECT bm25(a) FROM fe WHERE fe MATCH 'cafe'"),
            Err(Error::Corrupt)
        ));
        assert_eq!(fts_t_row_count(db, "SELECT rowid, bm25(fe) FROM fe")?, 0);
        let _ = db.exec("INSERT INTO ext VALUES (2, 'tea');")?;
        let ext_scan = bm25_query_scores(db, "SELECT rowid, bm25(fe) FROM fe ORDER BY rowid", &[])?;
        assert!(ext_scan.len() == 1 && ext_scan[0].0 == 2 && ext_scan[0].1.to_bits() == 0);
        // Distinct FTS5 tables sharing an alias, USING column merge, COLLATE on arg0, and TVF guard.
        bm25_exec_all(
            db,
            &[
                Str::lit("CREATE VIRTUAL TABLE f2 USING fts5(a);"),
                Str::lit("INSERT INTO f2(rowid, a) VALUES (1, 'hi'), (2, 'other'), (3, 'third');"),
                Str::lit("CREATE VIRTUAL TABLE fu USING fts5(a);"),
                Str::lit("CREATE TABLE u_rhs(a TEXT, f INT);"),
                Str::lit("INSERT INTO u_rhs VALUES ('cafe', 1);"),
            ],
        )?;
        let same_alias = bm25_query_scores(
            db,
            "SELECT 1, bm25(f) + bm25(f2) FROM f AS x JOIN f2 AS x ON 1 = 1 WHERE f MATCH 'cafe' AND f2 MATCH 'hi' LIMIT 1",
            &[],
        )?;
        assert!(same_alias.len() == 1 && bm25_close_rel(same_alias[0].1, -0.5108266237659908));
        let same_a = bm25_query_scores(
            db,
            "SELECT 1, bm25(f) FROM f AS x JOIN f2 AS x ON 1 = 1 WHERE f MATCH 'cafe' AND f2 MATCH 'hi' LIMIT 1",
            &[],
        )?;
        assert!(bm25_close_rel(same_a[0].1, -1.0e-6));
        assert!(matches!(
            db.exec("SELECT bm25(f) FROM f JOIN u_rhs USING(a) WHERE f.f MATCH 'cafe'"),
            Err(Error::Ambiguous)
        ));
        assert!(matches!(
            db.exec("SELECT bm25(a) FROM f JOIN u_rhs USING(a) WHERE f.f MATCH 'cafe'"),
            Err(Error::Sql(_))
        ));
        let using_ok = bm25_query_scores(
            db,
            "SELECT f.rowid, bm25(f.f) FROM f JOIN u_rhs USING(a) WHERE a MATCH 'cafe'",
            &[],
        )?;
        assert!(using_ok.len() == 1 && bm25_close_rel(using_ok[0].1, -0.5108256237659907));
        assert_eq!(
            fts_t_row_count(db, "SELECT bm25(a) FROM fu JOIN empty_t USING(a)")?,
            0
        );
        assert_eq!(
            fts_t_row_count(
                db,
                "SELECT bm25(x) FROM fu JOIN (SELECT 1 AS x WHERE 0) tx1 ON 1 = 1 JOIN (SELECT 1 AS x WHERE 0) tx2 USING(x)"
            )?,
            0
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT bm25(fu COLLATE NOCASE) FROM fu")?,
            0
        );
        assert_eq!(
            fts_t_row_count(db, "SELECT bm25(fu COLLATE BINARY) FROM fu")?,
            0
        );
        assert_eq!(
            fts_t_row_count(
                db,
                "SELECT bm25(f COLLATE NOCASE) FROM f WHERE f MATCH 'cafe' LIMIT 0"
            )?,
            0
        );
        assert!(matches!(
            db.exec("SELECT bm25(f COLLATE NOCASE) FROM f WHERE f MATCH 'cafe'"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("SELECT bm25(f COLLATE BINARY) FROM f WHERE f MATCH 'cafe'"),
            Err(Error::Sql(_))
        ));
        assert_eq!(
            fts_t_row_count(
                db,
                "SELECT 1 FROM empty_t, json_each('[1]') WHERE bm25(1) = 0"
            )?,
            0
        );
        assert_eq!(
            fts_t_row_count(
                db,
                "SELECT 1 FROM json_each('[1]') CROSS JOIN fu WHERE bm25(fu COLLATE NOCASE) = 0"
            )?,
            0
        );
        assert_eq!(
            fts_t_row_count(
                db,
                "SELECT 1 FROM u_rhs, json_each('[1]'), fu WHERE bm25(fu COLLATE NOCASE) = 0"
            )?,
            0
        );
        assert!(matches!(
            db.exec("SELECT * FROM json_each(bm25(fu COLLATE NOCASE)), fu"),
            Err(Error::NotFound)
        ));
        // Corrupt _docsize (short, trailing, missing) and _data avg (total_tokens == 0, n_hit > n_row).
        bm25_exec_all(
            db,
            &[
                Str::lit("CREATE VIRTUAL TABLE fbad USING fts5(a, b);"),
                Str::lit(
                    "INSERT INTO fbad(rowid, a, b) VALUES (1, 'ok', 'two'), (2, 'ok', 'three');",
                ),
                Str::lit("BEGIN IMMEDIATE;"),
            ],
        )?;
        let Some(fbad_cat) = &db.session.catalog else {
            return Err(Error::Corrupt.into());
        };
        let Some(fbad_fi) = fbad_cat.schema.fts_index("fbad") else {
            return Err(Error::Corrupt.into());
        };
        let fbad_sh = fts_open_shadows_cat(fbad_cat, &fbad_cat.schema.fts[fbad_fi as usize])?;
        fts_put_blob(
            &mut db.session.pager,
            &fbad_sh.docsize,
            1,
            b"\x01",
            &mut db.session.tree,
        )?;
        assert!(matches!(
            db.exec("SELECT bm25(fbad) FROM fbad WHERE fbad MATCH 'ok'"),
            Err(Error::Corrupt)
        ));
        fts_put_blob(
            &mut db.session.pager,
            &fbad_sh.docsize,
            1,
            b"\x01\x01\x00",
            &mut db.session.tree,
        )?;
        assert!(matches!(
            db.exec("SELECT bm25(fbad) FROM fbad WHERE fbad MATCH 'ok'"),
            Err(Error::Corrupt)
        ));
        fts_del_rowid(
            &mut db.session.pager,
            &fbad_sh.docsize,
            1,
            &mut db.session.tree,
        )?;
        assert!(matches!(
            db.exec("SELECT bm25(fbad) FROM fbad WHERE fbad MATCH 'ok'"),
            Err(Error::Corrupt)
        ));
        fts_put_blob(
            &mut db.session.pager,
            &fbad_sh.docsize,
            1,
            b"\x01\x01",
            &mut db.session.tree,
        )?;
        fts_put_blob(
            &mut db.session.pager,
            &fbad_sh.data,
            FTS_AVG_ROWID,
            b"\x02\x00\x00",
            &mut db.session.tree,
        )?;
        assert!(matches!(
            db.exec("SELECT bm25(fbad) FROM fbad WHERE fbad MATCH 'ok'"),
            Err(Error::Corrupt)
        ));
        fts_put_blob(
            &mut db.session.pager,
            &fbad_sh.data,
            FTS_AVG_ROWID,
            b"\x01\x02\x02",
            &mut db.session.tree,
        )?;
        assert!(matches!(
            db.exec("SELECT bm25(fbad) FROM fbad WHERE fbad MATCH 'ok'"),
            Err(Error::Corrupt)
        ));
        let _ = db.exec("ROLLBACK;")?;
        // Retained-memory accounting keeps live by_id and non-MATCH env.retained bounded.
        let pad = "x".repeat(400);
        let big = format!("ok {pad}");
        bm25_exec_all(
            db,
            &[
                Str::lit("CREATE TABLE ext_mem(k INT, body TEXT);"),
                Str::lit(
                    "CREATE VIRTUAL TABLE fe_mem USING fts5(body, content='ext_mem', content_rowid='k');",
                ),
            ],
        )?;
        let _ = db.exec_params(
            "INSERT INTO ext_mem VALUES (1, ?)",
            &[OwnedVal::Text(own_bytes(big.as_bytes()))],
        )?;
        let _ = db.exec_params(
            "INSERT INTO fe_mem(rowid, body) VALUES (1, ?)",
            &[OwnedVal::Text(own_bytes(big.as_bytes()))],
        )?;
        {
            let Some(cat) = &db.session.catalog else {
                return Err(Error::Corrupt.into());
            };
            let Some(fi_mem) = cat.schema.fts_index("fe_mem") else {
                return Err(Error::Corrupt.into());
            };
            let Some(fi_norm) = cat.schema.fts_index("f") else {
                return Err(Error::Corrupt.into());
            };
            let mut q_ext = parse_bound("SELECT body FROM fe_mem WHERE fe_mem MATCH 'ok'", &[])?;
            let mut env_ext = Scope {
                tables: Vec::new(),
                retained: 0,
                statements: 0,
                params: &[],
                hash_key: cat.schema.hash_key,
                bindings: Vec::new(),
                visible: None,
                view_stack: Vec::new(),
                pass: ReadPass::Direct,
                describe_only: false,
                no_values_merge: false,
                no_cte_cache: false,
                cte_cache_floor: 0,
                temp_desc: Vec::new(),
                outer: None,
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
            env_ext.fts_plans = fts_prepare_query(
                &mut db.session.pager,
                &mut q_ext,
                &cat.schema,
                &mut env_ext,
                1,
            )?;
            // 700 B fits by_id (499 B) or rel (531 B) alone, not both live together (1,030 B).
            env_ext.retained = MAX_RETAINED - 700;
            assert!(matches!(
                fts_source_relation(&mut db.session.pager, &cat.schema, &env_ext, fi_mem, 0),
                Err(Error::ResourceLimit)
            ));
            env_ext.retained = MAX_RETAINED - 1_200;
            assert!(matches!(
                fts_source_relation(&mut db.session.pager, &cat.schema, &env_ext, fi_mem, 0),
                Ok(_)
            ));
            let env_scan = Scope {
                tables: Vec::new(),
                retained: MAX_RETAINED - 100,
                statements: 0,
                params: &[],
                hash_key: cat.schema.hash_key,
                bindings: Vec::new(),
                visible: None,
                view_stack: Vec::new(),
                pass: ReadPass::Direct,
                describe_only: false,
                no_values_merge: false,
                no_cte_cache: false,
                cte_cache_floor: 0,
                temp_desc: Vec::new(),
                outer: None,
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
            assert!(matches!(
                fts_source_relation(&mut db.session.pager, &cat.schema, &env_scan, fi_mem, 0),
                Err(Error::ResourceLimit)
            ));
            assert!(matches!(
                fts_source_relation(&mut db.session.pager, &cat.schema, &env_scan, fi_norm, 0),
                Err(Error::ResourceLimit)
            ));
        }
        let bad_hit: Vec<FtsTokenHit> = vec![FtsTokenHit {
            rowid: 1,
            positions: vec![2 << 32],
        }];
        let mut bad_ret: u64 = 0;
        assert!(matches!(
            compact_phrase_hits(&bad_hit, &[1], 2, 1, &mut bad_ret),
            Err(Error::Corrupt)
        ));
        Ok(())
    }
}

#[test]
fn bm25_ranks_contentless_delete_porter_unicode61_remove_diacritics_2_wal_join_reads() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let writer = Database::open_writer("/bm25_wal.db", "/")?;
        let mut writer_scope = Scoped::new(writer, Database::close);
        let writer = &mut *writer_scope;
        // Leave deletes, re-insert, and a new combining-diacritic row uncheckpointed in WAL.
        bm25_exec_all(
            writer,
            &[
                Str::lit("PRAGMA journal_mode = WAL;"),
                Str::lit("PRAGMA wal_autocheckpoint = 0;"),
                Str::lit(
                    "CREATE TABLE docs(id INTEGER PRIMARY KEY, slug TEXT NOT NULL, updated INTEGER NOT NULL);",
                ),
                Str::lit(
                    "CREATE VIRTUAL TABLE docs_fts USING fts5(title, summary, body, notes, content='', contentless_delete=1, tokenize='porter unicode61 remove_diacritics 2');",
                ),
                Str::lit("BEGIN;"),
                Str::lit(
                    "INSERT INTO docs VALUES (1, 'title-hit', 100), (2, 'deleted', 200), (3, 'notes-hit', 300), (4, 'reborn', 400), (5, 'other', 500);",
                ),
                Str::lit(
                    "INSERT INTO docs_fts(rowid, title, summary, body, notes) VALUES (1, 'Café résumé', 'x', 'running bridges', 'y'), (2, 'Café café', 'café', 'secret running', 'z'), (3, 'alpha', 'beta', 'gamma', 'café'), (4, 'old', 'old', 'café', 'old'), (5, 'plain', 'text', 'here', 'now');",
                ),
                Str::lit("COMMIT;"),
                Str::lit("PRAGMA wal_checkpoint(TRUNCATE);"),
                Str::lit("BEGIN;"),
                Str::lit("DELETE FROM docs WHERE id = 2;"),
                Str::lit("DELETE FROM docs_fts WHERE rowid = 2;"),
                Str::lit("DELETE FROM docs_fts WHERE rowid = 4;"),
                Str::lit(
                    "INSERT INTO docs_fts(rowid, title, summary, body, notes) VALUES (4, 'reborn', 'Café', 'naïve runs', 'ok');",
                ),
                Str::lit("INSERT INTO docs VALUES (6, 'body-hit', 600);"),
                Str::lit(
                    "INSERT INTO docs_fts(rowid, title, summary, body, notes) VALUES (6, 'plain', 'item', 'Cafe\u{0301} bridged', 'ok');",
                ),
                Str::lit("COMMIT;"),
            ],
        )?;
        let reader = Database::open("/bm25_wal.db")?;
        let mut reader_scope = Scoped::new(reader, Database::close);
        let reader = &mut *reader_scope;
        let ranked = bm25_query_scores(
            reader,
            "SELECT d.id, bm25(docs_fts, 10.0, 4.0, 2.0, 1.0) AS score FROM docs_fts JOIN docs d ON d.id = docs_fts.rowid WHERE docs_fts MATCH ?1 ORDER BY score, d.id LIMIT 3",
            &[OwnedVal::Text(own_bytes(b"cafe"))],
        )?;
        assert_eq!(ranked.len() as u64, 3);
        assert_eq!(ranked[0].0, 1);
        assert_eq!(ranked[1].0, 4);
        assert_eq!(ranked[2].0, 6);
        assert!(bm25_close_rel(ranked[0].1, -1.9256017505470457e-6));
        assert!(bm25_close_rel(ranked[1].1, -1.6801909307875896e-6));
        assert!(bm25_close_rel(ranked[2].1, -1.3590733590733593e-6));
        // Deleted row stays invisible and its tokens do not match.
        assert_eq!(
            fts_t_row_count(
                reader,
                "SELECT rowid, bm25(docs_fts) FROM docs_fts WHERE docs_fts MATCH 'secret'"
            )?,
            0
        );
        assert_eq!(
            fts_t_row_count(
                reader,
                "SELECT rowid, bm25(docs_fts) FROM docs_fts WHERE docs_fts MATCH 'old'"
            )?,
            0
        );
        // Porter stemming plus diacritic folding combines in multi-term weighted search;
        // row 6 (5 tokens) outranks row 1 (6 tokens) because 'bridge' carries the higher IDF.
        let stemmed = bm25_query_scores(
            reader,
            "SELECT d.id, bm25(docs_fts, 10.0, 4.0, 2.0, 1.0) AS score FROM docs_fts JOIN docs d ON d.id = docs_fts.rowid WHERE docs_fts MATCH 'cafe bridge' ORDER BY score, d.id",
            &[],
        )?;
        assert_eq!(stemmed.len() as u64, 2);
        assert_eq!(stemmed[0].0, 6);
        assert_eq!(stemmed[1].0, 1);
        assert!(bm25_close_rel(stemmed[0].1, -0.45729181193307705));
        assert!(bm25_close_rel(stemmed[1].1, -0.4322582295822869));
        Ok(())
    }
}

#[test]
fn pragma_trusted_schema_off_rejects_bm25_in_views_triggers_and_check_constraints() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/bm25_trust.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        // Avoid MATCH here so trusted_schema = OFF assertions isolate bm25(f) from FtsMatch gating.
        bm25_exec_all(
            db,
            &[
                Str::lit("CREATE VIRTUAL TABLE f USING fts5(a);"),
                Str::lit("INSERT INTO f(rowid, a) VALUES (1, 'cafe');"),
                Str::lit("CREATE TABLE empty_t(a INT);"),
                Str::lit("CREATE TABLE log(v REAL);"),
                Str::lit("CREATE VIEW vf AS SELECT rowid, bm25(f) AS sc FROM f WHERE rowid = 1;"),
                Str::lit("CREATE VIEW ve AS SELECT bm25(a) FROM empty_t;"),
                Str::lit(
                    "CREATE VIEW v_sub AS SELECT (SELECT bm25(f) FROM f WHERE rowid = 1) AS sc;",
                ),
                Str::lit("CREATE VIEW v_plain AS SELECT rowid, a FROM f;"),
                Str::lit("CREATE TABLE t_chk(x INT CHECK(1 = 1 OR bm25(x) = 0));"),
                Str::lit("INSERT INTO t_chk VALUES (1);"),
                Str::lit("CREATE TABLE t_tr(x INT);"),
                Str::lit(
                    "CREATE TRIGGER tr_ins AFTER INSERT ON t_tr BEGIN INSERT INTO log SELECT bm25(f) FROM f WHERE rowid = 1; END;",
                ),
                Str::lit("CREATE TABLE t_when(x INT);"),
                Str::lit(
                    "CREATE TRIGGER tr_when AFTER INSERT ON t_when WHEN 0 BEGIN SELECT bm25(1); END;",
                ),
                Str::lit("CREATE TABLE t_when_sub(x INT);"),
                Str::lit(
                    "CREATE TRIGGER tr_when_sub AFTER INSERT ON t_when_sub WHEN 0 AND EXISTS (SELECT bm25(1)) BEGIN SELECT 1; END;",
                ),
                Str::lit("CREATE TABLE t_guard(x INT);"),
                Str::lit(
                    "CREATE TRIGGER tr_guard AFTER INSERT ON t_guard WHEN 0 AND bm25(NEW.x) = 0 BEGIN SELECT 1; END;",
                ),
                Str::lit("CREATE TABLE src(id INTEGER PRIMARY KEY, a TEXT);"),
                Str::lit(
                    "CREATE TRIGGER tr_sync AFTER INSERT ON src BEGIN INSERT INTO f(rowid, a) VALUES (NEW.id, NEW.a); END;",
                ),
                Str::lit("CREATE TABLE t_alt(x INT);"),
            ],
        )?;
        // Allowed in views while trusted_schema is ON; pre-prepared handles fail after flipping OFF.
        assert_eq!(fts_t_row_count(db, "SELECT * FROM vf")?, 1);
        assert_eq!(fts_t_row_count(db, "SELECT * FROM ve")?, 0);
        assert_eq!(fts_t_row_count(db, "SELECT * FROM v_sub")?, 1);
        bm25_exec_all(
            db,
            &[
                Str::lit("INSERT INTO t_tr VALUES (0);"),
                Str::lit("INSERT INTO t_when VALUES (0);"),
                Str::lit("INSERT INTO t_when_sub VALUES (0);"),
                Str::lit("INSERT INTO t_guard VALUES (0);"),
            ],
        )?;
        assert_eq!(fts_t_row_count(db, "SELECT * FROM log")?, 1);
        let mut pre = db.prepare("SELECT * FROM vf")?;
        let pre_flip = db.exec("PRAGMA trusted_schema = OFF;");
        let pre_step = pre.step(db);
        let pre_fin = checked_finish(pre, db);
        assert!(matches!(pre_flip, Ok(_)));
        assert!(matches!(pre_step, Err(Error::Sql(_))));
        assert!(matches!(pre_fin, Err(Error::Sql(_))));
        // Also cover a pre-prepared CREATE TABLE stepped after an unstepped PRAGMA prepare flips OFF.
        let _ = db.exec("PRAGMA trusted_schema = ON;")?;
        let mut pre_ddl = db.prepare("CREATE TABLE t_late(x INT CHECK(bm25(x) = 0))")?;
        let flip_res = 'try_4: {
            let off_stmt = match db.prepare("PRAGMA trusted_schema = OFF") {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match checked_finish(off_stmt, db) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            }
            Ok(())
        };
        let pre_ddl_step = pre_ddl.step(db);
        let pre_ddl_fin = checked_finish(pre_ddl, db);
        assert!(matches!(flip_res, Ok(_)));
        assert!(matches!(pre_ddl_step, Err(Error::Sql(_))));
        assert!(matches!(pre_ddl_fin, Err(Error::Sql(_))));
        // Direct top-level queries, plain FTS5 views, and FTS5 sync triggers stay allowed.
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid, bm25(f) FROM f WHERE f MATCH 'cafe'")?,
            1
        );
        assert_eq!(fts_t_row_count(db, "SELECT * FROM v_plain")?, 1);
        let _ = db.exec("INSERT INTO src VALUES (2, 'tea');")?;
        // Views (including empty-table and subquery) are rejected.
        assert!(matches!(db.exec("SELECT * FROM vf"), Err(Error::Sql(_))));
        assert!(matches!(db.exec("SELECT * FROM ve"), Err(Error::Sql(_))));
        assert!(matches!(db.exec("SELECT * FROM v_sub"), Err(Error::Sql(_))));
        // Triggers (body, skipped WHEN 0, skipped subquery, and WHEN guard) are rejected.
        assert!(matches!(
            db.exec("INSERT INTO t_tr VALUES (1)"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("INSERT INTO t_when VALUES (1)"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("INSERT INTO t_when_sub VALUES (1)"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("INSERT INTO t_guard VALUES (1)"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            prepare_error(db, "INSERT INTO t_guard VALUES (1)"),
            Some(Error::Sql(_))
        ));
        // CHECK constraints (existing, new CREATE TABLE, and ALTER TABLE) are rejected.
        assert!(matches!(
            db.exec("INSERT INTO t_chk VALUES (2)"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("CREATE TABLE t_new(x INT CHECK(bm25(x) = 0))"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("ALTER TABLE t_alt ADD COLUMN y INT CHECK(bm25(y) = 0)"),
            Err(Error::Sql(_))
        ));
        // Generated columns, partial indexes, and DEFAULT expressions reject bm25 (expression indexes are unsupported).
        assert!(matches!(
            db.exec("CREATE TABLE t_gen(x INT, y INT GENERATED ALWAYS AS (bm25(x)))"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("CREATE INDEX ix_expr ON t_alt(bm25(x))"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("CREATE INDEX ix_part ON t_alt(x) WHERE bm25(x) = 0"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("CREATE TABLE t_def(x INT DEFAULT (bm25(1)))"),
            Err(Error::Sql(_))
        ));
        // Flipping back ON re-enables the view; generated/partial-index/DEFAULT stay rejected unconditionally.
        let _ = db.exec("PRAGMA trusted_schema = ON;")?;
        assert_eq!(fts_t_row_count(db, "SELECT * FROM vf")?, 1);
        assert!(matches!(
            db.exec("CREATE TABLE t_gen_on(x INT, y INT GENERATED ALWAYS AS (bm25(x)))"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("CREATE INDEX ix_part_on ON t_alt(x) WHERE bm25(x) = 0"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("CREATE TABLE t_def_on(x INT DEFAULT (bm25(1)))"),
            Err(Error::Sql(_))
        ));
        // LIMIT/OFFSET, 0-row DML, cached view-reading trigger, INSTEAD OF, FK action,
        // BEFORE RAISE(IGNORE), transitive WHEN 0, STRICT, IF NOT EXISTS, and lifted IN.
        bm25_exec_all(
            db,
            &[
                Str::lit(
                    "CREATE VIEW v_lim_case AS SELECT 1 AS x LIMIT (CASE WHEN 1 THEN 1 ELSE bm25(1) END);",
                ),
                Str::lit("CREATE VIEW v_lim_off AS SELECT 1 AS x LIMIT 0 OFFSET bm25(1);"),
                Str::lit("CREATE VIEW v_lim_comma AS SELECT 1 AS x LIMIT bm25(1), 0;"),
                Str::lit("CREATE VIEW v_lim2 AS SELECT 1 AS x LIMIT bm25(1);"),
                Str::lit(
                    "CREATE VIEW v_in_lift AS SELECT x FROM t_alt WHERE 1 IN (SELECT t_alt.x FROM empty_t WHERE bm25(1) = 0);",
                ),
                Str::lit(
                    "CREATE VIEW v_in_lift_lim AS SELECT x FROM t_alt WHERE 1 IN (SELECT t_alt.x FROM empty_t WHERE EXISTS (SELECT 1 LIMIT bm25(1)));",
                ),
                Str::lit("CREATE TABLE t_tr_v(x INT);"),
                Str::lit(
                    "CREATE TRIGGER tr_v AFTER INSERT ON t_tr_v WHEN 0 BEGIN SELECT * FROM vf; END;",
                ),
                Str::lit("INSERT INTO t_tr_v VALUES (0);"),
                Str::lit("CREATE TABLE t_tr_lim(x INT);"),
                Str::lit(
                    "CREATE TRIGGER tr_lim AFTER INSERT ON t_tr_lim BEGIN SELECT 1 LIMIT (CASE WHEN 1 THEN 1 ELSE bm25(1) END); END;",
                ),
                Str::lit("CREATE TABLE t_tr_lim_sub(x INT);"),
                Str::lit(
                    "CREATE TRIGGER tr_lim_sub AFTER INSERT ON t_tr_lim_sub WHEN 0 BEGIN SELECT 1 LIMIT 0 OFFSET bm25(1); END;",
                ),
                Str::lit("CREATE TABLE t_tr_lim_when(x INT);"),
                Str::lit(
                    "CREATE TRIGGER tr_lim_when AFTER INSERT ON t_tr_lim_when WHEN NEW.x = 99 AND EXISTS (SELECT 1 LIMIT (CASE WHEN 1 THEN 1 ELSE bm25(1) END)) BEGIN SELECT 1; END;",
                ),
                Str::lit("CREATE TABLE t_when_new(x INT);"),
                Str::lit(
                    "CREATE TRIGGER tr_when_new AFTER INSERT ON t_when_new WHEN NEW.x = 99 AND EXISTS (SELECT bm25(1)) BEGIN SELECT 1; END;",
                ),
                Str::lit("CREATE TABLE t_bi(x INT);"),
                Str::lit(
                    "CREATE TRIGGER tr_bi_b BEFORE INSERT ON t_bi BEGIN SELECT RAISE(IGNORE); END;",
                ),
                Str::lit("CREATE TRIGGER tr_bi_a AFTER INSERT ON t_bi BEGIN SELECT bm25(1); END;"),
                Str::lit("CREATE TABLE t_c1(x INT);"),
                Str::lit("CREATE TABLE t_c2(x INT);"),
                Str::lit(
                    "CREATE TRIGGER tr_c1 AFTER INSERT ON t_c1 WHEN 0 BEGIN INSERT INTO t_c2 VALUES (1); END;",
                ),
                Str::lit("CREATE TRIGGER tr_c2 AFTER INSERT ON t_c2 BEGIN SELECT bm25(1); END;"),
                Str::lit("CREATE TABLE t_strict(x INT) STRICT;"),
                Str::lit(
                    "CREATE TRIGGER tr_strict BEFORE INSERT ON t_strict WHEN 0 BEGIN SELECT bm25(1); END;",
                ),
                Str::lit("CREATE TABLE t_up(id INT PRIMARY KEY, x INT);"),
                Str::lit("CREATE TRIGGER tr_up AFTER UPDATE ON t_up BEGIN SELECT bm25(1); END;"),
                Str::lit("CREATE TRIGGER tr_io INSTEAD OF INSERT ON vf BEGIN SELECT 1; END;"),
                Str::lit("INSERT INTO vf VALUES (1, 0.0);"),
            ],
        )?;
        // Positive controls under trusted_schema = ON so OFF assertions cannot be masked by runtime errors.
        assert_eq!(fts_t_row_count(db, "SELECT * FROM v_lim_case")?, 1);
        assert_eq!(fts_t_row_count(db, "SELECT * FROM v_lim_off")?, 0);
        assert_eq!(fts_t_row_count(db, "SELECT * FROM v_lim_comma")?, 0);
        assert_eq!(fts_t_row_count(db, "SELECT * FROM v_in_lift")?, 0);
        assert!(matches!(
            db.exec("SELECT * FROM v_in_lift_lim"),
            Err(Error::Unsupported)
        ));
        assert!(prepare_error(db, "SELECT * FROM v_lim2").is_none());
        bm25_exec_all(
            db,
            &[
                Str::lit("INSERT INTO t_tr_lim VALUES (0);"),
                Str::lit("INSERT INTO t_tr_lim_sub VALUES (0);"),
                Str::lit("INSERT INTO t_tr_lim_when VALUES (0);"),
                Str::lit("INSERT INTO t_when_new VALUES (0);"),
                Str::lit("INSERT INTO t_bi VALUES (0);"),
                Str::lit("INSERT INTO t_c1 VALUES (0);"),
                Str::lit("INSERT INTO t_up VALUES (0, 0) ON CONFLICT(id) DO UPDATE SET x = 2;"),
            ],
        )?;
        assert!(matches!(
            db.exec("INSERT INTO t_strict VALUES ('bad')"),
            Err(Error::Constraint)
        ));
        let _ = db.exec("PRAGMA trusted_schema = OFF;")?;
        assert!(matches!(
            db.exec("SELECT * FROM v_lim_case"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("SELECT * FROM v_lim_off"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("SELECT * FROM v_lim_comma"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            prepare_error(db, "SELECT * FROM v_lim2"),
            Some(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("SELECT * FROM v_in_lift"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("SELECT * FROM v_in_lift_lim"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("INSERT INTO t_tr SELECT 1 WHERE 0"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            prepare_error(db, "INSERT INTO t_tr VALUES (1)"),
            Some(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("INSERT INTO t_chk SELECT 2 WHERE 0"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("UPDATE t_chk SET x = 2 WHERE 0"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("UPDATE t_chk SET x = 2"),
            Err(Error::Sql(_))
        ));
        let _ = db.exec("DELETE FROM t_chk WHERE x = 999;")?;
        assert!(matches!(
            db.exec("INSERT INTO t_tr_v VALUES (1)"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("INSERT INTO t_tr_lim VALUES (1)"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("INSERT INTO t_tr_lim_sub VALUES (1)"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("INSERT INTO t_tr_lim_when VALUES (1)"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("INSERT INTO t_when_new VALUES (1)"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("INSERT INTO t_bi VALUES (1)"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("INSERT INTO t_c1 VALUES (1)"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("INSERT INTO t_strict VALUES ('bad')"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("INSERT INTO t_up VALUES (1, 1) ON CONFLICT(id) DO UPDATE SET x = 2"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("INSERT INTO vf VALUES (2, 0.0)"),
            Err(Error::Sql(_))
        ));
        let _ = db.exec("CREATE TABLE IF NOT EXISTS t_alt(x INT CHECK(bm25(x) = 0));")?;
        // FK ON DELETE SET NULL with zero triggers still gates child CHECK(bm25(...)).
        let db_fk = Database::open_writer("/bm25_trust_fk.db", "/")?;
        let mut db_fk_scope = Scoped::new(db_fk, Database::close);
        let db_fk = &mut *db_fk_scope;
        bm25_exec_all(
            db_fk,
            &[
                Str::lit("PRAGMA foreign_keys = ON;"),
                Str::lit("CREATE TABLE p(id INTEGER PRIMARY KEY);"),
                Str::lit(
                    "CREATE TABLE c(pid INT REFERENCES p(id) ON DELETE SET NULL CHECK(1 = 1 OR bm25(pid) = 0));",
                ),
                Str::lit("DELETE FROM p WHERE id = 999;"),
                Str::lit("INSERT INTO c SELECT 1 WHERE 0;"),
                Str::lit("PRAGMA trusted_schema = OFF;"),
            ],
        )?;
        assert!(matches!(
            db_fk.exec("DELETE FROM p WHERE id = 999"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db_fk.exec("INSERT INTO c SELECT 1 WHERE 0"),
            Err(Error::Sql(_))
        ));
        // Unrelated ALTER TABLE allows a direct bm25() view, but rejects nested views and other tables' CHECKs.
        let db2 = Database::open_writer("/bm25_trust_alter.db", "/")?;
        let mut db2_scope = Scoped::new(db2, Database::close);
        let db2 = &mut *db2_scope;
        bm25_exec_all(
            db2,
            &[
                Str::lit("CREATE VIRTUAL TABLE f USING fts5(a);"),
                Str::lit("CREATE VIEW vf AS SELECT rowid, bm25(f) AS sc FROM f WHERE rowid = 1;"),
                Str::lit("CREATE TABLE other(x INT);"),
                Str::lit("PRAGMA trusted_schema = OFF;"),
                Str::lit("ALTER TABLE other RENAME COLUMN x TO z;"),
                Str::lit("PRAGMA trusted_schema = ON;"),
                Str::lit("CREATE VIEW v_outer AS SELECT sc FROM vf;"),
                Str::lit("CREATE TABLE t_desc(k INT);"),
                Str::lit(
                    "CREATE VIEW v_desc AS SELECT k FROM t_desc WHERE 1 IN (SELECT t_desc.k FROM vf);",
                ),
                Str::lit("PRAGMA trusted_schema = OFF;"),
            ],
        )?;
        assert!(matches!(
            db2.exec("ALTER TABLE other RENAME COLUMN z TO w"),
            Err(Error::Sql(_))
        ));
        // Flipping back ON without dropping v_desc/v_outer must succeed (view_uses keeps TrustCheck.Inspect
        // across describe_source_cols and does not poison cached SqlObjects as InvalidView).
        bm25_exec_all(
            db2,
            &[
                Str::lit("PRAGMA trusted_schema = ON;"),
                Str::lit("ALTER TABLE other RENAME COLUMN z TO w;"),
                Str::lit("ALTER TABLE other RENAME COLUMN w TO z;"),
                Str::lit("DROP VIEW v_desc;"),
                Str::lit("DROP VIEW v_outer;"),
                Str::lit("CREATE TABLE t_chk(x INT CHECK(1 = 1 OR bm25(x) = 0));"),
                Str::lit("PRAGMA trusted_schema = OFF;"),
            ],
        )?;
        assert!(matches!(
            db2.exec("ALTER TABLE other ADD COLUMN y INT"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db2.exec("ALTER TABLE other RENAME COLUMN z TO w"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db2.exec("ALTER TABLE other RENAME TO other2"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db2.exec("ALTER TABLE t_chk ADD COLUMN y INT"),
            Err(Error::Sql(_))
        ));
        Ok(())
    }
}

#[test]
fn pragma_trusted_schema_off_rejects_fts5_match_in_views_and_triggers() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/match_trust.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        bm25_exec_all(
            db,
            &[
                Str::lit("CREATE VIRTUAL TABLE f USING fts5(a);"),
                Str::lit("INSERT INTO f(rowid, a) VALUES (1, 'hello'), (2, 'world');"),
                Str::lit("CREATE TABLE log(n INT);"),
                Str::lit("CREATE VIEW vm AS SELECT rowid FROM f WHERE f MATCH 'hello';"),
                Str::lit("CREATE VIEW v_col AS SELECT rowid FROM f WHERE a MATCH 'hello';"),
                Str::lit(
                    "CREATE VIEW v_sub AS SELECT (SELECT rowid FROM f WHERE f MATCH 'hello') AS r;",
                ),
                Str::lit(
                    "CREATE VIEW v_lim AS SELECT 1 AS x LIMIT (CASE WHEN 1 THEN 1 ELSE ('a' MATCH 'b') END);",
                ),
                Str::lit("CREATE VIEW v_plain AS SELECT rowid, a FROM f;"),
                Str::lit("CREATE TABLE t_tr(x INT);"),
                Str::lit(
                    "CREATE TRIGGER tr_ins AFTER INSERT ON t_tr BEGIN INSERT INTO log SELECT rowid FROM f WHERE f MATCH 'hello'; END;",
                ),
                Str::lit("CREATE TABLE t_when(x INT);"),
                Str::lit(
                    "CREATE TRIGGER tr_when AFTER INSERT ON t_when WHEN 0 BEGIN SELECT rowid FROM f WHERE f MATCH 'hello'; END;",
                ),
                Str::lit("CREATE TABLE t_when_sub(x INT);"),
                Str::lit(
                    "CREATE TRIGGER tr_when_sub AFTER INSERT ON t_when_sub WHEN 0 AND EXISTS (SELECT 1 FROM f WHERE f MATCH 'hello') BEGIN SELECT 1; END;",
                ),
                Str::lit("CREATE TABLE src(id INTEGER PRIMARY KEY, a TEXT);"),
                Str::lit(
                    "CREATE TRIGGER tr_sync AFTER INSERT ON src BEGIN INSERT INTO f(rowid, a) VALUES (NEW.id, NEW.a); END;",
                ),
                Str::lit("CREATE VIEW v_or AS SELECT 1 WHERE 1 = 1 OR 'a' MATCH 'b';"),
            ],
        )?;
        // Allowed while trusted_schema is ON; pre-prepared handles fail after flipping OFF.
        assert_eq!(fts_t_row_count(db, "SELECT * FROM vm")?, 1);
        assert_eq!(fts_t_row_count(db, "SELECT * FROM v_col")?, 1);
        assert_eq!(fts_t_row_count(db, "SELECT * FROM v_sub")?, 1);
        assert!(matches!(
            db.exec("SELECT * FROM v_or"),
            Err(Error::Unsupported)
        ));
        bm25_exec_all(
            db,
            &[
                Str::lit("INSERT INTO t_when VALUES (0);"),
                Str::lit("INSERT INTO t_when_sub VALUES (0);"),
            ],
        )?;
        let mut pre = db.prepare("SELECT * FROM vm")?;
        let pre_flip = db.exec("PRAGMA trusted_schema = OFF;");
        let pre_step = pre.step(db);
        let pre_fin = checked_finish(pre, db);
        assert!(matches!(pre_flip, Ok(_)));
        assert!(matches!(pre_step, Err(Error::Sql(_))));
        assert!(matches!(pre_fin, Err(Error::Sql(_))));
        // Direct MATCH, plain FTS5 views, FTS5 sync triggers, CREATE VIEW, and unrelated ALTER stay allowed.
        // (SQLite 3.55.0 also keeps WHERE f = 'hello' and FROM f('hello') allowed; neither form is supported yet.)
        assert_eq!(
            fts_t_row_count(db, "SELECT rowid FROM f WHERE f MATCH 'hello'")?,
            1
        );
        assert_eq!(fts_t_row_count(db, "SELECT * FROM v_plain")?, 2);
        let _ = db.exec("INSERT INTO src VALUES (3, 'tea');")?;
        let _ = db.exec("CREATE VIEW vm2 AS SELECT rowid FROM f WHERE f MATCH 'tea';")?;
        // Views (table MATCH, column MATCH, short-circuited OR, subquery, newly created) are rejected.
        for &v in ["vm", "v_col", "v_or", "v_sub", "vm2"].iter() {
            assert!(matches!(
                db.exec(&format!("SELECT * FROM {v}")),
                Err(Error::Sql(_))
            ));
        }
        // limit_term binds via bind_query -> fts_reject_unlowered, so MATCH in LIMIT is Unsupported.
        assert!(matches!(
            db.exec("SELECT * FROM v_lim"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            prepare_error(db, "SELECT * FROM vm"),
            Some(Error::Sql(_))
        ));
        // Triggers (body, skipped WHEN 0, and skipped WHEN subquery) are rejected.
        assert!(matches!(
            db.exec("INSERT INTO t_tr VALUES (1)"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("INSERT INTO t_tr SELECT 1 WHERE 0"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            prepare_error(db, "INSERT INTO t_tr VALUES (1)"),
            Some(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("INSERT INTO t_when VALUES (1)"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("INSERT INTO t_when_sub VALUES (1)"),
            Err(Error::Sql(_))
        ));
        // SchemaExpr rejects MATCH unconditionally in CHECK constraints.
        assert!(matches!(
            db.exec("CREATE TABLE tc(x TEXT CHECK(1 = 1 OR x MATCH 'a'))"),
            Err(Error::Unsupported)
        ));
        // Flipping back ON allows views and triggers again without poisoning cached objects.
        let _ = db.exec("PRAGMA trusted_schema = ON;")?;
        assert_eq!(fts_t_row_count(db, "SELECT * FROM vm2")?, 1);
        let _ = db.exec("INSERT INTO t_tr VALUES (1);")?;
        assert_eq!(fts_t_row_count(db, "SELECT * FROM log")?, 1);
        // Unrelated ALTER TABLE allows a direct MATCH view, but rejects a nested view over it (matching SQLite 3.55.0).
        let db2 = Database::open_writer("/match_trust_alter.db", "/")?;
        let mut db2_scope = Scoped::new(db2, Database::close);
        let db2 = &mut *db2_scope;
        bm25_exec_all(
            db2,
            &[
                Str::lit("CREATE VIRTUAL TABLE f USING fts5(a); CREATE TABLE other(z INT);"),
                Str::lit("CREATE VIEW vm AS SELECT rowid FROM f WHERE f MATCH 'hello';"),
                Str::lit("PRAGMA trusted_schema = OFF; ALTER TABLE other RENAME COLUMN z TO w;"),
                Str::lit("CREATE VIEW v_outer AS SELECT rowid FROM vm;"),
            ],
        )?;
        assert!(matches!(
            db2.exec("ALTER TABLE other RENAME COLUMN w TO z"),
            Err(Error::Sql(_))
        ));
        Ok(())
    }
}
