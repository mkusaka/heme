use super::*;

// Table-valued JSON functions (json_each, json_tree), lateral FROM joins,
// hidden columns (json, root), fullkey quoting, prepared statements/views,
// and per-row correlated SELECT subqueries.
pub fn jtvf_prep_rows(db: &mut Database, sql: &str) -> Result<Vec<String>, Error> {
    let mut st = db.prepare(sql)?;
    let ncols = st.column_count();
    let mut out: Vec<String> = Vec::new();
    let res = 'try_1: {
        loop {
            match match st.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            } {
                StepResult::Row => {
                    let mut line = String::with_capacity(64);
                    let mut c: u32 = 0;
                    while c < ncols {
                        if c > 0 {
                            line.push_str("|");
                        }
                        match match st.column(c) {
                            Ok(v) => v,
                            Err(e) => break 'try_1 Err(e),
                        } {
                            OwnedVal::Null => line.push_str("<NULL>"),
                            OwnedVal::Int(n) => line.push_str(&format!("{n}")),
                            OwnedVal::Real(f) => line.push_str(&format!("{f:?}")),
                            OwnedVal::Text(b) => line.push_str(
                                &bytes_to_str(b).unwrap_or_else(|_| "<BADUTF8>".to_string()),
                            ),
                            OwnedVal::Blob(_) => line.push_str("<BLOB>"),
                        }
                        c += 1;
                    }
                    out.push(line);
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

pub fn jtvf_exec(db: &mut Database, sql: &str) -> Result<(), Error> {
    let _ = db.exec(sql)?;
    Ok(())
}

#[test]
fn json_each_and_json_tree_schema_types_hidden_columns_fullkey_quoting_and_roots() -> TestResult {
    {
        let _fs = MemRoot::new();
        let db = Database::open_writer("/jtvf_basic.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        // SELECT * yields the 8 visible columns (excluding rowid, json, root).
        let st_cols = db.prepare("SELECT * FROM json_each('[1]')")?;
        assert_eq!(st_cols.column_count(), 8);
        checked_finish(st_cols, db)?;
        // All JSON value types and scalar/container atom behavior.
        let r_types = jtvf_prep_rows(
            db,
            "SELECT rowid, key, value, type, atom, parent, fullkey, path FROM json_each('[1, \"hi\", true, false, null, {\"a\":2}, [3]]')",
        )?;
        assert_eq!(r_types.len() as u64, 7);
        assert_eq!(&*r_types[0], "0|0|1|integer|1|<NULL>|$[0]|$");
        assert_eq!(&*r_types[1], "1|1|hi|text|hi|<NULL>|$[1]|$");
        assert_eq!(&*r_types[2], "2|2|1|true|1|<NULL>|$[2]|$");
        assert_eq!(&*r_types[3], "3|3|0|false|0|<NULL>|$[3]|$");
        assert_eq!(&*r_types[4], "4|4|<NULL>|null|<NULL>|<NULL>|$[4]|$");
        assert_eq!(&*r_types[5], "5|5|{\"a\":2}|object|<NULL>|<NULL>|$[5]|$");
        assert_eq!(&*r_types[6], "6|6|[3]|array|<NULL>|<NULL>|$[6]|$");
        // fullkey quoting: only [A-Za-z][A-Za-z0-9]* is unquoted; underscore, space, UTF-8, empty are quoted.
        let r_keys = jtvf_prep_rows(
            db,
            "SELECT key, fullkey FROM json_each('{\"a\":1,\"a1\":2,\"a_b\":3,\"x y\":4,\"café\":5,\"\":6,\"1a\":7}')",
        )?;
        assert_eq!(r_keys.len() as u64, 7);
        assert_eq!(&*r_keys[0], "a|$.a");
        assert_eq!(&*r_keys[1], "a1|$.a1");
        assert_eq!(&*r_keys[2], "a_b|$.\"a_b\"");
        assert_eq!(&*r_keys[3], "x y|$.\"x y\"");
        assert_eq!(&*r_keys[4], "café|$.\"café\"");
        assert_eq!(&*r_keys[5], "|$.\"\"");
        assert_eq!(&*r_keys[6], "1a|$.\"1a\"");
        // Control chars, quote, and backslash escaping in fullkey.
        let r_esc = jtvf_prep_rows(
            db,
            "SELECT fullkey FROM json_each('{\"a\\nb\":1,\"a\\\"b\":2,\"a\\\\b\":3,\"a\\u0001b\":4}')",
        )?;
        assert_eq!(r_esc.len() as u64, 4);
        assert_eq!(&*r_esc[0], "$.\"a\\nb\"");
        assert_eq!(&*r_esc[1], "$.\"a\\\"b\"");
        assert_eq!(&*r_esc[2], "$.\"a\\\\b\"");
        assert_eq!(&*r_esc[3], "$.\"a\\u0001b\"");
        // Hidden columns json and root plus 2-arg path.
        let r_hid = jtvf_prep_rows(
            db,
            "SELECT key, value, fullkey, path, json, root FROM json_each('{\"content\":[{\"type\":\"text\",\"text\":\"hi\"}]}', '$.content')",
        )?;
        assert_eq!(r_hid.len() as u64, 1);
        assert_eq!(
            &*r_hid[0],
            "0|{\"type\":\"text\",\"text\":\"hi\"}|$.content[0]|$.content|{\"content\":[{\"type\":\"text\",\"text\":\"hi\"}]}|$.content"
        );
        // Scalar root, 2-arg scalar, missing path, NULL, 0 args, empty container.
        let r_sc1 = jtvf_prep_rows(
            db,
            "SELECT key, value, type, atom, id, parent, fullkey, path FROM json_each('42')",
        )?;
        assert!(r_sc1.len() == 1 && r_sc1[0] == "<NULL>|42|integer|42|0|<NULL>|$|$");
        let r_sc2 = jtvf_prep_rows(
            db,
            "SELECT key, value, type, fullkey, path FROM json_each('{\"a\":42}', '$.a')",
        )?;
        assert!(r_sc2.len() == 1 && r_sc2[0] == "<NULL>|42|integer|$.a|$.a");
        assert_eq!(
            jtvf_prep_rows(db, "SELECT * FROM json_each('{\"a\":42}', '$.missing')")?.len() as u64,
            0
        );
        assert_eq!(
            jtvf_prep_rows(db, "SELECT * FROM json_each(NULL)")?.len() as u64,
            0
        );
        assert_eq!(
            jtvf_prep_rows(db, "SELECT * FROM json_each('{}', NULL)")?.len() as u64,
            0
        );
        assert_eq!(
            jtvf_prep_rows(db, "SELECT * FROM json_each()")?.len() as u64,
            0
        );
        assert_eq!(
            jtvf_prep_rows(db, "SELECT * FROM json_each('[]')")?.len() as u64,
            0
        );
        assert_eq!(
            jtvf_prep_rows(db, "SELECT * FROM json_each('{}')")?.len() as u64,
            0
        );
        // json_tree: preorder traversal, unique ids, matching parent links, 2-arg root & [#-1].
        let r_tree = jtvf_prep_rows(
            db,
            "SELECT rowid, key, type, atom, id, parent, fullkey, path FROM json_tree('{\"a\":[10,{\"b\":20}]}')",
        )?;
        assert_eq!(r_tree.len() as u64, 5);
        assert_eq!(&*r_tree[0], "0|<NULL>|object|<NULL>|0|<NULL>|$|$");
        assert_eq!(&*r_tree[1], "1|a|array|<NULL>|1|0|$.a|$");
        assert_eq!(&*r_tree[2], "2|0|integer|10|2|1|$.a[0]|$.a");
        assert_eq!(&*r_tree[3], "3|1|object|<NULL>|3|1|$.a[1]|$.a");
        assert_eq!(&*r_tree[4], "4|b|integer|20|4|3|$.a[1].b|$.a[1]");
        let r_t2 = jtvf_prep_rows(
            db,
            "SELECT key, type, parent, fullkey, path FROM json_tree('{\"a\":[10,{\"b\":20}]}', '$.a')",
        )?;
        assert_eq!(r_t2.len() as u64, 4);
        assert_eq!(&*r_t2[0], "a|array|<NULL>|$.a|$");
        assert_eq!(&*r_t2[1], "0|integer|1|$.a[0]|$.a");
        let r_tend = jtvf_prep_rows(
            db,
            "SELECT key, value, fullkey, path, root FROM json_tree('{\"a\":[10,20]}', '$.a[#-1]')",
        )?;
        assert!(r_tend.len() == 1 && r_tend[0] == "1|20|$.a[#-1]|$.a|$.a[#-1]");
        // Invalid JSON, invalid path, too many args, INDEXED BY, and table named json_each.
        assert!(matches!(
            db.exec("SELECT * FROM json_each('{bad}')"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            db.exec("SELECT * FROM json_each('{}', 'badpath')"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            db.exec("SELECT * FROM json_each('{}', '$', 'extra')"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            db.exec("SELECT * FROM json_each('[]') NOT INDEXED"),
            Err(Error::Sql(..))
        ));
        jtvf_exec(
            db,
            "CREATE TABLE json_each(x INT); INSERT INTO json_each VALUES(99);",
        )?;
        let r_tbl = jtvf_prep_rows(db, "SELECT x FROM json_each")?;
        assert!(r_tbl.len() == 1 && r_tbl[0] == "99");
        let r_fn = jtvf_prep_rows(db, "SELECT value FROM json_each('[7]')")?;
        assert!(r_fn.len() == 1 && r_fn[0] == "7");
        Ok(())
    }
}

#[test]
fn json_each_lateral_joins_left_join_views_and_forward_self_reference_errors() -> TestResult {
    {
        let _fs = MemRoot::new();
        let db = Database::open_writer("/jtvf_join.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        jtvf_exec(db, "CREATE TABLE docs(id INT, data TEXT);")?;
        jtvf_exec(
            db,
            "INSERT INTO docs VALUES (1, '{\"items\":[\"a\",\"b\"]}'), (2, '{\"items\":[]}'), (3, '{\"other\":1}'), (4, NULL);",
        )?;
        let r_inner = jtvf_prep_rows(
            db,
            "SELECT d.id, c.key, c.value FROM docs AS d, json_each(d.data, '$.items') AS c ORDER BY d.id, c.key",
        )?;
        assert_eq!(r_inner.len() as u64, 2);
        assert_eq!(&*r_inner[0], "1|0|a");
        assert_eq!(&*r_inner[1], "1|1|b");
        let r_on = jtvf_prep_rows(
            db,
            "SELECT d.id, c.value FROM docs AS d JOIN json_each(d.data, '$.items') AS c ON c.value = 'b'",
        )?;
        assert!(r_on.len() == 1 && r_on[0] == "1|b");
        let r_left = jtvf_prep_rows(
            db,
            "SELECT d.id, c.key, c.value FROM docs AS d LEFT JOIN json_each(d.data, '$.items') AS c ORDER BY d.id, c.key",
        )?;
        assert_eq!(r_left.len() as u64, 5);
        assert_eq!(&*r_left[0], "1|0|a");
        assert_eq!(&*r_left[1], "1|1|b");
        assert_eq!(&*r_left[2], "2|<NULL>|<NULL>");
        assert_eq!(&*r_left[3], "3|<NULL>|<NULL>");
        assert_eq!(&*r_left[4], "4|<NULL>|<NULL>");
        // Stored view referencing lateral json_each + prepared statement execution.
        jtvf_exec(
            db,
            "CREATE VIEW v_items AS SELECT d.id, c.key, c.value FROM docs AS d, json_each(d.data, '$.items') AS c",
        )?;
        let r_view = jtvf_prep_rows(db, "SELECT id, value FROM v_items ORDER BY id, key")?;
        assert!(r_view.len() == 2 && r_view[0] == "1|a" && r_view[1] == "1|b");
        // Forward reference and self reference fail NotFound.
        assert!(matches!(
            db.exec("SELECT c.key FROM json_each(d.data) AS c, docs AS d"),
            Err(Error::NotFound)
        ));
        assert!(matches!(
            db.exec("SELECT c.key FROM docs AS d, json_each(c.value) AS c"),
            Err(Error::NotFound)
        ));
        Ok(())
    }
}

#[test]
fn per_row_correlated_select_subqueries_short_circuit_128_rows_errors_and_session_search_source()
-> TestResult {
    {
        let _fs = MemRoot::new();
        let db = Database::open_writer("/jtvf_corr.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        // Exact session_search_source shape (nested UNION ALL + ORDER BY + json_each(m.data, '$.content')).
        jtvf_exec(
            db,
            "CREATE TABLE session_v2(id TEXT PRIMARY KEY, title TEXT);",
        )?;
        jtvf_exec(
            db,
            "CREATE TABLE session_message(id TEXT PRIMARY KEY, session_id TEXT NOT NULL, type TEXT NOT NULL, data TEXT NOT NULL);",
        )?;
        jtvf_exec(
            db,
            "CREATE TABLE session_part(id TEXT PRIMARY KEY, message_id TEXT NOT NULL, session_id TEXT NOT NULL, type TEXT NOT NULL, ordinal INT NOT NULL, data TEXT NOT NULL);",
        )?;
        jtvf_exec(
            db,
            "CREATE VIEW session_search_source AS SELECT source_id, session_id, title, summary, user_text, assistant_text FROM (SELECT id AS source_id, id AS session_id, substr(title, 1, 65536) AS title, NULL AS summary, NULL AS user_text, NULL AS assistant_text FROM session_v2 WHERE trim(coalesce(title, '')) <> '' UNION ALL SELECT m.id, m.session_id, NULL, CASE WHEN m.type = 'compaction' AND json_extract(m.data, '$.status') = 'completed' THEN nullif(substr(json_extract(m.data, '$.summary'), 1, 65536), '') END, CASE WHEN m.type = 'user' THEN nullif(substr(json_extract(m.data, '$.text'), 1, 65536), '') END, CASE WHEN m.type = 'assistant' AND json_extract(m.data, '$.time.completed') IS NOT NULL THEN substr((SELECT group_concat(t, char(10) || char(10)) FROM (SELECT 0 AS o, p.ordinal AS k, substr(json_extract(p.data, '$.text'), 1, 65536) AS t FROM session_part AS p WHERE p.message_id = m.id AND p.type = 'text' AND json_valid(p.data) UNION ALL SELECT 1, c.key, substr(json_extract(m.data, c.fullkey || '.text'), 1, 65536) FROM json_each(m.data, '$.content') AS c WHERE json_extract(m.data, c.fullkey || '.type') = 'text' ORDER BY 1, 2) WHERE trim(t) <> ''), 1, 65536) END FROM session_message AS m WHERE m.type IN ('user', 'assistant', 'compaction') AND json_valid(m.data) AND json_type(m.data) = 'object') WHERE coalesce(title, summary, user_text, assistant_text) IS NOT NULL",
        )?;
        // Query on 0 rows works (eager describe validation passes).
        assert_eq!(
            jtvf_prep_rows(db, "SELECT * FROM session_search_source")?.len() as u64,
            0
        );
        jtvf_exec(
            db,
            "INSERT INTO session_v2 VALUES ('s1', 'Hello Title'), ('s2', '   ');",
        )?;
        jtvf_exec(
            db,
            "INSERT INTO session_message VALUES ('m1', 's1', 'user', '{\"text\":\"ask me\"}'), ('m2', 's1', 'assistant', '{\"time\":{\"completed\":1},\"content\":[{\"type\":\"tool\",\"text\":\"skip\"},{\"type\":\"text\",\"text\":\"inline1\"},{\"type\":\"text\",\"text\":\"   \"},{\"type\":\"text\",\"text\":\"inline2\"}]}'), ('m3', 's1', 'assistant', '{\"content\":[{\"type\":\"text\",\"text\":\"streaming\"}]}'), ('m4', 's1', 'compaction', '{\"status\":\"completed\",\"summary\":\"sum1\"}'), ('m5', 's1', 'user', 'not-json');",
        )?;
        jtvf_exec(
            db,
            "INSERT INTO session_part VALUES ('p1', 'm2', 's1', 'text', 2, '{\"text\":\"partB\"}'), ('p2', 'm2', 's1', 'text', 1, '{\"text\":\"partA\"}'), ('p3', 'm2', 's1', 'tool', 0, '{\"text\":\"skip\"}');",
        )?;
        let r_src = jtvf_prep_rows(
            db,
            "SELECT source_id, title, summary, user_text, replace(assistant_text, char(10), '/') FROM session_search_source ORDER BY source_id",
        )?;
        assert_eq!(r_src.len() as u64, 4);
        assert_eq!(&*r_src[0], "m1|<NULL>|<NULL>|ask me|<NULL>");
        assert_eq!(
            &*r_src[1],
            "m2|<NULL>|<NULL>|<NULL>|partA//partB//inline1//inline2"
        );
        assert_eq!(&*r_src[2], "m4|<NULL>|sum1|<NULL>|<NULL>");
        assert_eq!(&*r_src[3], "s1|Hello Title|<NULL>|<NULL>|<NULL>");
        // Filtered query via Direct db.query matches prepared execution.
        let r_one = jtvf_prep_rows(
            db,
            "SELECT source_id, replace(assistant_text, char(10), '/') FROM session_search_source WHERE source_id = 'm2'",
        )?;
        assert!(r_one.len() == 1 && r_one[0] == "m2|partA//partB//inline1//inline2");
        assert_eq!(
            b10e_read_i64(db, "SELECT count(*) FROM session_search_source")?,
            4
        );
        // Capability probe from search-index.
        let r_probe = jtvf_prep_rows(
            db,
            "SELECT json_extract('{\"a\":[1]}', '$.a'), json_valid('{}'), json_type('{}'), (SELECT count(*) FROM json_each('[1]'))",
        )?;
        assert!(r_probe.len() == 1 && r_probe[0] == "[1]|1|object|1");
        // CASE WHEN short-circuits correlated subquery (would fail if evaluated on k=0).
        jtvf_exec(
            db,
            "CREATE TABLE guard(k INT, raw TEXT); INSERT INTO guard VALUES (0, '{bad}'), (1, '[10,20]');",
        )?;
        let r_guard = jtvf_prep_rows(
            db,
            "SELECT g.k, CASE WHEN g.k = 1 THEN (SELECT count(*) FROM json_each(g.raw)) ELSE -1 END FROM guard AS g ORDER BY g.k",
        )?;
        assert!(r_guard.len() == 2 && r_guard[0] == "0|-1" && r_guard[1] == "1|2");
        // Correlated comparison is not folded against NULL placeholder; ORDER BY + LIMIT work.
        let r_cmp = jtvf_prep_rows(
            db,
            "SELECT g.k, ((SELECT count(*) FROM json_each(CASE WHEN g.k = 1 THEN g.raw ELSE '[]' END)) = 2) FROM guard AS g ORDER BY g.k DESC LIMIT 1",
        )?;
        assert!(r_cmp.len() == 1 && r_cmp[0] == "1|1");
        // More than 128 outer rows do not hit env.statements limit.
        jtvf_exec(db, "CREATE TABLE many(id INT, j TEXT);")?;
        let mut i: i64 = 0;
        while i < 150 {
            jtvf_exec(db, &format!("INSERT INTO many VALUES ({i}, '[{i}]')"))?;
            i += 1;
        }
        let r_many = jtvf_prep_rows(
            db,
            "SELECT m.id, (SELECT value FROM json_each(m.j)) FROM many AS m ORDER BY m.id DESC LIMIT 2",
        )?;
        assert!(r_many.len() == 2 && r_many[0] == "149|149" && r_many[1] == "148|148");
        let r_many_all = jtvf_prep_rows(
            db,
            "SELECT m.id, (SELECT value FROM json_each(m.j)) FROM many AS m ORDER BY m.id",
        )?;
        assert!(r_many_all.len() == 150 && r_many_all[0] == "0|0" && r_many_all[149] == "149|149");
        // Eager validation on 0-row table catches missing column and >1 scalar columns.
        jtvf_exec(db, "CREATE TABLE empty_t(id INT);")?;
        assert!(matches!(
            db.exec("SELECT (SELECT bogus.x FROM json_each('[]')) FROM empty_t"),
            Err(Error::NotFound)
        ));
        assert!(matches!(
            db.exec("SELECT (SELECT 1, 2 FROM (SELECT empty_t.id)) FROM empty_t"),
            Err(Error::Unsupported)
        ));
        Ok(())
    }
}

pub fn jtvf_prep_only(db: &mut Database, sql: &str) -> Result<(), Error> {
    let st = db.prepare(sql)?;
    checked_finish(st, db)
}

#[test]
fn json_each_json_tree_decorrelated_predicates_nested_ctes_and_lateral_guard_scoping() -> TestResult
{
    {
        let _fs = MemRoot::new();
        let db = Database::open_writer("/jtvf_rev.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        // decorrelated subquery with defer_filter does not drop WHERE predicate.
        jtvf_exec(db, "CREATE TABLE p(k INT); INSERT INTO p VALUES (1);")?;
        jtvf_exec(
            db,
            "CREATE TABLE c(k INT, x INT, s TEXT); INSERT INTO c VALUES (1, 5, 'no');",
        )?;
        jtvf_exec(
            db,
            "CREATE TABLE u(x INT, v TEXT); INSERT INTO u VALUES (6, 'leaked');",
        )?;
        assert!(matches!(db.exec("SELECT p.k, (SELECT (SELECT u.v FROM u WHERE u.x > c.x) FROM c WHERE c.k = p.k AND length(c.s) = 5) FROM p"), Err(Error::Unsupported)));
        // subqueries inside TVF arguments are not silently replaced with NULL.
        assert!(matches!(
            db.exec("SELECT EXISTS (SELECT 1 FROM json_each((SELECT '[1]')))"),
            Ok(_)
        ));
        let r_ex = jtvf_prep_rows(
            db,
            "SELECT EXISTS (SELECT 1 FROM json_each((SELECT '[1]')))",
        )?;
        assert!(r_ex.len() == 1 && r_ex[0] == "1");
        // per-row subquery nested inside LHS of another per-row IN (SELECT ...).
        jtvf_exec(
            db,
            "CREATE TABLE m(a TEXT, b TEXT, ok INT); INSERT INTO m VALUES ('[1]', '[1]', 0), ('[2]', '[3]', 1);",
        )?;
        let r_in = jtvf_prep_rows(
            db,
            "SELECT (SELECT value FROM json_each(m.a)) IN (SELECT value FROM json_each(m.b)) FROM m ORDER BY m.ok",
        )?;
        assert!(r_in.len() == 2 && r_in[0] == "1" && r_in[1] == "0");
        let r_in_sc = jtvf_prep_rows(
            db,
            "SELECT (CASE WHEN m.ok = 1 THEN (SELECT value FROM json_each(m.a)) ELSE 1 END) IN (SELECT value FROM json_each(m.b)) FROM m ORDER BY m.ok",
        )?;
        assert!(r_in_sc.len() == 2 && r_in_sc[0] == "1" && r_in_sc[1] == "0");
        // SetTest inside eager and lateral TVF arguments is walked and indexed.
        let r_st = jtvf_prep_rows(
            db,
            "SELECT value FROM json_each(CASE WHEN 1 IN (SELECT 1) THEN '[1]' ELSE '[2]' END)",
        )?;
        assert!(r_st.len() == 1 && r_st[0] == "1");
        jtvf_exec(
            db,
            "CREATE TABLE docs(id INT, j TEXT); INSERT INTO docs VALUES (1, '[7]');",
        )?;
        assert!(matches!(db.exec("SELECT d.id, x.value FROM docs AS d, json_each(CASE WHEN d.id = 1 AND (x.key IN (SELECT 1)) IS NULL THEN '[1]' ELSE '[]' END) AS x"), Err(Error::NotFound)));
        let r_st_lat = jtvf_prep_rows(
            db,
            "SELECT d.id, x.value FROM docs AS d, json_each(CASE WHEN d.id IN (SELECT 1) THEN '[9]' ELSE '[]' END) AS x",
        )?;
        assert!(r_st_lat.len() == 1 && r_st_lat[0] == "1|9");
        // outer_extra preserved in CTE materialization and FTS5 MATCH RHS.
        jtvf_exec(
            db,
            "CREATE TABLE a(x INT); INSERT INTO a VALUES (10), (20);",
        )?;
        jtvf_exec(
            db,
            "CREATE TABLE b(y INT, term TEXT); INSERT INTO b VALUES (42, 'hello');",
        )?;
        let r_cte2 = jtvf_prep_rows(
            db,
            "SELECT (WITH cte AS (SELECT b.y) SELECT * FROM cte) FROM a, b WHERE a.x = 10",
        )?;
        assert!(r_cte2.len() == 1 && r_cte2[0] == "42");
        jtvf_exec(
            db,
            "CREATE TABLE ft_src(id INTEGER PRIMARY KEY, body TEXT); CREATE VIRTUAL TABLE ft USING fts5(body, content='ft_src', content_rowid='id'); INSERT INTO ft_src VALUES (1, 'hello world'); INSERT INTO ft(rowid, body) VALUES (1, 'hello world');",
        )?;
        let r_fts2 = jtvf_prep_rows(
            db,
            "SELECT (SELECT count(*) FROM ft WHERE ft MATCH b.term) FROM a, b WHERE a.x = 10",
        )?;
        assert!(r_fts2.len() == 1 && r_fts2[0] == "1");
        // prepared speculative fallback with enclosing CTE does not corrupt fragments.
        jtvf_exec(db, "CREATE TABLE ae(x INT);")?;
        let r_spec = jtvf_prep_rows(
            db,
            "WITH cte AS (SELECT 1 AS v) SELECT (SELECT cte.v FROM cte UNION ALL SELECT ae.x LIMIT 1) FROM ae",
        )?;
        assert_eq!(r_spec.len() as u64, 0);
        // outer-dependent CTE is not stuck on row 0 across per-row iterations.
        let r_cte_row = jtvf_prep_rows(
            db,
            "WITH cte AS (SELECT a.x) SELECT (SELECT * FROM cte) FROM a ORDER BY a.x",
        )?;
        assert!(r_cte_row.len() == 2 && r_cte_row[0] == "10" && r_cte_row[1] == "20");
        // parent_shadows_outer checks env.outer_extra too (3-level nested query).
        jtvf_exec(db, "CREATE TABLE a3(k INT); INSERT INTO a3 VALUES (1);")?;
        jtvf_exec(db, "CREATE TABLE b3(x INT); INSERT INTO b3 VALUES (999);")?;
        let r_3l = jtvf_prep_rows(
            db,
            "SELECT (SELECT a3.k + (SELECT x + 1) FROM (SELECT 10 AS x) AS c3) FROM a3, b3",
        );
        assert!(
            (match r_3l {
                Err(Error::Unsupported) => true,
                Ok(rows) => rows.len() == 1 && rows[0] == "12",
                _ => false,
            })
        );
        // ambiguous sibling outer columns fail Error.Ambiguous.
        assert!(matches!(
            db.exec("SELECT (SELECT x + 0) FROM (SELECT 1 AS x) AS s1, (SELECT 2 AS x) AS s2"),
            Err(Error::Ambiguous)
        ));
        // NULL-padded LEFT JOIN rowid stays NULL (not 0).
        jtvf_exec(db, "CREATE TABLE l(id INT); INSERT INTO l VALUES (1);")?;
        jtvf_exec(db, "CREATE TABLE r(id INT);")?;
        let r_lj = jtvf_prep_rows(
            db,
            "SELECT COALESCE((SELECT r.rowid + 0), -99), (SELECT x.rowid IS NULL) FROM l LEFT JOIN r ON 0 LEFT JOIN json_each('[]') AS x",
        )?;
        assert!(r_lj.len() == 1 && r_lj[0] == "-99|1");
        // physical table named json_each cannot hijack prepared TVF joins or subquery inspection.
        jtvf_exec(
            db,
            "CREATE TABLE json_each(x INT); INSERT INTO json_each VALUES (99);",
        )?;
        let r_hij = jtvf_prep_rows(
            db,
            "SELECT d.id, x.value FROM docs AS d, json_each(d.j) AS x",
        )?;
        assert!(r_hij.len() == 1 && r_hij[0] == "1|7");
        assert!(matches!(
            jtvf_prep_only(db, "SELECT d.id, x.x FROM docs AS d, json_each(d.j) AS x"),
            Err(Error::NotFound)
        ));
        jtvf_exec(
            db,
            "CREATE TABLE mv(value INT); INSERT INTO mv VALUES (99);",
        )?;
        let r_hij2 = jtvf_prep_rows(db, "SELECT (SELECT value FROM json_each('[7]')) FROM mv")?;
        assert!(r_hij2.len() == 1 && r_hij2[0] == "7");
        // safe outer-only WHERE and inner JOIN ON guards run before lateral json_each;
        // LEFT JOIN ... ON evaluates json_each before filtering, matching SQLite 3.55.0.
        jtvf_exec(
            db,
            "CREATE TABLE dj(k INT, j TEXT); INSERT INTO dj VALUES (1, '[42]'), (2, 'bad');",
        )?;
        let r_g1 = jtvf_prep_rows(
            db,
            "SELECT x.value FROM dj, json_each(dj.j) x WHERE json_valid(dj.j)",
        )?;
        assert!(r_g1.len() == 1 && r_g1[0] == "42");
        let r_gi = jtvf_prep_rows(
            db,
            "SELECT dj.k, x.value FROM dj JOIN json_each(dj.j) x ON json_valid(dj.j) ORDER BY dj.k",
        )?;
        assert!(r_gi.len() == 1 && r_gi[0] == "1|42");
        assert!(matches!(
            jtvf_prep_rows(
                db,
                "SELECT dj.k, x.value FROM dj LEFT JOIN json_each(dj.j) x ON json_valid(dj.j) ORDER BY dj.k"
            ),
            Err(Error::Sql(_))
        ));
        // simple CASE short-circuits unselected correlated branches.
        let r_sc = jtvf_prep_rows(
            db,
            "SELECT dj.k, CASE json_valid(dj.j) WHEN 1 THEN (SELECT count(*) FROM json_each(dj.j)) ELSE -1 END FROM dj ORDER BY dj.k",
        )?;
        assert!(r_sc.len() == 2 && r_sc[0] == "1|1" && r_sc[1] == "2|-1");
        // ORDER BY LIMIT discards losing rows before evaluating projection-only per-row subqueries.
        let r_ord = jtvf_prep_rows(
            db,
            "SELECT (SELECT value FROM json_each(dj.j)) FROM dj ORDER BY dj.k LIMIT 1",
        )?;
        assert!(r_ord.len() == 1 && r_ord[0] == "42");
        // container values preserve JSON subtype while strings stay plain text.
        let r_sub = jtvf_prep_rows(
            db,
            "SELECT json_array(value), json_quote(value) FROM json_each('[[1], \"[1]\", {\"a\":1}, 5, null]')",
        )?;
        assert_eq!(r_sub.len() as u64, 5);
        assert_eq!(&*r_sub[0], "[[1]]|[1]");
        assert_eq!(&*r_sub[1], "[\"[1]\"]|\"[1]\"");
        assert_eq!(&*r_sub[2], "[{\"a\":1}]|{\"a\":1}");
        assert_eq!(&*r_sub[3], "[5]|5");
        assert_eq!(&*r_sub[4], "[null]|null");
        // large array does not copy hidden json column per row when unreferenced.
        let mut big = String::with_capacity(20_500);
        big.push_str("[");
        let mut bi: u64 = 0;
        while bi < 10_000 {
            if bi > 0 {
                big.push_str(",");
            }
            big.push_str("0");
            bi += 1;
        }
        big.push_str("]");
        let r_big = jtvf_prep_rows(db, &format!("SELECT count(*) FROM json_each('{big}')"))?;
        assert!(r_big.len() == 1 && r_big[0] == "10000");
        // aggregate/window in lateral tvf_args rejected at prepare time.
        assert!(matches!(
            jtvf_prep_only(db, "SELECT * FROM ae, json_each(ae.x, max(1))"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            jtvf_prep_only(
                db,
                "SELECT * FROM ae, json_each(ae.x, row_number() OVER ())"
            ),
            Err(Error::Sql(..))
        ));
        // json_each('{bad}', NULL) parses JSON before returning empty on NULL path.
        assert!(matches!(
            db.exec("SELECT * FROM json_each('{bad}', NULL)"),
            Err(Error::Sql(..))
        ));
        // USING accepts hidden TVF columns (json/root).
        jtvf_exec(
            db,
            "CREATE TABLE tj(json TEXT); INSERT INTO tj VALUES ('[1]');",
        )?;
        let r_u = jtvf_prep_rows(
            db,
            "SELECT value FROM tj JOIN json_each('[1]') USING (json)",
        )?;
        assert!(r_u.len() == 1 && r_u[0] == "1");
        // ambiguous lateral TVF arg fails Ambiguous uniformly in exec and prepare.
        jtvf_exec(
            db,
            "CREATE TABLE d1(data TEXT); CREATE TABLE d2(data TEXT);",
        )?;
        assert!(matches!(
            db.exec("SELECT x.value FROM d1, d2, json_each(data) AS x"),
            Err(Error::Ambiguous)
        ));
        assert!(matches!(
            jtvf_prep_only(db, "SELECT x.value FROM d1, d2, json_each(data) AS x"),
            Err(Error::Ambiguous)
        ));
        // lift_projection does not hijack (SELECT m.x FROM json_each(m.j)).
        let r_lp = jtvf_prep_rows(
            db,
            "SELECT (SELECT docs.id FROM json_each(docs.j)) FROM docs",
        )?;
        assert!(r_lp.len() == 1 && r_lp[0] == "1");
        // unrelated throwing virtual generated column is not materialized by run_correlated_rows.
        jtvf_exec(
            db,
            "CREATE TABLE vg(id INT, j TEXT, n INT); INSERT INTO vg VALUES (1, '[5]', -9223372036854775808);",
        )?;
        jtvf_exec(
            db,
            "ALTER TABLE vg ADD COLUMN bad INT GENERATED ALWAYS AS (abs(n)) VIRTUAL;",
        )?;
        assert!(matches!(
            db.exec("SELECT bad FROM vg"),
            Err(Error::IntegerOverflow)
        ));
        let r_vg = jtvf_prep_rows(
            db,
            "SELECT vg.id, (SELECT count(*) FROM json_each(vg.j)) FROM vg",
        )?;
        assert!(r_vg.len() == 1 && r_vg[0] == "1|1");
        // self-contained inner per-row subquery does not leak used_outer across rowid tables.
        jtvf_exec(db, "CREATE TABLE s_a(k INT); INSERT INTO s_a VALUES (1);")?;
        jtvf_exec(db, "CREATE TABLE s_b(y INT); INSERT INTO s_b VALUES (10);")?;
        jtvf_exec(db, "CREATE TABLE s_p(z INT); INSERT INTO s_p VALUES (2);")?;
        let r_nl = jtvf_prep_rows(
            db,
            "SELECT (SELECT s_a.k + (SELECT (SELECT s_b.y + 1) FROM s_b) FROM s_p) FROM s_a",
        )?;
        assert!(r_nl.len() == 1 && r_nl[0] == "12");
        // json_tree preserves supplied root path spelling (e.g. $[#-1].x -> path $[#-1]).
        let r_np = jtvf_prep_rows(
            db,
            "SELECT key, fullkey, path FROM json_tree('[{\"x\":1},{\"x\":2}]', '$[#-1].x')",
        )?;
        assert!(r_np.len() == 1 && r_np[0] == "x|$[#-1].x|$[#-1]");
        // Trigger/FTS5 integration: trigger OuterScope + correlated subquery (outer_extra), Visibility.Hidden,
        // and src.tvf_kind vs table named json_each.
        jtvf_exec(db, "CREATE TABLE tr_m_t(x INT, json TEXT)")?;
        jtvf_exec(db, "CREATE TABLE tr_m_log(tag TEXT)")?;
        jtvf_exec(db, "CREATE TABLE tr_m_ca(y INT)")?;
        jtvf_exec(db, "INSERT INTO tr_m_ca VALUES (10)")?;
        jtvf_exec(db, "CREATE VIRTUAL TABLE tr_m_ft USING fts5(body)")?;
        jtvf_exec(db, "INSERT INTO tr_m_ft(rowid, body) VALUES (1, 'hello')")?;
        // Correlated subquery inside trigger accesses both parent row (s_a.k) and trigger NEW.x via outer_extra.
        jtvf_exec(
            db,
            "CREATE TRIGGER tr_m_corr AFTER INSERT ON tr_m_t WHEN (SELECT (SELECT s_a.k + (SELECT NEW.x) FROM s_p) FROM s_a) = 6 BEGIN INSERT INTO tr_m_log VALUES ('corr'); END",
        )?;
        // Compound ORDER BY NEW.x inside a correlated subquery skips arm 0's correlated outer slot 0 (s_a.k)
        // and matches arm 1's trigger-bound NEW.x (col 1): 5 < 100, returning 5 rather than 100.
        jtvf_exec(
            db,
            "CREATE TRIGGER tr_m_slot AFTER INSERT ON tr_m_t WHEN (SELECT (SELECT b FROM (SELECT s_a.k AS a, 100 AS b UNION ALL SELECT 999 AS a, NEW.x AS b ORDER BY NEW.x LIMIT 1)) FROM s_a) = 5 BEGIN INSERT INTO tr_m_log VALUES ('slot5'); END",
        )?;
        // SELECT * on json_each AS new does NOT expand hidden `json`, so compound ORDER BY new.json with OLD.x in later arm fails closed.
        jtvf_exec(
            db,
            "CREATE TRIGGER tr_m_hid_star AFTER UPDATE ON tr_m_t WHEN EXISTS (SELECT * FROM json_each('[1]') AS new UNION ALL SELECT OLD.x, 2, 3, 4, 5, 6, 7, 8 FROM tr_m_ca AS new ORDER BY new.json LIMIT 1) BEGIN INSERT INTO tr_m_log VALUES ('bad'); END",
        )?;
        jtvf_exec(db, "INSERT INTO tr_m_t VALUES (5, 'hello');")?;
        let r_mc = jtvf_prep_rows(db, "SELECT tag FROM tr_m_log ORDER BY tag")?;
        assert!(r_mc.len() == 2 && r_mc[0] == "corr" && r_mc[1] == "slot5");
        assert!(jtvf_exec(db, "UPDATE tr_m_t SET x = 6;").is_err());
        jtvf_exec(db, "DROP TRIGGER tr_m_hid_star;")?;
        // Explicit projection of new.json from json_each AS new DOES shadow and resolve locally alongside OLD.x.
        jtvf_exec(
            db,
            "CREATE TRIGGER tr_m_hid_exp AFTER UPDATE ON tr_m_t WHEN (SELECT j FROM (SELECT new.json AS j FROM json_each('[1]') AS new UNION ALL SELECT CAST(OLD.x AS TEXT) FROM tr_m_ca AS new ORDER BY new.json LIMIT 1)) = '5' BEGIN INSERT INTO tr_m_log VALUES ('hid_exp'); END",
        )?;
        jtvf_exec(db, "UPDATE tr_m_t SET x = 7;")?;
        let r_he = jtvf_prep_rows(db, "SELECT count(*) FROM tr_m_log WHERE tag = 'hid_exp'")?;
        assert!(r_he.len() == 1 && r_he[0] == "1");
        // FTS5 MATCH RHS referencing json_each(...) hidden `json` column (even with a table named `json_each`) is rejected as inner column.
        assert!(jtvf_prep_rows(db, "SELECT count(*) FROM tr_m_ft, json_each('\"hello\"') AS new WHERE tr_m_ft.body MATCH new.json").is_err());
        // Same inside a trigger that has a NEW.json column: inner hidden `json` still beats trigger NEW.json.
        jtvf_exec(
            db,
            "CREATE TRIGGER tr_m_fts_hid AFTER INSERT ON tr_m_t WHEN (SELECT count(*) FROM tr_m_ft, json_each('\"hello\"') AS new WHERE tr_m_ft.body MATCH new.json) = 1 BEGIN INSERT INTO tr_m_log VALUES ('bad_fts'); END",
        )?;
        assert!(jtvf_exec(db, "INSERT INTO tr_m_t VALUES (8, 'hello');").is_err());
        jtvf_exec(db, "DROP TRIGGER tr_m_fts_hid;")?;
        Ok(())
    }
}

#[test]
fn json_each_json_tree_trigger_correlation_hidden_columns_and_prepare_exec_parity() -> TestResult {
    {
        let _fs = MemRoot::new();
        let db = Database::open_writer("/jtvf_r2.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        jtvf_exec(db, "CREATE TABLE a1(k INT); INSERT INTO a1 VALUES (1);")?;
        jtvf_exec(db, "CREATE TABLE b1(y INT); INSERT INTO b1 VALUES (10);")?;
        jtvf_exec(db, "CREATE TABLE c1(z INT); INSERT INTO c1 VALUES (100);")?;
        // child_has_bad_ref inspects env.outer_extra and TVF unqualified columns.
        let r_mt = jtvf_prep_rows(
            db,
            "SELECT (SELECT a1.k + (SELECT b1.y + c1.z) FROM b1) FROM a1, c1",
        )?;
        assert!(r_mt.len() == 1 && r_mt[0] == "111");
        let r_tu = jtvf_prep_rows(
            db,
            "SELECT (SELECT c.key + value) FROM json_each('[10]') AS c",
        )?;
        assert!(r_tu.len() == 1 && r_tu[0] == "10");
        assert!(matches!(
            jtvf_prep_rows(
                db,
                "SELECT (SELECT c.key + nope) FROM json_each('[10]') AS c"
            ),
            Err(Error::NotFound)
        ));
        // Trigger + mixed 2-level correlation, trigger-only + 0,
        // and trigger scope beating two tied non-trigger sibling scopes.
        jtvf_exec(
            db,
            "CREATE TABLE tr2(x INT); CREATE TABLE tr2_log(tag TEXT);",
        )?;
        jtvf_exec(
            db,
            "CREATE TRIGGER tr2_mix AFTER INSERT ON tr2 WHEN (SELECT (SELECT a1.k + (SELECT b1.y + NEW.x) FROM b1) FROM a1) = 16 BEGIN INSERT INTO tr2_log VALUES ('mix'); END",
        )?;
        jtvf_exec(
            db,
            "CREATE TRIGGER tr2_only AFTER INSERT ON tr2 WHEN (SELECT (SELECT a1.k + (SELECT NEW.x + 0) FROM b1) FROM a1) = 6 BEGIN INSERT INTO tr2_log VALUES ('only'); END",
        )?;
        jtvf_exec(
            db,
            "CREATE TRIGGER tr2_tie AFTER INSERT ON tr2 WHEN (SELECT (SELECT new.x + k.v) FROM (SELECT 111 AS x) AS new, (SELECT 222 AS x) AS new, (SELECT 1 AS v) AS k) = 6 BEGIN INSERT INTO tr2_log VALUES ('tie'); END",
        )?;
        jtvf_exec(
            db,
            "CREATE TRIGGER tr2_mix_self AFTER INSERT ON tr2 WHEN (SELECT (SELECT (SELECT b1.y + NEW.x) FROM b1) FROM (SELECT 99 AS y) AS s_sh WHERE (SELECT count(*) FROM (SELECT (SELECT b1.y + NEW.x) FROM b1) WHERE 1) = 1) = 15 BEGIN INSERT INTO tr2_log VALUES ('mix_self'); END",
        )?;
        jtvf_exec(db, "INSERT INTO tr2 VALUES (5);")?;
        let r_tr = jtvf_prep_rows(db, "SELECT tag FROM tr2_log ORDER BY tag")?;
        assert!(
            r_tr.len() == 4
                && r_tr[0] == "mix"
                && r_tr[1] == "mix_self"
                && r_tr[2] == "only"
                && r_tr[3] == "tie"
        );
        // WITHOUT ROWID trigger + correlated outer rowid + local implicit rowid fails Ambiguous.
        jtvf_exec(
            db,
            "CREATE TABLE tw(id INT PRIMARY KEY, x INT) WITHOUT ROWID;",
        )?;
        jtvf_exec(
            db,
            "CREATE TABLE t_out(a INT); INSERT INTO t_out(rowid, a) VALUES (42, 1);",
        )?;
        jtvf_exec(
            db,
            "CREATE TABLE t_loc(b INT); INSERT INTO t_loc(rowid, b) VALUES (99, 2);",
        )?;
        jtvf_exec(
            db,
            "CREATE TRIGGER tr_wr AFTER INSERT ON tw WHEN (SELECT (SELECT new.rowid + o.k FROM t_loc AS new) FROM t_out AS new, (SELECT 1 AS k) AS o) > 0 BEGIN INSERT INTO tr2_log VALUES ('wr_bad'); END",
        )?;
        assert!(matches!(
            jtvf_exec(db, "INSERT INTO tw VALUES (1, 10);"),
            Err(Error::Ambiguous)
        ));
        jtvf_exec(db, "DROP TRIGGER tr_wr;")?;
        // ORDER BY ordinal after `*` expansion disables premature LIMIT pushdown.
        jtvf_exec(
            db,
            "CREATE TABLE ord_s(x INT, j TEXT); INSERT INTO ord_s VALUES (1, '[10]'), (2, '[20]');",
        )?;
        let r_od = jtvf_prep_rows(
            db,
            "SELECT *, (SELECT value FROM json_each(ord_s.j)) FROM ord_s ORDER BY 3 DESC LIMIT 1",
        )?;
        assert!(r_od.len() == 1 && r_od[0] == "2|[20]|20");
        let r_oa = jtvf_prep_rows(
            db,
            "SELECT *, (SELECT value FROM json_each(ord_s.j)) FROM ord_s ORDER BY 3 ASC LIMIT 1",
        )?;
        assert!(r_oa.len() == 1 && r_oa[0] == "1|[10]|10");
        let r_o1 = jtvf_prep_rows(
            db,
            "SELECT *, (SELECT value FROM json_each(ord_s.j)) FROM ord_s ORDER BY 1 DESC LIMIT 1",
        )?;
        assert!(r_o1.len() == 1 && r_o1[0] == "2|[20]|20");
        jtvf_exec(
            db,
            "CREATE TABLE ord_nm(x INT, j TEXT); INSERT INTO ord_nm VALUES (10, '[30]'), (5, '[50]'), (20, '[10]');",
        )?;
        let r_nm3 = jtvf_prep_rows(
            db,
            "SELECT *, (SELECT value FROM json_each(ord_nm.j)) FROM ord_nm ORDER BY 3 DESC LIMIT 1",
        )?;
        assert!(r_nm3.len() == 1 && r_nm3[0] == "5|[50]|50");
        let r_nm1 = jtvf_prep_rows(
            db,
            "SELECT *, (SELECT value FROM json_each(ord_nm.j)) FROM ord_nm ORDER BY 1 DESC LIMIT 1",
        )?;
        assert!(r_nm1.len() == 1 && r_nm1[0] == "20|[10]|10");
        let r_nmn = jtvf_prep_rows(
            db,
            "SELECT *, (SELECT v FROM (SELECT value AS v FROM json_each(ord_nm.j))) FROM ord_nm ORDER BY 3 DESC LIMIT 1",
        )?;
        assert!(r_nmn.len() == 1 && r_nmn[0] == "5|[50]|50");
        // FTS5: TVF rowid, USING merged column, WITHOUT ROWID trigger rowid.
        jtvf_exec(
            db,
            "CREATE VIRTUAL TABLE ft2 USING fts5(body); INSERT INTO ft2(rowid, body) VALUES (1, '1'); INSERT INTO ft2(rowid, body) VALUES (2, 'hello');",
        )?;
        jtvf_exec(
            db,
            "CREATE TABLE ot2(id INT); INSERT INTO ot2(rowid, id) VALUES (1, 1);",
        )?;
        assert!(matches!(
            jtvf_prep_rows(
                db,
                "SELECT (SELECT count(*) + o.k FROM ft2, json_each('[1]') AS j WHERE ft2 MATCH j.rowid) FROM ot2 AS j, (SELECT 1 AS k) AS o"
            ),
            Err(Error::Unsupported)
        ));
        jtvf_exec(
            db,
            "CREATE TABLE u_a(x TEXT); INSERT INTO u_a VALUES ('hello');",
        )?;
        jtvf_exec(
            db,
            "CREATE TABLE u_b(x TEXT); INSERT INTO u_b VALUES ('hello');",
        )?;
        let r_um = jtvf_prep_rows(
            db,
            "SELECT (SELECT count(*) + length(u_a.x) FROM ft2, (SELECT 1) WHERE ft2 MATCH x) FROM u_a JOIN u_b USING (x)",
        )?;
        assert!(r_um.len() == 1 && r_um[0] == "6");
        jtvf_exec(
            db,
            "CREATE TRIGGER tr_wr_fts AFTER INSERT ON tw WHEN (SELECT (SELECT count(*) + o.k FROM ft2, t_loc AS new WHERE ft2 MATCH new.rowid) FROM t_out AS new, (SELECT 1 AS k) AS o) >= 0 BEGIN INSERT INTO tr2_log VALUES ('wr_fts_bad'); END",
        )?;
        assert!(jtvf_exec(db, "INSERT INTO tw VALUES (2, 10);").is_err());
        jtvf_exec(db, "DROP TRIGGER tr_wr_fts;")?;
        // hidden columns referenced through enclosing CTE are preserved.
        let r_hc = jtvf_prep_rows(
            db,
            "WITH cte AS (SELECT x.json AS j, x.root AS r) SELECT (SELECT j || '|' || r FROM cte) FROM json_each('{\"a\":1}', '$.a') AS x",
        )?;
        assert!(r_hc.len() == 1 && r_hc[0] == "{\"a\":1}|$.a");
        // USING on hidden `json` does not expose it via qualified `x.*` (8 columns, not 9).
        let st_uh = db.prepare(
            "SELECT x.* FROM (SELECT '[1]' AS json) JOIN json_each('[1]') AS x USING (json)",
        )?;
        assert_eq!(st_uh.column_count(), 8);
        checked_finish(st_uh, db)?;
        // outer CASE short-circuits before nested IN LHS guard; random() guard stays consistent.
        let r_sc = jtvf_prep_rows(
            db,
            "SELECT CASE WHEN k = 2 THEN (CASE WHEN abs(-9223372036854775808) THEN (SELECT value FROM json_each(a1.k)) END) IN (SELECT value FROM json_each(a1.k)) ELSE 7 END FROM a1",
        )?;
        assert!(r_sc.len() == 1 && r_sc[0] == "7");
        jtvf_exec(
            db,
            "CREATE TABLE rt(j TEXT); INSERT INTO rt VALUES ('[11]');",
        )?;
        for _ in 0u64..48 {
            let r_rg = jtvf_prep_rows(
                db,
                "SELECT CASE WHEN (random() & 1) = 1 THEN (SELECT value FROM json_each(rt.j)) ELSE 22 END FROM rt",
            )?;
            assert!(r_rg.len() == 1 && (r_rg[0] == "11" || r_rg[0] == "22"));
            let r_rg2 = jtvf_prep_rows(
                db,
                "SELECT CASE WHEN (1, random() & 1) = (1, 1) THEN (SELECT value FROM json_each(rt.j)) ELSE 22 END FROM rt",
            )?;
            assert!(r_rg2.len() == 1 && (r_rg2[0] == "11" || r_rg2[0] == "22"));
            let r_rg3 = jtvf_prep_rows(
                db,
                "SELECT CASE WHEN (1, 0) = (random() & 1, 0) THEN (SELECT value FROM json_each(rt.j)) ELSE 22 END FROM rt",
            )?;
            assert!(r_rg3.len() == 1 && (r_rg3[0] == "11" || r_rg3[0] == "22"));
        }
        // JSON subtype preserved across correlated outer bindings.
        let r_js = jtvf_prep_rows(
            db,
            "SELECT (SELECT json_array(x.value)) FROM json_each('[[1],\"[1]\"]') AS x",
        )?;
        assert!(r_js.len() == 2 && r_js[0] == "[[1]]" && r_js[1] == "[\"[1]\"]");
        // `main.` rejects derived-table correlated outer scopes.
        assert!(matches!(
            jtvf_prep_rows(db, "SELECT (SELECT main.x.a + 1) FROM (SELECT 3 AS a) AS x"),
            Err(Error::NotFound)
        ));
        let r_mn = jtvf_prep_rows(db, "SELECT (SELECT main.a1.k + 1) FROM a1")?;
        assert!(r_mn.len() == 1 && r_mn[0] == "2");
        // TVF named `json_each` is not confused with an outer CTE named `json_each` in truth checks.
        jtvf_exec(
            db,
            "CREATE TABLE pt(\"true\" INT); INSERT INTO pt VALUES (1);",
        )?;
        let r_tc = jtvf_prep_rows(
            db,
            "WITH json_each AS (SELECT true) SELECT (SELECT 1 FROM json_each('[1]')) FROM pt",
        )?;
        assert!(r_tc.len() == 1 && r_tc[0] == "1");
        // prepare vs exec parity for window/agg in TVF args and SELECT alias in eager TVF arg.
        match db.prepare("SELECT * FROM json_each(row_number() OVER ())") {
            Ok(st) => {
                checked_finish(st, db)?;
                assert!(false);
            }
            Err(e) => {
                assert!(matches!(e, Error::Sql(_)));
            }
        }
        assert!(matches!(
            db.exec("SELECT * FROM json_each(row_number() OVER ())"),
            Err(Error::Sql(_))
        ));
        match db.prepare("SELECT * FROM a1, json_each(row_number() OVER (ORDER BY a1.k))") {
            Ok(st) => {
                checked_finish(st, db)?;
                assert!(false);
            }
            Err(e) => {
                assert!(matches!(e, Error::Sql(_)));
            }
        }
        assert!(matches!(
            db.exec("SELECT * FROM a1, json_each(row_number() OVER (ORDER BY a1.k))"),
            Err(Error::Sql(_))
        ));
        let r_al = jtvf_prep_rows(db, "SELECT '[1]' AS foo, x.value FROM json_each(foo) AS x")?;
        assert!(r_al.len() == 1 && r_al[0] == "[1]|1");
        // deferrable error inside hidden-correlation subquery in untaken CASE branch.
        let r_sp = jtvf_prep_rows(
            db,
            "SELECT CASE WHEN 0 THEN (SELECT abs(-9223372036854775808) FROM (SELECT a1.k)) ELSE 9 END FROM a1",
        )?;
        assert!(r_sp.len() == 1 && r_sp[0] == "9");
        // embedded NUL truncates root path in fullkey/path/root.
        let r_nul = jtvf_prep_rows(
            db,
            "SELECT fullkey, path, root FROM json_each('{\"a\":1}', '$.a' || char(0) || 'x')",
        )?;
        assert!(r_nul.len() == 1 && r_nul[0] == "$.a|$.a|$.a");
        // unrelated throwing virtual generated column is not materialized on substring match.
        jtvf_exec(
            db,
            "CREATE TABLE vg2(id INT, j TEXT, n INT); INSERT INTO vg2 VALUES (1, '[7]', -9223372036854775808);",
        )?;
        jtvf_exec(
            db,
            "ALTER TABLE vg2 ADD COLUMN bad INT GENERATED ALWAYS AS (abs(n)) VIRTUAL;",
        )?;
        assert!(matches!(
            db.exec("SELECT bad FROM vg2"),
            Err(Error::IntegerOverflow)
        ));
        let r_vg = jtvf_prep_rows(
            db,
            "SELECT (SELECT count(*) AS bad FROM json_each(vg2.j)) FROM vg2",
        )?;
        assert!(r_vg.len() == 1 && r_vg[0] == "1");
        // view rename tracking rewrites per-row correlated outer column references
        // (drop unrelated triggers first since rename.blood fails closed when triggers exist).
        jtvf_exec(
            db,
            "DROP TRIGGER tr2_mix; DROP TRIGGER tr2_mix_self; DROP TRIGGER tr2_only; DROP TRIGGER tr2_tie;",
        )?;
        jtvf_exec(
            db,
            "CREATE TABLE d_r2(j TEXT); INSERT INTO d_r2 VALUES ('[42]');",
        )?;
        jtvf_exec(
            db,
            "CREATE VIEW v_r2 AS SELECT (SELECT value FROM json_each(d_r2.j)) AS val FROM d_r2;",
        )?;
        jtvf_exec(db, "ALTER TABLE d_r2 RENAME COLUMN j TO body;")?;
        let r_vr = jtvf_prep_rows(db, "SELECT val FROM v_r2")?;
        assert!(r_vr.len() == 1 && r_vr[0] == "42");
        let r_vsql = jtvf_prep_rows(db, "SELECT sql FROM sqlite_master WHERE name = 'v_r2'")?;
        assert!(
            r_vsql.len() == 1
                && r_vsql[0]
                    == "CREATE VIEW v_r2 AS SELECT (SELECT value FROM json_each(d_r2.body)) AS val FROM d_r2"
        );
        Ok(())
    }
}

#[test]
fn json_each_json_tree_row_value_subquery_slots_rowid_precedence_and_json_subtypes() -> TestResult {
    {
        let _fs = MemRoot::new();
        let db = Database::open_writer("/jtvf_r3.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        // per-row subqueries in non-first row-value subquery slots are evaluated.
        jtvf_exec(
            db,
            "CREATE TABLE t10(j TEXT); INSERT INTO t10 VALUES ('[10]');",
        )?;
        let r_in1 = jtvf_prep_rows(
            db,
            "SELECT (1, (SELECT value FROM json_each(t10.j))) IN (SELECT 1, 10) FROM t10",
        )?;
        assert!(r_in1.len() == 1 && r_in1[0] == "1");
        let r_in0 = jtvf_prep_rows(
            db,
            "SELECT (1, (SELECT value FROM json_each(t10.j))) IN (SELECT 1, 99) FROM t10",
        )?;
        assert!(r_in0.len() == 1 && r_in0[0] == "0");
        let r_eq = jtvf_prep_rows(
            db,
            "SELECT (1, (SELECT value FROM json_each(t10.j))) = (SELECT 1, 10) FROM t10",
        )?;
        assert!(r_eq.len() == 1 && r_eq[0] == "1");
        let r_eqs = jtvf_prep_rows(
            db,
            "SELECT (SELECT 1, 10) = (1, (SELECT value FROM json_each(t10.j))) FROM t10",
        )?;
        assert!(r_eqs.len() == 1 && r_eqs[0] == "1");
        let r_btw = jtvf_prep_rows(
            db,
            "SELECT (SELECT 1, 10) BETWEEN (0, 0) AND (1, (SELECT value FROM json_each(t10.j))) FROM t10",
        )?;
        assert!(r_btw.len() == 1 && r_btw[0] == "1");
        let r_rc = jtvf_prep_rows(
            db,
            "SELECT CASE (SELECT 1, 10) WHEN (1, 10) THEN (SELECT value FROM json_each(t10.j)) ELSE 0 END FROM t10",
        )?;
        assert!(r_rc.len() == 1 && r_rc[0] == "10");
        // sub_needed_in_expr descends into .SetTest row-value arguments.
        jtvf_exec(
            db,
            "CREATE TABLE tb(j TEXT); INSERT INTO tb VALUES ('{bad}');",
        )?;
        let r_sc0 = jtvf_prep_rows(
            db,
            "SELECT (1, CASE WHEN 0 THEN (SELECT value FROM json_each(tb.j)) END) = (1, 10) FROM tb",
        )?;
        assert!(r_sc0.len() == 1 && r_sc0[0] == "<NULL>");
        // WITHOUT ROWID trigger rejects outer implicit rowid alias (with or without local AS new),
        // while permitting an explicit `rowid` column.
        jtvf_exec(
            db,
            "CREATE TABLE tw(id INT PRIMARY KEY, x INT) WITHOUT ROWID;",
        )?;
        jtvf_exec(
            db,
            "CREATE TABLE t_out(a INT); INSERT INTO t_out(rowid, a) VALUES (42, 1);",
        )?;
        jtvf_exec(
            db,
            "CREATE TABLE t_ipk(id INTEGER PRIMARY KEY, a INT); INSERT INTO t_ipk VALUES (43, 1);",
        )?;
        jtvf_exec(
            db,
            "CREATE TABLE t_exp(rowid INT, a INT); INSERT INTO t_exp VALUES (77, 1);",
        )?;
        jtvf_exec(db, "CREATE TABLE tlog(v INT);")?;
        jtvf_exec(
            db,
            "CREATE VIRTUAL TABLE ft3 USING fts5(body); INSERT INTO ft3(rowid, body) VALUES (1, '42');",
        )?;
        jtvf_exec(
            db,
            "CREATE TRIGGER tr_imp AFTER INSERT ON tw WHEN (SELECT (SELECT new.rowid + o.k) FROM t_out AS new, (SELECT 1 AS k) AS o) > 0 BEGIN INSERT INTO tlog VALUES (1); END",
        )?;
        assert!(matches!(
            jtvf_exec(db, "INSERT INTO tw VALUES (1, 10);"),
            Err(Error::Ambiguous)
        ));
        jtvf_exec(db, "DROP TRIGGER tr_imp;")?;
        jtvf_exec(
            db,
            "CREATE TRIGGER tr_ipk AFTER INSERT ON tw WHEN (SELECT (SELECT new.rowid + o.k) FROM t_ipk AS new, (SELECT 1 AS k) AS o) > 0 BEGIN INSERT INTO tlog VALUES (2); END",
        )?;
        assert!(matches!(
            jtvf_exec(db, "INSERT INTO tw VALUES (2, 10);"),
            Err(Error::Ambiguous)
        ));
        jtvf_exec(db, "DROP TRIGGER tr_ipk;")?;
        jtvf_exec(
            db,
            "CREATE TRIGGER tr_fts_imp AFTER INSERT ON tw WHEN (SELECT (SELECT count(*) + o.k FROM ft3 WHERE ft3 MATCH new.rowid) FROM t_out AS new, (SELECT 1 AS k) AS o) >= 0 BEGIN INSERT INTO tlog VALUES (3); END",
        )?;
        assert!(matches!(
            jtvf_exec(db, "INSERT INTO tw VALUES (3, 10);"),
            Err(Error::Ambiguous)
        ));
        jtvf_exec(db, "DROP TRIGGER tr_fts_imp;")?;
        jtvf_exec(
            db,
            "CREATE TRIGGER tr_exp AFTER INSERT ON tw WHEN (SELECT (SELECT new.rowid + o.k) FROM t_exp AS new, (SELECT 0 AS k) AS o) = 77 BEGIN INSERT INTO tlog VALUES (77); END",
        )?;
        jtvf_exec(db, "INSERT INTO tw VALUES (4, 10);")?;
        let r_tl = jtvf_prep_rows(db, "SELECT v FROM tlog")?;
        assert!(r_tl.len() == 1 && r_tl[0] == "77");
        jtvf_exec(db, "DROP TRIGGER tr_exp;")?;
        // deferrable error before a hidden correlated UNION ALL arm inside a row-value test.
        jtvf_exec(db, "CREATE TABLE ae(k INT);")?;
        let r_ae = jtvf_prep_rows(
            db,
            "SELECT (1, (SELECT abs(-9223372036854775808) UNION ALL SELECT ae.k)) = (1, 1) FROM ae",
        )?;
        assert_eq!(r_ae.len() as u64, 0);
        jtvf_exec(db, "CREATE TABLE a1(k INT); INSERT INTO a1 VALUES (1);")?;
        let r_a1 = jtvf_prep_rows(
            db,
            "SELECT CASE WHEN 0 THEN (1, (SELECT abs(-9223372036854775808) UNION ALL SELECT a1.k)) = (1, 1) ELSE 9 END FROM a1",
        )?;
        assert!(r_a1.len() == 1 && r_a1[0] == "9");
        // forward- and self-shadowed outer aliases fail NotFound uniformly in prepare and exec.
        assert!(matches!(
            jtvf_prep_only(
                db,
                "SELECT (SELECT x.value FROM json_each(ot.j) AS x, (SELECT '[2]' AS j) AS ot) FROM (SELECT '{bad}' AS j) AS ot"
            ),
            Err(Error::NotFound)
        ));
        assert!(matches!(
            jtvf_prep_rows(
                db,
                "SELECT (SELECT x.value FROM json_each(ot.j) AS x, (SELECT '[2]' AS j) AS ot) FROM (SELECT '{bad}' AS j) AS ot"
            ),
            Err(Error::NotFound)
        ));
        assert!(matches!(
            jtvf_prep_only(
                db,
                "SELECT (SELECT x.value FROM json_each(x.value) AS x) FROM (SELECT '{bad}' AS value) AS x"
            ),
            Err(Error::NotFound)
        ));
        assert!(matches!(
            jtvf_prep_rows(
                db,
                "SELECT (SELECT x.value FROM json_each(x.value) AS x) FROM (SELECT '{bad}' AS value) AS x"
            ),
            Err(Error::NotFound)
        ));
        // EXISTS discards projection and ORDER BY ordinal.
        let r_ex1 = jtvf_prep_rows(
            db,
            "SELECT EXISTS(SELECT (SELECT abs(-9223372036854775808)) ORDER BY 1)",
        )?;
        assert!(r_ex1.len() == 1 && r_ex1[0] == "1");
        jtvf_exec(
            db,
            "CREATE TABLE e1(a INT, b INT); INSERT INTO e1 VALUES (1, 2);",
        )?;
        let r_ex2 = jtvf_prep_rows(
            db,
            "SELECT EXISTS(SELECT *, (SELECT abs(-9223372036854775808)) FROM e1 ORDER BY 3)",
        )?;
        assert!(r_ex2.len() == 1 && r_ex2[0] == "1");
        // exact post-expansion ORDER BY ordinal keeps scan LIMIT on non-correlated columns.
        jtvf_exec(
            db,
            "CREATE TABLE ts(k INT, j TEXT); INSERT INTO ts VALUES (1, '[2]'), (2, 'bad');",
        )?;
        let r_ts = jtvf_prep_rows(
            db,
            "SELECT *, (SELECT value FROM json_each(ts.j)) FROM ts ORDER BY 2 LIMIT 1",
        )?;
        assert!(r_ts.len() == 1 && r_ts[0] == "1|[2]|2");
        // explicit sibling `rowid` column wins over implicit rowid alias at same outer depth.
        let r_rw = jtvf_prep_rows(
            db,
            "SELECT (SELECT rowid + x.key) FROM json_each('[1]') AS x, (SELECT 99 AS rowid) AS r",
        )?;
        assert!(r_rw.len() == 1 && r_rw[0] == "99");
        // TVF container JSON subtype survives scalar subquery return (and resets per row),
        // while `json(...)`, `UNION ALL`, mixed `CASE`/`COALESCE`, and `ORDER BY` stay plain text
        // across scalar subqueries (matching SQLite 3.55.0).
        let r_sj = jtvf_prep_rows(
            db,
            "SELECT json_array((SELECT value FROM json_each(x.value))) FROM json_each('[[[1]],[\"[1]\"],[]]') AS x",
        )?;
        assert!(
            r_sj.len() == 3 && r_sj[0] == "[[1]]" && r_sj[1] == "[\"[1]\"]" && r_sj[2] == "[null]"
        );
        let r_sjn = jtvf_prep_rows(
            db,
            "SELECT json_array((SELECT (SELECT value FROM json_each('[[1]]'))))",
        )?;
        assert!(r_sjn.len() == 1 && r_sjn[0] == "[[1]]");
        let r_sjj = jtvf_prep_rows(
            db,
            "SELECT json_array((SELECT x.value FROM (SELECT 1), json_each('[[1]]') AS x))",
        )?;
        assert!(r_sjj.len() == 1 && r_sjj[0] == "[[1]]");
        let r_sjc = jtvf_prep_rows(
            db,
            "SELECT json_array((SELECT CASE WHEN 1 THEN value END FROM json_each('[[1]]')))",
        )?;
        assert!(r_sjc.len() == 1 && r_sjc[0] == "[[1]]");
        let r_sjco = jtvf_prep_rows(
            db,
            "SELECT json_array((SELECT coalesce(value, '[9]') FROM json_each('[[1]]')))",
        )?;
        assert!(r_sjco.len() == 1 && r_sjco[0] == "[[1]]");
        let r_sjf = jtvf_prep_rows(db, "SELECT json_array((SELECT json('[1]')))")?;
        assert!(r_sjf.len() == 1 && r_sjf[0] == "[\"[1]\"]");
        let r_sju = jtvf_prep_rows(
            db,
            "SELECT json_array((SELECT value FROM json_each('[[1]]') UNION ALL SELECT '[2]' LIMIT 1))",
        )?;
        assert!(r_sju.len() == 1 && r_sju[0] == "[\"[1]\"]");
        let r_sjm = jtvf_prep_rows(
            db,
            "SELECT json_array((SELECT CASE WHEN 1 THEN json('[1]') ELSE value END FROM json_each('[2]')))",
        )?;
        assert!(r_sjm.len() == 1 && r_sjm[0] == "[\"[1]\"]");
        let r_sjm0 = jtvf_prep_rows(
            db,
            "SELECT json_array((SELECT CASE WHEN 0 THEN json('[1]') ELSE value END FROM json_each('[[2]]')))",
        )?;
        assert!(r_sjm0.len() == 1 && r_sjm0[0] == "[\"[2]\"]");
        let r_sjo = jtvf_prep_rows(
            db,
            "SELECT json_array((SELECT value FROM json_each('[[2],[1]]') ORDER BY 1 LIMIT 1))",
        )?;
        assert!(r_sjo.len() == 1 && r_sjo[0] == "[\"[1]\"]");
        // escaped object member names preserve raw escape spelling in fullkey/path.
        let r_eu = jtvf_prep_rows(db, "SELECT key, fullkey FROM json_each('{\"a\\u0062\":1}')")?;
        assert!(r_eu.len() == 1 && r_eu[0] == "ab|$.\"a\\u0062\"");
        let r_es = jtvf_prep_rows(db, "SELECT key, fullkey FROM json_each('{\"a\\/b\":1}')")?;
        assert!(r_es.len() == 1 && r_es[0] == "a/b|$.\"a\\/b\"");
        let r_et = jtvf_prep_rows(
            db,
            "SELECT key, fullkey, path FROM json_tree('{\"a\\u0062\":{\"c\":1}}')",
        )?;
        assert!(
            r_et.len() == 3
                && r_et[1] == "ab|$.\"a\\u0062\"|$"
                && r_et[2] == "c|$.\"a\\u0062\".c|$.\"a\\u0062\""
        );
        // `json_array` in a correlated subquery does not trigger quadratic hidden `json` copies.
        let mut big = String::with_capacity(20_500);
        big.push_str("[");
        let mut bi: u64 = 0;
        while bi < 10_000 {
            if bi > 0 {
                big.push_str(",");
            }
            big.push_str("0");
            bi += 1;
        }
        big.push_str("]");
        let r_big = jtvf_prep_rows(
            db,
            &format!("SELECT (SELECT json_array(x.value)) FROM json_each('{big}') AS x LIMIT 1"),
        )?;
        assert!(r_big.len() == 1 && r_big[0] == "[0]");
        Ok(())
    }
}

pub fn jtvf_rows(db: &mut Database, tag: &str, sql: &str) -> Vec<String> {
    match jtvf_prep_rows(db, sql) {
        Ok(rows) => rows,
        Err(err) => {
            let _ = tag.to_string();
            let _ = err;
            assert!(false);
            Vec::new()
        }
    }
}

pub fn jtvf_empty(db: &mut Database, sql: &str) {
    match jtvf_prep_rows(db, sql) {
        Ok(rows) => {
            if !rows.is_empty() {
                let _ = sql.to_string();
                assert!(false);
            }
        }
        Err(err) => {
            let _ = sql.to_string();
            let _ = err;
            assert!(false);
        }
    }
}

pub fn jtvf_exec_ok(db: &mut Database, tag: &str, sql: &str) {
    match db.exec(sql) {
        Ok(_) => {}
        Err(err) => {
            let _ = tag.to_string();
            let _ = err;
            assert!(false);
        }
    }
}

#[test]
fn json_each_json_tree_describe_only_outer_refs_cleanup_and_join_next_result_budget_cap()
-> TestResult {
    {
        let _fs = MemRoot::new();
        let db = Database::open_writer("/jtvf_retained_cap.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE p(k INT, v INT); INSERT INTO p VALUES(1, 2); CREATE TABLE kv(k INT); INSERT INTO kv VALUES(1);")?;
        fresh_catalog(&mut db.session)?;
        let Some(cat) = &db.session.catalog else {
            return Err(Error::Corrupt.into());
        };
        let outer_p = OuterScope {
            name: "p".to_string(),
            cols: vec![
                ColSpec {
                    name: "k".to_string(),
                    decl: "INT".to_string(),
                    affinity: Affinity::Integer,
                    coll: Collation::Binary,
                    source: 0,
                    pk: false,
                    integer_pk: false,
                    slot: 0,
                    dflt: Dflt::None,
                    generated_virtual: false,
                    has_coll: true,
                    visibility: Visibility::Visible,
                    not_null: false,
                    dflt_text: None,
                    generated: false,
                    generated_expr: String::new(),
                    autoincrement: false,
                    is_json_tvf_val: false,
                },
                ColSpec {
                    name: "v".to_string(),
                    decl: "INT".to_string(),
                    affinity: Affinity::Integer,
                    coll: Collation::Binary,
                    source: 0,
                    pk: false,
                    integer_pk: false,
                    slot: 1,
                    dflt: Dflt::None,
                    generated_virtual: false,
                    has_coll: true,
                    visibility: Visibility::Visible,
                    not_null: false,
                    dflt_text: None,
                    generated: false,
                    generated_expr: String::new(),
                    autoincrement: false,
                    is_json_tvf_val: false,
                },
            ],
            vals: vec![OwnedVal::Int(1), OwnedVal::Int(2)],
            rowid: 1,
            without_rowid: false,
            depth: 1,
            parent_cols: vec![0, 1],
            rowid_null: false,
            rowid_alias: None,
            require_qualifier: false,
            from_main: true,
            track_table: None,
            track_aliased: false,
            track_cols: Vec::new(),
        };
        let key = db.session.hash_key;
        // Direct run_query with an active env.outer and describe_only = false: LIMIT 0 must
        // truncate and refund child outer_refs on exit and error, keep caller entries, and
        // still collect outer_refs when describe_only starts true.
        {
            let mut q1 = parse_select("SELECT (SELECT p.k) LIMIT 0")?;
            q1.outer = Some(outer_p.clone());
            let mut e1 = Scope {
                tables: Vec::new(),
                retained: 0,
                statements: 0,
                params: &[],
                outer: Some(outer_p.clone()),
                hash_key: key,
                bindings: Vec::new(),
                visible: None,
                view_stack: Vec::new(),
                pass: ReadPass::Direct,
                describe_only: false,
                no_values_merge: false,
                no_cte_cache: false,
                cte_cache_floor: 0,
                temp_desc: Vec::new(),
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
            };
            let mut r1 = relation();
            let mut o1 = Output::memory();
            assert!(matches!(
                run_query(
                    &mut db.session.pager,
                    &mut q1,
                    &cat.schema,
                    &mut e1,
                    Run {
                        destination: Destination::Typed,
                        depth: 2,
                        header: false,
                        pull: false,
                        exists_only: false,
                        key_proj: KeyProj::None,
                        trusted_indexes: false
                    },
                    &mut r1,
                    &mut o1
                ),
                Ok(_)
            ));
            assert!(e1.outer_refs.is_empty() && e1.retained == 0);
        }
        {
            let mut q2 = parse_select(
                "SELECT (SELECT value FROM json_each('[' || p.k || ']')) FROM kv LIMIT 0",
            )?;
            q2.outer = Some(outer_p.clone());
            let mut e2 = Scope {
                tables: Vec::new(),
                retained: 0,
                statements: 0,
                params: &[],
                outer: Some(outer_p.clone()),
                hash_key: key,
                bindings: Vec::new(),
                visible: None,
                view_stack: Vec::new(),
                pass: ReadPass::Direct,
                describe_only: false,
                no_values_merge: false,
                no_cte_cache: false,
                cte_cache_floor: 0,
                temp_desc: Vec::new(),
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
            };
            let mut r2 = relation();
            let mut o2 = Output::memory();
            assert!(matches!(
                run_query(
                    &mut db.session.pager,
                    &mut q2,
                    &cat.schema,
                    &mut e2,
                    Run {
                        destination: Destination::Typed,
                        depth: 2,
                        header: false,
                        pull: false,
                        exists_only: false,
                        key_proj: KeyProj::None,
                        trusted_indexes: false
                    },
                    &mut r2,
                    &mut o2
                ),
                Ok(_)
            ));
            assert!(e2.outer_refs.is_empty() && e2.retained == 0);
        }
        {
            let mut qe = parse_select("SELECT (SELECT p.k), (SELECT 1, 2) LIMIT 0")?;
            qe.outer = Some(outer_p.clone());
            let mut ee = Scope {
                tables: Vec::new(),
                retained: 0,
                statements: 0,
                params: &[],
                outer: Some(outer_p.clone()),
                hash_key: key,
                bindings: Vec::new(),
                visible: None,
                view_stack: Vec::new(),
                pass: ReadPass::Direct,
                describe_only: false,
                no_values_merge: false,
                no_cte_cache: false,
                cte_cache_floor: 0,
                temp_desc: Vec::new(),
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
            };
            let mut re = relation();
            let mut oe = Output::memory();
            assert!(matches!(
                run_query(
                    &mut db.session.pager,
                    &mut qe,
                    &cat.schema,
                    &mut ee,
                    Run {
                        destination: Destination::Typed,
                        depth: 2,
                        header: false,
                        pull: false,
                        exists_only: false,
                        key_proj: KeyProj::None,
                        trusted_indexes: false
                    },
                    &mut re,
                    &mut oe
                ),
                Err(Error::Unsupported)
            ));
            assert!(!ee.describe_only && ee.outer_refs.is_empty() && ee.retained == 0);
        }
        {
            let mut qp = parse_select("SELECT (SELECT p.k) LIMIT 0")?;
            qp.outer = Some(outer_p.clone());
            let mut ep = Scope {
                tables: Vec::new(),
                retained: 0,
                statements: 0,
                params: &[],
                outer: Some(outer_p.clone()),
                hash_key: key,
                bindings: Vec::new(),
                visible: None,
                view_stack: Vec::new(),
                pass: ReadPass::Direct,
                describe_only: false,
                no_values_merge: false,
                no_cte_cache: false,
                cte_cache_floor: 0,
                temp_desc: Vec::new(),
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
            };
            push_outer_ref(&mut ep, (9, 0))?;
            let mut rp = relation();
            let mut op = Output::memory();
            assert!(matches!(
                run_query(
                    &mut db.session.pager,
                    &mut qp,
                    &cat.schema,
                    &mut ep,
                    Run {
                        destination: Destination::Typed,
                        depth: 2,
                        header: false,
                        pull: false,
                        exists_only: false,
                        key_proj: KeyProj::None,
                        trusted_indexes: false
                    },
                    &mut rp,
                    &mut op
                ),
                Ok(_)
            ));
            assert!(
                ep.outer_refs.len() == 1
                    && ep.outer_refs[0].0 == 9
                    && ep.outer_refs[0].1 == 0
                    && ep.retained == 8
            );
        }
        {
            let mut qd = parse_select("SELECT (SELECT p.k) LIMIT 0")?;
            qd.outer = Some(outer_p.clone());
            let mut ed = Scope {
                tables: Vec::new(),
                retained: 0,
                statements: 0,
                params: &[],
                describe_only: true,
                outer: Some(outer_p.clone()),
                hash_key: key,
                bindings: Vec::new(),
                visible: None,
                view_stack: Vec::new(),
                pass: ReadPass::Direct,
                no_values_merge: false,
                no_cte_cache: false,
                cte_cache_floor: 0,
                temp_desc: Vec::new(),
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
            };
            let mut rd = relation();
            let mut od = Output::memory();
            assert!(matches!(
                run_query(
                    &mut db.session.pager,
                    &mut qd,
                    &cat.schema,
                    &mut ed,
                    Run {
                        destination: Destination::Typed,
                        depth: 2,
                        header: false,
                        pull: false,
                        exists_only: false,
                        key_proj: KeyProj::None,
                        trusted_indexes: false
                    },
                    &mut rd,
                    &mut od
                ),
                Ok(_)
            ));
            assert!(
                ed.outer_refs.len() == 1
                    && ed.outer_refs[0].0 == 1
                    && ed.outer_refs[0].1 == 0
                    && ed.retained == 8
            );
        }
        // Direct prepare_nested_mode (parent_exists -> skip_exec): truncates on success and error
        // when describe_only starts false, and preserves refs when describe_only starts true.
        {
            let mut qx = parse_select("SELECT (SELECT p.k)")?;
            qx.outer = Some(outer_p.clone());
            let mut ex = Scope {
                tables: Vec::new(),
                retained: 0,
                statements: 0,
                params: &[],
                outer: Some(outer_p.clone()),
                hash_key: key,
                bindings: Vec::new(),
                visible: None,
                view_stack: Vec::new(),
                pass: ReadPass::Direct,
                describe_only: false,
                no_values_merge: false,
                no_cte_cache: false,
                cte_cache_floor: 0,
                temp_desc: Vec::new(),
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
            };
            assert!(matches!(
                prepare_nested_mode(
                    &mut db.session.pager,
                    &mut qx,
                    &cat.schema,
                    &mut ex,
                    2,
                    true
                ),
                Ok(_)
            ));
            assert!(ex.outer_refs.is_empty() && ex.retained == 0);
        }
        {
            let mut qxe = parse_select("SELECT (SELECT (SELECT p.k) + (SELECT 1, 2))")?;
            qxe.outer = Some(outer_p.clone());
            let mut exe = Scope {
                tables: Vec::new(),
                retained: 0,
                statements: 0,
                params: &[],
                outer: Some(outer_p.clone()),
                hash_key: key,
                bindings: Vec::new(),
                visible: None,
                view_stack: Vec::new(),
                pass: ReadPass::Direct,
                describe_only: false,
                no_values_merge: false,
                no_cte_cache: false,
                cte_cache_floor: 0,
                temp_desc: Vec::new(),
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
            };
            assert!(matches!(
                prepare_nested_mode(
                    &mut db.session.pager,
                    &mut qxe,
                    &cat.schema,
                    &mut exe,
                    2,
                    true
                ),
                Err(Error::Unsupported)
            ));
            assert!(!exe.describe_only && exe.outer_refs.is_empty() && exe.retained == 0);
        }
        {
            let mut qxd = parse_select("SELECT (SELECT p.k)")?;
            qxd.outer = Some(outer_p.clone());
            let mut exd = Scope {
                tables: Vec::new(),
                retained: 0,
                statements: 0,
                params: &[],
                describe_only: true,
                outer: Some(outer_p.clone()),
                hash_key: key,
                bindings: Vec::new(),
                visible: None,
                view_stack: Vec::new(),
                pass: ReadPass::Direct,
                no_values_merge: false,
                no_cte_cache: false,
                cte_cache_floor: 0,
                temp_desc: Vec::new(),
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
            };
            assert!(matches!(
                prepare_nested_mode(
                    &mut db.session.pager,
                    &mut qxd,
                    &cat.schema,
                    &mut exd,
                    2,
                    true
                ),
                Ok(_)
            ));
            assert!(exd.outer_refs.len() == 1 && exd.retained == 8);
        }
        // Direct compound_source: LIMIT 0, skipped trailing UNION ALL arms (LIMIT 1), per-arm
        // cleanup under tight retained budget, and error unwind via defer.
        let ob = outer_scope_bytes(&outer_p);
        {
            let mut qc0 = parse_select("SELECT p.k UNION ALL SELECT p.v LIMIT 0")?;
            qc0.outer = Some(outer_p.clone());
            let mut ec0 = Scope {
                tables: Vec::new(),
                retained: 0,
                statements: 0,
                params: &[],
                outer: Some(outer_p.clone()),
                hash_key: key,
                bindings: Vec::new(),
                visible: None,
                view_stack: Vec::new(),
                pass: ReadPass::Direct,
                describe_only: false,
                no_values_merge: false,
                no_cte_cache: false,
                cte_cache_floor: 0,
                temp_desc: Vec::new(),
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
            };
            assert!(matches!(
                compound_source(
                    &mut db.session.pager,
                    &mut qc0,
                    &cat.schema,
                    &mut ec0,
                    2,
                    false
                ),
                Ok(_)
            ));
            assert!(ec0.outer_refs.is_empty() && ec0.retained == ec0.tables[0].retained);
        }
        {
            let mut qcd = parse_select("SELECT p.k UNION ALL SELECT p.v LIMIT 0")?;
            qcd.outer = Some(outer_p.clone());
            let mut ecd = Scope {
                tables: Vec::new(),
                retained: 0,
                statements: 0,
                params: &[],
                describe_only: true,
                outer: Some(outer_p.clone()),
                hash_key: key,
                bindings: Vec::new(),
                visible: None,
                view_stack: Vec::new(),
                pass: ReadPass::Direct,
                no_values_merge: false,
                no_cte_cache: false,
                cte_cache_floor: 0,
                temp_desc: Vec::new(),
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
            };
            assert!(matches!(
                compound_source(
                    &mut db.session.pager,
                    &mut qcd,
                    &cat.schema,
                    &mut ecd,
                    2,
                    false
                ),
                Ok(_)
            ));
            assert!(ecd.outer_refs.len() == 2 && ecd.retained == ecd.tables[0].retained + 16);
        }
        {
            let mut qcm = parse_select("SELECT p.k UNION ALL SELECT p.v LIMIT 0")?;
            qcm.outer = Some(outer_p.clone());
            let base_ret: u64 = MAX_RETAINED - ob - 8;
            let mut ecm = Scope {
                tables: Vec::new(),
                retained: base_ret,
                statements: 0,
                params: &[],
                outer: Some(outer_p.clone()),
                hash_key: key,
                bindings: Vec::new(),
                visible: None,
                view_stack: Vec::new(),
                pass: ReadPass::Direct,
                describe_only: false,
                no_values_merge: false,
                no_cte_cache: false,
                cte_cache_floor: 0,
                temp_desc: Vec::new(),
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
            };
            assert!(matches!(
                compound_source(
                    &mut db.session.pager,
                    &mut qcm,
                    &cat.schema,
                    &mut ecm,
                    2,
                    false
                ),
                Ok(_)
            ));
            assert!(ecm.outer_refs.is_empty() && ecm.retained == base_ret + ecm.tables[0].retained);
        }
        {
            let mut qc1 =
                parse_select("SELECT 1 UNION ALL SELECT p.k UNION ALL SELECT p.v LIMIT 1")?;
            qc1.outer = Some(outer_p.clone());
            let mut ec1 = Scope {
                tables: Vec::new(),
                retained: 0,
                statements: 0,
                params: &[],
                outer: Some(outer_p.clone()),
                hash_key: key,
                bindings: Vec::new(),
                visible: None,
                view_stack: Vec::new(),
                pass: ReadPass::Direct,
                describe_only: false,
                no_values_merge: false,
                no_cte_cache: false,
                cte_cache_floor: 0,
                temp_desc: Vec::new(),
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
            };
            assert!(matches!(
                compound_source(
                    &mut db.session.pager,
                    &mut qc1,
                    &cat.schema,
                    &mut ec1,
                    2,
                    false
                ),
                Ok(_)
            ));
            assert!(ec1.outer_refs.is_empty() && ec1.retained == ec1.tables[0].retained);
        }
        {
            let mut qce =
                parse_select("SELECT 1 UNION ALL SELECT (SELECT p.k) + (SELECT 1, 2) LIMIT 1")?;
            qce.outer = Some(outer_p.clone());
            let mut ece = Scope {
                tables: Vec::new(),
                retained: 0,
                statements: 0,
                params: &[],
                outer: Some(outer_p.clone()),
                hash_key: key,
                bindings: Vec::new(),
                visible: None,
                view_stack: Vec::new(),
                pass: ReadPass::Direct,
                describe_only: false,
                no_values_merge: false,
                no_cte_cache: false,
                cte_cache_floor: 0,
                temp_desc: Vec::new(),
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
            };
            assert!(matches!(
                compound_source(
                    &mut db.session.pager,
                    &mut qce,
                    &cat.schema,
                    &mut ece,
                    2,
                    false
                ),
                Err(Error::Unsupported)
            ));
            assert!(!ece.describe_only && ece.outer_refs.is_empty() && ece.retained == 0);
        }
        // join_next honors pre-populated acc.results.retained via join_probe_cap for both
        // new_pinned_guards and j_tvf_eval.
        let mut qg = parse_select("SELECT 1 FROM p CROSS JOIN kv")?;
        for _ in qg.facts.len() as u64..qg.exprs.len() as u64 {
            qg.facts.push(ExprFacts {
                aff: Affinity::None,
                declared: None,
                explicit: None,
                ep_collate: false,
                depth: 1,
                aggregate: false,
                window: false,
                need: 0,
            });
        }
        let cols: [ColSpec; 2] = [
            ColSpec {
                name: "x".to_string(),
                decl: "INT".to_string(),
                affinity: Affinity::Integer,
                coll: Collation::Binary,
                source: 0,
                pk: false,
                integer_pk: false,
                slot: 0,
                dflt: Dflt::None,
                generated_virtual: false,
                has_coll: true,
                visibility: Visibility::Visible,
                not_null: false,
                dflt_text: None,
                generated: false,
                generated_expr: String::new(),
                autoincrement: false,
                is_json_tvf_val: false,
            },
            ColSpec {
                name: "y".to_string(),
                decl: "INT".to_string(),
                affinity: Affinity::Integer,
                coll: Collation::Binary,
                source: 1,
                pk: false,
                integer_pk: false,
                slot: 0,
                dflt: Dflt::None,
                generated_virtual: false,
                has_coll: true,
                visibility: Visibility::Visible,
                not_null: false,
                dflt_text: None,
                generated: false,
                generated_expr: String::new(),
                autoincrement: false,
                is_json_tvf_val: false,
            },
        ];
        let tref = TableRef {
            cols: &cols,
            rowid_alias: None,
            root: 0,
            without_rowid: false,
            generated: None,
        };
        let mut acc = accumulator(&qg, false);
        acc.results.retained = MAX_RETAINED - 10;
        assert!(
            join_probe_cap(0, &acc, 0) == 10
                && join_probe_cap(4, &acc, 0) == 6
                && join_probe_cap(11, &acc, 0) == 0
        );
        acc.tvf_retained = 3;
        assert!(join_probe_cap(0, &acc, 0) == 7 && join_probe_cap(7, &acc, 0) == 0);
        acc.results.retained = u64::MAX;
        assert_eq!(join_probe_cap(u64::MAX, &acc, 0), 0);
        acc.tvf_retained = 0;
        let e_x = ExprId {
            raw: qg.exprs.len() as u64 as u32,
        };
        qg.exprs.push(ExprNode {
            kind: ExprKind::Col(0),
            qualifier: None,
            outer_col: NO_TRIGGER_OUTER_COL,
            in_main: false,
            no_alias: false,
            from_outer: false,
            hint: 0,
            json_lit: JsonLit::None,
            affinity: Affinity::None,
            register_coll: None,
            collate: None,
        });
        qg.facts.push(ExprFacts {
            aff: Affinity::None,
            declared: None,
            explicit: None,
            ep_collate: false,
            depth: 1,
            aggregate: false,
            window: false,
            need: 0,
        });
        let e_z = ExprId {
            raw: qg.exprs.len() as u64 as u32,
        };
        qg.exprs.push(ExprNode {
            kind: ExprKind::Lit(Val::Int(0)),
            qualifier: None,
            outer_col: NO_TRIGGER_OUTER_COL,
            in_main: false,
            no_alias: false,
            from_outer: false,
            hint: 0,
            json_lit: JsonLit::None,
            affinity: Affinity::None,
            register_coll: None,
            collate: None,
        });
        qg.facts.push(ExprFacts {
            aff: Affinity::None,
            declared: None,
            explicit: None,
            ep_collate: false,
            depth: 1,
            aggregate: false,
            window: false,
            need: 0,
        });
        let e_x0 = ExprId {
            raw: qg.exprs.len() as u64 as u32,
        };
        qg.exprs.push(ExprNode {
            kind: ExprKind::Bin(ExprBin {
                lhs: e_x,
                rhs: e_z,
                op: OP_AND,
            }),
            qualifier: None,
            outer_col: NO_TRIGGER_OUTER_COL,
            in_main: false,
            no_alias: false,
            from_outer: false,
            hint: 0,
            json_lit: JsonLit::None,
            affinity: Affinity::None,
            register_coll: None,
            collate: None,
        });
        qg.facts.push(ExprFacts {
            aff: Affinity::None,
            declared: None,
            explicit: None,
            ep_collate: false,
            depth: 1,
            aggregate: false,
            window: false,
            need: 0,
        });
        let e_rnd = ExprId {
            raw: qg.exprs.len() as u64 as u32,
        };
        qg.exprs.push(ExprNode {
            kind: ExprKind::Call(Call {
                func: Scalar::Core(CoreFn::Random),
                first: 0,
                count: 0,
            }),
            qualifier: None,
            outer_col: NO_TRIGGER_OUTER_COL,
            in_main: false,
            no_alias: false,
            from_outer: false,
            hint: 0,
            json_lit: JsonLit::None,
            affinity: Affinity::None,
            register_coll: None,
            collate: None,
        });
        qg.facts.push(ExprFacts {
            aff: Affinity::None,
            declared: None,
            explicit: None,
            ep_collate: false,
            depth: 1,
            aggregate: false,
            window: false,
            need: 0,
        });
        let e_r0 = ExprId {
            raw: qg.exprs.len() as u64 as u32,
        };
        qg.exprs.push(ExprNode {
            kind: ExprKind::Bin(ExprBin {
                lhs: e_rnd,
                rhs: e_z,
                op: OP_AND,
            }),
            qualifier: None,
            outer_col: NO_TRIGGER_OUTER_COL,
            in_main: false,
            no_alias: false,
            from_outer: false,
            hint: 0,
            json_lit: JsonLit::None,
            affinity: Affinity::None,
            register_coll: None,
            collate: None,
        });
        qg.facts.push(ExprFacts {
            aff: Affinity::None,
            declared: None,
            explicit: None,
            ep_collate: false,
            depth: 1,
            aggregate: false,
            window: false,
            need: 0,
        });
        let e_eq = ExprId {
            raw: qg.exprs.len() as u64 as u32,
        };
        qg.exprs.push(ExprNode {
            kind: ExprKind::Bin(ExprBin {
                lhs: e_x0,
                rhs: e_r0,
                op: CMP_EQ,
            }),
            qualifier: None,
            outer_col: NO_TRIGGER_OUTER_COL,
            in_main: false,
            no_alias: false,
            from_outer: false,
            hint: 0,
            json_lit: JsonLit::None,
            affinity: Affinity::None,
            register_coll: None,
            collate: None,
        });
        qg.facts.push(ExprFacts {
            aff: Affinity::None,
            declared: None,
            explicit: None,
            ep_collate: false,
            depth: 1,
            aggregate: false,
            window: false,
            need: 0,
        });
        qg.filter = Some(e_eq);
        let Some(pin_need) =
            vec_grow_delta_bytes(0, 0, 1, std::mem::size_of::<PinnedGuardExpr>() as u64)
        else {
            return Err(Error::Corrupt.into());
        };
        let env_j = Scope {
            tables: vec![relation(), relation()],
            retained: 0,
            statements: 0,
            params: &[],
            hash_key: key,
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
        };
        let scans: [SourceScan; 2] = [empty_source_scan(), empty_source_scan()];
        let mut steps: Vec<StepPlan> = vec![
            StepPlan {
                source: 0,
                start: 0,
                width: 1,
                packed: false,
                packed_locals: Vec::new(),
                step: JoinStep::Walk(Residual::None),
                on_filters: Vec::new(),
                post_filters: Vec::new(),
            },
            StepPlan {
                source: 1,
                start: 1,
                width: 1,
                packed: false,
                packed_locals: Vec::new(),
                step: JoinStep::Walk(Residual::None),
                on_filters: Vec::new(),
                post_filters: Vec::new(),
            },
        ];
        let mut tup = Tuple {
            values: vec![Val::Int(1), Val::Null],
            bytes: Bytes::new(),
            key: Bytes::new(),
            sql: qg.sql,
            tvf_guard_end: 1,
            key_peak: 0,
            steps: 0,
            fast: false,
            skip_filter: false,
            guard_skipped: false,
            pending_inner_res: Residual::None,
            memo_gen: 0,
            usable: 0,
            max_pg: 0,
            reachable: 0,
            direct_cols: Vec::new(),
        };
        let mut probes: Vec<ProbeState> = Vec::new();
        let mut out_j = Output::memory();
        acc.results.retained = MAX_RETAINED - pin_need + 1;
        assert!(matches!(
            join_next(
                &mut db.session.pager,
                &mut qg,
                tref,
                &cat.schema,
                &env_j,
                &[0, 1],
                &scans,
                &steps,
                1,
                &mut tup,
                &mut probes,
                &mut acc,
                &mut out_j
            ),
            Err(Error::ResourceLimit)
        ));
        acc.results.retained = MAX_RETAINED - pin_need;
        assert!(matches!(
            join_next(
                &mut db.session.pager,
                &mut qg,
                tref,
                &cat.schema,
                &env_j,
                &[0, 1],
                &scans,
                &steps,
                1,
                &mut tup,
                &mut probes,
                &mut acc,
                &mut out_j
            ),
            Ok(_)
        ));
        let tvf_off = qg.lits.len() as u64 as u32;
        qg.lits.extend_from_slice(b"[1]");
        let tvf_val: Val = Val::LitText {
            off: tvf_off,
            len: 3,
        };
        let tvf_arg = ExprId {
            raw: qg.exprs.len() as u64 as u32,
        };
        qg.exprs.push(ExprNode {
            kind: ExprKind::Lit(tvf_val),
            qualifier: None,
            outer_col: NO_TRIGGER_OUTER_COL,
            in_main: false,
            no_alias: false,
            from_outer: false,
            hint: 0,
            json_lit: JsonLit::None,
            affinity: Affinity::None,
            register_coll: None,
            collate: None,
        });
        qg.facts.push(ExprFacts {
            aff: Affinity::None,
            declared: None,
            explicit: None,
            ep_collate: false,
            depth: 1,
            aggregate: false,
            window: false,
            need: 0,
        });
        qg.filter = None;
        qg.sources[1].tvf_lateral = true;
        tup.tvf_guard_end = 0;
        for _ in 0u64..7 {
            tup.values.push(Val::Null);
        }
        steps[1] = StepPlan {
            source: 1,
            start: 1,
            width: 8,
            packed: false,
            packed_locals: Vec::new(),
            step: JoinStep::Tvf(TvfKind::JsonEach, vec![tvf_arg], Residual::None),
            on_filters: Vec::new(),
            post_filters: Vec::new(),
        };
        let tvf_probe_args: [OwnedVal; 1] = [OwnedVal::Text(own_bytes(b"[1]"))];
        let tvf_need = j_tvf_eval(
            TvfKind::JsonEach,
            &tvf_probe_args,
            false,
            false,
            MAX_RETAINED,
        )?
        .retained;
        assert!(tvf_need > 256);
        let seen_before = acc.seen;
        acc.results.retained = MAX_RETAINED - tvf_need + 1;
        assert!(matches!(
            join_next(
                &mut db.session.pager,
                &mut qg,
                tref,
                &cat.schema,
                &env_j,
                &[0, 1],
                &scans,
                &steps,
                1,
                &mut tup,
                &mut probes,
                &mut acc,
                &mut out_j
            ),
            Err(Error::ResourceLimit)
        ));
        assert_eq!(acc.seen, seen_before);
        acc.results.retained = MAX_RETAINED - tvf_need;
        qg.skip_proj = seen_before + 1;
        assert!(matches!(
            join_next(
                &mut db.session.pager,
                &mut qg,
                tref,
                &cat.schema,
                &env_j,
                &[0, 1],
                &scans,
                &steps,
                1,
                &mut tup,
                &mut probes,
                &mut acc,
                &mut out_j
            ),
            Ok(_)
        ));
        assert!(acc.seen == seen_before + 1 && acc.results.rows.is_empty());
        qg.skip_proj = 0;
        acc.results.retained = 0;
        assert!(matches!(
            join_next(
                &mut db.session.pager,
                &mut qg,
                tref,
                &cat.schema,
                &env_j,
                &[0, 1],
                &scans,
                &steps,
                1,
                &mut tup,
                &mut probes,
                &mut acc,
                &mut out_j
            ),
            Ok(_)
        ));
        assert_eq!(acc.results.rows.len() as u64, 1);
        Ok(())
    }
}

#[test]
fn guard_expr_may_fail_preserves_exprwalk_guardmayfail_bounds_and_fail_closed_semantics()
-> TestResult {
    let mut q = parse_select("SELECT 1 FROM p WHERE json_valid(k)")?;
    let plain_cols: Vec<ColSpec> = vec![ColSpec {
        name: "k".to_string(),
        decl: "TEXT".to_string(),
        affinity: Affinity::Text,
        coll: Collation::Binary,
        pk: false,
        integer_pk: false,
        slot: 0,
        dflt: Dflt::None,
        generated_virtual: false,
        is_json_tvf_val: false,
        has_coll: true,
        source: 0,
        visibility: Visibility::Visible,
        not_null: false,
        dflt_text: None,
        generated: false,
        generated_expr: String::new(),
        autoincrement: false,
    }];
    let tvf_cols: Vec<ColSpec> = vec![ColSpec {
        name: "k".to_string(),
        decl: "TEXT".to_string(),
        affinity: Affinity::Text,
        coll: Collation::Binary,
        pk: false,
        integer_pk: false,
        slot: 0,
        dflt: Dflt::None,
        generated_virtual: false,
        is_json_tvf_val: true,
        has_coll: true,
        source: 0,
        visibility: Visibility::Visible,
        not_null: false,
        dflt_text: None,
        generated: false,
        generated_expr: String::new(),
        autoincrement: false,
    }];
    let virt_cols: Vec<ColSpec> = vec![ColSpec {
        name: "k".to_string(),
        decl: "TEXT".to_string(),
        affinity: Affinity::Text,
        coll: Collation::Binary,
        pk: false,
        integer_pk: false,
        slot: 0,
        dflt: Dflt::None,
        generated_virtual: true,
        is_json_tvf_val: false,
        has_coll: true,
        source: 0,
        visibility: Visibility::Visible,
        not_null: false,
        dflt_text: None,
        generated: false,
        generated_expr: String::new(),
        autoincrement: false,
    }];
    let col = ExprId {
        raw: q.exprs.len() as u64 as u32,
    };
    q.exprs.push(ExprNode {
        kind: ExprKind::Col(0),
        qualifier: None,
        outer_col: NO_TRIGGER_OUTER_COL,
        in_main: false,
        no_alias: false,
        from_outer: false,
        hint: 0,
        json_lit: JsonLit::None,
        affinity: Affinity::None,
        register_coll: None,
        collate: None,
    });
    let cmp_col = ExprId {
        raw: q.exprs.len() as u64 as u32,
    };
    q.exprs.push(ExprNode {
        kind: ExprKind::CmpCol(CmpCol {
            col: 0,
            op: CMP_EQ,
            lit: Val::Int(1),
            aff: Affinity::Integer,
            coll: Collation::Binary,
        }),
        qualifier: None,
        outer_col: NO_TRIGGER_OUTER_COL,
        in_main: false,
        no_alias: false,
        from_outer: false,
        hint: 0,
        json_lit: JsonLit::None,
        affinity: Affinity::None,
        register_coll: None,
        collate: None,
    });
    let cmp_oob = ExprId {
        raw: q.exprs.len() as u64 as u32,
    };
    q.exprs.push(ExprNode {
        kind: ExprKind::CmpCol(CmpCol {
            col: 9,
            op: CMP_EQ,
            lit: Val::Int(1),
            aff: Affinity::Integer,
            coll: Collation::Binary,
        }),
        qualifier: None,
        outer_col: NO_TRIGGER_OUTER_COL,
        in_main: false,
        no_alias: false,
        from_outer: false,
        hint: 0,
        json_lit: JsonLit::None,
        affinity: Affinity::None,
        register_coll: None,
        collate: None,
    });
    let lit_plain = ExprId {
        raw: q.exprs.len() as u64 as u32,
    };
    q.exprs.push(ExprNode {
        kind: ExprKind::Lit(Val::LitText { off: 0, len: 0 }),
        json_lit: JsonLit::None,
        qualifier: None,
        outer_col: NO_TRIGGER_OUTER_COL,
        in_main: false,
        no_alias: false,
        from_outer: false,
        hint: 0,
        affinity: Affinity::None,
        register_coll: None,
        collate: None,
    });
    let arg0 = q.args.len() as u64 as u32;
    q.args.push(col);
    q.args.push(col);
    let jv1 = ExprId {
        raw: q.exprs.len() as u64 as u32,
    };
    q.exprs.push(ExprNode {
        kind: ExprKind::Call(Call {
            func: Scalar::Json(JsonFn::JsonValid),
            first: arg0,
            count: 1,
        }),
        qualifier: None,
        outer_col: NO_TRIGGER_OUTER_COL,
        in_main: false,
        no_alias: false,
        from_outer: false,
        hint: 0,
        json_lit: JsonLit::None,
        affinity: Affinity::None,
        register_coll: None,
        collate: None,
    });
    let jv2 = ExprId {
        raw: q.exprs.len() as u64 as u32,
    };
    q.exprs.push(ExprNode {
        kind: ExprKind::Call(Call {
            func: Scalar::Json(JsonFn::JsonValid),
            first: arg0,
            count: 2,
        }),
        qualifier: None,
        outer_col: NO_TRIGGER_OUTER_COL,
        in_main: false,
        no_alias: false,
        from_outer: false,
        hint: 0,
        json_lit: JsonLit::None,
        affinity: Affinity::None,
        register_coll: None,
        collate: None,
    });
    let jv_oob = ExprId {
        raw: q.exprs.len() as u64 as u32,
    };
    q.exprs.push(ExprNode {
        kind: ExprKind::Call(Call {
            func: Scalar::Json(JsonFn::JsonValid),
            first: 999_999,
            count: 1,
        }),
        qualifier: None,
        outer_col: NO_TRIGGER_OUTER_COL,
        in_main: false,
        no_alias: false,
        from_outer: false,
        hint: 0,
        json_lit: JsonLit::None,
        affinity: Affinity::None,
        register_coll: None,
        collate: None,
    });
    let in_oob = ExprId {
        raw: q.exprs.len() as u64 as u32,
    };
    q.exprs.push(ExprNode {
        kind: ExprKind::InList(InList {
            operand: col,
            first: 999_999,
            count: 1,
            negated: false,
        }),
        qualifier: None,
        outer_col: NO_TRIGGER_OUTER_COL,
        in_main: false,
        no_alias: false,
        from_outer: false,
        hint: 0,
        json_lit: JsonLit::None,
        affinity: Affinity::None,
        register_coll: None,
        collate: None,
    });
    let eq = ExprId {
        raw: q.exprs.len() as u64 as u32,
    };
    q.exprs.push(ExprNode {
        kind: ExprKind::Bin(ExprBin {
            op: CMP_EQ,
            lhs: col,
            rhs: lit_plain,
        }),
        qualifier: None,
        outer_col: NO_TRIGGER_OUTER_COL,
        in_main: false,
        no_alias: false,
        from_outer: false,
        hint: 0,
        json_lit: JsonLit::None,
        affinity: Affinity::None,
        register_coll: None,
        collate: None,
    });
    let cat = ExprId {
        raw: q.exprs.len() as u64 as u32,
    };
    q.exprs.push(ExprNode {
        kind: ExprKind::Bin(ExprBin {
            op: OP_CONCAT,
            lhs: col,
            rhs: lit_plain,
        }),
        qualifier: None,
        outer_col: NO_TRIGGER_OUTER_COL,
        in_main: false,
        no_alias: false,
        from_outer: false,
        hint: 0,
        json_lit: JsonLit::None,
        affinity: Affinity::None,
        register_coll: None,
        collate: None,
    });
    let arrow = ExprId {
        raw: q.exprs.len() as u64 as u32,
    };
    q.exprs.push(ExprNode {
        kind: ExprKind::Bin(ExprBin {
            op: OP_ARROW,
            lhs: col,
            rhs: lit_plain,
        }),
        qualifier: None,
        outer_col: NO_TRIGGER_OUTER_COL,
        in_main: false,
        no_alias: false,
        from_outer: false,
        hint: 0,
        json_lit: JsonLit::None,
        affinity: Affinity::None,
        register_coll: None,
        collate: None,
    });
    let ext = ExprId {
        raw: q.exprs.len() as u64 as u32,
    };
    q.exprs.push(ExprNode {
        kind: ExprKind::Extension(0),
        qualifier: None,
        outer_col: NO_TRIGGER_OUTER_COL,
        in_main: false,
        no_alias: false,
        from_outer: false,
        hint: 0,
        json_lit: JsonLit::None,
        affinity: Affinity::None,
        register_coll: None,
        collate: None,
    });
    let truth = ExprId {
        raw: q.exprs.len() as u64 as u32,
    };
    q.exprs.push(ExprNode {
        kind: ExprKind::Truth(true),
        qualifier: None,
        outer_col: NO_TRIGGER_OUTER_COL,
        in_main: false,
        no_alias: false,
        from_outer: false,
        hint: 0,
        json_lit: JsonLit::None,
        affinity: Affinity::None,
        register_coll: None,
        collate: None,
    });
    let rid = ExprId {
        raw: q.exprs.len() as u64 as u32,
    };
    q.exprs.push(ExprNode {
        kind: ExprKind::Rowid,
        qualifier: None,
        outer_col: NO_TRIGGER_OUTER_COL,
        in_main: false,
        no_alias: false,
        from_outer: false,
        hint: 0,
        json_lit: JsonLit::None,
        affinity: Affinity::None,
        register_coll: None,
        collate: None,
    });
    let star = ExprId {
        raw: q.exprs.len() as u64 as u32,
    };
    q.exprs.push(ExprNode {
        kind: ExprKind::Star,
        qualifier: None,
        outer_col: NO_TRIGGER_OUTER_COL,
        in_main: false,
        no_alias: false,
        from_outer: false,
        hint: 0,
        json_lit: JsonLit::None,
        affinity: Affinity::None,
        register_coll: None,
        collate: None,
    });
    let both = ExprId {
        raw: q.exprs.len() as u64 as u32,
    };
    q.exprs.push(ExprNode {
        kind: ExprKind::And(eq, jv1),
        qualifier: None,
        outer_col: NO_TRIGGER_OUTER_COL,
        in_main: false,
        no_alias: false,
        from_outer: false,
        hint: 0,
        json_lit: JsonLit::None,
        affinity: Affinity::None,
        register_coll: None,
        collate: None,
    });
    let p = &plain_cols;
    let tv = &tvf_cols;
    let vt = &virt_cols;
    assert!(!guard_expr_may_fail(&q, cmp_col, p, 0));
    assert!(guard_expr_may_fail(&q, cmp_col, vt, 0));
    assert!(guard_expr_may_fail(&q, cmp_oob, p, 0));
    assert!(!guard_expr_may_fail(&q, jv1, p, 0));
    assert!(guard_expr_may_fail(&q, jv1, tv, 0));
    assert!(guard_expr_may_fail(&q, jv2, p, 0));
    assert!(guard_expr_may_fail(&q, jv_oob, p, 0));
    assert!(guard_expr_may_fail(&q, in_oob, p, 0));
    assert!(!guard_expr_may_fail(&q, eq, p, 0));
    assert!(guard_expr_may_fail(&q, eq, tv, 0));
    assert!(guard_expr_may_fail(&q, cat, p, 0));
    assert!(guard_expr_may_fail(&q, arrow, p, 0));
    assert!(guard_expr_may_fail(&q, ext, p, 0));
    assert!(!guard_expr_may_fail(&q, truth, p, 0));
    assert!(!guard_expr_may_fail(&q, rid, p, 0));
    assert!(guard_expr_may_fail(&q, star, p, 0));
    assert!(!guard_expr_may_fail(&q, both, p, 0));
    assert!(guard_expr_may_fail(&q, both, tv, 0));
    assert!(guard_expr_may_fail(&q, both, p, MAX_EXPR_DEPTH - 1));
    Ok(())
}
