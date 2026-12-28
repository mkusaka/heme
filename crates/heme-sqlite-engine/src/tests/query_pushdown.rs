use super::*;

pub fn run_with_spare_budget(db: &mut Database, sql: &str, spare: u64) -> Result<Relation, Error> {
    let Some(cat) = &db.session.catalog else {
        return Err(Error::Corrupt);
    };
    let mut q = parse_bound(sql, &[])?;
    let mut env = Scope {
        tables: Vec::new(),
        retained: MAX_RETAINED - spare,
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
    let mut rel = relation();
    let mut sink = Output::memory();
    let _ = run_query(
        &mut db.session.pager,
        &mut q,
        &cat.schema,
        &mut env,
        Run {
            destination: Destination::Typed,
            depth: 0,
            header: false,
            pull: false,
            exists_only: false,
            trusted_indexes: false,
            key_proj: KeyProj::None,
            pushed: PushedRef::Absent,
        },
        &mut rel,
        &mut sink,
    )?;
    Ok(rel)
}

pub fn wrap_replace_20(expr: &str) -> Str {
    let open = "replace(".repeat(20);
    let close = ", 'z', 'z')".repeat(20);
    Str::from(format!("{open}{expr}{close}"))
}

pub fn count_pushed_eqs(items: &[PushItem]) -> u64 {
    let mut n: u64 = 0;
    for item in items.iter() {
        if matches!(item, PushItem::Eq(_)) {
            n += 1;
        }
    }
    n
}

#[test]
fn equality_pushdown_avoids_materializing_views_and_union_all_arms_under_a_tight_memory_budget()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/pd.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "
            CREATE TABLE a(id TEXT PRIMARY KEY, body TEXT);
            CREATE TABLE b(id TEXT PRIMARY KEY, body TEXT);
            CREATE TABLE doc(id TEXT PRIMARY KEY, tag TEXT);
            CREATE VIEW va AS SELECT id AS source_id, body FROM a;
            CREATE VIEW vstar(sid, payload) AS SELECT * FROM a;
            CREATE VIEW vu AS
                SELECT id AS source_id, body FROM a
                UNION ALL
                SELECT id AS source_id, body FROM b;
            CREATE VIEW vnest AS SELECT source_id, body FROM vu;
            BEGIN;
        ",
        )?;
        let pad = "x".repeat(400);
        for i in 0u64..80 {
            let _ = db.exec_params(
                "INSERT INTO a VALUES (?, ?)",
                &[
                    OwnedVal::Text(own_bytes(format!("a-{i}").as_bytes())),
                    OwnedVal::Text(own_bytes(pad.as_bytes())),
                ],
            )?;
            let _ = db.exec_params(
                "INSERT INTO b VALUES (?, ?)",
                &[
                    OwnedVal::Text(own_bytes(format!("b-{i}").as_bytes())),
                    OwnedVal::Text(own_bytes(pad.as_bytes())),
                ],
            )?;
        }
        let _ = db.exec("INSERT INTO doc VALUES ('a-42', 'ok'), ('b-17', 'ok'); COMMIT;")?;
        // Without a pushed equality, 160 * 400 B (~64 KiB) exceeds the 4 KiB spare budget.
        assert!(matches!(
            run_with_spare_budget(db, "SELECT source_id FROM vu", 4096),
            Err(Error::ResourceLimit)
        ));
        // Single-table view, renamed SELECT *, UNION ALL, nested view, derived table, and join all fit.
        assert_eq!(
            run_with_spare_budget(
                db,
                "SELECT source_id FROM va WHERE source_id = 'a-42'",
                4096
            )?
            .rows
            .len() as u64,
            1
        );
        assert_eq!(
            run_with_spare_budget(db, "SELECT sid FROM vstar WHERE 'a-42' = sid", 4096)?
                .rows
                .len() as u64,
            1
        );
        assert_eq!(
            run_with_spare_budget(
                db,
                "SELECT source_id FROM vu WHERE source_id = 'b-17'",
                4096
            )?
            .rows
            .len() as u64,
            1
        );
        assert_eq!(
            run_with_spare_budget(
                db,
                "SELECT source_id FROM vnest WHERE source_id = 'a-42'",
                4096
            )?
            .rows
            .len() as u64,
            1
        );
        assert_eq!(run_with_spare_budget(db, "SELECT s.source_id FROM (SELECT id AS source_id, body FROM a UNION ALL SELECT id, body FROM b) AS s WHERE s.source_id = 'b-17'", 4096)?.rows.len() as u64, 1);
        assert_eq!(run_with_spare_budget(db, "SELECT s.source_id FROM vu AS s, doc AS d WHERE s.source_id = 'a-42' AND d.id = 'a-42'", 4096)?.rows.len() as u64, 1);
        assert_eq!(run_with_spare_budget(db, "SELECT s.source_id FROM vu AS s JOIN doc AS d ON s.source_id = d.id AND s.source_id = 'b-17'", 4096)?.rows.len() as u64, 1);
        assert_eq!(
            run_with_spare_budget(db, "SELECT source_id FROM vu WHERE source_id = NULL", 4096)?
                .rows
                .len() as u64,
            0
        );
        // Bound parameter via prepared query and index-seek page-request check.
        let before = db.session.pager.requests;
        let hit = db.query_params(
            "SELECT source_id FROM vu WHERE source_id = ?",
            &[OwnedVal::Text(own_bytes(b"b-17"))],
        )?;
        let used = db.session.pager.requests - before;
        assert_eq!(hit.len(), 1);
        assert!(used < 20);
        Ok(())
    }
}

pub fn query_first_col_texts(db: &mut Database, sql: &str) -> Result<Vec<Str>, Error> {
    let rows = db.query(sql)?;
    let mut out: Vec<Str> = Vec::new();
    for i in 0..rows.len() {
        let Some(cell) = rows.cell(i, 0) else {
            return Err(Error::Corrupt);
        };
        match cell {
            OwnedVal::Text(b) => out.push(Str::from(String::from_utf8_lossy(b))),
            OwnedVal::Int(n) => out.push(Str::from(format!("{n}"))),
            OwnedVal::Real(f) => out.push(Str::from(format!("{f:?}"))),
            OwnedVal::Null => out.push(Str::lit("NULL")),
            OwnedVal::Blob(_) => out.push(Str::lit("BLOB")),
        }
    }
    Ok(out)
}

