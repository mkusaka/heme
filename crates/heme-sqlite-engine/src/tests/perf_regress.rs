use super::*;

pub fn pr_query_int(db: &mut Database, sql: &str) -> Result<i64, Error> {
    let res = db.query_params(sql, &[])?;
    assert!(res.rows.len() == 1 && res.rows[0].vals.len() == 1);
    let OwnedVal::Int(n) = &res.rows[0].vals[0] else {
        return Err(Error::Corrupt);
    };
    Ok(*n)
}

pub fn pr_query_text(db: &mut Database, sql: &str) -> Result<Vec<u8>, Error> {
    let res = db.query_params(sql, &[])?;
    assert!(res.rows.len() == 1 && res.rows[0].vals.len() == 1);
    let OwnedVal::Text(s) = &res.rows[0].vals[0] else {
        return Err(Error::Corrupt);
    };
    Ok(s.clone())
}

#[test]
fn dml_subquery_caches_uncorrelated_subsets_and_correlated_child_templates_across_rows()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/pr_c013", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, g INT, v INT); CREATE TABLE ref(k INT, g INT, addv INT); CREATE TABLE empty_t(id INTEGER PRIMARY KEY, v INT)")?;
        for i in 1..25i64 {
            let g: i64 = i % 4;
            let _ = db.exec_params(
                "INSERT INTO t VALUES(?1, ?2, ?3)",
                &[OwnedVal::Int(i), OwnedVal::Int(g), OwnedVal::Int(i * 10)],
            )?;
        }
        let _ = db.exec(
            "INSERT INTO ref VALUES(1, 0, 100), (2, 1, 200), (3, 2, 300), (4, 3, 400), (5, 1, 50)",
        )?;
        // Empty table with uncorrelated SET subquery stays a clean no-op.
        let _ = db.exec("UPDATE empty_t SET v = (SELECT max(addv) FROM ref)")?;
        assert_eq!(pr_query_int(db, "SELECT count(*) FROM empty_t")?, 0);
        // Uncorrelated WHERE IN + uncorrelated SET scalar across many rows.
        let _ = db.exec("UPDATE t SET v = (SELECT max(addv) FROM ref) WHERE g IN (SELECT g FROM ref WHERE addv >= 300)")?;
        assert_eq!(
            pr_query_int(db, "SELECT count(*) FROM t WHERE v = 400")?,
            12
        );
        assert_eq!(
            pr_query_int(db, "SELECT sum(v) FROM t WHERE g = 0")?,
            (4 + 8 + 12 + 16 + 20 + 24) * 10
        );
        // Correlated filter + uncorrelated SET subquery (SET subset cached once, filter template reused).
        let _ = db.exec("UPDATE t SET v = v + (SELECT min(addv) FROM ref) WHERE EXISTS (SELECT 1 FROM ref WHERE ref.g = t.g AND ref.addv = 50)")?;
        assert_eq!(pr_query_int(db, "SELECT v FROM t WHERE id = 1")?, 60);
        assert_eq!(pr_query_int(db, "SELECT v FROM t WHERE id = 5")?, 100);
        assert_eq!(pr_query_int(db, "SELECT v FROM t WHERE id = 2")?, 400);
        // Correlated scalar SET subquery with outer bound parameter across all rows.
        let _ = db.exec_params(
            "UPDATE t SET v = (SELECT sum(addv) + ?1 FROM ref WHERE ref.g = t.g)",
            &[OwnedVal::Int(7)],
        )?;
        assert_eq!(pr_query_int(db, "SELECT v FROM t WHERE id = 4")?, 107);
        assert_eq!(pr_query_int(db, "SELECT v FROM t WHERE id = 1")?, 257);
        assert_eq!(pr_query_int(db, "SELECT v FROM t WHERE id = 2")?, 307);
        assert_eq!(pr_query_int(db, "SELECT v FROM t WHERE id = 3")?, 407);
        // Correlated DELETE filter across rows.
        let _ = db.exec_params(
            "DELETE FROM t WHERE id > (SELECT count(*) * ?1 FROM ref WHERE ref.g = t.g)",
            &[OwnedVal::Int(10)],
        )?;
        // g=1 has 2 ref rows (keep id <= 20: 1,5,9,13,17 => 5); others have 1 ref row (keep id <= 10: 2+2+3=7).
        assert_eq!(pr_query_int(db, "SELECT count(*) FROM t")?, 12);
        Ok(())
    }
}

