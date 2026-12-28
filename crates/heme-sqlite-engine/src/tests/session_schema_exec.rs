use super::*;

pub fn assert_catalog_matches_reload(db: &mut Database) -> Result<(), Error> {
    let Some(live) = db.session.catalog.clone() else {
        return Err(Error::Corrupt);
    };
    let fresh = {
        let hash_key = db.session.hash_key;
        ss_writer_catalog_with_key(&mut db.session.pager, hash_key)
    }?;
    assert!(live.epoch == fresh.epoch);
    assert_eq!(live.trees.len() as u64, fresh.trees.len() as u64);
    for i in 0..live.trees.len() as u64 {
        assert!(live.trees[i as usize].id == fresh.trees[i as usize].id);
        assert!(live.trees[i as usize].root == fresh.trees[i as usize].root);
        assert!(live.trees[i as usize].kind == fresh.trees[i as usize].kind);
        assert!(live.trees[i as usize].unique == fresh.trees[i as usize].unique);
        assert_eq!(
            live.trees[i as usize].slots.len() as u64,
            fresh.trees[i as usize].slots.len() as u64
        );
        for j in 0..live.trees[i as usize].slots.len() as u64 {
            assert!(
                live.trees[i as usize].slots[j as usize]
                    == fresh.trees[i as usize].slots[j as usize]
            );
        }
        assert_eq!(
            live.trees[i as usize].order.len() as u64,
            fresh.trees[i as usize].order.len() as u64
        );
        for j in 0..live.trees[i as usize].order.len() as u64 {
            let a = live.trees[i as usize].order[j as usize];
            let b = fresh.trees[i as usize].order[j as usize];
            assert_eq!(a.field, b.field);
            assert!(a.coll == b.coll);
            assert!(a.direction == b.direction);
        }
    }
    assert_eq!(live.tables.len() as u64, fresh.tables.len() as u64);
    for i in 0..live.tables.len() as u64 {
        assert!(live.tables[i as usize].primary == fresh.tables[i as usize].primary);
        assert_eq!(
            live.tables[i as usize].secondaries.len() as u64,
            fresh.tables[i as usize].secondaries.len() as u64
        );
        for j in 0..live.tables[i as usize].secondaries.len() as u64 {
            assert!(
                live.tables[i as usize].secondaries[j as usize]
                    == fresh.tables[i as usize].secondaries[j as usize]
            );
        }
    }
    assert_eq!(
        live.schema.indexes.len() as u64,
        fresh.schema.indexes.len() as u64
    );
    for i in 0..live.schema.indexes.len() as u64 {
        let a = &live.schema.indexes[i as usize];
        let b = &fresh.schema.indexes[i as usize];
        assert_eq!(&*a.name, &*b.name);
        assert_eq!(&*a.table, &*b.table);
        assert_eq!(a.root, b.root);
        assert!(a.unique == b.unique);
        assert_eq!(&*a.sql, &*b.sql);
        assert_eq!(&*a.predicate, &*b.predicate);
        assert_eq!(a.layout.arity, b.layout.arity);
        assert_eq!(a.layout.keys.len() as u64, b.layout.keys.len() as u64);
        for j in 0..a.layout.keys.len() as u64 {
            assert_eq!(
                a.layout.keys[j as usize].column,
                b.layout.keys[j as usize].column
            );
            assert!(a.layout.keys[j as usize].coll == b.layout.keys[j as usize].coll);
            assert!(a.layout.keys[j as usize].desc == b.layout.keys[j as usize].desc);
        }
    }
    let Some(lo) = &live.objects else {
        return Err(Error::Corrupt);
    };
    let Some(fo) = &fresh.objects else {
        return Err(Error::Corrupt);
    };
    assert_eq!(lo.bytes.schema, fo.bytes.schema);
    assert_eq!(lo.bytes.exprs, fo.bytes.exprs);
    assert_eq!(lo.bytes.refs, fo.bytes.refs);
    assert!(matches!(lo.state, BindingState::Deferred));
    assert_eq!(lo.order.len() as u64, fo.order.len() as u64);
    for i in 0..lo.order.len() as u64 {
        assert!(lo.order[i as usize].id == fo.order[i as usize].id);
        match (lo.order[i as usize].slot, fo.order[i as usize].slot) {
            (ObjectSlot::Table(a), ObjectSlot::Table(b)) => {
                assert!(a == b);
            }
            (ObjectSlot::Index(a), ObjectSlot::Index(b)) => {
                assert!(a == b);
            }
            (ObjectSlot::View(a), ObjectSlot::View(b)) => {
                assert_eq!(a, b);
            }
            (ObjectSlot::Trigger(a), ObjectSlot::Trigger(b)) => {
                assert_eq!(a, b);
            }
            (ObjectSlot::Virtual(a), ObjectSlot::Virtual(b)) => {
                assert_eq!(a, b);
            }
            _ => {
                assert!(false);
            }
        }
    }
    assert_eq!(lo.references.len() as u64, fo.references.len() as u64);
    for i in 0..lo.references.len() as u64 {
        assert!(lo.references[i as usize].owner == fo.references[i as usize].owner);
        assert_eq!(
            lo.references[i as usize].ordinal,
            fo.references[i as usize].ordinal
        );
        assert_eq!(
            &*lo.references[i as usize].parent_name,
            &*fo.references[i as usize].parent_name
        );
        match (
            &lo.references[i as usize].resolved,
            &fo.references[i as usize].resolved,
        ) {
            (Some(a), Some(b)) => {
                assert!(a.table == b.table);
                assert!(a.tree == b.tree);
            }
            (None, None) => {}
            _ => {
                assert!(false);
            }
        }
    }
    Ok(())
}