#[test]
fn equality_pushdown_reaches_2_level_union_all_past_coalesce_guard_same_name_aliases_and_old_new_triggers()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/two.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let r1 = wrap_replace_20("c1");
        let r2 = wrap_replace_20("c2");
        let r3 = wrap_replace_20("c3");
        let r4 = wrap_replace_20("c4");
        let _ = db.exec(&format!("
            CREATE TABLE t1(id TEXT PRIMARY KEY, c1 TEXT, flag INT, slug TEXT UNIQUE);
            CREATE INDEX t1_flag ON t1(id) WHERE flag = 1;
            CREATE TABLE t2(id TEXT PRIMARY KEY, parent_id TEXT, kind TEXT, data TEXT);
            CREATE INDEX t2_kind ON t2(kind);
            CREATE TABLE t3(owner_id TEXT, ord INT, kind TEXT, data TEXT, PRIMARY KEY(owner_id, ord));
            CREATE TABLE doc(id INTEGER PRIMARY KEY, source_id TEXT NOT NULL UNIQUE, parent_id TEXT NOT NULL);
            CREATE TABLE sink(doc_id INT, sid TEXT, c1 TEXT, c2 TEXT, c3 TEXT, c4 TEXT);
            CREATE VIEW v_two AS
            SELECT source_id, parent_id, {r1} AS c1, {r2} AS c2, {r3} AS c3, {r4} AS c4
            FROM (
                SELECT id AS source_id, id AS parent_id,
                       substr(c1, 1, 65536) AS c1, NULL AS c2, NULL AS c3, NULL AS c4
                FROM t1
                WHERE trim(coalesce(c1, '')) <> ''
                UNION ALL
                SELECT m.id, m.parent_id, NULL,
                       CASE WHEN m.kind = 'c' AND json_extract(m.data, '$.status') = 'done'
                            THEN nullif(substr(json_extract(m.data, '$.s'), 1, 65536), '') END,
                       CASE WHEN m.kind = 'u'
                            THEN nullif(substr(json_extract(m.data, '$.t'), 1, 65536), '') END,
                       CASE WHEN m.kind = 'a' AND json_extract(m.data, '$.done') IS NOT NULL
                            THEN substr((
                                SELECT group_concat(t, char(10) || char(10)) FROM (
                                    SELECT 0 AS o, p.ord AS k, substr(json_extract(p.data, '$.t'), 1, 65536) AS t
                                    FROM t3 AS p WHERE p.owner_id = m.id AND p.kind = 'text' AND json_valid(p.data)
                                    UNION ALL
                                    SELECT 1, c.key, substr(json_extract(m.data, c.fullkey || '.t'), 1, 65536)
                                    FROM json_each(m.data, '$.content') AS c
                                    WHERE json_extract(m.data, c.fullkey || '.type') = 'text'
                                    ORDER BY 1, 2
                                ) WHERE trim(t) <> ''
                            ), 1, 65536) END
                FROM t2 AS m
                WHERE m.kind IN ('u', 'a', 'c') AND json_valid(m.data) AND json_type(m.data) = 'object'
            )
            WHERE coalesce(c1, c2, c3, c4) IS NOT NULL;
            CREATE TRIGGER tr_t2_ins AFTER INSERT ON t2 BEGIN
                INSERT INTO sink
                SELECT d.id, s.source_id, s.c1, s.c2, s.c3, s.c4
                FROM v_two AS s, doc AS d
                WHERE s.source_id = NEW.id AND d.source_id = NEW.id;
            END;
            CREATE TRIGGER tr_t3_del AFTER DELETE ON t3 BEGIN
                INSERT INTO sink
                SELECT d.id, s.source_id, s.c1, s.c2, s.c3, s.c4
                FROM v_two AS s, doc AS d
                WHERE s.source_id = OLD.owner_id AND d.source_id = OLD.owner_id;
            END;
            BEGIN;
        "))?;
        let pad = "p".repeat(1000);
        for i in 0u64..200 {
            let _ = db.exec_params(
                "INSERT INTO t1 VALUES (?, ?, 1, ?)",
                &[
                    OwnedVal::Text(own_bytes(format!("s-{i}").as_bytes())),
                    OwnedVal::Text(own_bytes(pad.as_bytes())),
                    OwnedVal::Text(own_bytes(format!("sl-{i}").as_bytes())),
                ],
            )?;
            let j = format!("{{\"t\":\"{pad}\"}}");
            let _ = db.exec_params(
                "INSERT INTO t2 VALUES (?, 's-0', 'u', ?)",
                &[
                    OwnedVal::Text(own_bytes(format!("m-{i}").as_bytes())),
                    OwnedVal::Text(own_bytes(j.as_bytes())),
                ],
            )?;
            let _ = db.exec_params(
                "INSERT INTO t3 VALUES (?, 0, 'text', ?)",
                &[
                    OwnedVal::Text(own_bytes(format!("m-{i}").as_bytes())),
                    OwnedVal::Text(own_bytes(j.as_bytes())),
                ],
            )?;
        }
        let _ = db.exec("
            INSERT INTO t2 VALUES ('m-a', 's-1', 'a', '{\"done\":1,\"content\":[{\"type\":\"text\",\"t\":\"inline\"}]}');
            INSERT INTO t3 VALUES ('m-a', 0, 'text', '{\"t\":\"first\"}'), ('m-a', 1, 'text', '{\"t\":\"second\"}');
            INSERT INTO doc VALUES (1, 's-42', 's-42'), (2, 'm-a', 's-1'), (3, 'm-new', 's-1');
            COMMIT;
        ")?;
        // Full materialization exceeds 8 KiB; point lookups on both arms fit and seek.
        assert!(matches!(
            run_with_spare_budget(db, "SELECT source_id FROM v_two", 8192),
            Err(Error::ResourceLimit)
        ));
        assert_eq!(
            run_with_spare_budget(
                db,
                "SELECT source_id FROM v_two WHERE source_id = 's-42'",
                8192
            )?
            .rows
            .len() as u64,
            1
        );
        assert_eq!(
            run_with_spare_budget(
                db,
                "SELECT source_id FROM v_two WHERE source_id = 'm-a'",
                8192
            )?
            .rows
            .len() as u64,
            1
        );
        assert_eq!(
            run_with_spare_budget(
                db,
                "SELECT source_id FROM v_two WHERE source_id = 'missing'",
                8192
            )?
            .rows
            .len() as u64,
            0
        );
        let b_full = db.session.pager.requests;
        let _ = db.query("SELECT count(*) FROM v_two")?;
        let full_reqs = db.session.pager.requests - b_full;
        assert!(full_reqs > 100);
        let b_sel = db.session.pager.requests;
        let _ = db.query("SELECT c4 FROM v_two WHERE source_id = 'm-a'")?;
        assert!(db.session.pager.requests - b_sel < 25);
        let b_ins = db.session.pager.requests;
        let _ = db.exec("INSERT INTO t2 VALUES ('m-new', 's-1', 'c', '{\"status\":\"done\",\"s\":\"summary\"}')")?;
        let ins_reqs = db.session.pager.requests - b_ins;
        assert!(ins_reqs * 2 < full_reqs);
        let b_del = db.session.pager.requests;
        let _ = db.exec("DELETE FROM t3 WHERE owner_id = 'm-a' AND ord = 1")?;
        let del_reqs = db.session.pager.requests - b_del;
        assert!(del_reqs * 2 < full_reqs);
        assert!(
            query_first_col_texts(db, "SELECT c2 FROM sink WHERE sid = 'm-new'")?
                == vec![Str::lit("summary")]
        );
        assert!(
            query_first_col_texts(db, "SELECT c4 FROM sink WHERE sid = 'm-a'")?
                == vec![Str::lit("first\n\ninline")]
        );
        Ok(())
    }
}

#[test]
fn equality_pushdown_skips_poison_rows_in_filtered_out_view_rows_and_matches_sqlite_error_order()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/trig.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let rbody = wrap_replace_20("title");
        let _ = db.exec(&format!("
            CREATE TABLE item(id TEXT PRIMARY KEY, title TEXT);
            CREATE TABLE note(id TEXT PRIMARY KEY, item_id TEXT, data TEXT);
            CREATE INDEX idx_note_item ON note(item_id);
            CREATE TABLE doc(id TEXT PRIMARY KEY, seq INTEGER);
            CREATE TABLE sink(seq INTEGER, kind TEXT, body TEXT);
            CREATE VIRTUAL TABLE ft USING fts5(body, content='', contentless_delete=1);
            CREATE VIEW search_v AS
                SELECT id AS source_id, 'item' AS kind, {rbody} AS body
                FROM item
                WHERE coalesce(title, '') != ''
                UNION ALL
                SELECT n.item_id AS source_id, 'note' AS kind,
                    (SELECT group_concat(je.value, ' ') FROM json_each(n.data) AS je) AS body
                FROM note AS n
                WHERE coalesce(json_extract(n.data, '$[0]'), '') != '';
            CREATE TRIGGER tr_doc_ins AFTER INSERT ON doc BEGIN
                INSERT INTO sink(seq, kind, body)
                SELECT d.seq, s.kind, s.body
                FROM search_v AS s, doc AS d
                WHERE s.source_id = NEW.id AND d.id = NEW.id;
                INSERT INTO ft(rowid, body)
                SELECT d.seq, s.body
                FROM search_v AS s, doc AS d
                WHERE s.kind = 'note' AND s.source_id = NEW.id AND d.id = NEW.id;
            END;
            INSERT INTO item VALUES ('k1', 'hello world'), ('bad', 'ignored');
            INSERT INTO note VALUES ('n1', 'k1', '[\"alpha\",\"beta\"]'), ('nbad', 'bad', '{{not-json');
        "))?;
        assert!(matches!(db.query("SELECT body FROM search_v"), Err(_)));
        let _ = db.exec("INSERT INTO doc VALUES ('k1', 10)")?;
        assert_eq!(wr_int(db, "SELECT count(*) FROM sink")?, 2);
        assert!(
            query_first_col_texts(db, "SELECT body FROM sink ORDER BY kind")?
                == vec![Str::lit("hello world"), Str::lit("alpha beta")]
        );
        assert_eq!(
            wr_int(db, "SELECT count(*) FROM ft WHERE ft MATCH 'alpha'")?,
            1
        );
        // Unindexed WHERE/ON/projection poison stays ahead of pushed equality.
        let _ = db.exec("
            CREATE TABLE raw(k TEXT, data TEXT);
            INSERT INTO raw VALUES ('bad', '{not-json'), ('ok', '{\"v\":7}');
            CREATE TABLE rj(x INT);
            INSERT INTO rj VALUES (7);
            CREATE VIEW vraw AS SELECT k, json_extract(data, '$.v') AS v FROM raw WHERE json_extract(data, '$.v') IS NOT NULL;
            CREATE VIEW vraw_proj AS SELECT k, json_extract(data, '$.v') AS v FROM raw;
            CREATE VIEW v1 AS SELECT k, data FROM raw;
            CREATE VIEW v2 AS SELECT k, json_extract(data, '$.v') AS v FROM v1 WHERE json_extract(data, '$.v') IS NOT NULL;
            CREATE VIEW v2_alias AS SELECT k, json_extract(data, '$.v') AS v FROM v1 WHERE v IS NOT NULL;
            CREATE VIEW v1_ua AS SELECT k, data FROM raw UNION ALL SELECT k, data FROM raw WHERE 0;
            CREATE VIEW v2_ua AS SELECT k, json_extract(data, '$.v') AS v FROM v1_ua WHERE json_extract(data, '$.v') IS NOT NULL;
            CREATE VIEW v2_on AS SELECT v1.k FROM v1 JOIN rj ON json_extract(v1.data, '$.v') IS NOT NULL;
            CREATE VIEW v2_on_tvf AS SELECT raw.k FROM raw JOIN json_each('[1]') ON json_extract(raw.data, '$.v') IS NOT NULL;
            CREATE VIEW v2_on_left AS SELECT v1.k FROM v1 LEFT JOIN rj ON json_extract(v1.data, '$.v') IS NOT NULL WHERE rj.x = 7;
            CREATE VIEW v2_vg_on AS SELECT vraw_proj.k FROM vraw_proj JOIN rj ON vraw_proj.v IS NOT NULL;
        ")?;
        assert!(matches!(
            db.query("SELECT v FROM vraw WHERE k = 'ok'"),
            Err(_)
        ));
        assert_eq!(wr_int(db, "SELECT v FROM vraw_proj WHERE k = 'ok'")?, 7);
        assert!(matches!(
            db.query("SELECT v FROM v2 WHERE k = 'ok'"),
            Err(_)
        ));
        assert!(matches!(
            db.query("SELECT v FROM v2_alias WHERE k = 'ok'"),
            Err(_)
        ));
        assert!(matches!(
            db.query("SELECT v FROM v2_ua WHERE k = 'ok'"),
            Err(_)
        ));
        assert!(matches!(
            db.query("SELECT k FROM v2_on WHERE k = 'ok'"),
            Err(_)
        ));
        assert!(matches!(
            db.query("SELECT k FROM v2_on_tvf WHERE k = 'ok'"),
            Err(_)
        ));
        assert!(matches!(
            db.query("SELECT k FROM v2_on_left WHERE k = 'ok'"),
            Err(_)
        ));
        assert!(matches!(
            db.query("SELECT k FROM v2_vg_on WHERE k = 'ok'"),
            Err(_)
        ));
        assert!(matches!(
            db.query("SELECT k FROM v1 WHERE json_extract(data, '$.v') IS NOT NULL AND k = 'ok'"),
            Err(_)
        ));
        assert!(matches!(db.query("SELECT v1.k FROM v1 JOIN rj ON json_extract(v1.data, '$.v') IS NOT NULL AND v1.k = 'ok'"), Err(_)));
        assert!(matches!(db.query("SELECT v1.k FROM v1 JOIN rj ON json_extract(v1.data, '$.v') IS NOT NULL JOIN rj AS r2 ON v1.k = 'ok'"), Err(_)));
        // Fallible LEFT JOIN ON stops collection before a later INNER JOIN ON, while WHERE still pushes.
        assert!(matches!(db.query("SELECT v1.k FROM v1 LEFT JOIN rj ON json_extract(v1.data, '$.v') IS NOT NULL JOIN rj AS r2 ON rj.x = 7 AND v1.k = 'ok'"), Err(_)));
        assert!(matches!(db.query("SELECT v1.k FROM v1 LEFT JOIN rj ON json_extract(v1.data, '$.v') IS NOT NULL JOIN rj AS r2 ON v1.k = 'ok' WHERE rj.x = 7"), Err(_)));
        assert!(
            query_first_col_texts(
                db,
                "SELECT v1.k FROM v1 LEFT JOIN rj ON json_extract(v1.data, '$.v') IS NOT NULL WHERE v1.k = 'ok'"
            )? == vec![Str::lit("ok")]
        );
        // Unlowered JOIN ... USING (...) over a fallible projection blocks pushdown like ON.
        let _ = db.exec("
            CREATE TABLE rjv(v INT);
            INSERT INTO rjv VALUES (7);
            CREATE VIEW v_using AS SELECT vraw_proj.k FROM vraw_proj JOIN rjv USING (v) WHERE rjv.v = 7;
        ")?;
        assert!(matches!(
            db.query("SELECT k FROM v_using WHERE k = 'ok'"),
            Err(_)
        ));
        assert!(matches!(db.query("SELECT k FROM (SELECT vraw_proj.k FROM vraw_proj LEFT JOIN rjv USING (v) WHERE rjv.v = 7) WHERE k = 'ok'"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT vraw_proj.k FROM vraw_proj JOIN rjv USING (v) WHERE rjv.v = 7 UNION ALL SELECT k FROM raw WHERE 0) WHERE k = 'ok'"), Err(_)));
        assert!(matches!(db.query("SELECT vraw_proj.k FROM vraw_proj LEFT JOIN rjv USING (v) JOIN rjv AS r2 ON vraw_proj.k = 'ok' WHERE rjv.v = 7"), Err(_)));
        assert!(matches!(db.query("SELECT vraw_proj.k FROM vraw_proj JOIN rjv USING (v) JOIN rjv AS r2 ON rjv.v = 7 AND vraw_proj.k = 'ok'"), Err(_)));
        assert!(
            query_first_col_texts(
                db,
                "SELECT vraw_proj.k FROM vraw_proj JOIN rjv USING (v) WHERE vraw_proj.k = 'ok'"
            )? == vec![Str::lit("ok")]
        );
        // Fallible view/derived/CTE projections (including CTE shadowing a base table) block unindexed pushdown.
        assert!(matches!(
            db.query("SELECT k FROM vraw_proj WHERE v IS NOT NULL AND k = 'ok'"),
            Err(_)
        ));
        assert!(matches!(
            db.query("SELECT k FROM vraw_proj WHERE v = 7 AND k = 'ok'"),
            Err(_)
        ));
        assert!(matches!(
            db.query("SELECT k FROM vraw_proj WHERE coalesce(v, 0) IS NOT NULL AND k = 'ok'"),
            Err(_)
        ));
        assert!(matches!(db.query("SELECT k FROM (SELECT k, 1 AS g FROM raw UNION ALL SELECT k, json_extract(data, '$.v') AS g FROM raw) WHERE g IS NOT NULL AND k = 'ok'"), Err(_)));
        assert!(matches!(db.query("WITH c AS (SELECT json_extract(data, '$.v') AS g FROM raw) SELECT v1.k FROM v1, c WHERE c.g IS NOT NULL AND v1.k = 'ok'"), Err(_)));
        assert!(matches!(db.query("WITH rj AS (SELECT json_extract(data, '$.v') AS x FROM raw) SELECT v1.k FROM v1, rj WHERE rj.x = 7 AND v1.k = 'ok'"), Err(_)));
        assert!(
            query_first_col_texts(
                db,
                "SELECT k FROM v1 WHERE k = 'ok' AND json_extract(data, '$.v') IS NOT NULL"
            )? == vec![Str::lit("ok")]
        );
        assert!(
            query_first_col_texts(
                db,
                "SELECT k FROM vraw_proj WHERE k = 'ok' AND v IS NOT NULL"
            )? == vec![Str::lit("ok")]
        );
        // Seek-only pushdown fires only on a guaranteed-winning 1-row unique seek and
        // rejects 0-col constants, absorbed/pinned columns, competing unique keys, and rowid refs.
        let _ = db.exec(
            "
            CREATE TABLE pk(k TEXT PRIMARY KEY, k2 TEXT UNIQUE, data TEXT);
            INSERT INTO pk VALUES ('bad', 'u1', '{'), ('ok', 'u2', '{\"v\":1}');
            CREATE TABLE ipk(k INTEGER PRIMARY KEY, data TEXT);
            INSERT INTO ipk VALUES (1, '{'), (2, '{\"v\":1}');
            CREATE TABLE wr(k TEXT PRIMARY KEY, data TEXT) WITHOUT ROWID;
            INSERT INTO wr VALUES ('bad', '{'), ('ok', '{\"v\":1}');
            CREATE TABLE pk_nc(k TEXT COLLATE NOCASE PRIMARY KEY, data TEXT);
            INSERT INTO pk_nc VALUES ('bad', '{'), ('ok', '{\"v\":1}');
            CREATE TABLE rjs(x TEXT);
            INSERT INTO rjs VALUES ('u1');
        ",
        )?;
        assert!(
            query_first_col_texts(
                db,
                "SELECT k FROM (SELECT k, json_extract(data, '$.v') AS c1 FROM pk) WHERE coalesce(c1, 'x') IS NOT NULL AND k = 'ok'"
            )? == vec![Str::lit("ok")]
        );
        assert!(
            query_first_col_texts(
                db,
                "SELECT k FROM (SELECT k, json_extract(data, '$.v') AS c1 FROM ipk) WHERE coalesce(c1, 'x') IS NOT NULL AND k = '2'"
            )? == vec![Str::lit("2")]
        );
        assert!(
            query_first_col_texts(
                db,
                "SELECT k FROM (SELECT k, json_extract(data, '$.v') AS c1 FROM ipk) WHERE coalesce(c1, 'x') IS NOT NULL AND k = 'abc'"
            )? == Vec::<Str>::new()
        );
        assert!(
            query_first_col_texts(
                db,
                "SELECT k FROM (SELECT k, json_extract(data, '$.v') AS c1 FROM wr) WHERE coalesce(c1, 'x') IS NOT NULL AND k = 'ok'"
            )? == vec![Str::lit("ok")]
        );
        assert!(
            query_first_col_texts(
                db,
                "SELECT k, json_extract('{', '$') AS c1 FROM (SELECT k, data AS c1 FROM pk) WHERE coalesce(c1, 'x') IS NOT NULL AND k = 'nope'"
            )? == Vec::<Str>::new()
        );
        assert!(matches!(db.query("SELECT k, json_extract('{', '$') AS z FROM (SELECT k, data FROM pk) WHERE z IS NOT NULL AND k = 'nope'"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k, json_extract(data, '$.v') AS c1 FROM pk NOT INDEXED) WHERE coalesce(c1, 'x') IS NOT NULL AND k = 'ok'"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k, json_extract(data, '$.v') AS c1 FROM pk_nc) WHERE coalesce(c1, 'x') IS NOT NULL AND k COLLATE BINARY = 'ok'"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k, json_extract(data, '$.v') AS c1 FROM pk WHERE k2 = 'u1') WHERE coalesce(c1, 'x') IS NOT NULL AND k = 'ok'"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k, json_extract(data, '$.v') AS c1 FROM pk WHERE k2 IN ('u1')) WHERE coalesce(c1, 'x') IS NOT NULL AND k = 'ok'"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k, json_extract(data, '$.v') AS c1 FROM pk WHERE rowid = 1) WHERE coalesce(c1, 'x') IS NOT NULL AND k = 'ok'"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k, json_extract(data, '$.v') AS c1 FROM pk WHERE rowid IN (1)) WHERE coalesce(c1, 'x') IS NOT NULL AND k = 'ok'"), Err(_)));
        assert!(matches!(db.query("SELECT s.k FROM rjs CROSS JOIN (SELECT k, k2 FROM (SELECT k, k2, json_extract(data, '$.v') AS c1 FROM pk) WHERE c1 IS NOT NULL) AS s ON s.k2 = rjs.x WHERE s.k = 'ok'"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k, json_extract('{', '$') AS c1 FROM pk) WHERE coalesce(c1, 'x') IS NOT NULL AND k = 'nope'"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k, (0 AND (data = 'x')) + (json_extract('{', '$') IS NOT NULL) AS c1 FROM pk) WHERE c1 IS NOT NULL AND k = 'nope'"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k, (data IN ()) + (json_extract('{', '$') IS NOT NULL) AS c1 FROM pk) WHERE c1 IS NOT NULL AND k = 'nope'"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k, json_extract(k, '$') AS c1 FROM pk) WHERE c1 IS NOT NULL AND k = '{'"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k, json_extract(data, '$.v') AS c1 FROM pk WHERE data = '{') WHERE c1 IS NOT NULL AND k = 'nope'"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k, json_extract(data, '$.v') AS c1 FROM pk UNION ALL SELECT k, json_extract(data, '$.v') AS c1 FROM raw) WHERE coalesce(c1, 'x') IS NOT NULL AND k = 'ok'"), Err(_)));
        // Without an outer guard, fallible single-table inner WHERE still blocks 0-col/pinned/competing seeks.
        assert!(matches!(db.query("SELECT k FROM (SELECT k FROM pk WHERE json_extract('{', '$') IS NOT NULL) WHERE k = 'nope'"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k FROM pk WHERE abs(-9223372036854775808) > 0) WHERE k = 'nope'"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k FROM ipk WHERE json_extract('{', '$') IS NOT NULL) WHERE k = 99"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k FROM pk WHERE data = '{' AND json_extract(data, '$.v') IS NOT NULL) WHERE k = 'nope'"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k, data FROM pk WHERE json_extract(data, '$.v') IS NOT NULL) WHERE k = 'nope' AND data = '{'"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k FROM pk WHERE json_extract(k, '$') IS NOT NULL) WHERE k = '{'"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k FROM pk WHERE (0 AND data = 'x') + (json_extract('{', '$') IS NOT NULL) > 0) WHERE k = 'nope'"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k FROM pk WHERE k2 = 'u1' AND json_extract(data, '$.v') IS NOT NULL) WHERE k = 'ok'"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k FROM pk WHERE k2 IN ('u1') AND json_extract(data, '$.v') IS NOT NULL) WHERE k = 'ok'"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k, k2 FROM pk WHERE json_extract(data, '$.v') IS NOT NULL) WHERE k = 'ok' AND k2 = 'u1'"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k FROM pk WHERE rowid IN (1) AND json_extract(data, '$.v') IS NOT NULL) WHERE k = 'ok'"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k FROM pk WHERE rowid IS 1 AND json_extract(data, '$.v') IS NOT NULL) WHERE k = 'ok'"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k FROM pk WHERE json_extract('{', '$') IS NOT NULL UNION ALL SELECT k FROM raw WHERE 0) WHERE k = 'nope'"), Err(_)));
        assert!(
            query_first_col_texts(
                db,
                "SELECT k FROM (SELECT k FROM pk WHERE json_extract(data, '$.v') IS NOT NULL) WHERE k = 'ok'"
            )? == vec![Str::lit("ok")]
        );
        let _ = db.exec(
            "
            CREATE TABLE t_nu(k TEXT, k2 TEXT, data TEXT);
            CREATE INDEX ix_nu_k ON t_nu(k);
            CREATE INDEX ix_nu_k2 ON t_nu(k2);
            INSERT INTO t_nu VALUES ('bad', 'x', '{'), ('ok', 'x', '{\"v\":1}');
        ",
        )?;
        assert!(matches!(db.query("SELECT k FROM (SELECT k FROM t_nu WHERE k2 = 'x' AND json_extract(data, '$.v') IS NOT NULL) WHERE k = 'ok'"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k FROM t_nu WHERE k2 IN ('x') AND json_extract(data, '$.v') IS NOT NULL) WHERE k = 'ok'"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k FROM t_nu WHERE k2 IS 'x' AND json_extract(data, '$.v') IS NOT NULL) WHERE k = 'ok'"), Err(_)));
        assert!(
            query_first_col_texts(
                db,
                "SELECT k FROM (SELECT k FROM t_nu WHERE json_extract(data, '$.v') IS NOT NULL) WHERE k = 'ok'"
            )? == vec![Str::lit("ok")]
        );
        // Page-1 catalog scans and NOT NULL IS [NOT] NULL folding must not skip fallible inner WHERE.
        assert!(matches!(db.query("SELECT r FROM (SELECT rowid AS r FROM sqlite_schema WHERE json_extract('{', '$') IS NOT NULL) WHERE r = 99"), Err(_)));
        assert!(matches!(db.query("SELECT r FROM (SELECT rowid AS r FROM main.sqlite_master WHERE abs(-9223372036854775808) > 0) WHERE r = 99"), Err(_)));
        assert!(matches!(db.query("SELECT r FROM (SELECT rowid AS r FROM sqlite_schema WHERE json_extract('{', '$') IS NOT NULL) WHERE r = NULL"), Err(_)));
        let _ = db.exec(
            "
            CREATE TABLE t_nn(k INTEGER PRIMARY KEY, d TEXT NOT NULL, i INT NOT NULL);
            INSERT INTO t_nn VALUES (1, '{', 5), (2, '{\"v\":1}', 6);
            CREATE TABLE wr_nn(k TEXT, d TEXT, PRIMARY KEY(k, d)) WITHOUT ROWID;
            INSERT INTO wr_nn VALUES ('1', 'x');
        ",
        )?;
        assert!(matches!(db.query("SELECT k FROM (SELECT k FROM t_nn WHERE abs(-9223372036854775808) > (d IS NULL)) WHERE k = 99"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k FROM t_nn WHERE abs(-9223372036854775808) > ((+d) IS NOT NULL)) WHERE k = 99"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k FROM t_nn WHERE abs(-9223372036854775808) > ((-i) IS (NULL))) WHERE k = 99"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k FROM t_nn WHERE abs(-9223372036854775808) > (d IS NOT DISTINCT FROM NULL)) WHERE k = 99"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k, +d AS a FROM t_nn WHERE abs(-9223372036854775808) > (a IS NULL)) WHERE k = 99"), Err(_)));
        assert!(matches!(db.query("SELECT k FROM (SELECT k FROM wr_nn WHERE abs(-9223372036854775808) > (d IS NULL)) WHERE k = '99'"), Err(_)));
        assert!(
            query_first_col_texts(
                db,
                "SELECT k FROM (SELECT k FROM t_nn WHERE json_extract(d, '$.v') IS NOT NULL) WHERE k = 2"
            )? == vec![Str::lit("2")]
        );
        // Wide (>64 item) SELECT list still rejects SELECT-only alias guards.
        let wide = "1, ".repeat(65);
        assert!(matches!(db.query(&format!("SELECT {wide}json_extract(data, '$.v') AS z FROM v1 WHERE z IS NOT NULL AND k = 'ok'")), Err(_)));
        {
            let Some(cat) = &db.session.catalog else {
                return Err(Error::Corrupt.into());
            };
            let mut env = Scope {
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
            let q_stop = parse_bound(
                "SELECT v1.k FROM v1 JOIN rj ON v1.k = 'ok' WHERE json_extract(v1.data, '$.v') IS NOT NULL",
                &[],
            )?;
            assert_eq!(
                collect_source_pushdown(&q_stop, &cat.schema, &mut env, 0, 1).len() as u64,
                0
            );
            let q_keep = parse_bound(
                "SELECT k FROM v1 WHERE k = 'ok' AND json_extract(data, '$.v') IS NOT NULL",
                &[],
            )?;
            assert_eq!(
                count_pushed_eqs(&collect_source_pushdown(
                    &q_keep,
                    &cat.schema,
                    &mut env,
                    0,
                    1
                )),
                1
            );
        }
        let _ = db.exec("CREATE INDEX idx_raw_k ON raw(k);")?;
        assert_eq!(wr_int(db, "SELECT v FROM vraw WHERE k = 'ok'")?, 7);
        Ok(())
    }
}