#[test]
fn clustered_page_cache_reuses_leaf_copy_and_invalidates_across_leaves_and_writes() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/pr_c017", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA page_size=512; CREATE TABLE wr(k INT PRIMARY KEY, grp INT, pad TEXT) WITHOUT ROWID; CREATE TABLE probe(id INTEGER PRIMARY KEY, k INT)")?;
        let pad_bytes = vec![97; 64];
        for i in 1..45i64 {
            let _ = db.exec_params(
                "INSERT INTO wr VALUES(?1, ?2, ?3)",
                &[
                    OwnedVal::Int(i),
                    OwnedVal::Int(i % 5),
                    OwnedVal::Text(pad_bytes.clone()),
                ],
            )?;
        }
        let _ =
            db.exec("INSERT INTO probe VALUES(1, 3), (2, 4), (3, 3), (4, 40), (5, 41), (6, 40)")?;
        // Direct unit check on load_clustered_entry across multiple leaves.
        let root: u32 = {
            let Some(cat) = &db.session.catalog else {
                return Err(Error::Corrupt.into());
            };
            let Some(ti) = cat.schema.table_index("wr") else {
                return Err(Error::NotFound.into());
            };
            cat.schema.tables[ti as usize].root
        };
        let mut b = scan_buffers(&db.session.pager);
        let mut cpage = ClusteredPageCache {
            pgno: 0,
            slot: 0,
            usable: 0,
            inc: 0,
            content: 0,
            mutation: 0,
            schema_epoch: 0,
            snap_id: 0,
            lease_id: 0,
            version: VersionKey::Virtual(Epoch { raw: 0 }),
        };
        let mut ic = IndexCursor::open_borrowed(&db.session.pager, root, None);
        let mut visited: u64 = 0;
        let mut same_leaf_hits: u64 = 0;
        let mut leaf_switches: u64 = 0;
        let mut prev_pgno: u32 = 0;
        while let Some(j) = ic.next(&mut db.session.pager, b"")? {
            let (ord, found) = load_clustered_entry(
                &mut db.session.pager,
                &mut ic,
                j,
                None,
                b"",
                &mut b,
                &mut cpage,
            )?;
            assert!(matches!(ord, Ordering::Equal) && matches!(found, Some(_)));
            assert!(cpage.pgno != 0 && b.page.len() as u64 == usable(&db.session.pager));
            if prev_pgno == cpage.pgno {
                same_leaf_hits += 1;
            } else if prev_pgno != 0 {
                leaf_switches += 1;
            }
            prev_pgno = cpage.pgno;
            visited += 1;
        }
        assert!(visited == 44 && same_leaf_hits > 10 && leaf_switches >= 2);
        // Prepared join probing the same clustered rows before write, inside a rolled-back
        // transaction, and after a committed write must never serve stale cached page bytes.
        let jsql = "SELECT sum(wr.grp) FROM probe JOIN wr ON wr.k = probe.k";
        assert_eq!(pr_query_int(db, jsql)?, 3 + 4 + 3 + 0 + 1 + 0);
        let _ = db.exec("BEGIN; UPDATE wr SET grp = 99 WHERE k = 3")?;
        assert_eq!(pr_query_int(db, jsql)?, 99 + 4 + 99 + 0 + 1 + 0);
        let _ = db.exec("ROLLBACK")?;
        assert_eq!(pr_query_int(db, jsql)?, 3 + 4 + 3 + 0 + 1 + 0);
        let _ = db.exec("UPDATE wr SET grp = 77 WHERE k IN (3, 40)")?;
        assert_eq!(pr_query_int(db, jsql)?, 77 + 4 + 77 + 77 + 1 + 77);
        // Full scan range + outer clustered join.
        assert_eq!(
            pr_query_int(
                db,
                "SELECT count(*) FROM wr JOIN probe ON wr.k = probe.k WHERE wr.k BETWEEN 3 AND 41"
            )?,
            6
        );
        Ok(())
    }
}