#[test]
fn opening_and_refreshing_a_writer_loads_sqlite_schema_once() -> TestResult {
    let tmp = TempDir::with_prefix("bsqlite-schema-once")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let path = format!("{dir}/db");
    {
        let seed = Database::open_writer(&path, dir)?;
        let mut seed_scope = Scoped::new(seed, Database::close);
        let seed = &mut *seed_scope;
        if shared_wal_supported() {
            let _ = seed.exec("PRAGMA journal_mode=WAL")?;
        }
        let _ = seed.exec("CREATE TABLE a(id INTEGER PRIMARY KEY, v TEXT); CREATE TABLE b(x)")?;
    }
    {
        let wt = Database::open_writer_trusted(&path, dir)?;
        let mut wt_scope = Scoped::new(wt, Database::close);
        let wt = &mut *wt_scope;
        assert_eq!(wt.session.pager.observed.catalogs, 1);
    }
    let w1 = Database::open_writer(&path, dir)?;
    let mut w1_scope = Scoped::new(w1, Database::close);
    let w1 = &mut *w1_scope;
    assert_eq!(w1.session.pager.observed.catalogs, 1);
    if shared_wal_supported() {
        let w2 = Database::open_writer(&path, dir)?;
        let mut w2_scope = Scoped::new(w2, Database::close);
        let w2 = &mut *w2_scope;
        assert_eq!(w2.session.pager.observed.catalogs, 1);
        let _ = w2.exec("CREATE TABLE c(x INT); INSERT INTO c VALUES(9)")?;
        let before = w1.session.pager.observed.catalogs;
        let res = w1.query("SELECT x FROM c")?;
        assert_eq!(res.rows.len() as u64, 1);
        assert!(matches!(res.rows[0].vals[0], OwnedVal::Int(9)));
        assert_eq!(w1.session.pager.observed.catalogs, before + 1);
    };
    Ok(())
}