#[test]
fn equality_pushdown_preserves_collation_affinity_real_rounding_left_join_and_non_pushable_clauses()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/sem.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "
            CREATE TABLE tb(tag TEXT, k TEXT COLLATE BINARY);
            CREATE TABLE tn(tag TEXT, k TEXT COLLATE NOCASE);
            INSERT INTO tb VALUES ('A', 'ABC'), ('a', 'abc');
            INSERT INTO tn VALUES ('b', 'abc');
            CREATE VIEW v_ab AS SELECT tag, k FROM tb UNION ALL SELECT tag, k FROM tn;
            CREATE VIEW v_ba AS SELECT tag, k FROM tn UNION ALL SELECT tag, k FROM tb;

            CREATE TABLE tt(k TEXT);
            CREATE TABLE ti(k INTEGER);
            CREATE TABLE tu(k);
            INSERT INTO tt VALUES ('1'), ('01');
            INSERT INTO ti VALUES (1);
            INSERT INTO tu VALUES (1), ('1');
            CREATE VIEW v_ti AS SELECT k FROM tt UNION ALL SELECT k FROM ti;
            CREATE VIEW v_tu AS SELECT k FROM tt UNION ALL SELECT k FROM tu;
            CREATE VIEW v_iu AS SELECT k FROM ti UNION ALL SELECT k FROM tu;

            CREATE TABLE tr(r REAL);
            INSERT INTO tr VALUES (9007199254740993);
            CREATE VIEW vr AS SELECT r FROM tr;

            CREATE TABLE dup(a INT, b INT);
            INSERT INTO dup VALUES (1, 2), (2, 1);
            CREATE VIEW vdup AS SELECT a AS x, b AS x FROM dup;
            CREATE VIEW vlim AS SELECT a FROM dup ORDER BY a LIMIT 1;
            CREATE VIEW vgrp AS SELECT a, count(*) AS c FROM dup GROUP BY a;
            CREATE VIEW vwin AS SELECT a, row_number() OVER (ORDER BY a) AS rn FROM dup;
            CREATE VIEW vcoll AS SELECT k COLLATE NOCASE AS k FROM tb;
            CREATE VIEW valias AS SELECT 99 AS a, a AS orig FROM dup;
        ",
        )?;
        assert!(
            query_first_col_texts(db, "SELECT tag FROM v_ab WHERE k = 'ABC' ORDER BY tag")?
                == vec![Str::lit("A")]
        );
        assert!(
            query_first_col_texts(db, "SELECT tag FROM v_ba WHERE k = 'ABC' ORDER BY tag")?
                == vec![Str::lit("A"), Str::lit("a"), Str::lit("b")]
        );
        assert!(
            query_first_col_texts(
                db,
                "SELECT tag FROM v_ab WHERE k COLLATE NOCASE = 'ABC' ORDER BY tag"
            )? == vec![Str::lit("A"), Str::lit("a"), Str::lit("b")]
        );
        assert!(
            query_first_col_texts(
                db,
                "SELECT tag FROM v_ba WHERE k = 'ABC' COLLATE BINARY ORDER BY tag"
            )? == vec![Str::lit("A")]
        );
        assert_eq!(wr_int(db, "SELECT count(*) FROM v_ti WHERE k = '1'")?, 1);
        assert_eq!(wr_int(db, "SELECT count(*) FROM v_ti WHERE k = 1")?, 1);
        assert_eq!(wr_int(db, "SELECT count(*) FROM v_tu WHERE k = 1")?, 1);
        assert_eq!(wr_int(db, "SELECT count(*) FROM v_iu WHERE k = '1'")?, 1);
        assert_eq!(
            wr_int(db, "SELECT count(*) FROM vr WHERE r = 9007199254740992")?,
            1
        );
        assert_eq!(wr_int(db, "SELECT \"x:1\" FROM vdup WHERE x = 1")?, 2);
        assert_eq!(wr_int(db, "SELECT x FROM vdup WHERE \"x:1\" = 2")?, 1);
        assert_eq!(wr_int(db, "SELECT a FROM valias WHERE orig = 2")?, 99);
        assert_eq!(wr_int(db, "SELECT count(*) FROM vcoll WHERE k = 'abc'")?, 2);
        assert_eq!(wr_int(db, "SELECT count(*) FROM vlim WHERE a = 2")?, 0);
        assert_eq!(wr_int(db, "SELECT c FROM vgrp WHERE a = 1")?, 1);
        assert_eq!(wr_int(db, "SELECT rn FROM vwin WHERE a = 2")?, 2);
        assert_eq!(
            wr_int(
                db,
                "SELECT count(*) FROM vdup AS l LEFT JOIN dup AS r ON l.x = 1 AND l.x = r.a"
            )?,
            2
        );
        assert_eq!(
            wr_int(
                db,
                "SELECT count(*) FROM dup AS l LEFT JOIN vdup AS r ON l.a = r.x WHERE r.x = 1"
            )?,
            1
        );
        let _ = db.exec(
            "
            CREATE TABLE ev(k TEXT COLLATE NOCASE);
            CREATE TABLE ev_out(side TEXT, n INT);
            CREATE VIEW vb AS SELECT k FROM tb;
            CREATE TRIGGER tr_ev AFTER INSERT ON ev BEGIN
                INSERT INTO ev_out SELECT 'col_left', count(*) FROM vb WHERE vb.k = NEW.k;
                INSERT INTO ev_out SELECT 'lit_left', count(*) FROM vb WHERE NEW.k = vb.k;
            END;
            INSERT INTO ev VALUES ('ABC');
        ",
        )?;
        assert_eq!(
            wr_int(db, "SELECT n FROM ev_out WHERE side = 'col_left'")?,
            1
        );
        assert_eq!(
            wr_int(db, "SELECT n FROM ev_out WHERE side = 'lit_left'")?,
            2
        );
        assert_eq!(
            wr_int(
                db,
                "SELECT count(*) FROM vdup AS v WHERE v.x = (SELECT max(d.a) FROM dup AS d WHERE d.b = v.\"x:1\")"
            )?,
            2
        );
        let _ = db.exec("
            CREATE TABLE gv(flag INT, data TEXT);
            INSERT INTO gv(flag, data) VALUES (0, '{bad'), (NULL, '{bad'), (1, '{\"k\":\"ok\"}');
            ALTER TABLE gv ADD COLUMN k TEXT GENERATED ALWAYS AS (json_extract(data, '$.k')) VIRTUAL;
            CREATE VIEW vgv AS SELECT k FROM gv WHERE flag = 1;
            CREATE VIEW vgv_star AS SELECT * FROM gv WHERE flag = 1;
            CREATE TABLE gvb(x INT, s TEXT, k INT GENERATED ALWAYS AS (x + 1) VIRTUAL);
            INSERT INTO gvb(x, s) VALUES (1, 'ab');
            CREATE VIEW vgvb AS SELECT k FROM gvb WHERE s BETWEEN 'a' AND ('b' || 'c');
        ")?;
        assert_eq!(wr_int(db, "SELECT count(*) FROM vgv WHERE k = 'ok'")?, 1);
        assert_eq!(
            wr_int(db, "SELECT count(*) FROM vgv_star WHERE k = 'ok'")?,
            1
        );
        assert_eq!(wr_int(db, "SELECT k FROM vgvb WHERE k = 2")?, 2);
        Ok(())
    }
}

