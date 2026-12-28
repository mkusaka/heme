use super::*;

pub fn qp_col_names(rs: &RowSet) -> Vec<String> {
    let mut names = Vec::with_capacity(rs.columns.len());
    for c in rs.columns.iter() {
        names.push(c.name.to_string());
    }
    names
}

#[test]
fn database_query_and_query_params_execute_read_and_setting_pragmas_across_comments_and_semicolons()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_memory_rw()?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE parents(id INTEGER PRIMARY KEY, code TEXT UNIQUE);\nCREATE TABLE items(id INTEGER PRIMARY KEY, parent_id INT REFERENCES parents(id) ON DELETE CASCADE, name TEXT NOT NULL DEFAULT 'anon');\nCREATE INDEX idx_items_name ON items(name);")?;
        // 1. PRAGMA table_info via both `query` and `query_params(..., [])`, including leading
        //    comments/whitespace, lowercase `pragma`, `main.` schema prefix, and trailing `;`.
        let ti = db.query("PRAGMA table_info(items)")?;
        assert_eq!(ti.len(), 3);
        assert!(
            qp_col_names(&ti)
                == vec![
                    "cid".to_string(),
                    "name".to_string(),
                    "type".to_string(),
                    "notnull".to_string(),
                    "dflt_value".to_string(),
                    "pk".to_string()
                ]
        );
        assert!(matches!(ti.cell(0, 0), Some(c00) if c00.as_i64() == Some(0)));
        assert!(matches!(ti.cell(0, 1), Some(c01) if c01.as_str() == Some("id".to_string())));
        assert!(matches!(ti.cell(0, 2), Some(c02) if c02.as_str() == Some("INTEGER".to_string())));
        assert!(matches!(ti.cell(0, 5), Some(c05) if c05.as_i64() == Some(1)));
        assert!(matches!(ti.cell(2, 1), Some(c21) if c21.as_str() == Some("name".to_string())));
        assert!(matches!(ti.cell(2, 3), Some(c23) if c23.as_i64() == Some(1)));
        assert!(matches!(ti.cell(2, 4), Some(c24) if c24.as_str() == Some("'anon'".to_string())));
        let ti_commented = db.query_params("  \n\t-- leading line comment\n  /* block comment */ pragma main.table_info('items') ; /* trailing */ -- end\n", &[])?;
        assert_eq!(ti_commented.len(), 3);
        assert!(
            qp_col_names(&ti_commented)
                == vec![
                    "cid".to_string(),
                    "name".to_string(),
                    "type".to_string(),
                    "notnull".to_string(),
                    "dflt_value".to_string(),
                    "pk".to_string()
                ]
        );
        assert!(
            matches!(ti_commented.cell(1, 1), Some(pcol) if pcol.as_str() == Some("parent_id".to_string()))
        );
        // Missing table in `table_info` returns 0 rows while preserving the 6 column definitions.
        let ti_empty = db.query("PRAGMA table_info(no_such_table)")?;
        assert!(ti_empty.is_empty());
        assert!(
            qp_col_names(&ti_empty)
                == vec![
                    "cid".to_string(),
                    "name".to_string(),
                    "type".to_string(),
                    "notnull".to_string(),
                    "dflt_value".to_string(),
                    "pk".to_string()
                ]
        );
        // 2. index_list, foreign_key_list, database_list, journal_mode, page_size, integrity_check.
        let il = db.query("PRAGMA index_list(items)")?;
        assert_eq!(il.len(), 1);
        assert!(
            qp_col_names(&il)
                == vec![
                    "seq".to_string(),
                    "name".to_string(),
                    "unique".to_string(),
                    "origin".to_string(),
                    "partial".to_string()
                ]
        );
        assert!(
            matches!(il.cell(0, 1), Some(iname) if iname.as_str() == Some("idx_items_name".to_string()))
        );
        let fkl = db.query_params("PRAGMA foreign_key_list(items);", &[])?;
        assert_eq!(fkl.len(), 1);
        assert!(
            matches!(fkl.cell(0, 2), Some(ftbl) if ftbl.as_str() == Some("parents".to_string()))
        );
        assert!(
            matches!(fkl.cell(0, 6), Some(fdel) if fdel.as_str() == Some("CASCADE".to_string()))
        );
        let dbl = db.query("PRAGMA database_list")?;
        assert_eq!(dbl.len(), 1);
        assert!(matches!(dbl.cell(0, 1), Some(dbn) if dbn.as_str() == Some("main".to_string())));
        let jm_mem = db.query("PRAGMA journal_mode")?;
        assert_eq!(jm_mem.len(), 1);
        assert!(qp_col_names(&jm_mem) == vec!["journal_mode".to_string()]);
        assert!(
            matches!(jm_mem.cell(0, 0), Some(jmv) if jmv.as_str() == Some("memory".to_string()))
        );
        let ps = db.query("PRAGMA page_size;")?;
        assert_eq!(ps.len(), 1);
        assert!(qp_col_names(&ps) == vec!["page_size".to_string()]);
        assert!(matches!(ps.cell(0, 0), Some(psv) if psv.as_i64() == Some(4096)));
        let ic = db.query("PRAGMA integrity_check")?;
        assert_eq!(ic.len(), 1);
        assert!(qp_col_names(&ic) == vec!["integrity_check".to_string()]);
        assert!(matches!(ic.cell(0, 0), Some(icv) if icv.as_str() == Some("ok".to_string())));
        // 3. user_version and foreign_keys getters and setters via `query` / `query_params`.
        let uv0 = db.query("PRAGMA user_version")?;
        assert!(uv0.len() == 1 && matches!(uv0.cell(0, 0), Some(uv0v) if uv0v.as_i64() == Some(0)));
        let set_uv = db.query("PRAGMA user_version = 42;")?;
        assert!(set_uv.is_empty());
        let uv1 = db.query_params("PRAGMA user_version", &[])?;
        assert!(
            uv1.len() == 1 && matches!(uv1.cell(0, 0), Some(uv1v) if uv1v.as_i64() == Some(42))
        );
        let fk0 = db.query("PRAGMA foreign_keys")?;
        assert!(fk0.len() == 1 && matches!(fk0.cell(0, 0), Some(fk0v) if fk0v.as_i64() == Some(0)));
        let set_fk = db.query_params("PRAGMA foreign_keys = ON", &[])?;
        assert!(set_fk.is_empty());
        let fk1 = db.query("PRAGMA foreign_keys;")?;
        assert!(fk1.len() == 1 && matches!(fk1.cell(0, 0), Some(fk1v) if fk1v.as_i64() == Some(1)));
        Ok(())
    }
}