#[test]
fn create_table_and_create_index_update_the_catalog_incrementally_and_match_reload() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let base = db.session.pager.observed.catalogs;
        let _ = db.exec("BEGIN")?;
        for i in 0u64..200 {
            let _ = db.exec(&format!(
                "CREATE TABLE t{i}(id INTEGER PRIMARY KEY, v TEXT)"
            ))?;
        }
        let stmts = [
            "CREATE TABLE child(id INTEGER PRIMARY KEY, p INT REFERENCES parent(k))",
            "CREATE TABLE parent(id INTEGER PRIMARY KEY, k INT, u TEXT UNIQUE,
                c INT CHECK(c > 0), d INT DEFAULT (1 + 2))",
            "CREATE UNIQUE INDEX parent_k ON parent(k)",
            "CREATE TABLE self_ref(id INTEGER PRIMARY KEY, p INT REFERENCES self_ref(id))",
            "CREATE TABLE wr(a INT, b TEXT, c INT UNIQUE, PRIMARY KEY(a, b DESC)) WITHOUT ROWID",
            "CREATE INDEX wr_c ON wr(c) WHERE c > 0",
            "CREATE TABLE st(a INT PRIMARY KEY, b ANY) STRICT",
            "CREATE TABLE gen(a INT, b INT GENERATED ALWAYS AS (a * 2) VIRTUAL)",
            "CREATE INDEX ix_t0 ON t0(v)",
            "CREATE TABLE IF NOT EXISTS t0(id INTEGER PRIMARY KEY, v TEXT)",
            "CREATE INDEX IF NOT EXISTS ix_t0 ON t0(v)",
        ];
        for &sql in stmts.iter() {
            let _ = db.exec(sql)?;
        }
        let _ = db.exec("COMMIT")?;
        assert_eq!(db.session.pager.observed.catalogs, base);
        assert_catalog_matches_reload(db)?;
        // Forward FK resolved via CREATE UNIQUE INDEX and ALTER after mid-tree insert.
        let _ = db.exec("PRAGMA foreign_keys = ON")?;
        assert!(matches!(
            db.exec("INSERT INTO child VALUES(1, 42)"),
            Err(Error::Constraint)
        ));
        let _ = db.exec("INSERT INTO parent(id, k, u, c) VALUES(1, 42, 'a', 5)")?;
        let _ = db.exec("INSERT INTO child VALUES(1, 42)")?;
        let _ = db.exec("ALTER TABLE parent RENAME COLUMN u TO u2")?;
        // First AUTOINCREMENT table reloads once for sqlite_sequence; later ones do not.
        let before_ai = db.session.pager.observed.catalogs;
        let _ = db.exec("CREATE TABLE ai1(id INTEGER PRIMARY KEY AUTOINCREMENT, v TEXT)")?;
        assert_eq!(db.session.pager.observed.catalogs, before_ai + 1);
        let _ = db.exec("CREATE TABLE ai2(id INTEGER PRIMARY KEY AUTOINCREMENT, v TEXT)")?;
        assert_eq!(db.session.pager.observed.catalogs, before_ai + 1);
        assert_catalog_matches_reload(db)?;
        // Savepoint rollback, failed CREATE UNIQUE INDEX, and full rollback leave no phantoms.
        let _ = db.exec("INSERT INTO t0 VALUES(1, 'dup'), (2, 'dup')")?;
        let _ = db.exec("BEGIN; SAVEPOINT sp; CREATE TABLE sp_t(x); CREATE INDEX sp_i ON t0(v)")?;
        let _ = db.exec("ROLLBACK TO sp; RELEASE sp")?;
        assert!(matches!(db.query("SELECT * FROM sp_t"), Err(_)));
        assert!(matches!(
            db.exec("CREATE UNIQUE INDEX dup_i ON t0(v)"),
            Err(Error::Constraint)
        ));
        let _ = db.exec("CREATE TABLE tx_t(x); ROLLBACK")?;
        assert!(matches!(db.query("SELECT * FROM tx_t"), Err(_)));
        let q = "SELECT count(*) FROM sqlite_schema WHERE name IN ('sp_t','sp_i','dup_i','tx_t')";
        let left = db.query(q)?;
        assert!(matches!(left.rows[0].vals[0], OwnedVal::Int(0)));
        let _ = db.exec("CREATE TABLE after_rb(x TEXT); CREATE INDEX after_rb_i ON after_rb(x)")?;
        assert_catalog_matches_reload(db)?;
        Ok(())
    }
}

pub fn padded_ddl(prefix: &str, suffix: &str) -> Result<Str, Error> {
    let pad = MAX_SQL_BYTES - prefix.len() as u64 - suffix.len() as u64;
    let mut buf = Vec::with_capacity(MAX_SQL_BYTES as usize);
    buf.push_bytes(prefix.as_bytes());
    for _ in 0..pad {
        buf.push(b' ');
    }
    buf.push_bytes(suffix.as_bytes());
    Ok(match str_from_utf8(&buf) {
        Ok(v) => v,
        Err(Malformed { .. }) => return Err(Error::Corrupt),
    })
}

