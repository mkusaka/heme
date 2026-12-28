use super::*;

pub fn run_corr_query(
    db: &mut Database,
    sql: &str,
    start_execs: u64,
) -> Result<(Relation, u64, Plan), Error> {
    fresh_catalog(&mut db.session)?;
    let Some(cat) = &db.session.catalog else {
        return Err(Error::Corrupt);
    };
    let mut q = parse_select(sql)?;
    let mut env = Scope {
        tables: Vec::new(),
        retained: 0,
        statements: 0,
        params: &[],
        hash_key: db.session.hash_key,
        correlated_execs: start_execs,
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
    let mut rel = relation();
    let mut out = Output::memory();
    let done = run_query(
        &mut db.session.pager,
        &mut q,
        &cat.schema,
        &mut env,
        Run {
            destination: Destination::Typed,
            header: false,
            pull: false,
            exists_only: false,
            trusted_indexes: false,
            depth: 0,
            key_proj: KeyProj::None,
            pushed: PushedRef::Absent,
        },
        &mut rel,
        &mut out,
    )?;
    Ok((rel, env.correlated_execs, done.plan))
}

pub fn prep_i64_col(db: &mut Database, sql: &str, arg: i64) -> Result<Vec<i64>, Error> {
    let mut st = db.prepare(sql)?;
    let res = 'try_1: {
        match st.bind(1, &OwnedVal::Int(arg)) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        let mut vals: Vec<i64> = Vec::new();
        while (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        }) == StepResult::Row
        {
            let OwnedVal::Int(v) = (match st.column(0) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            })
            .clone() else {
                break 'try_1 Err(Error::Corrupt);
            };
            vals.push(v);
        }
        Ok(vals)
    };
    checked_finish(st, db)?;
    Ok(res?)
}