#[test]
fn json1_read_and_modify_paths_preserve_values_and_restore_parent_node_on_error() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/pr_c018", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE jd(id INTEGER PRIMARY KEY, doc TEXT)")?;
        let _ = db.exec("INSERT INTO jd VALUES(1, '{\"a\":[1,2,{\"x\":\"hi\",\"y\":true,\"z\":null,\"n\":3.5}],\"b\":{\"k\":\"v\\\"q\"}}')")?;
        assert!(&pr_query_text(db, "SELECT json(doc) FROM jd WHERE id = 1")? == b"{\"a\":[1,2,{\"x\":\"hi\",\"y\":true,\"z\":null,\"n\":3.5}],\"b\":{\"k\":\"v\\\"q\"}}");
        assert!(
            &pr_query_text(
                db,
                "SELECT json_extract(doc, '$.a[2].x') FROM jd WHERE id = 1"
            )? == b"hi"
        );
        assert!(
            &pr_query_text(
                db,
                "SELECT json_extract(doc, '$.a[#-1].x') FROM jd WHERE id = 1"
            )? == b"hi"
        );
        assert!(&pr_query_text(db, "SELECT doc -> '$.a[2].x' FROM jd WHERE id = 1")? == b"\"hi\"");
        assert!(&pr_query_text(db, "SELECT doc ->> '$.b.k' FROM jd WHERE id = 1")? == b"v\"q");
        assert_eq!(
            pr_query_int(
                db,
                "SELECT json_extract(json_set(doc, '$.a[1]', 99, '$.a[#]', 7, '$.b.added', 'ok'), '$.a[3]') FROM jd WHERE id = 1"
            )?,
            7
        );
        assert!(
            &pr_query_text(
                db,
                "SELECT json_set('{\"a\":1,\"b\":2}', '$.a', 10, '$.c', 30)"
            )? == b"{\"a\":10,\"b\":2,\"c\":30}"
        );
        assert!(
            &pr_query_text(
                db,
                "SELECT json_insert('{\"a\":1,\"b\":2}', '$.a', 10, '$.c', 30)"
            )? == b"{\"a\":1,\"b\":2,\"c\":30}"
        );
        assert!(
            &pr_query_text(
                db,
                "SELECT json_replace('{\"a\":1,\"b\":2}', '$.a', 10, '$.c', 30)"
            )? == b"{\"a\":10,\"b\":2}"
        );
        assert!(
            &pr_query_text(
                db,
                "SELECT json_remove('{\"a\":[10,20,30],\"b\":2}', '$.a[1]', '$.b')"
            )? == b"{\"a\":[10,30]}"
        );
        assert!(
            &pr_query_text(
                db,
                "SELECT json_patch('{\"a\":{\"x\":1,\"y\":2}}', '{\"a\":{\"y\":null,\"z\":[1,2]}}')"
            )? == b"{\"a\":{\"x\":1,\"z\":[1,2]}}"
        );
        // Error during j_modify_at (budget overflow) leaves the parent node's kind intact.
        let mut doc = j_parse(b"{\"a\":1,\"b\":2}")?;
        let steps = j_parse_path(b"$.c")?;
        let vid = j_doc_new(&mut doc, JKind::True)?;
        doc.budget_bytes = MAX_BUFFERED_RECORD;
        assert!(
            (match {
                let node = doc.root;
                j_modify(&mut doc, node, &steps, 0, 0, vid)
            } {
                Err(Error::ResourceLimit) => true,
                _ => false,
            })
        );
        assert!(
            (match &doc.nodes[doc.root as usize].kind {
                JKind::Object(members) => members.len() == 2,
                _ => false,
            })
        );
        Ok(())
    }
}

#[test]
fn operand_budget_deduplicates_slots_across_bitset_word_boundaries_in_linear_time() -> TestResult {
    let mut q = empty_query();
    operand_budget(&q, &[])?;
    let mut vals: Vec<OwnedVal> = Vec::new();
    for _ in 0..250u64 {
        vals.push(OwnedVal::Int(0));
    }
    let ten = vec![120; 10];
    let slots: [u64; 8] = [0, 63, 64, 65, 127, 128, 129, 249];
    for &s in slots.iter() {
        vals[s as usize] = OwnedVal::Blob(ten.clone());
    }
    vals[130] = OwnedVal::Text("".as_bytes().to_vec());
    vals[131] = OwnedVal::Text("z".as_bytes().to_vec());
    // Repeat the 8 non-empty slots 50 times each (plus zero-byte slots) -> 80 distinct bytes.
    for _ in 0..50u64 {
        for &s in slots.iter() {
            q.operands.push(Operand {
                node: ExprId { raw: 0 },
                slot: ParamId { raw: s as u32 },
            });
        }
        q.operands.push(Operand {
            node: ExprId { raw: 0 },
            slot: ParamId { raw: 130 },
        });
        q.operands.push(Operand {
            node: ExprId { raw: 0 },
            slot: ParamId { raw: 10 },
        });
    }
    q.lits = vec![0; (MAX_BUFFERED_RECORD - 80) as usize];
    operand_budget(&q, &vals)?;
    // Adding one more 1-byte distinct slot above word 0 exceeds MAX_BUFFERED_RECORD.
    q.operands.push(Operand {
        node: ExprId { raw: 0 },
        slot: ParamId { raw: 131 },
    });
    assert!(
        (match operand_budget(&q, &vals) {
            Err(Error::ResourceLimit) => true,
            _ => false,
        })
    );
    // Exact 65-element boundary (slot 64 is index 0 of seen_hi).
    let mut q65 = empty_query();
    let mut v65: Vec<OwnedVal> = Vec::new();
    for _ in 0..64u64 {
        v65.push(OwnedVal::Null);
    }
    v65.push(OwnedVal::Blob(ten.clone()));
    q65.operands.push(Operand {
        node: ExprId { raw: 0 },
        slot: ParamId { raw: 64 },
    });
    q65.operands.push(Operand {
        node: ExprId { raw: 0 },
        slot: ParamId { raw: 64 },
    });
    q65.lits = vec![0; (MAX_BUFFERED_RECORD - 10) as usize];
    operand_budget(&q65, &v65)?;
    // Out-of-range slot still fails Corrupt even when repeated earlier slots are valid.
    let mut qbad = empty_query();
    qbad.operands.push(Operand {
        node: ExprId { raw: 0 },
        slot: ParamId { raw: 0 },
    });
    qbad.operands.push(Operand {
        node: ExprId { raw: 0 },
        slot: ParamId { raw: 250 },
    });
    assert!(
        (match operand_budget(&qbad, &vals) {
            Err(Error::Corrupt) => true,
            _ => false,
        })
    );
    Ok(())
}