#[test]
fn incremental_create_rejects_canonical_sql_that_would_fail_on_reopen() -> TestResult {
    {
        let _fs = MemRoot::new();

        {
            let db = Database::open_writer("/db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("CREATE TABLE t(x INT)")?;
            for &bad in [
                "CREATE TABLE main.if(x)",
                "CREATE TABLE IF NOT EXISTS if(x)",
                "CREATE INDEX main.if ON t(x)",
            ]
            .iter()
            {
                assert!(matches!(db.exec(bad), Err(Error::Corrupt)));
            }
            let big_table = padded_ddl("CREATE TABLE\"q\"", "(x)")?;
            assert_eq!(big_table.len() as u64, MAX_SQL_BYTES);
            assert!(matches!(db.exec(&big_table), Err(Error::Unsupported)));
            let big_index = padded_ddl("CREATE INDEX\"q\"", "ON t(x)")?;
            assert_eq!(big_index.len() as u64, MAX_SQL_BYTES);
            assert!(matches!(db.exec(&big_index), Err(Error::Unsupported)));
            let count = db.query("SELECT count(*) FROM sqlite_schema")?;
            assert!(matches!(count.rows[0].vals[0], OwnedVal::Int(1)));
        }
        let reopened = Database::open_writer("/db", "")?;
        let mut reopened_scope = Scoped::new(reopened, Database::close);
        let reopened = &mut *reopened_scope;
        assert_eq!(reopened.session.pager.observed.catalogs, 1);
        let count = reopened.query("SELECT count(*) FROM sqlite_schema")?;
        assert!(matches!(count.rows[0].vals[0], OwnedVal::Int(1)));
        // Autoindex byte charge runs before canonical reparse, matching collect_physical.
        assert!(MAX_BUFFERED_RECORD <= u32::MAX as u64);
        assert!(MAX_RETAINED <= u32::MAX as u64);
        let Some(mut near_cap) = reopened.session.catalog.as_deref().cloned() else {
            return Err(Error::Corrupt.into());
        };
        assert!(matches!(
            set_catalog_schema_bytes(&mut near_cap, MAX_BUFFERED_RECORD + 1),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            set_catalog_schema_bytes(&mut near_cap, u32::MAX as u64 + 1),
            Err(Error::Unsupported)
        ));
        set_catalog_schema_bytes(&mut near_cap, MAX_BUFFERED_RECORD - 200)?;
        let bad_unique =
            write_table_with_key("CREATE TABLE main.if(x UNIQUE)", reopened.session.hash_key)?;
        let trow = SchemaRowPos {
            rowid: 10,
            bytes: 150,
        };
        let arows = [(
            SchemaRowPos {
                rowid: 11,
                bytes: 150,
            },
            PageId { raw: 3 },
        )];
        let over = catalog_append_table(
            &reopened.session.pager,
            near_cap,
            &bad_unique,
            trow,
            PageId { raw: 2 },
            &arows,
        );
        assert!(matches!(over, Err(Error::Unsupported)));
        Ok(())
    }
}

pub fn unique_table_sql(name: &str, count: u64) -> Str {
    let mut sql = format!("CREATE TABLE {name}(");
    for i in 0..count {
        if i > 0 {
            sql.push_str(", ");
        }
        sql.push_str(&format!("c{i} INT UNIQUE"));
    }
    sql.push_str(")");
    Str::from(sql)
}

#[test]
fn incremental_create_table_checks_many_autoindexes_with_keyed_map_and_rejects_collisions()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let count = ADMIT_INDEX_MIN + 4;
        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        // >= ADMIT_INDEX_MIN autoindexes on an empty schema (existing < ADMIT_INDEX_MIN).
        let base = db.session.pager.observed.catalogs;
        let _ = db.exec(&unique_table_sql("first_wide", count))?;
        assert_eq!(db.session.pager.observed.catalogs, base);
        assert_catalog_matches_reload(db)?;
        // Add a view, an FTS5 table, and an index; existing is already >= ADMIT_INDEX_MIN.
        let _ = db.exec("CREATE VIEW v0 AS SELECT c0 FROM first_wide")?;
        let _ = db.exec("CREATE VIRTUAL TABLE f0 USING fts5(body)")?;
        let _ = db.exec("CREATE INDEX ix0 ON first_wide(c0, c1)")?;
        let before_wide = db.session.pager.observed.catalogs;
        let _ = db.exec(&unique_table_sql("second_wide", count))?;
        assert_eq!(db.session.pager.observed.catalogs, before_wide);
        assert_catalog_matches_reload(db)?;
        // Exercise collisions against every schema namespace (ASCII case-folded) on the
        // >= ADMIT_INDEX_MIN SecureMap path; verify the unmodified fixture appends cleanly first.
        let Some(snap) = db.session.catalog.clone() else {
            return Err(Error::Corrupt.into());
        };
        let existing = snap.schema.tables.len() as u64
            + snap.schema.views.len() as u64
            + snap.schema.fts.len() as u64
            + snap.schema.indexes.len() as u64;
        assert!(existing >= ADMIT_INDEX_MIN);
        let coll = write_table_with_key(&unique_table_sql("coll", count), db.session.hash_key)?;
        assert_eq!(coll.autos.len() as u64, count);
        let trow = SchemaRowPos {
            rowid: 10_000,
            bytes: 256,
        };
        let mut arows: Vec<(SchemaRowPos, PageId)> = Vec::new();
        for k in 0..count {
            let pos = SchemaRowPos {
                rowid: 10_001 + k as i64,
                bytes: 160,
            };
            arows.push((pos, PageId { raw: 2 }));
        }
        let ok = catalog_append_table(
            &db.session.pager,
            (*snap).clone(),
            &coll,
            trow,
            PageId { raw: 2 },
            &arows,
        );
        assert!(matches!(ok, Ok(_)));
        let clash = "Sqlite_AutoIndex_Coll_17";
        for kind in 0..4u64 {
            let mut bad_cat = (*snap).clone();
            if kind == 0 {
                bad_cat.schema.tables[0].name = clash.to_text();
            } else if kind == 1 {
                bad_cat.schema.views[0].name = clash.to_text();
            } else if kind == 2 {
                bad_cat.schema.fts[0].name = clash.to_text();
            } else {
                bad_cat.schema.indexes[0].name = clash.to_text();
            }
            assert!(catalog_autos_collide(&bad_cat.schema, &coll.autos));
            assert!(catalog_autos_collide(
                &bad_cat.schema,
                &[coll.autos[16].clone()]
            ));
            let res = catalog_append_table(
                &db.session.pager,
                bad_cat,
                &coll,
                trow,
                PageId { raw: 2 },
                &arows,
            );
            assert!(matches!(res, Err(Error::Corrupt)));
        }
        // Stored autoindex mismatch and duplicate names within autos (above and below threshold).
        let mut dup_stored = coll.clone();
        dup_stored.autos[(count - 1) as usize].name = Str::lit("Sqlite_AutoIndex_Coll_1");
        let mismatch = catalog_append_table(
            &db.session.pager,
            (*snap).clone(),
            &dup_stored,
            trow,
            PageId { raw: 2 },
            &arows,
        );
        assert!(matches!(mismatch, Err(Error::Corrupt)));
        assert!(!catalog_autos_collide(&snap.schema, &coll.autos));
        assert!(catalog_autos_collide(&snap.schema, &dup_stored.autos));
        let empty_schema = Schema {
            tables: Vec::new(),
            indexes: Vec::new(),
            views: Vec::new(),
            hash_key: db.session.hash_key,
            fts: Vec::new(),
        };
        assert!(!catalog_autos_collide(&empty_schema, &coll.autos));
        assert!(catalog_autos_collide(&empty_schema, &dup_stored.autos));
        let small = [
            coll.autos[0].clone(),
            dup_stored.autos[(count - 1) as usize].clone(),
        ];
        assert!(catalog_autos_collide(&empty_schema, &small));
        assert_catalog_matches_reload(db)?;
        Ok(())
    }
}