#[test]
fn database_query_on_file_and_read_only_connections_enforces_writer_rules_tsv_output_and_rejects_invalid_pragmas_or_dml()
-> TestResult {
    let td = TempDir::with_prefix("bsqlite-query-pragma-973")?;
    let mut td_scope = Scoped::new(td, TempDir::close_quiet);
    let td = &mut *td_scope;
    let dir = td.path();
    let db_path = format!("{dir}/test.db");
    let tsv_path = format!("{dir}/pragma.tsv");
    {
        let rw = Database::open_rw(&db_path)?;
        let mut rw_scope = Scoped::new(rw, Database::close);
        let rw = &mut *rw_scope;
        let _ = rw.exec("CREATE TABLE items(id INTEGER PRIMARY KEY, name TEXT); INSERT INTO items VALUES(1, 'alpha');")?;
        let jm0 = rw.query("PRAGMA journal_mode")?;
        assert!(matches!(jm0.cell(0, 0), Some(j0) if j0.as_str() == Some("delete".to_string())));
        let _ = rw.query("PRAGMA user_version = 19")?;
        // Verify `write_tsv` also supports `PRAGMA` with headers.
        let tsv_fd = match fs::open_mode_os(&tsv_path, OpenHow::Truncate, 384) {
            Ok(v) => v,
            Err(IoError { .. }) => return Err(Error::Io.into()),
        };
        let raw_fd = tsv_fd.raw;
        let out_res = rw.write_tsv("PRAGMA table_info(items)", true, raw_fd);
        close_quiet(Fd { raw: raw_fd });
        let tsv_out = match out_res {
            Ok(o) => o,
            Err(e) => return Err(e.into()),
        };
        assert_eq!(tsv_out.rows, 2);
        let tsv_text = fs::read_text(&tsv_path).map_err(|_| Error::Io)?;
        assert!(tsv_text.starts_with("cid\tname\ttype\tnotnull\tdflt_value\tpk\n0\tid\tINTEGER\t0\t\t1\n1\tname\tTEXT\t0\t\t0\n"));
    }
    // Read-only `Database.open` allows read-only and connection-local PRAGMAs, and refuses
    // on-disk mutating PRAGMAs (`user_version = ...`, `application_id = ...`, `journal_mode = WAL`).
    {
        let ro = Database::open(&db_path)?;
        let mut ro_scope = Scoped::new(ro, Database::close);
        let ro = &mut *ro_scope;
        let uv = ro.query("PRAGMA user_version")?;
        assert!(matches!(uv.cell(0, 0), Some(uvv) if uvv.as_i64() == Some(19)));
        let jm = ro.query("PRAGMA journal_mode")?;
        assert!(matches!(jm.cell(0, 0), Some(jmv) if jmv.as_str() == Some("delete".to_string())));
        let ps = ro.query("PRAGMA page_size")?;
        assert!(matches!(ps.cell(0, 0), Some(psv) if psv.as_i64() == Some(4096)));
        let ic = ro.query("PRAGMA integrity_check")?;
        assert!(matches!(ic.cell(0, 0), Some(icv) if icv.as_str() == Some("ok".to_string())));
        let ti = ro.query_params("PRAGMA table_info(items)", &[])?;
        assert_eq!(ti.len(), 2);
        // Connection-local foreign_keys toggle is allowed on read-only connection.
        let _ = ro.query("PRAGMA foreign_keys = ON")?;
        let fk = ro.query("PRAGMA foreign_keys")?;
        assert!(matches!(fk.cell(0, 0), Some(fkv) if fkv.as_i64() == Some(1)));
        // Mutating on-disk header/journal PRAGMAs fail with `Error.Transaction` on a read-only handle.
        assert!(matches!(
            ro.query("PRAGMA user_version = 99"),
            Err(Error::Transaction)
        ));
        assert!(matches!(
            ro.query("PRAGMA application_id = 7"),
            Err(Error::Transaction)
        ));
        assert!(matches!(
            ro.query("PRAGMA journal_mode = WAL"),
            Err(Error::Transaction)
        ));
        let uv_after = ro.query("PRAGMA user_version")?;
        assert!(matches!(uv_after.cell(0, 0), Some(uva) if uva.as_i64() == Some(19)));
    }
    // Switching to WAL via `Database.query("PRAGMA journal_mode = WAL")` on a writer returns `"wal"`.
    {
        let rw2 = Database::open_rw(&db_path)?;
        let mut rw2_scope = Scoped::new(rw2, Database::close);
        let rw2 = &mut *rw2_scope;
        let wal_rs = rw2.query("PRAGMA journal_mode = WAL")?;
        assert_eq!(wal_rs.len(), 1);
        assert!(matches!(wal_rs.cell(0, 0), Some(wv) if wv.as_str() == Some("wal".to_string())));
        // Invalid PRAGMAs, parameter arity mismatches, multi-statement SQL, and non-query DML/DDL
        // are all rejected cleanly.
        assert!(matches!(
            rw2.query("PRAGMA no_such_pragma"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            rw2.query("PRAGMA temp.user_version"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(rw2.query("PRAGMA"), Err(Error::Sql(..))));
        assert!(matches!(rw2.query("PRAGMA = 1"), Err(Error::Sql(..))));
        assert!(matches!(
            rw2.query("PRAGMA table_info()"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            rw2.query("PRAGMA user_version = SELECT"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            rw2.query_params("PRAGMA table_info(items)", &[OwnedVal::Int(1)]),
            Err(Error::Usage)
        ));
        assert!(matches!(
            rw2.query_params("PRAGMA user_version = ?", &[OwnedVal::Int(5)]),
            Err(Error::Usage)
        ));
        assert!(matches!(
            rw2.query("PRAGMA user_version; SELECT 1"),
            Err(Error::Usage)
        ));
        assert!(matches!(
            rw2.query("PRAGMA user_version; PRAGMA page_size"),
            Err(Error::Usage)
        ));
        assert!(matches!(
            rw2.query("INSERT INTO items VALUES(2, 'beta')"),
            Err(Error::Sql(0))
        ));
        assert!(matches!(
            rw2.query("UPDATE items SET name = 'gamma' WHERE id = 1"),
            Err(Error::Sql(0))
        ));
        assert!(matches!(
            rw2.query("DELETE FROM items WHERE id = 1"),
            Err(Error::Sql(0))
        ));
        assert!(matches!(
            rw2.query("CREATE TABLE extra(x INT)"),
            Err(Error::Sql(0))
        ));
        assert!(matches!(rw2.query("BEGIN"), Err(Error::Sql(0))));
        Ok(())
    }
}