#[test]
fn indexed_correlated_projection_subqueries_seek_per_row_only_when_bounded() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/rel_corr.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        for &s in ["CREATE TABLE users(id INTEGER PRIMARY KEY, name TEXT, email TEXT UNIQUE); CREATE TABLE posts(id INTEGER PRIMARY KEY, uid INT, tag TEXT COLLATE NOCASE, x INT);", "CREATE TABLE likes(post_id INT, uid INT, x INT); CREATE INDEX idx_lp ON likes(post_id); CREATE INDEX idx_lpd ON likes(post_id DESC);", "CREATE TABLE likes_wr(post_id INT, uid INT, x INT, PRIMARY KEY(post_id, uid)) WITHOUT ROWID; CREATE TABLE likes_pk(post_id INT, uid INT, PRIMARY KEY(post_id, uid));", "CREATE TABLE likes_raw(post_id INT, uid INT); CREATE TABLE likes_one(id INTEGER PRIMARY KEY, v INT); CREATE TABLE likes_part(post_id INT, ok INT); CREATE INDEX idx_part ON likes_part(post_id) WHERE ok = 1;", "CREATE TABLE likes_txt(k TEXT); CREATE INDEX idx_lt ON likes_txt(k); INSERT INTO users VALUES (1, 'a', 'a@x'), (2, 'b', 'b@x');", "INSERT INTO posts VALUES (1, 1, 'A', 1), (2, 1, 'B', -9223372036854775808), (3, 2, 'C', 1), (4, 2, 'D', 1), (5, 99, 'E', 1);", "INSERT INTO likes VALUES (1, 1, 1), (1, 2, 1), (4, 1, 1), (NULL, 1, -9223372036854775808), (999, 1, -9223372036854775808);", "INSERT INTO likes_wr VALUES (1, 1, 1), (1, 2, 1), (4, 1, 1), (999, 1, -9223372036854775808); INSERT INTO likes_pk VALUES (1, 1), (4, 1), (4, 2);", "INSERT INTO likes_raw VALUES (1, 1); INSERT INTO likes_part VALUES (1, 1); INSERT INTO likes_txt VALUES ('A'), ('1'); INSERT INTO likes_one VALUES (1, 7), (999, -9223372036854775808);"].iter() {
let _ = db.exec(s)?;
}
        // JOIN + ORDER BY + LIMIT seeks only the surviving 2 rows (including 0-like post 3).
        let (r_lim, e_lim, _) = run_corr_query(
            db,
            "SELECT p.id, (SELECT count(*) FROM likes l WHERE l.post_id = p.id) FROM posts p JOIN users u ON u.id = p.uid ORDER BY p.id DESC LIMIT 2",
            0,
        )?;
        assert_eq!(e_lim, 2);
        assert_eq!(r_lim.rows.len() as u64, 2);
        assert!(matches!(r_lim.rows[0].vals[0], OwnedVal::Int(4)));
        assert!(matches!(r_lim.rows[0].vals[1], OwnedVal::Int(1)));
        assert!(matches!(r_lim.rows[1].vals[0], OwnedVal::Int(3)));
        assert!(matches!(r_lim.rows[1].vals[1], OwnedVal::Int(0)));
        // Single-table point lookup keeps RowidSeek (skipping overflowing row 2) and rowid inner seek skips row 999.
        let (r_pt, e_pt, p_pt) = run_corr_query(
            db,
            "SELECT (SELECT count(*) FROM likes l WHERE l.post_id = p.id), (SELECT o.v FROM likes_one o WHERE o.id = p.id AND abs(o.v) > 0) FROM posts p WHERE abs(p.x) > 0 AND p.id = 1",
            0,
        )?;
        assert!(matches!(p_pt, Plan::RowidSeek(1)));
        assert_eq!(e_pt, 2);
        assert!(matches!(r_pt.rows[0].vals[0], OwnedVal::Int(2)));
        assert!(matches!(r_pt.rows[0].vals[1], OwnedVal::Int(7)));
        // JOIN point lookup via unique key, non-fallible residual filter, and unqualified single-table WHERE.
        let (r_eq, e_eq, _) = run_corr_query(
            db,
            "SELECT (SELECT count(*) FROM likes l WHERE l.post_id = p.id AND l.uid > 0) FROM posts p JOIN users u ON u.id = p.uid WHERE p.id = 1",
            0,
        )?;
        assert_eq!(e_eq, 1);
        assert!(matches!(r_eq.rows[0].vals[0], OwnedVal::Int(2)));
        let (r_uq, e_uq, p_uq) = run_corr_query(
            db,
            "SELECT (SELECT count(*) FROM likes l WHERE l.post_id = u.id) FROM users u WHERE email = 'a@x'",
            0,
        )?;
        assert!(matches!(p_uq, Plan::IndexEq));
        assert_eq!(e_uq, 1);
        assert!(matches!(r_uq.rows[0].vals[0], OwnedVal::Int(2)));
        // NULL-bound indexed comparisons yield empty IndexEq seeks (ASC, DESC, WITHOUT ROWID, INDEXED BY, and k = 1 AND k = NULL).
        for &sql in ["SELECT count(*) FROM likes l WHERE l.post_id = NULL AND abs(l.x) > 0", "SELECT count(*) FROM likes l INDEXED BY idx_lpd WHERE abs(l.x) > 0 AND l.post_id = NULL", "SELECT count(*) FROM likes l INDEXED BY idx_lp WHERE l.post_id = 999 AND l.post_id = NULL AND abs(l.x) > 0", "SELECT count(*) FROM likes_wr l WHERE l.post_id = NULL AND abs(l.x) > 0"].iter() {
let (rn, _, pn) = run_corr_query(db, sql, 0)?;
assert!(matches!(pn, Plan::IndexEq));
assert!(matches!(rn.rows[0].vals[0], OwnedVal::Int(0)));
}
        // LEFT JOIN NULL-padded outer key, WITHOUT ROWID, composite PK, EXISTS, and inner-first BINARY collation.
        let (r_lj, e_lj, _) = run_corr_query(
            db,
            "SELECT (SELECT count(*) FROM likes l WHERE l.post_id = u.id), (SELECT sum(l.x) FROM likes l WHERE l.post_id = u.id), (SELECT total(l.x) FROM likes l WHERE l.post_id = u.id), (SELECT count(*) FROM likes_wr w WHERE w.post_id = u.id) FROM posts p LEFT JOIN users u ON u.id = p.uid WHERE p.id = 5",
            0,
        )?;
        assert_eq!(e_lj, 4);
        assert!(matches!(r_lj.rows[0].vals[0], OwnedVal::Int(0)));
        assert!(matches!(r_lj.rows[0].vals[1], OwnedVal::Null));
        let OwnedVal::Real(tot) = &r_lj.rows[0].vals[2] else {
            return Err(Error::Corrupt.into());
        };
        assert!(*tot == 0.0);
        assert!(matches!(r_lj.rows[0].vals[3], OwnedVal::Int(0)));
        let (r_wr, e_wr, _) = run_corr_query(
            db,
            "SELECT (SELECT count(*) FROM likes_wr l WHERE l.post_id = p.id), (SELECT count(*) FROM likes_pk k WHERE k.post_id = p.id), EXISTS(SELECT 1 FROM likes l WHERE l.post_id = p.id), (SELECT count(*) FROM likes_txt t WHERE t.k = p.tag) FROM posts p WHERE p.id = 1",
            0,
        )?;
        assert_eq!(e_wr, 4);
        assert!(matches!(r_wr.rows[0].vals[0], OwnedVal::Int(2)));
        assert!(matches!(r_wr.rows[0].vals[1], OwnedVal::Int(1)));
        assert!(matches!(r_wr.rows[0].vals[2], OwnedVal::Int(1)));
        assert!(matches!(r_wr.rows[0].vals[3], OwnedVal::Int(1)));
        // Fallible residual filter on non-rowid index stays decorrelated and returns 0 on NULL outer key (no overflow).
        let (r_nf, e_nf, _) = run_corr_query(
            db,
            "SELECT (SELECT count(*) FROM likes l WHERE l.post_id = u.id AND abs(l.x) > 0) FROM posts p LEFT JOIN users u ON u.id = p.uid WHERE p.id = 5",
            0,
        )?;
        assert_eq!(e_nf, 0);
        assert!(matches!(r_nf.rows[0].vals[0], OwnedVal::Int(0)));
        // LIMIT 0 executes 0 child queries yet validates missing columns; prepared WHERE ?1 and LIMIT ?1 work.
        let (r_z, e_z, _) = run_corr_query(
            db,
            "SELECT (SELECT count(*) FROM likes l WHERE l.post_id = p.id) FROM posts p LIMIT 0",
            0,
        )?;
        assert_eq!(e_z, 0);
        assert_eq!(r_z.rows.len() as u64, 0);
        assert!(matches!(db.exec("SELECT (SELECT count(l.nope) FROM likes l WHERE l.post_id = p.id) FROM posts p LIMIT 0"), Err(Error::NotFound)));
        assert!(
            prep_i64_col(
                db,
                "SELECT (SELECT count(*) FROM likes l WHERE l.post_id = p.id) FROM posts p JOIN users u ON u.id = p.uid WHERE p.id = ?1",
                1
            )? == vec![2]
        );
        assert!(
            prep_i64_col(
                db,
                "SELECT (SELECT count(*) FROM likes l WHERE l.post_id = p.id) FROM posts p JOIN users u ON u.id = p.uid ORDER BY p.id DESC LIMIT ?1",
                2
            )? == vec![1, 0]
        );
        // Unselective WHERE stays decorrelated and succeeds even at MAX_CORRELATED_EXECS - 1.
        let (r_unsel, e_unsel, _) = run_corr_query(
            db,
            "SELECT (SELECT count(*) FROM likes l WHERE l.post_id = p.id) FROM posts p WHERE p.id > 0",
            MAX_CORRELATED_EXECS - 1,
        )?;
        assert_eq!(r_unsel.rows.len() as u64, 5);
        assert_eq!(e_unsel, MAX_CORRELATED_EXECS - 1);
        // Sibling per-row subquery referenced by ORDER BY keeps the indexed subquery decorrelated (5 execs, not 10).
        let (_, e_sib, _) = run_corr_query(
            db,
            "SELECT (SELECT count(*) FROM likes l WHERE l.post_id = p.id), (SELECT count(*) FROM likes_raw o WHERE o.post_id > p.id) AS c2 FROM posts p ORDER BY c2 LIMIT 2",
            0,
        )?;
        assert_eq!(e_sib, 5);
        assert!(order_may_use_sub(&parse_select(
            "SELECT (SELECT count(*) FROM likes l WHERE l.post_id = p.id) AS cnt FROM posts p ORDER BY cnt IN (SELECT 1) LIMIT 2"
        )?));
        // Non-seekable, fallible-residual, unselective, 1-to-many, shadowed, ORDER BY-subquery, DISTINCT, and nested cases stay decorrelated.
        for &sql in ["SELECT (SELECT count(*) FROM likes_raw l WHERE l.post_id = p.id) FROM posts p WHERE p.id = 1", "SELECT (SELECT count(*) FROM likes l NOT INDEXED WHERE l.post_id = p.id) FROM posts p WHERE p.id = 1", "SELECT (SELECT count(*) FROM likes_part l WHERE l.post_id = p.id) FROM posts p WHERE p.id = 1", "SELECT (SELECT count(*) FROM likes l WHERE l.post_id = p.id AND abs(l.x) > 0) FROM posts p WHERE p.id = 1", "SELECT (SELECT abs(l.x) AS ax FROM likes l WHERE l.post_id = p.id AND ax > 0) FROM posts p WHERE p.id = 1", "SELECT EXISTS(SELECT 1 FROM likes_txt l WHERE l.k = p.id) FROM posts p WHERE p.id = 1", "SELECT EXISTS(SELECT 1 FROM likes_txt l WHERE p.tag = l.k) FROM posts p WHERE p.id = 1", "WITH likes AS (SELECT post_id FROM likes_raw) SELECT (SELECT count(*) FROM likes l WHERE l.post_id = p.id) FROM posts p WHERE p.id = 1", "SELECT (SELECT count(*) FROM likes l WHERE l.post_id = p.id) FROM posts p JOIN likes_raw r ON r.post_id = p.id WHERE p.id = 1", "SELECT (SELECT count(*) FROM likes l WHERE l.post_id = p.id) FROM posts p LEFT JOIN users u ON p.id = 1", "SELECT (SELECT count(*) FROM likes l WHERE l.post_id = u.id) FROM users u WHERE u.email COLLATE NOCASE = 'a@x'", "SELECT p.id, (SELECT count(*) FROM likes l WHERE l.post_id = p.id) AS cnt FROM posts p ORDER BY cnt DESC LIMIT 2", "SELECT p.id, (SELECT count(*) FROM likes l WHERE l.post_id = p.id) AS cnt FROM posts p ORDER BY cnt IN (SELECT 1) LIMIT 2", "SELECT p.id, (SELECT count(*) FROM likes l WHERE l.post_id = p.id) AS cnt FROM posts p ORDER BY (cnt, 1) IN (SELECT 1, 1) LIMIT 2", "SELECT p.id, (SELECT count(*) FROM likes l WHERE l.post_id = p.id) AS cnt FROM posts p ORDER BY (SELECT 1) LIMIT 2", "SELECT p.id, (SELECT count(*) FROM likes l WHERE l.post_id = p.id) FROM posts p ORDER BY 2 DESC LIMIT 2", "SELECT DISTINCT (SELECT count(*) FROM likes l WHERE l.post_id = p.id) FROM posts p LIMIT 2", "SELECT (SELECT count(*) FROM likes l WHERE l.post_id = p.id) FROM posts p", "SELECT EXISTS(SELECT (SELECT count(*) FROM likes l WHERE l.post_id = p.id) FROM posts p WHERE p.id = 1)"].iter() {
let (_, ec, _) = run_corr_query(db, sql, 0)?;
assert_eq!(ec, 0);
}
        Ok(())
    }
}