#[test]
fn equality_pushdown_skips_unsafe_columns_left_join_rhs_forced_partial_indexes_deep_lifted_subs_and_bounds_scan_work()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/guard.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "
            CREATE TABLE src(id INTEGER PRIMARY KEY, body TEXT);
            CREATE VIRTUAL TABLE ft USING fts5(body, content='src', content_rowid='id');
            INSERT INTO src VALUES (1, 'ok'), (2, 'ok');
            INSERT INTO ft(rowid, body) VALUES (1, 'ok'), (2, 'ok');
            DELETE FROM src WHERE id = 1;
        ",
        )?;
        assert!(
            query_first_col_texts(
                db,
                "SELECT body FROM (SELECT rowid AS id, body FROM ft WHERE ft MATCH 'ok' AND (rowid + 0) != 1) WHERE body = 'ok'"
            )? == vec![Str::lit("ok")]
        );
        assert!(
            query_first_col_texts(
                db,
                "SELECT body FROM (SELECT rowid AS id, body FROM ft WHERE ft MATCH 'ok' AND nullif(rowid, 1) = 2) WHERE body = 'ok'"
            )? == vec![Str::lit("ok")]
        );
        assert!(
            query_first_col_texts(
                db,
                "SELECT body FROM (SELECT rowid AS id, body FROM ft WHERE ft MATCH 'ok') WHERE id = 2"
            )? == vec![Str::lit("ok")]
        );
        assert!(matches!(db.query("SELECT r FROM (SELECT rowid AS r FROM ft WHERE ft MATCH 'ok' AND json_extract('{', '$') IS NOT NULL) WHERE r = 99"), Err(_)));
        let _ = db.exec(
            "CREATE VIRTUAL TABLE ft_in USING fts5(body); INSERT INTO ft_in VALUES ('hello');",
        )?;
        assert!(matches!(db.query("SELECT r FROM (SELECT rowid AS r FROM ft_in WHERE json_extract('{', '$') IS NOT NULL) WHERE r = 99"), Err(_)));
        assert!(
            query_first_col_texts(
                db,
                "SELECT value FROM (SELECT value FROM json_each('[{}]') WHERE length(zeroblob(67108864 - key)) = 67108864) WHERE value = '{}'"
            )? == vec![Str::lit("{}")]
        );
        assert_eq!(
            wr_int(
                db,
                "SELECT count(*) FROM (SELECT value FROM json_each('[[1,2,3]]') WHERE nullif(length(zeroblob(67108860 + key)), 67108860) = 1) WHERE value = 'x'"
            )?,
            0
        );
        assert_eq!(
            wr_int(
                db,
                "SELECT count(*) FROM (SELECT value FROM json_tree('[[1,2,3]]') WHERE length(zeroblob(67108860 + (key IS NOT NULL))) > 0) WHERE value = 'x'"
            )?,
            0
        );
        let _ = db.exec(
            "
            CREATE TABLE td(id INT);
            INSERT INTO td VALUES (NULL), (1);
            ALTER TABLE td ADD COLUMN k INT DEFAULT 0;
            INSERT INTO td VALUES (2, 3);
        ",
        )?;
        {
            let Some(mut cat) = db.session.catalog.as_deref().cloned() else {
                return Err(Error::Corrupt.into());
            };
            let Some(ti) = cat.schema.table_index("td") else {
                return Err(Error::Corrupt.into());
            };
            cat.schema.tables[ti as usize].cols[1].dflt = Dflt::Unsupported;
            let mut q = parse_bound(
                "SELECT k FROM (SELECT id, k FROM td WHERE id = 2) WHERE k = 3",
                &[],
            )?;
            let mut env = Scope {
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
            let mut rel = relation();
            let mut sink = Output::memory();
            let _ = run_query(
                &mut db.session.pager,
                &mut q,
                &cat.schema,
                &mut env,
                Run {
                    destination: Destination::Typed,
                    depth: 0,
                    header: false,
                    pull: false,
                    exists_only: false,
                    trusted_indexes: false,
                    key_proj: KeyProj::None,
                    pushed: PushedRef::Absent,
                },
                &mut rel,
                &mut sink,
            )?;
            assert_eq!(rel.rows.len() as u64, 1);
        }
        let _ = db.exec(
            "
            CREATE TABLE la(id INT);
            CREATE TABLE lb(id INT, x INT, n INT);
            INSERT INTO la VALUES (1);
            INSERT INTO lb VALUES (1, 2, 0);
            CREATE VIEW vlb AS SELECT id, x, n FROM lb;
        ",
        )?;
        assert_eq!(
            wr_int(
                db,
                "SELECT count(*) FROM la LEFT JOIN vlb ON la.id = vlb.id WHERE abs(coalesce(vlb.n, -9223372036854775808)) > 0 AND vlb.x = 1"
            )?,
            0
        );
        assert_eq!(
            wr_int(
                db,
                "SELECT count(*) FROM la LEFT JOIN vlb ON la.id = vlb.id WHERE vlb.x = 1 AND abs(coalesce(vlb.n, -9223372036854775808)) > 0"
            )?,
            0
        );
        // Spare literal budget, scan-step cap, pre-admission budget checks, and CTE-cap fail-closed.
        {
            let Some(cat) = &db.session.catalog else {
                return Err(Error::Corrupt.into());
            };
            let q = parse_bound(
                "SELECT id FROM vlb WHERE x = '12345678' AND n = 'abcdefgh'",
                &[],
            )?;
            let mut env = Scope {
                tables: Vec::new(),
                retained: MAX_RETAINED - 10,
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
            assert_eq!(
                count_pushed_eqs(&collect_source_pushdown(&q, &cat.schema, &mut env, 0, 1)),
                1
            );
            let mut env_cap = Scope {
                tables: Vec::new(),
                retained: 0,
                statements: 128,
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
            assert_eq!(
                collect_source_pushdown(&q, &cat.schema, &mut env_cap, 0, 1).len() as u64,
                0
            );
            let mut env_pw = Scope {
                tables: Vec::new(),
                retained: 0,
                statements: 0,
                params: &[],
                push_work: MAX_PUSH_WORK,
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
            assert_eq!(
                collect_source_pushdown(&q, &cat.schema, &mut env_pw, 0, 1).len() as u64,
                0
            );
            let ones = "1,".repeat(4200);
            let q_big = parse_bound(
                &format!("SELECT id FROM vlb WHERE 1 IN ({ones}1) AND x = 1"),
                &[],
            )?;
            let mut env_big = Scope {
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
            assert_eq!(
                collect_source_pushdown(&q_big, &cat.schema, &mut env_big, 0, 1).len() as u64,
                0
            );
            assert_eq!(env_big.push_work, 1);
            let mut q_on = parse_bound(
                &format!("SELECT t.k FROM t JOIN t AS t2 ON 1 IN ({ones}1)"),
                &[],
            )?;
            assert!(has_fallible_join_on(&cat.schema, &env_big, &q_on));
            let items: Vec<PushItem> = vec![PushItem::Eq(PushedEq {
                col: Str::lit("k"),
                val: OwnedVal::Int(1),
                col_on_left: true,
                lit_aff: Affinity::None,
                lit_coll: None,
                col_explicit: None,
                lit_explicit: None,
            })];
            push_into_select(
                &mut db.session.pager,
                &cat.schema,
                &mut env_big,
                &mut q_on,
                &[],
                &items,
                PushSourceKind::Derived,
                1,
            );
            assert_eq!(env_big.push_work, 2);
            assert!(q_on.filter.is_none());
            // Past MAX_PUSH_CTE_SCAN, FilterRead fails closed instead of treating a base table as a CTE.
            let mut q_cte = parse_bound("SELECT x FROM lb", &[])?;
            for ci in 0..(MAX_PUSH_CTE_SCAN + 1) {
                q_cte.ctes.push(CommonTable {
                    name: Str::from(format!("c{ci}")),
                    columns: Vec::new(),
                    sql: Str::lit("SELECT 1"),
                    base: None,
                    definition: Str::new(),
                    body_at: 0,
                });
            }
            let mut b = MAX_PUSH_SCAN_STEPS;
            assert!(is_unsafe_col(
                &cat.schema,
                &env_big,
                &q_cte,
                "x",
                None,
                ColRefCheck::FilterRead,
                &mut b
            ));
        }
        // Unadmitted JOIN ON with 4,000 subqueries fails fast with NotFound and stays bounded.
        {
            let ones = "1,".repeat(4200);
            let subs = "1 IN x,".repeat(3999);
            let open_n = "NOT (".repeat(40);
            let close_n = " AND 0)".repeat(40);
            let q_adv = format!(
                "SELECT k FROM (SELECT t.k FROM t JOIN t AS t2 ON {open_n}1 IN ({ones}1){close_n} WHERE 1 IN ({subs}1 IN x)) WHERE k = 1"
            );
            assert!(matches!(db.query(&q_adv), Err(Error::NotFound)));
        }
        let _ = db.exec(
            "
            CREATE TABLE tp(k INT, z INT, a INT, b INT, c INT, d INT);
            INSERT INTO tp VALUES (1, 1, 1, 1, 1, 1);
            CREATE INDEX ix_tp ON tp(k) WHERE a = 1 AND b = 1 AND c = 1 AND d = 1;
        ",
        )?;
        let z_pad = "z = 1 AND ".repeat(29);
        let _ = db.exec(&format!("CREATE VIEW vtp AS SELECT k FROM tp INDEXED BY ix_tp WHERE {z_pad}a = 1 AND b = 1 AND c = 1 AND d = 1;"))?;
        assert_eq!(wr_int(db, "SELECT k FROM vtp WHERE k = 1")?, 1);
        let _ = db.exec(
            "
            CREATE TABLE tl(k INT, x INT);
            CREATE TABLE tu(y INT);
            INSERT INTO tl VALUES (1, 5);
            INSERT INTO tu VALUES (1);
        ",
        )?;
        let plus94 = " + 0".repeat(94);
        let _ = db.exec(&format!("CREATE VIEW v_lift_in AS SELECT k FROM tl WHERE (tl.x{plus94}) IN (SELECT tl.x FROM tu);"))?;
        assert_eq!(wr_int(db, "SELECT k FROM v_lift_in WHERE k = 1")?, 1);
        let plus92 = " + 0".repeat(92);
        let _ = db.exec(&format!("CREATE VIEW v_lift_sc AS SELECT k, (tl.x{plus92}) AS a FROM tl WHERE (SELECT a FROM tu) = 5;"))?;
        assert_eq!(wr_int(db, "SELECT k FROM v_lift_sc WHERE k = 1")?, 1);
        let _ = db.exec("CREATE TABLE tn(k INT, j TEXT); INSERT INTO tn VALUES (1, '[1]');")?;
        let tail = " UNION ALL SELECT k, j FROM tn WHERE 0".repeat(59);
        let _ = db.exec(&format!("CREATE VIEW vn1 AS SELECT k, j FROM tn{tail};"))?;
        for i in 2u64..8 {
            let prev = i - 1;
            let _ = db.exec(&format!("CREATE VIEW vn{i} AS SELECT k, j FROM vn{prev};"))?;
        }
        assert_eq!(
            wr_int(
                db,
                "SELECT (SELECT value FROM json_each(vn7.j)) FROM vn7 WHERE k = 1"
            )?,
            1
        );
        {
            let Some(cat) = &db.session.catalog else {
                return Err(Error::Corrupt.into());
            };
            let mut q = parse_bound("SELECT k FROM vn7 WHERE k = 1", &[])?;
            let mut env = Scope {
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
            let mut rel = relation();
            let mut sink = Output::memory();
            let _ = run_query(
                &mut db.session.pager,
                &mut q,
                &cat.schema,
                &mut env,
                Run {
                    destination: Destination::Typed,
                    depth: 0,
                    header: false,
                    pull: false,
                    exists_only: false,
                    trusted_indexes: false,
                    key_proj: KeyProj::None,
                    pushed: PushedRef::Absent,
                },
                &mut rel,
                &mut sink,
            )?;
            assert_eq!(rel.rows.len() as u64, 1);
            assert_eq!(env.spec_work, 0);
            assert_eq!(env.total_spec_work, 0);
            assert!(env.push_work > 0);
            Ok(())
        }
    }
}
