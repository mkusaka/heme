use super::*;

pub fn seek_image() -> Result<Vec<u8>, Error> {
    let mut db = numbered_pages(8)?;
    // Two adjacent table cells with rowids 1,2 and integer constants 1,0.
    let head = *b"\x0d\x00\x00\x00\x02\x01\xf8\x00\x01\xf8\x01\xfc";
    let cells = *b"\x02\x01\x02\x09\x02\x02\x02\x08";
    for i in 0..head.len() as u64 {
        db[(512 + i) as usize] = head[i as usize];
    }
    for i in 0..cells.len() as u64 {
        db[(1016 + i) as usize] = cells[i as usize];
    }
    Ok(db)
}

#[test]
fn borrowed_seek_rejects_overlapping_pointers_nonmonotone_keys_and_cyclic_freeblocks_before_publishing_a_proof()
-> TestResult {
    {
        let _fs = MemRoot::new();

        for damage in 0u64..3 {
            let mut db = seek_image()?;
            if damage == 0 {
                db[523] = 248;
            }
            if damage == 1 {
                db[1017] = 3;
            }
            if damage == 2 {
                h_put_be16(&mut db, 517, 496);
                h_put_be16(&mut db, 513, 500);
                h_put_be16(&mut db, 1012, 500);
                h_put_be16(&mut db, 1014, 4);
            }
            fs::write("/bad", &db)?;
            let p = test_pager("/bad", 4)?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            for &key in [1i64, 2].iter() {
                assert!(
                    (match 'try_1: {
                        let _ = match seek_borrowed_rowid(p, 2, key) {
                            Ok(v) => v,
                            Err(e) => break 'try_1 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(e) => matches!(e, Error::Corrupt),
                    })
                );
            }
        }
        Ok(())
    }
}

#[test]
fn stack_decoder_matches_record_prefix_on_unprojected_trailing_fields_and_validates_projected_bounds()
-> TestResult {
    for &reserved in [10u8, 11].iter() {
        let row = [3u8, 9, reserved];
        assert!(
            matches!(decode_local_col(&row, 0, Affinity::Integer, Val::Null)?, Val::Int(v) if v == 1)
        );
        assert!(
            (match 'try_2: {
                let _ = match decode_local_col(&row, 1, Affinity::Integer, Val::Null) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Unsupported),
            })
        );
    }
    assert!(
        (match 'try_3: {
            let _ = match decode_local_col(b"\x02\x01", 0, Affinity::Integer, Val::Null) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    assert!(
        (match 'try_4: {
            let _ = match decode_local_col(b"\x02\x09\x00", 0, Affinity::Integer, Val::Null) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    assert!(
        (match 'try_5: {
            let _ = match decode_local_col(b"\x02\x80\x01", 0, Affinity::Integer, Val::Null) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Truncated),
        })
    );
    Ok(())
}

#[test]
fn borrowed_seek_rejects_interior_child_page_1_on_right_first_cell_and_interpolated_descents()
-> TestResult {
    {
        let _fs = MemRoot::new();

        // Page 2 = interior table page with 3 separators (keys 10, 20, 30), all children = 1 (corrupt!).
        let mut db = numbered_pages(8)?;
        // Header: kind 0x05, free 0, count 3, cell_start 496 (0x01f0), frag 0, right_child 1, ptrs 496, 501, 506
        let ihdr = *b"\x05\x00\x00\x00\x03\x01\xf0\x00\x00\x00\x00\x01\x01\xf0\x01\xf5\x01\xfa";
        for i in 0..ihdr.len() as u64 {
            db[(512 + i) as usize] = ihdr[i as usize];
        }
        let icells = *b"\x00\x00\x00\x01\x0a\x00\x00\x00\x01\x14\x00\x00\x00\x01\x1e";
        for i in 0..icells.len() as u64 {
            db[(512 + 496 + i) as usize] = icells[i as usize];
        }
        fs::write("/bad_tree", &db)?;
        let p = test_pager("/bad_tree", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        // First-cell (5 <= 10), interpolated middle (15 in (10,20]), and right-child (40 > 30) all reject child page 1.
        for &key in [5i64, 15, 40].iter() {
            assert!(
                (match 'try_6: {
                    let _ = match seek_local_rowid(p, 2, key) {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::Corrupt),
                })
            );
        }
        Ok(())
    }
}

#[test]
fn stack_decoder_uses_alter_defaults_only_for_absent_fields_and_applies_real_affinity_to_signed_integer_serials()
-> TestResult {
    let old = *b"\x03\x00\x02\xff\x7f";
    assert!(matches!(
        decode_local_col(&old, 0, Affinity::Integer, Val::Int(42))?,
        Val::Null
    ));
    assert!(
        matches!(decode_local_col(&old, 1, Affinity::Real, Val::Null)?, Val::Real(v) if v == -129.0)
    );
    assert!(
        matches!(decode_local_col(&old, 2, Affinity::Integer, Val::Int(42))?, Val::Int(n) if n == 42)
    );
    Ok(())
}

#[test]
fn borrowed_leaf_expires_on_eviction_and_slot_reuse_even_when_the_same_row_comes_back() -> TestResult
{
    {
        let _fs = MemRoot::new();

        fs::write("/db", &seek_image()?)?;
        let p = test_pager("/db", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let Some(old) = seek_borrowed_rowid(p, 2, 1)? else {
            return Err(Error::Corrupt.into());
        };
        let Some(row) = local_record(p, old)? else {
            return Err(Error::Corrupt.into());
        };
        assert!(
            matches!(decode_local_col(row, 0, Affinity::Integer, Val::Null)?, Val::Int(n) if n == 1)
        );
        evict(p, old.ticket.slot)?;
        let Some(fresh) = seek_borrowed_rowid(p, 2, 2)? else {
            return Err(Error::Corrupt.into());
        };
        assert!(fresh.ticket.slot == old.ticket.slot);
        assert!(
            (match 'try_7: {
                let _ = match local_record(p, old) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Corrupt),
            })
        );
        assert!(matches!(local_record(p, fresh)?, Some(_)));
        assert!(matches!(seek_local_rowid(p, 2, 3)?, LocalRow::Missing));
        let LocalRow::Local(payload) = seek_local_rowid(p, 2, 2)? else {
            return Err(Error::Corrupt.into());
        };
        assert!(
            matches!(decode_local_col(payload, 0, Affinity::Integer, Val::Null)?, Val::Int(v) if v == 0)
        );
        Ok(())
    }
}

#[test]
fn patch_page_retires_the_layout_and_borrowed_record_before_a_private_page_is_read_again()
-> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/db", &seek_image()?)?;
        let p = test_pager("/db", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let t = fetch(p, pg(2), VisibilityAt::Current, ReadHint::Seek)?;
        p.phase = Phase::Editing;
        p.edits.live = Some(p.snap.head);
        p.proof = Proof::Closed(p.lease.id, p.snap.id);
        let version = VersionId { raw: 1 };
        let copy = fork_frame(p, t, version)?;
        assert_eq!(seek_layout(&mut p.pool, copy)?.header.count, 2);
        assert!(matches!(proven_layout(&p.pool, copy.tag), None));
        patch_page(
            p,
            WriteTicket {
                frame: copy,
                version,
            },
            Patch::Fill(11, 1, 248),
        )?;
        let Some(updated) = resident(&p.pool, copy.tag) else {
            return Err(Error::Corrupt.into());
        };
        assert!(stale_ticket(p, copy));
        assert!(
            matches!(p.pool.frames[updated.slot.raw as usize], Some(f) if matches!(f.layout, LayoutProof::Unchecked))
        );
        assert!(
            (match 'try_8: {
                let _ = match seek_layout(&mut p.pool, updated) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Corrupt),
            })
        );
        Ok(())
    }
}

#[test]
fn sparse_rowids_include_both_i64_endpoints_and_overflow_hands_the_owned_leaf_to_the_existing_reader()
-> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/db", &test_bytes(&FIXTURE_BASIC))?;
        let p = test_pager("/db", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let schema = load_schema(p)?;
        let root = schema.tables[0].root;
        for &key in [i64::MIN, -3, 1, 2, 8, 9, i64::MAX].iter() {
            let Some(hit) = seek_borrowed_rowid(p, root, key)? else {
                return Err(Error::Corrupt.into());
            };
            assert_eq!(hit.cell.rowid, key);
        }
        assert!(matches!(seek_borrowed_rowid(p, root, 0)?, None));
        let LocalRow::Overflow(hit) = seek_local_rowid(p, root, 7)? else {
            return Err(Error::Corrupt.into());
        };
        assert!(matches!(local_record(p, hit)?, None));
        let mut q = parse_select("SELECT length(b) FROM t")?;
        let mut page = Bytes::new();
        page.extend_from_slice(page_view(p, hit.ticket)?);
        let mut bytes = Bytes::new();
        let mut rec = Rec {
            types: Vec::new(),
            offs: Vec::new(),
            body: 0,
        };
        let tbl = &schema.tables[0];
        let tref = TableRef {
            cols: &tbl.cols,
            root: tbl.root,
            without_rowid: tbl.without_rowid,
            rowid_alias: tbl.rowid_alias,
            generated: None,
        };
        bind_query(&mut q, tref)?;
        q.resident = resident_slots(&q, tref);
        let tail = load_row(
            p,
            &page[..usable(p) as usize],
            hit.cell,
            &q,
            &mut rec,
            &mut bytes,
        )?;
        assert!(
            tail.over && matches!(rec_val(&bytes, &rec, 1)?, Val::Text { len, .. } if len == 2000)
        );
        Ok(())
    }
}

#[test]
fn a_cached_main_leaf_cannot_hide_a_poisoned_pager_or_consume_a_wrapping_request_counter()
-> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/db", &seek_image()?)?;
        let p = test_pager("/db", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        assert!(matches!(seek_borrowed_rowid(p, 2, 1)?, Some(_)));
        p.requests = u64::MAX;
        assert!(
            (match 'try_9: {
                let _ = match seek_borrowed_rowid(p, 2, 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::ResourceLimit),
            })
        );
        p.phase = Phase::Poisoned;
        assert!(
            (match 'try_10: {
                let _ = match seek_borrowed_rowid(p, 2, 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Io),
            })
        );
        Ok(())
    }
}

#[test]
fn a_committed_leaf_keeps_its_proof_across_eviction_while_a_new_main_generation_is_proven_again()
-> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/db", &seek_image()?)?;
        let p = test_pager("/db", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let Some(first) = seek_borrowed_rowid(p, 2, 1)? else {
            return Err(Error::Corrupt.into());
        };
        let tag = first.ticket.tag;
        let Some(known) = proven_layout(&p.pool, tag) else {
            return Err(Error::Corrupt.into());
        };
        assert!(known.header.count == 2 && known.low == 1 && known.high == 2);
        evict(p, first.ticket.slot)?;
        assert!(
            matches!(resident(&p.pool, tag), None)
                && matches!(proven_layout(&p.pool, tag), Some(_))
        );
        let Some(again) = seek_borrowed_rowid(p, 2, 2)? else {
            return Err(Error::Corrupt.into());
        };
        assert!(again.ticket.tag == tag && stale_ticket(p, first.ticket));
        assert!(
            (if let Some(f) = p.pool.frames[again.ticket.slot.raw as usize]
                && let LayoutProof::Table(_, l) = f.layout
                && l == known
            {
                true
            } else {
                false
            })
        );
        // Nonmonotone keys under a later main epoch: that tag has no proof.
        let fd = fs::open("/db", OpenHow::ReadWrite)?;
        let _fd_guard = Scoped::new(fd, close_quiet);
        write_exact(fd, 1017, b"\x03")?;
        p.snap.main_epoch = tick(&mut p.clock)?;
        let next = Tag {
            page: tag.page,
            version: VersionKey::Main(p.snap.main_epoch),
        };
        for &key in [1i64, 2].iter() {
            assert!(
                (match 'try_11: {
                    let _ = match seek_borrowed_rowid(p, 2, key) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::Corrupt),
                })
            );
        }
        assert!(
            matches!(proven_layout(&p.pool, next), None)
                && matches!(proven_layout(&p.pool, tag), Some(_))
        );
        let Some(old) = resident(&p.pool, tag) else {
            return Err(Error::Corrupt.into());
        };
        assert!(seek_layout(&mut p.pool, old)? == known);
        Ok(())
    }
}

pub fn ix_rows(db: &mut Database, sql: &str, params: &[OwnedVal]) -> Result<Str, Error> {
    fs_prepared(db, sql, params)
}

pub fn ix_exec_param(db: &mut Database, sql: &str, params: &[OwnedVal]) -> Result<(), Error> {
    let mut st = db.prepare(sql)?;
    let run = 'try_12: {
        for i in 0..params.len() as u64 {
            match st.bind((i + 1) as u32, &params[i as usize].clone()) {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
        }
        if (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_12 Err(e),
        }) != StepResult::Done
        {
            break 'try_12 Err(Error::Corrupt);
        }
        Ok(())
    };
    checked_finish(st, db)?;
    if let Err(e) = run {
        return Err(e);
    };
    Ok(())
}

#[test]
fn index_without_rowid_clustered_seek_composite_pk_hints_overflow_and_tiny_pool() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut big = Str::lit("z");
        for _ in 0..600u64 {
            big.push_str("x");
        }
        {
            let db = Database::open_writer("/wr_idx.db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("PRAGMA page_size=512; CREATE TABLE wr1(k TEXT PRIMARY KEY, v INT) WITHOUT ROWID; CREATE TABLE wr_nc(k TEXT COLLATE NOCASE PRIMARY KEY, v INT) WITHOUT ROWID; CREATE TABLE wr_comp(a INT, b TEXT COLLATE NOCASE, c INT, v TEXT, PRIMARY KEY(a ASC, b DESC, c ASC)) WITHOUT ROWID; CREATE INDEX i_wrc ON wr_comp(c); CREATE TABLE wr_desc(k INT PRIMARY KEY DESC, v INT) WITHOUT ROWID;")?;
            let _ = db.exec(&Str::from(format!("BEGIN; INSERT INTO wr1 VALUES('a',1),('b',2),('k001',10),('k002',20),('k003',30),('{big}',99); INSERT INTO wr_nc VALUES('Alpha',1),('beta',2),('Zebra',3),('@tag',4),(x'6162',5),(x'4142',6); INSERT INTO wr_desc VALUES(-10,1),(0,2),(5,3),(10,4),(20,5); COMMIT;")))?;
            for i in 10..90u64 {
                let _ = db.exec(&Str::from(format!("INSERT INTO wr1 VALUES('m{i}', {i})")))?;
            }
            for &a in [1i64, 2].iter() {
                for &b in ["a", "b", "c", "D"].iter() {
                    for &c in [1i64, 2, 3].iter() {
                        let _ = db.exec(&Str::from(format!(
                            "INSERT INTO wr_comp VALUES({a}, '{b}', {c}, '{a}:{b}:{c}')"
                        )))?;
                    }
                }
            }
            // Plan selection: clustered PK is used for eq/range; NOT INDEXED stays PrimaryIndex.
            assert!(matches!(
                db.query("SELECT v FROM wr1 WHERE k = 'k002'")?.outcome.plan,
                Plan::IndexEq
            ));
            assert!(matches!(
                db.query("SELECT v FROM wr1 WHERE k BETWEEN 'k001' AND 'k003'")?
                    .outcome
                    .plan,
                Plan::IndexRange
            ));
            assert!(matches!(
                db.query("SELECT v FROM wr1 NOT INDEXED WHERE k = 'k002'")?
                    .outcome
                    .plan,
                Plan::PrimaryIndex
            ));
            assert!(matches!(
                db.query("SELECT v FROM wr1 INDEXED BY sqlite_autoindex_wr1_1 WHERE k = 'k002'")?
                    .outcome
                    .plan,
                Plan::IndexEq
            ));
            assert!(matches!(
                db.query("SELECT v FROM wr_comp WHERE a = 1 AND b = 'B' AND c = 2")?
                    .outcome
                    .plan,
                Plan::IndexEq
            ));
            assert!(matches!(
                db.query("SELECT v FROM wr_comp WHERE a = 1 AND b BETWEEN 'a' AND 'c'")?
                    .outcome
                    .plan,
                Plan::IndexRange
            ));
            // Parameterized lookups, rebinding across text/null/NaN, and overflow key.
            db.session.pager.fast_paths = false;
            let st_sel = db.prepare("SELECT v FROM wr1 WHERE k = ?1")?;
            assert!(matches!(st_sel.plan.body, PreparedBody::Select(_)));
            checked_finish(st_sel, db)?;
            db.session.pager.fast_paths = true;
            let mut st = db.prepare("SELECT v FROM wr1 WHERE k = ?1")?;
            let run = 'try_13: {
                assert!(matches!(st.plan.body, PreparedBody::Point(_)));
                match st.bind(1, &OwnedVal::Text(own_bytes(b"k002"))) {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                };
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_13 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_13 Err(e),
                        }) == 20
                        && (match st.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_13 Err(e),
                        }) == StepResult::Done
                );
                match st.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                };
                match st.bind(1, &OwnedVal::Text(own_bytes(b"missing"))) {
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
                match st.bind(1, &OwnedVal::Null) {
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
                match st.bind(1, &OwnedVal::Real(0.0 / 0.0)) {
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
                match st.bind(1, &OwnedVal::Text(big.as_bytes().to_vec())) {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                };
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_13 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_13 Err(e),
                        }) == 99
                        && (match st.step(db) {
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
            // Residual filter after clustered full-PK equality still filters non-matching row.
            assert_eq!(
                &*ix_rows(db, "SELECT v FROM wr1 WHERE k = 'k002' AND v = 999", &[])?,
                ""
            );
            assert_eq!(
                &*ix_rows(
                    db,
                    "SELECT v FROM wr_nc WHERE k = ?1",
                    &[OwnedVal::Text(own_bytes(b"ALPHA"))]
                )?,
                "1\n"
            );
            assert_eq!(
                &*ix_rows(db, "SELECT v FROM wr_nc WHERE k LIKE 'a%' ORDER BY v", &[])?,
                "1\n5\n6\n"
            );
            assert_eq!(
                &*ix_rows(
                    db,
                    "SELECT v FROM wr_desc WHERE k BETWEEN 0 AND 10 ORDER BY k",
                    &[]
                )?,
                "2\n3\n4\n"
            );
            assert_eq!(
                &*ix_rows(
                    db,
                    "SELECT v FROM wr_comp WHERE a = ?1 AND b BETWEEN ?2 AND ?3 ORDER BY v",
                    &[
                        OwnedVal::Int(2),
                        OwnedVal::Text(own_bytes(b"a")),
                        OwnedVal::Text(own_bytes(b"c"))
                    ]
                )?,
                &*ix_rows(
                    db,
                    "SELECT v FROM wr_comp NOT INDEXED WHERE a = 2 AND b BETWEEN 'a' AND 'c' ORDER BY v",
                    &[]
                )?
            );
        }
        // Tiny 4-frame pool parity on multi-page WITHOUT ROWID tree.
        for sql in [
            Str::lit("SELECT v FROM wr1 WHERE k = 'm55'"),
            Str::lit("SELECT v FROM wr1 WHERE k BETWEEN 'm20' AND 'm30' ORDER BY v"),
            Str::from(format!("SELECT v FROM wr1 WHERE k = '{big}'")),
        ]
        .iter()
        {
            assert_eq!(
                &*b7_pager_sql("/wr_idx.db", 4, sql)?,
                &*b7_pager_sql("/wr_idx.db", 0, sql)?
            );
        }
        Ok(())
    }
}

#[test]
fn index_composite_narrowing_covers_asc_desc_nulls_scoring_5_columns_and_bound_params() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/comp_idx.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, a INT, b INT, c TEXT COLLATE NOCASE, v TEXT); CREATE INDEX ia ON t(a); CREATE INDEX iabc ON t(a, b, c); CREATE INDEX iabd ON t(a ASC, b DESC); CREATE INDEX iadd ON t(a DESC, b DESC);")?;
        let _ = db.exec("CREATE TABLE t5(id INTEGER PRIMARY KEY, c1 INT, c2 INT, c3 INT, c4 INT, c5 INT); CREATE INDEX i5 ON t5(c1, c2, c3, c4, c5);")?;
        let _ = db.exec("CREATE TABLE tp(id INTEGER PRIMARY KEY, k INT, v INT); CREATE INDEX ip ON tp(k) WHERE v > 0; INSERT INTO tp VALUES(1,1,1),(2,1,0),(3,1,-2),(4,2,5);")?;
        let mut rid = 1i64;
        for &a in [-1i64, 1, 2, 3].iter() {
            for &b in [-1i64, 5, 10, 15, 20].iter() {
                for &c in ["N", "a1", "A2", "b1", "ab_x"].iter() {
                    let av = if a < 0 {
                        Str::lit("NULL")
                    } else {
                        Str::from(format!("{a}"))
                    };
                    let bv = if b < 0 {
                        Str::lit("NULL")
                    } else {
                        Str::from(format!("{b}"))
                    };
                    let cv = if c == "N" {
                        Str::lit("NULL")
                    } else {
                        Str::from(format!("'{c}'"))
                    };
                    let _ = db.exec(&Str::from(format!(
                        "INSERT INTO t VALUES({rid}, {av}, {bv}, {cv}, 'r{rid}')"
                    )))?;
                    rid += 1;
                }
            }
        }
        let _ = db.exec("INSERT INTO t VALUES(900, 1, 10, x'6133', 'blob');")?;
        for i in 1..25i64 {
            let _ = db.exec(&Str::from(format!("INSERT INTO t5 VALUES({i}, {i} % 2, ({i} / 2) % 2, ({i} / 4) % 2, ({i} / 8) % 2, {i})")))?;
        }
        // Scoring prefers iabc (eq + range or 2-eq) over single-column ia even though ia is first.
        fresh_catalog(&mut db.session)?;
        let Some(cat) = &db.session.catalog else {
            return Err(Error::Corrupt.into());
        };
        let s = cat.schema.clone();
        let tbl = &s.tables[0];
        let tref = TableRef {
            cols: &tbl.cols,
            root: tbl.root,
            without_rowid: tbl.without_rowid,
            rowid_alias: tbl.rowid_alias,
            generated: None,
        };
        let mut q_rng = parse_select("SELECT id FROM t WHERE a = 1 AND b BETWEEN 10 AND 15")?;
        bind_query(&mut q_rng, tref)?;
        assert!(
            matches!(choose_index(&s, &q_rng, tref)?, Some(p_rng) if p_rng.root == s.indexes[1].root)
        );
        let mut q_eq2 = parse_select("SELECT id FROM t WHERE a = 1 AND b = 10")?;
        bind_query(&mut q_eq2, tref)?;
        assert!(
            matches!(choose_index(&s, &q_eq2, tref)?, Some(p_eq2) if p_eq2.root == s.indexes[1].root)
        );
        // Exact parity across hints, ASC/DESC, NULLs, empty bounds, one-sided bounds, missing leading column.
        let preds = [
            "a = 1 AND b = 10",
            "a = 1 AND b BETWEEN 10 AND 15",
            "a = 1 AND b > 5 AND b < 20",
            "a = 1 AND b >= 20 AND b <= 5",
            "a = 1 AND b <= 10",
            "a = 1 AND b >= 15",
            "a = 1 AND b > 5 AND b > 10 AND b < 20 AND b <= 15",
            "a = 1 AND b = 10 AND c LIKE 'a%'",
            "a = 1 AND b = 10 AND c LIKE 'ab%'",
            "a = 1 AND b = 10 AND c = 'A1'",
            "b = 10",
            "a <= 2",
            "a >= 2",
        ];
        for &pred in preds.iter() {
            let base = ix_rows(
                db,
                &Str::from(format!(
                    "SELECT id FROM t NOT INDEXED WHERE {pred} ORDER BY id"
                )),
                &[],
            )?;
            for &hint in [
                "",
                "INDEXED BY iabc",
                "INDEXED BY iabd",
                "INDEXED BY iadd",
                "INDEXED BY ia",
            ]
            .iter()
            {
                assert_eq!(
                    &*ix_rows(
                        db,
                        &Str::from(format!("SELECT id FROM t {hint} WHERE {pred} ORDER BY id")),
                        &[]
                    )?,
                    &*base
                );
            }
        }
        // 5-column composite (4 eq + 1 range).
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t5 WHERE c1 = 1 AND c2 = 0 AND c3 = 1 AND c4 = 0 AND c5 BETWEEN 1 AND 25 ORDER BY id",
                &[]
            )?,
            &*ix_rows(
                db,
                "SELECT id FROM t5 NOT INDEXED WHERE c1 = 1 AND c2 = 0 AND c3 = 1 AND c4 = 0 AND c5 BETWEEN 1 AND 25 ORDER BY id",
                &[]
            )?
        );
        // Parameterized edge cases: repeated param, conflicting bounds, rowid+index, residual filter, projected param, NULLs.
        let st_r = db.prepare("SELECT id FROM t WHERE a = ?1 AND b BETWEEN ?2 AND ?3")?;
        assert!(
            matches!(&st_r.plan.body, PreparedBody::Select(pl) if matches!((&**pl).query.filter, None) && (&**pl).range.count == 1)
        );
        checked_finish(st_r, db)?;
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE a = ?1 AND b = ?1 ORDER BY id",
                &[OwnedVal::Int(1)]
            )?,
            ""
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE a = ?1 AND a = ?2 ORDER BY id",
                &[OwnedVal::Int(1), OwnedVal::Int(2)]
            )?,
            ""
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE a = ?1 AND a = 1 ORDER BY id",
                &[OwnedVal::Int(2)]
            )?,
            ""
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE a = ?1 AND b BETWEEN ?2 AND ?3 ORDER BY id",
                &[OwnedVal::Int(1), OwnedVal::Null, OwnedVal::Int(15)]
            )?,
            ""
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE a = ?1 AND b BETWEEN ?2 AND ?3 ORDER BY id",
                &[OwnedVal::Int(1), OwnedVal::Int(10), OwnedVal::Null]
            )?,
            ""
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE a = ?1 AND b BETWEEN ?2 AND ?3 ORDER BY id",
                &[OwnedVal::Null, OwnedVal::Int(10), OwnedVal::Int(15)]
            )?,
            ""
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE a = ?1 AND b = 10 AND c LIKE 'a%' ORDER BY id",
                &[OwnedVal::Int(1)]
            )?,
            &*ix_rows(
                db,
                "SELECT id FROM t NOT INDEXED WHERE a = 1 AND b = 10 AND c LIKE 'a%' ORDER BY id",
                &[]
            )?
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE id >= ?1 AND id <= ?2 AND a = ?3 ORDER BY id",
                &[OwnedVal::Int(1), OwnedVal::Int(1), OwnedVal::Int(1)]
            )?,
            ""
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE a BETWEEN ?1 AND ?2 AND a > ?3 ORDER BY id",
                &[OwnedVal::Int(1), OwnedVal::Int(3), OwnedVal::Int(2)]
            )?,
            &*ix_rows(
                db,
                "SELECT id FROM t NOT INDEXED WHERE a BETWEEN 1 AND 3 AND a > 2 ORDER BY id",
                &[]
            )?
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT ?2, id FROM t WHERE a = ?1 AND b = 10 AND c = 'a1' ORDER BY id",
                &[OwnedVal::Int(1), OwnedVal::Text(own_bytes(b"tag"))]
            )?,
            &*ix_rows(
                db,
                "SELECT 'tag', id FROM t NOT INDEXED WHERE a = 1 AND b = 10 AND c = 'a1' ORDER BY id",
                &[]
            )?
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE a = ?1 AND v = 'r40' ORDER BY id",
                &[OwnedVal::Int(2)]
            )?,
            &*ix_rows(
                db,
                "SELECT id FROM t NOT INDEXED WHERE a = 2 AND v = 'r40' ORDER BY id",
                &[]
            )?
        );
        // Partial index must never drop excluded rows.
        assert_eq!(
            &*ix_rows(db, "SELECT id FROM tp WHERE k = 1 ORDER BY id", &[])?,
            "1\n2\n3\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM tp WHERE k = ?1 ORDER BY id",
                &[OwnedVal::Int(1)]
            )?,
            "1\n2\n3\n"
        );
        Ok(())
    }
}

#[test]
fn index_like_prefix_narrowing_covers_ascii_1_127_utf_8_blobs_desc_concat_bounds_and_concurrency()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/like_idx.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA page_size=512; CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT COLLATE NOCASE); CREATE INDEX i_asc ON t(x); CREATE INDEX i_desc ON t(x DESC); CREATE TABLE tb(id INTEGER PRIMARY KEY, x TEXT); CREATE INDEX ib ON tb(x); CREATE TABLE ti(id INTEGER PRIMARY KEY, x INT); CREATE INDEX ii ON ti(x COLLATE NOCASE); CREATE TABLE tr(id INTEGER PRIMARY KEY, x TEXT COLLATE RTRIM); CREATE INDEX ir ON tr(x);")?;
        let _ = db.exec("BEGIN;")?;
        let mut rid = 1i64;
        for c in 1u8..0x80 {
            ix_exec_param(
                db,
                "INSERT INTO t VALUES(?1, ?2)",
                &[OwnedVal::Int(rid), OwnedVal::Text(vec![c])],
            )?;
            rid += 1;
            ix_exec_param(
                db,
                "INSERT INTO t VALUES(?1, ?2)",
                &[OwnedVal::Int(rid), OwnedVal::Text(vec![c, 0x41])],
            )?;
            rid += 1;
            ix_exec_param(
                db,
                "INSERT INTO t VALUES(?1, ?2)",
                &[OwnedVal::Int(rid), OwnedVal::Text(vec![c, 0x7f])],
            )?;
            rid += 1;
        }
        for extra in [
            OwnedVal::Text(Vec::new()),
            OwnedVal::Text(vec![0]),
            OwnedVal::Text(vec![0x61, 0, 0x62]),
            OwnedVal::Text("é".as_bytes().to_vec()),
            OwnedVal::Text("É".as_bytes().to_vec()),
            OwnedVal::Text("café".as_bytes().to_vec()),
            OwnedVal::Text("prefix042_mid_xyz".as_bytes().to_vec()),
            OwnedVal::Text("PREFIX042_end".as_bytes().to_vec()),
            OwnedVal::Text("prefix043".as_bytes().to_vec()),
            OwnedVal::Blob(own_bytes(b"a")),
            OwnedVal::Blob(own_bytes(b"ab")),
            OwnedVal::Blob(own_bytes(b"AB")),
            OwnedVal::Blob(own_bytes(b"[")),
            OwnedVal::Blob(own_bytes(b"z")),
            OwnedVal::Blob(own_bytes(b"Z")),
            OwnedVal::Blob(own_bytes(b"prefix042_b")),
            OwnedVal::Blob(vec![0xc2, 0x61]),
            OwnedVal::Null,
            OwnedVal::Int(123),
            OwnedVal::Real(12.5),
        ]
        .iter()
        {
            ix_exec_param(
                db,
                "INSERT INTO t VALUES(?1, ?2)",
                &[OwnedVal::Int(rid), extra.clone()],
            )?;
            rid += 1;
        }
        let _ = db.exec("INSERT INTO tb VALUES(1,'alpha'),(2,'ALPHA'),(3,'beta'); INSERT INTO ti VALUES(1,1),(2,12),(3,20),(4,'12x'); INSERT INTO tr VALUES(1,'a'),(2,'a '),(3,'ab'),(4,'b'); COMMIT;")?;
        // Verify plan eligibility.
        assert!(matches!(
            db.query("SELECT id FROM t WHERE x LIKE 'prefix042%'")?
                .outcome
                .plan,
            Plan::IndexRange
        ));
        assert!(matches!(
            db.query("SELECT id FROM t WHERE x LIKE 'prefix042%xyz%'")?
                .outcome
                .plan,
            Plan::IndexRange
        ));
        assert!(matches!(
            db.query("SELECT id FROM t WHERE x LIKE '%'")?.outcome.plan,
            Plan::TableScan
        ));
        assert!(matches!(
            db.query("SELECT id FROM t WHERE x LIKE '_a'")?.outcome.plan,
            Plan::TableScan
        ));
        assert!(matches!(
            db.query("SELECT id FROM t WHERE x LIKE 'a!%' ESCAPE '!'")?
                .outcome
                .plan,
            Plan::TableScan
        ));
        assert!(matches!(
            db.query("SELECT id FROM t WHERE x NOT LIKE 'a%'")?
                .outcome
                .plan,
            Plan::TableScan
        ));
        assert!(matches!(
            db.query("SELECT id FROM tb WHERE x LIKE 'a%'")?
                .outcome
                .plan,
            Plan::TableScan
        ));
        assert!(matches!(
            db.query("SELECT id FROM ti WHERE x LIKE '1%'")?
                .outcome
                .plan,
            Plan::TableScan
        ));
        // Every ASCII byte 0x01..0x7f (including @, A, Z, [, `, a, z, {, ~, 0x7f) matches NOT INDEXED on ASC & DESC.
        for c in 1u8..0x80 {
            if c == b'%' || c == b'_' {
                continue;
            }
            let pat = OwnedVal::Text(vec![c, b'%']);
            let expected = ix_rows(
                db,
                "SELECT id FROM t NOT INDEXED WHERE x LIKE ?1 ORDER BY id",
                &[pat.clone()],
            )?;
            assert_eq!(
                &*ix_rows(
                    db,
                    "SELECT id FROM t INDEXED BY i_asc WHERE x LIKE ?1 ORDER BY id",
                    &[pat.clone()]
                )?,
                &*expected
            );
            assert_eq!(
                &*ix_rows(
                    db,
                    "SELECT id FROM t INDEXED BY i_desc WHERE x LIKE ?1 ORDER BY id",
                    &[pat.clone()]
                )?,
                &*expected
            );
            assert_eq!(
                &*ix_rows(db, "SELECT id FROM t WHERE x LIKE ?1 ORDER BY id", &[pat])?,
                &*expected
            );
        }
        // Combined LIKE + range + UTF-8 + non-TEXT affinity.
        for &sql in [
            "SELECT id FROM t WHERE x LIKE 'a%' AND x >= 'ab'",
            "SELECT id FROM t WHERE x LIKE 'a%' AND x <= 'ab'",
            "SELECT id FROM t WHERE x LIKE 'a%' AND x > 'b'",
            "SELECT id FROM t WHERE x LIKE 'a%' AND x = 'ab'",
            "SELECT id FROM t WHERE x LIKE 'prefix042%xyz%'",
            "SELECT id FROM t WHERE x LIKE 'é%'",
            "SELECT id FROM t WHERE x LIKE 'café%'",
            "SELECT id FROM t WHERE x LIKE '1%'",
        ]
        .iter()
        {
            let ref_sql = sql.replace("FROM t WHERE", "FROM t NOT INDEXED WHERE");
            assert_eq!(
                &*ix_rows(db, &Str::from(format!("{sql} ORDER BY id")), &[])?,
                &*ix_rows(db, &Str::from(format!("{ref_sql} ORDER BY id")), &[])?
            );
            let desc_sql = sql.replace("FROM t WHERE", "FROM t INDEXED BY i_desc WHERE");
            assert_eq!(
                &*ix_rows(db, &Str::from(format!("{desc_sql} ORDER BY id")), &[])?,
                &*ix_rows(db, &Str::from(format!("{ref_sql} ORDER BY id")), &[])?
            );
        }
        assert_eq!(
            &*ix_rows(db, "SELECT id FROM ti WHERE x LIKE '1%' ORDER BY id", &[])?,
            "1\n2\n4\n"
        );
        // Concat bounds in BETWEEN and binary comparisons (BINARY, NOCASE, RTRIM, DESC).
        assert!(matches!(
            db.query("SELECT id FROM t WHERE x BETWEEN 'prefix' AND ('prefix' || '~')")?
                .outcome
                .plan,
            Plan::IndexRange
        ));
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE x BETWEEN ?1 AND (?1 || '~') ORDER BY id",
                &[OwnedVal::Text(own_bytes(b"prefix"))]
            )?,
            &*ix_rows(
                db,
                "SELECT id FROM t NOT INDEXED WHERE x BETWEEN 'prefix' AND 'prefix~' ORDER BY id",
                &[]
            )?
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t INDEXED BY i_desc WHERE x BETWEEN ?1 AND (?1 || '~') ORDER BY id",
                &[OwnedVal::Text(own_bytes(b"prefix"))]
            )?,
            &*ix_rows(
                db,
                "SELECT id FROM t NOT INDEXED WHERE x BETWEEN 'prefix' AND 'prefix~' ORDER BY id",
                &[]
            )?
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE (?1 || '043') >= x AND x >= ?1 ORDER BY id",
                &[OwnedVal::Text(own_bytes(b"prefix"))]
            )?,
            &*ix_rows(
                db,
                "SELECT id FROM t NOT INDEXED WHERE x BETWEEN 'prefix' AND 'prefix043' ORDER BY id",
                &[]
            )?
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM tr WHERE x BETWEEN 'a' AND ('a' || '  ') ORDER BY id",
                &[]
            )?,
            "1\n2\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE x BETWEEN 'a' AND ('a' || NULL) ORDER BY id",
                &[]
            )?,
            ""
        );
        // Concurrent mutation while stepping a borrowed 2-phase LIKE scan.
        let mut st = db.prepare("SELECT id FROM t INDEXED BY i_asc WHERE x LIKE 'prefix042%'")?;
        let mut seen = 0i64;
        let run = 'try_14: {
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                }) == StepResult::Row
            );
            seen += 1;
            for k in 5000..5030i64 {
                let _ = match db.exec(&Str::from(format!(
                    "INSERT INTO t VALUES({k}, 'zzzz_pad_{k}')"
                ))) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                };
            }
            while (match st.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            }) == StepResult::Row
            {
                seen += 1;
            }
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        assert_eq!(seen, 3);
        Ok(())
    }
}

#[test]
fn index_between_with_parenthesized_scalar_concat_collate_null_and_row_value_bounds() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/btw_paren.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT COLLATE NOCASE); CREATE INDEX ix ON t(x); INSERT INTO t VALUES(1,'pre'),(2,'prefix'),(3,'prefix042'),(4,'prefix~'),(5,'prefix~~'),(6,'z'),(7,NULL),(8,'a'),(9,'a '),(10,'ab'); CREATE TABLE tn(id INTEGER PRIMARY KEY, n INT); CREATE INDEX inx ON tn(n); INSERT INTO tn VALUES(1,1),(2,2),(3,3),(4,4),(5,NULL); CREATE TABLE tr(id INTEGER PRIMARY KEY, a INT, b TEXT); INSERT INTO tr VALUES(1,1,'a'),(2,1,'b'),(3,1,'c'),(4,2,'a'),(5,3,'z');")?;
        // Parenthesized and unparenthesized concat bounds keep IndexRange narrowing.
        assert!(matches!(
            db.query("SELECT id FROM t WHERE x BETWEEN 'prefix' AND ('prefix' || '~')")?
                .outcome
                .plan,
            Plan::IndexRange
        ));
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE x BETWEEN 'prefix' AND ('prefix' || '~') ORDER BY id",
                &[]
            )?,
            "2\n3\n4\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE x BETWEEN 'prefix' AND 'prefix' || '~' ORDER BY id",
                &[]
            )?,
            "2\n3\n4\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE (x) BETWEEN ('pre' || 'fix') AND (('prefix' || '~')) ORDER BY id",
                &[]
            )?,
            "2\n3\n4\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE x BETWEEN 'prefix' AND ('pre' || 'fix' || '~') ORDER BY id",
                &[]
            )?,
            "2\n3\n4\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE x BETWEEN ?1 AND (?1 || '~') ORDER BY id",
                &[OwnedVal::Text(own_bytes(b"prefix"))]
            )?,
            "2\n3\n4\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE x BETWEEN 'a' AND ('a' || NULL) ORDER BY id",
                &[]
            )?,
            ""
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE x BETWEEN ('a' || NULL) AND 'z' ORDER BY id",
                &[]
            )?,
            ""
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE x NOT BETWEEN 'prefix' AND ('prefix' || '~') ORDER BY id",
                &[]
            )?,
            "1\n5\n6\n8\n9\n10\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE x BETWEEN 'prefix' AND ('prefix' || (0 + 42)) ORDER BY id",
                &[]
            )?,
            "2\n3\n"
        );
        // Parenthesized arithmetic, precedence with || / + / AND / OR, COLLATE, and NULL.
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM tn WHERE n BETWEEN 1 AND (1 + 2) ORDER BY id",
                &[]
            )?,
            "1\n2\n3\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM tn WHERE n NOT BETWEEN 1 AND (1 + 2) ORDER BY id",
                &[]
            )?,
            "4\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM tn WHERE n BETWEEN (0 + 1) AND (1 + 2) AND n > 1 ORDER BY id",
                &[]
            )?,
            "2\n3\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM tn WHERE n BETWEEN 1 AND (1 + 1) OR n = 4 ORDER BY id",
                &[]
            )?,
            "1\n2\n4\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE x BETWEEN 'A' COLLATE BINARY AND ('b' || 'c') ORDER BY id",
                &[]
            )?,
            "8\n9\n10\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE x BETWEEN 'a' COLLATE NOCASE AND ('a' || 'b') ORDER BY id",
                &[]
            )?,
            "8\n9\n10\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT (2 BETWEEN 1 AND 1 + 2), (2 BETWEEN 0 AND 2 = 2), ((2 BETWEEN 0 AND 2) = 1), (1 BETWEEN 0 AND 1 AND 0), (1 BETWEEN 0 AND 1 OR 0)",
                &[]
            )?,
            "1\t0\t1\t0\t1\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT ('B' BETWEEN 'a' COLLATE NOCASE AND ('b' || 'c')), ('B' BETWEEN ('a' || '') COLLATE BINARY AND ('b' || 'c')), ('a' BETWEEN ('a' || '') COLLATE NOCASE AND ('A' || '~')), ('B' BETWEEN 'a' AND ('b' || '~') COLLATE NOCASE)",
                &[]
            )?,
            "1\t0\t0\t0\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT COALESCE(NULL BETWEEN 'a' AND ('a' || 'b'), -1), COALESCE('a' BETWEEN 'a' AND ('a' || NULL), -1), ('b' NOT BETWEEN 'c' AND ('a' || NULL))",
                &[]
            )?,
            "-1\t-1\t1\n"
        );
        // Row-value BETWEEN remains intact alongside parenthesized concat elements.
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT (1, 2) BETWEEN (1, 2) AND (3, 4), (1, 2) BETWEEN (1, 3) AND (3, 4), (1, 2) NOT BETWEEN (1, 3) AND (3, 4)",
                &[]
            )?,
            "1\t0\t1\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM tr WHERE (a, b) BETWEEN (1, ('a' || '')) AND (1, ('b' || '~')) ORDER BY id",
                &[]
            )?,
            "1\n2\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM tr WHERE (a, b) NOT BETWEEN (1, 'b') AND (2, ('a' || '')) ORDER BY id",
                &[]
            )?,
            "1\n5\n"
        );
        // Fallible and unbounded concat bounds remain fail-closed with Unsupported.
        assert!(matches!(
            db.query("SELECT id FROM t WHERE x BETWEEN 'a' AND ('a' || json('!'))"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.query("SELECT id FROM t WHERE x BETWEEN 'a' COLLATE NOCASE AND ('a' || json('!'))"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.query("SELECT id FROM t WHERE x BETWEEN 'a' AND (x || '~')"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.query("SELECT id FROM t WHERE x BETWEEN 'a' AND (zeroblob(100000000) || '~')"),
            Err(Error::Unsupported)
        ));
        Ok(())
    }
}

#[test]
fn index_between_concat_enforces_shared_per_row_scratch_budget_and_clause_boundaries() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/btw_budget.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT COLLATE NOCASE); CREATE INDEX ix ON t(x); INSERT INTO t VALUES(1,'pre'),(2,'prefix'),(3,'prefix042'),(4,'prefix~'),(5,'prefix~~'),(6,'z'),(7,NULL),(8,'a'),(9,'a '),(10,'ab'); CREATE TABLE tr(id INTEGER PRIMARY KEY, a INT, b TEXT); INSERT INTO tr VALUES(1,1,'a'),(2,1,'b'),(3,2,'c'); CREATE TABLE tu(id INTEGER PRIMARY KEY, x TEXT COLLATE NOCASE, v INT); CREATE INDEX ixu ON tu(x); INSERT INTO tu VALUES(1,'pre',1),(2,'prefix',2),(3,'prefix~',3),(4,'z',4); CREATE TABLE te(id INTEGER PRIMARY KEY, x TEXT COLLATE NOCASE, v INT); CREATE INDEX ixe ON te(x); CREATE TABLE tv(id INTEGER PRIMARY KEY, x TEXT, g TEXT GENERATED ALWAYS AS (zeroblob(67108864)) VIRTUAL);")?;
        let prefix = OwnedVal::Text(own_bytes(b"prefix"));
        let big5 = OwnedVal::Text(vec![97; 5_242_880]);
        let big8 = OwnedVal::Text(vec![97; 8_388_608]);
        let big10 = OwnedVal::Text(vec![97; 10_485_760]);
        let big16 = OwnedVal::Text(vec![97; 16_777_216]);
        let tiny_a = OwnedVal::Text(own_bytes(b"a"));
        let big8_over = OwnedVal::Text(vec![97; 8_388_609]);
        // Over-budget bound parameter and exact MAX_BUFFERED_RECORD / 4 boundary fail closed at execution.
        assert!(matches!(
            ix_rows(
                db,
                "SELECT id FROM t WHERE x BETWEEN 'a' AND (?1 || ?1)",
                &[big10.clone()]
            ),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            ix_rows(
                db,
                "SELECT id FROM t WHERE x BETWEEN ?1 AND (?1 || '~')",
                &[big16.clone()]
            ),
            Err(Error::Unsupported)
        ));
        // Constant-operand prepared BETWEEN retains its budget check after operand resolution.
        assert!(matches!(
            ix_rows(
                db,
                "SELECT count(*) FROM t WHERE 'a' BETWEEN 'a' AND (?1 || ?1)",
                &[big10.clone()]
            ),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            ix_rows(
                db,
                "SELECT count(*) FROM t WHERE 'a' BETWEEN 'a' AND (?1 || ?1)",
                &[big8_over]
            ),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            ix_rows(
                db,
                "SELECT count(*) FROM t WHERE 'a' BETWEEN 'a' AND (?1 || ?1 || ?1 || ?1)",
                &[big10.clone()]
            ),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            ix_rows(
                db,
                "SELECT count(*) FROM t WHERE 'a' BETWEEN 'a' AND ((?1 || ?1) || (?1 || ?1))",
                &[big10.clone()]
            ),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            ix_rows(
                db,
                "SELECT count(*) FROM tr WHERE (1, 'a') BETWEEN (1, 'a') AND (1, (?1 || ?1))",
                &[big10.clone()]
            ),
            Err(Error::Unsupported)
        ));
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT count(*) FROM t WHERE 'a' BETWEEN 'a' AND (?1 || ?1)",
                &[tiny_a]
            )?,
            "10\n"
        );
        // Nested and sibling budget-reset bypasses and tmp-saturating siblings fail closed.
        assert!(matches!(
            ix_rows(
                db,
                "SELECT id FROM t WHERE x BETWEEN 'a' AND (((?1 || ?1) + 0) || ((?1 || ?1) + 0))",
                &[big5.clone()]
            ),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            ix_rows(
                db,
                "SELECT id FROM t WHERE x BETWEEN 'a' AND (((?1 || ?1) + 0) || ((?1 || ?1) + 0) || ((?1 || ?1) + 0) || ((?1 || ?1) + 0))",
                &[big8]
            ),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            ix_rows(
                db,
                "SELECT id FROM t WHERE x BETWEEN 'a' AND ((?1 || ?1) + (?1 || ?1))",
                &[big5.clone()]
            ),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            ix_rows(
                db,
                "SELECT id FROM t WHERE x BETWEEN 'a' AND ('a' || 'b') AND (?1 || ?1) IS NOT NULL",
                &[big10.clone()]
            ),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            ix_rows(
                db,
                "SELECT id FROM tr WHERE (a, (?1 || ?1)) BETWEEN (1, ('a' || '')) AND (1, ('b' || '~'))",
                &[big10.clone()]
            ),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            ix_rows(
                db,
                "SELECT id FROM tr WHERE (a, (?1 || ?1)) BETWEEN (1, (?1 || ?1)) AND (2, 'z')",
                &[big5]
            ),
            Err(Error::Unsupported)
        ));
        assert!(matches!(db.query("SELECT id FROM t WHERE zeroblob(67108864) IS NOT NULL AND x BETWEEN 'a' AND ('a' || 'b')"), Err(Error::Unsupported)));
        assert!(matches!(
            db.query("SELECT id FROM tv WHERE g IS NOT NULL AND x BETWEEN 'a' AND ('a' || 'b')"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.query("SELECT id FROM tv WHERE g = 'z' AND x BETWEEN 'a' AND ('a' || 'b')"),
            Err(Error::Unsupported)
        ));
        // Clauses where tmp is not freshly cleared (HAVING, SELECT, ORDER BY, shared alias CASE, dirty ON) stay fail-closed.
        assert!(matches!(
            db.query("SELECT x FROM t GROUP BY x HAVING x BETWEEN 'a' AND ('a' || 'b')"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(db.query("SELECT zeroblob(67108864), CASE WHEN x BETWEEN 'a' AND ('a' || 'b') THEN 1 END FROM t"), Err(Error::Unsupported)));
        assert!(matches!(db.query("SELECT CASE WHEN x BETWEEN 'a' AND ('a' || 'b') THEN 1 END AS k, zeroblob(67108864) FROM t WHERE k"), Err(Error::Unsupported)));
        assert!(matches!(db.query("SELECT id FROM t ORDER BY CASE WHEN x BETWEEN 'a' AND ('a' || 'b') THEN 1 ELSE 0 END"), Err(Error::Unsupported)));
        assert!(matches!(db.query("SELECT t.id FROM t JOIN t AS t2 ON zeroblob(67108864) IS NOT NULL WHERE t.x BETWEEN 'a' AND ('a' || 'b')"), Err(Error::Unsupported)));
        for &bad_sql in ["SELECT id FROM t WHERE x BETWEEN 'a' COLLATE NOCASE AND (?1 || 'b')", "SELECT id FROM t WHERE x BETWEEN 'a' COLLATE NOCASE AND ((SELECT ?1) || 'b')", "SELECT id FROM t WHERE x BETWEEN 'a' COLLATE NOCASE AND ((SELECT (SELECT ?1)) || 'b')", "WITH c AS (SELECT ?1 AS s) SELECT id FROM t WHERE x BETWEEN 'a' COLLATE NOCASE AND ((SELECT s FROM c) || 'b')", "SELECT id FROM t WHERE x BETWEEN 'a' COLLATE NOCASE AND (EXISTS (SELECT 1 FROM t WHERE x = ?1) || 'b')", "SELECT id FROM tr WHERE (a, b) BETWEEN (1, 'a' COLLATE NOCASE) AND (1, ((SELECT ?1) || 'b'))", "UPDATE tu SET v = 1 WHERE x BETWEEN 'a' COLLATE NOCASE AND ((SELECT ?1) || 'b')", "SELECT id FROM t WHERE x BETWEEN 'a' COLLATE NOCASE AND (-(id = (SELECT ?1)) || 'b')", "SELECT id FROM t WHERE x BETWEEN 'a' COLLATE NOCASE AND (-((SELECT ?1) = id) || 'b')", "SELECT id FROM t WHERE x BETWEEN 'a' COLLATE NOCASE AND (-(rowid = (SELECT ?1)) || 'b')", "SELECT id FROM t WHERE x BETWEEN 'a' COLLATE NOCASE AND (-(id = (SELECT 1)) || 'b')", "SELECT id FROM t WHERE x BETWEEN 'a' COLLATE NOCASE AND (-(id < (SELECT ?1)) || 'b')", "SELECT id FROM t WHERE x BETWEEN 'a' COLLATE NOCASE AND (-(id <= (SELECT ?1)) || 'b')", "SELECT id FROM t WHERE x BETWEEN 'a' COLLATE NOCASE AND (-(id > (SELECT ?1)) || 'b')", "SELECT id FROM t WHERE x BETWEEN 'a' COLLATE NOCASE AND (-(id >= (SELECT ?1)) || 'b')", "SELECT id FROM t WHERE x BETWEEN 'a' COLLATE NOCASE AND (-(id != (SELECT 1)) || 'b')", "SELECT id FROM t WHERE x BETWEEN 'a' COLLATE NOCASE AND (-(id IS (SELECT ?1)) || 'b')", "SELECT id FROM t WHERE x BETWEEN 'a' COLLATE NOCASE AND (-(id IS NOT (SELECT ?1)) || 'b')", "SELECT id FROM t WHERE x BETWEEN 'a' COLLATE NOCASE AND (-(id = EXISTS (SELECT 1 FROM t WHERE x = ?1)) || 'b')", "SELECT id FROM t WHERE x BETWEEN 'a' COLLATE NOCASE AND (-(id = ((SELECT 1, 2) = (SELECT ?1, 2))) || 'b')", "SELECT id FROM t WHERE x BETWEEN 'a' COLLATE NOCASE AND (NOT (id = (SELECT ?1)) || 'b')", "SELECT id FROM t WHERE x BETWEEN 'a' COLLATE NOCASE AND (+(id = (SELECT ?1)) || 'b')", "SELECT id FROM t WHERE x BETWEEN 'a' COLLATE NOCASE AND (-(id = ?1) || 'b')", "SELECT id FROM t WHERE x BETWEEN 'a' COLLATE NOCASE AND (CAST((id = (SELECT ?1)) AS TEXT) || 'b')", "SELECT id FROM t WHERE x BETWEEN 'a' COLLATE NOCASE AND (COALESCE(id = (SELECT ?1), 0) || 'b')", "SELECT id FROM t WHERE x BETWEEN 'a' COLLATE NOCASE AND (CASE WHEN id = (SELECT ?1) THEN 'a' ELSE 'b' END || 'b')", "SELECT id FROM tr WHERE (a, b) BETWEEN (1, 'a' COLLATE NOCASE) AND (1, (-(id = (SELECT ?1)) || 'b'))", "UPDATE tu SET v = 1 WHERE x BETWEEN 'a' COLLATE NOCASE AND (-(id = (SELECT ?1)) || 'b')", "DELETE FROM tu WHERE x BETWEEN 'a' COLLATE NOCASE AND (-(id = (SELECT ?1)) || 'b')"].iter() {
assert!((match db.prepare(bad_sql) {
Ok(st) => {
checked_finish(st, db)?;
false
},
Err(e) => matches!(e, Error::Unsupported),
}));
}
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE x BETWEEN 'a' COLLATE NOCASE AND ('a' || 'b') ORDER BY id",
                &[]
            )?,
            "8\n9\n10\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE x BETWEEN 'a' COLLATE NOCASE AND (-(id = 1) || 'b') ORDER BY id",
                &[]
            )?,
            ""
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE x BETWEEN 'a' COLLATE NOCASE AND ('a' || -(id = 1)) ORDER BY id",
                &[]
            )?,
            "8\n9\n"
        );
        // speedtest1 170 aggregate shape keeps IndexRange and matches NOT INDEXED.
        assert!(matches!(
            db.query_params(
                "SELECT count(*), avg(id) FROM t WHERE x BETWEEN ?1 AND (?1 || '~')",
                &[prefix.clone()]
            )?
            .outcome
            .plan,
            Plan::IndexRange
        ));
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT count(*), avg(id) FROM t WHERE x BETWEEN ?1 AND (?1 || '~')",
                &[prefix.clone()]
            )?,
            &*ix_rows(
                db,
                "SELECT count(*), avg(id) FROM t NOT INDEXED WHERE x BETWEEN ?1 AND (?1 || '~')",
                &[prefix.clone()]
            )?
        );
        // Scalar subqueries in BETWEEN, CASE inside WHERE, and clean JOIN ON match SQLite 3.55.0.
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE x BETWEEN (SELECT 'prefix') AND ((SELECT 'prefix') || '~') ORDER BY id",
                &[]
            )?,
            "2\n3\n4\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE x BETWEEN 'prefix' AND ('prefix' || (SELECT '~')) ORDER BY id",
                &[]
            )?,
            "2\n3\n4\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t WHERE CASE WHEN x BETWEEN 'prefix' AND ('prefix' || '~') THEN 1 ELSE 0 END ORDER BY id",
                &[]
            )?,
            "2\n3\n4\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT t.id FROM t JOIN t AS t2 ON t.id = t2.id AND t.x BETWEEN 'prefix' AND ('prefix' || '~') ORDER BY t.id",
                &[]
            )?,
            "2\n3\n4\n"
        );
        // UPDATE on non-empty and empty tables (and over-budget rejection on non-empty), plus INSERT ... SELECT and DELETE.
        ix_exec_param(
            db,
            "UPDATE tu SET v = v + 10 WHERE x BETWEEN ?1 AND (?1 || '~')",
            &[prefix.clone()],
        )?;
        assert_eq!(
            &*ix_rows(db, "SELECT id, v FROM tu ORDER BY id", &[])?,
            "1\t1\n2\t12\n3\t13\n4\t4\n"
        );
        assert!(matches!(
            ix_exec_param(
                db,
                "UPDATE tu SET v = v + 10 WHERE x BETWEEN ?1 AND (?1 || '~')",
                &[big16]
            ),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            ix_exec_param(
                db,
                "UPDATE tu SET v = (SELECT 99) WHERE x BETWEEN 'a' AND (?1 || ?1)",
                &[big10.clone()]
            ),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            ix_exec_param(
                db,
                "UPDATE tu SET v = (SELECT 99) WHERE 'a' BETWEEN 'a' AND (?1 || ?1)",
                &[big10.clone()]
            ),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            ix_exec_param(
                db,
                "UPDATE tu SET v = 1 WHERE 'a' BETWEEN 'a' AND (?1 || ?1)",
                &[big10.clone()]
            ),
            Err(Error::Unsupported)
        ));
        assert_eq!(
            &*ix_rows(db, "SELECT id, v FROM tu ORDER BY id", &[])?,
            "1\t1\n2\t12\n3\t13\n4\t4\n"
        );
        ix_exec_param(
            db,
            "UPDATE te SET v = 1 WHERE x BETWEEN ?1 AND (?1 || '~')",
            &[prefix.clone()],
        )?;
        ix_exec_param(
            db,
            "UPDATE te SET v = (SELECT 99) WHERE x BETWEEN 'a' AND (?1 || ?1)",
            &[big10],
        )?;
        ix_exec_param(
            db,
            "INSERT INTO te(id, x, v) SELECT id, x, v FROM tu WHERE x BETWEEN ?1 AND (?1 || '~')",
            &[prefix.clone()],
        )?;
        assert_eq!(
            &*ix_rows(db, "SELECT id FROM te ORDER BY id", &[])?,
            "2\n3\n"
        );
        ix_exec_param(
            db,
            "DELETE FROM tu WHERE x BETWEEN ?1 AND (?1 || '~')",
            &[prefix],
        )?;
        assert_eq!(
            &*ix_rows(db, "SELECT id FROM tu ORDER BY id", &[])?,
            "1\n4\n"
        );
        // Empty lifted IN and correlated row-scalar subquery stay strictly fail-closed on OP_CONCAT.
        assert!(matches!(db.exec("DELETE FROM te"), Ok(_)));
        assert!(matches!(
            db.query("SELECT ('a' || 'b') IN (SELECT t.x FROM te) FROM t"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(db.query("SELECT 1 FROM t WHERE (1, 2) = (SELECT ('a' || 'b'), ('c' || 'd') FROM tr WHERE tr.a = t.id LIMIT 1)"), Err(Error::Unsupported)));
        Ok(())
    }
}

#[test]
fn scalar_fast_like_match_matches_sqlite_semantics_on_simd_boundaries_nul_utf_8_and_limits()
-> TestResult {
    assert!(like_match(b"", b"", b"")?);
    assert!(!like_match(b"a", b"", b"")?);
    assert!(like_match(b"", b"%", b"")?);
    assert!(like_match(b"", b"%%%", b"")?);
    assert!(like_match(b"abc", b"ABC", b"")?);
    assert!(like_match(b"abc", b"A%", b"")?);
    assert!(like_match(b"abc", b"%C", b"")?);
    assert!(like_match(b"abc", b"%B%", b"")?);
    assert!(!like_match(b"abc", b"ab", b"")?);
    assert!(!like_match(b"ab", b"abc", b"")?);
    // Non-letter ASCII fold boundaries must not conflate.
    assert!(!like_match(b"@", b"`", b"")?);
    assert!(!like_match(b"[", b"{", b"")?);
    assert!(!like_match(b"@", b"A", b"")?);
    assert!(like_match(b"@[`{", b"@[`{", b"")?);
    // Non-ASCII does not fold; `_` skips one UTF-8 scalar.
    assert!(like_match("café".as_bytes(), "%fé%".as_bytes(), b"")?);
    assert!(!like_match("cafÉ".as_bytes(), "%fé%".as_bytes(), b"")?);
    assert!(like_match("aéb".as_bytes(), b"a_b", b"")?);
    assert!(like_match("a🦊b".as_bytes(), b"a_b", b"")?);
    assert!(!like_match("a🦊b".as_bytes(), b"a____b", b"")?);
    // SIMD boundary offsets (0, 15, 16, 31, 32, 63, end) and >32-byte needle.
    let mut long_pat = Bytes::new();
    long_pat.push(b'%');
    for i in 0..40u64 {
        long_pat.push((97 + (i % 26)) as u8);
    }
    long_pat.push(b'%');
    for &pos in [0u64, 15, 16, 31, 32, 63].iter() {
        let mut hay = Bytes::new();
        for _ in 0..pos {
            hay.push(b'Z');
        }
        for i in 0..40u64 {
            hay.push((65 + (i % 26)) as u8);
        }
        for _ in 0..20u64 {
            hay.push(b'9');
        }
        assert!(like_match(&hay, &long_pat, b"")?);
        hay[(pos + 20) as usize] = b'0';
        assert!(!like_match(&hay, &long_pat, b"")?);
    }
    // Single-byte and 2-byte contains (alpha + non-alpha) across SIMD boundary.
    let mut pad80 = Bytes::new();
    for _ in 0..80u64 {
        pad80.push(b'.');
    }
    assert!(!like_match(&pad80, b"%q%", b"")?);
    assert!(!like_match(&pad80, b"%7%", b"")?);
    pad80[67] = b'Q';
    assert!(like_match(&pad80, b"%q%", b"")?);
    pad80[68] = b'7';
    assert!(like_match(&pad80, b"%q7%", b"")?);
    // Embedded NUL via eval_like / SQL and 50,000-byte pattern limit even on byte-0 mismatch.
    let mut ok_pat = Bytes::new();
    for _ in 0..50_000u64 {
        ok_pat.push(b'a');
    }
    assert!(!like_match(b"b", &ok_pat, b"")?);
    ok_pat.push(b'a');
    assert!(
        (match 'try_15: {
            let _ = match like_match(b"b", &ok_pat, b"") {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::ResourceLimit),
        })
    );
    // Escape and truncated UTF-8.
    assert!(like_match(b"a%b_c", b"a!%b!_c", b"!")?);
    assert!(!like_match(b"axbyc", b"a!%b!_c", b"!")?);
    assert!(like_match(&[0xc2, 0x61], b"%a%", b"")?);
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/like_nul.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT x'610062' LIKE 'a', x'610062' LIKE 'a%', x'610062' LIKE '%b%', x'610062' LIKE '%a'",
                &[]
            )?,
            "1\t1\t0\t1\n"
        );
        Ok(())
    }
}

#[test]
fn index_two_phase_like_keeps_range_filters_and_disjoint_text_blob_bounds() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/like_bounds.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT COLLATE NOCASE); CREATE INDEX ix ON t(x); CREATE INDEX ixd ON t(x DESC); INSERT INTO t VALUES(1,'ab'),(2,X'4142'),(3,X'6162'),(4,'ac'),(5,X'6262'),(6,X''),(7,X'00'),(8,NULL),(9,'a'),(10,'a9'),(11,'b');")?;
        let _ = db.exec("CREATE TABLE twr(x TEXT COLLATE NOCASE PRIMARY KEY, id INT) WITHOUT ROWID; INSERT INTO twr VALUES('ab',1),(X'4142',2),(X'6162',3),('ac',4),(X'6262',5),(X'',6),(X'00',7),('a',9),('a9',10),('b',11);")?;
        let _ = db.exec("CREATE TABLE tm(id INTEGER PRIMARY KEY, a INT, b TEXT COLLATE NOCASE); CREATE INDEX im ON tm(a, b); INSERT INTO tm VALUES(1,1,'a'),(2,1,X'41'),(3,1,'a4'),(4,1,'a9'),(5,1,X'61'),(6,2,'a');")?;
        // Parameterized range and BETWEEN combined with LIKE on a table containing BLOBs.
        for &hint in ["", "INDEXED BY ix", "INDEXED BY ixd"].iter() {
            for &hi in ["b", "0", "a5"].iter() {
                let expected = ix_rows(
                    db,
                    "SELECT id FROM t NOT INDEXED WHERE x < ?1 AND x LIKE 'a%' ORDER BY id",
                    &[OwnedVal::Text(hi.as_bytes().to_vec())],
                )?;
                assert_eq!(
                    &*ix_rows(
                        db,
                        &Str::from(format!(
                            "SELECT id FROM t {hint} WHERE x < ?1 AND x LIKE 'a%' ORDER BY id"
                        )),
                        &[OwnedVal::Text(hi.as_bytes().to_vec())]
                    )?,
                    &*expected
                );
            }
            for param in [
                OwnedVal::Int(1),
                OwnedVal::Blob(own_bytes(b"\x50")),
                OwnedVal::Blob(own_bytes(b"\x62")),
                OwnedVal::Blob(own_bytes(b"\x00")),
            ]
            .iter()
            {
                let expected = ix_rows(
                    db,
                    "SELECT id FROM t NOT INDEXED WHERE x < ?1 AND x LIKE 'a%' ORDER BY id",
                    &[param.clone()],
                )?;
                assert_eq!(
                    &*ix_rows(
                        db,
                        &Str::from(format!(
                            "SELECT id FROM t {hint} WHERE x < ?1 AND x LIKE 'a%' ORDER BY id"
                        )),
                        &[param.clone()]
                    )?,
                    &*expected
                );
                let exp_cnt = ix_rows(
                    db,
                    "SELECT count(*) FROM t NOT INDEXED WHERE x < ?1 AND x LIKE 'a%'",
                    &[param.clone()],
                )?;
                assert_eq!(
                    &*ix_rows(
                        db,
                        &Str::from(format!(
                            "SELECT count(*) FROM t {hint} WHERE x < ?1 AND x LIKE 'a%'"
                        )),
                        &[param.clone()]
                    )?,
                    &*exp_cnt
                );
            }
            for (lo, hi) in [
                (
                    OwnedVal::Text(own_bytes(b"a")),
                    OwnedVal::Text(own_bytes(b"b")),
                ),
                (
                    OwnedVal::Text(own_bytes(b"z")),
                    OwnedVal::Text(own_bytes(b"a")),
                ),
                (
                    OwnedVal::Text(own_bytes(b"a")),
                    OwnedVal::Blob(own_bytes(b"\x62")),
                ),
                (
                    OwnedVal::Blob(own_bytes(b"\x40")),
                    OwnedVal::Blob(own_bytes(b"\x62")),
                ),
            ]
            .iter()
            {
                let expected = ix_rows(
                    db,
                    "SELECT id FROM t NOT INDEXED WHERE x BETWEEN ?1 AND ?2 AND x LIKE 'a%' ORDER BY id",
                    &[lo.clone(), hi.clone()],
                )?;
                assert_eq!(
                    &*ix_rows(
                        db,
                        &Str::from(format!(
                            "SELECT id FROM t {hint} WHERE x BETWEEN ?1 AND ?2 AND x LIKE 'a%' ORDER BY id"
                        )),
                        &[lo.clone(), hi.clone()]
                    )?,
                    &*expected
                );
                let exp_cnt = ix_rows(
                    db,
                    "SELECT count(*) FROM t NOT INDEXED WHERE x BETWEEN ?1 AND ?2 AND x LIKE 'a%'",
                    &[lo.clone(), hi.clone()],
                )?;
                assert_eq!(
                    &*ix_rows(
                        db,
                        &Str::from(format!(
                            "SELECT count(*) FROM t {hint} WHERE x BETWEEN ?1 AND ?2 AND x LIKE 'a%'"
                        )),
                        &[lo.clone(), hi.clone()]
                    )?,
                    &*exp_cnt
                );
            }
            let exp_gt = ix_rows(
                db,
                "SELECT id FROM t NOT INDEXED WHERE x > ?1 AND x LIKE 'a%' ORDER BY id",
                &[OwnedVal::Blob(own_bytes(b"\x60"))],
            )?;
            assert_eq!(&*exp_gt, "3\n");
            assert_eq!(
                &*ix_rows(
                    db,
                    &Str::from(format!(
                        "SELECT id FROM t {hint} WHERE x > ?1 AND x LIKE 'a%' ORDER BY id"
                    )),
                    &[OwnedVal::Blob(own_bytes(b"\x60"))]
                )?,
                &*exp_gt
            );
            // Literal BLOB upper bounds must never overlap TEXT and BLOB passes.
            for &pred in [
                "x < X'62' AND x LIKE 'a%'",
                "x <= X'61' AND x LIKE 'a%'",
                "x < X'50' AND x LIKE 'a%'",
                "x BETWEEN 'a' AND X'62' AND x LIKE 'a%'",
                "x >= X'41' AND x <= X'62' AND x LIKE 'a%'",
                "x > X'60' AND x LIKE 'a%'",
                "x < 'a5' AND x LIKE 'a%'",
            ]
            .iter()
            {
                let exp_ids = ix_rows(
                    db,
                    &Str::from(format!(
                        "SELECT id FROM t NOT INDEXED WHERE {pred} ORDER BY id"
                    )),
                    &[],
                )?;
                let exp_cnt = ix_rows(
                    db,
                    &Str::from(format!("SELECT count(*) FROM t NOT INDEXED WHERE {pred}")),
                    &[],
                )?;
                assert_eq!(
                    &*ix_rows(
                        db,
                        &Str::from(format!("SELECT id FROM t {hint} WHERE {pred} ORDER BY id")),
                        &[]
                    )?,
                    &*exp_ids
                );
                assert_eq!(
                    &*ix_rows(
                        db,
                        &Str::from(format!("SELECT count(*) FROM t {hint} WHERE {pred}")),
                        &[]
                    )?,
                    &*exp_cnt
                );
            }
        }
        // Same checks on WITHOUT ROWID clustered primary key.
        for &pred in [
            "x < X'62' AND x LIKE 'a%'",
            "x BETWEEN 'a' AND X'62' AND x LIKE 'a%'",
            "x >= X'41' AND x <= X'62' AND x LIKE 'a%'",
            "x > X'60' AND x LIKE 'a%'",
        ]
        .iter()
        {
            let exp_ids = ix_rows(
                db,
                &Str::from(format!(
                    "SELECT id FROM twr NOT INDEXED WHERE {pred} ORDER BY id"
                )),
                &[],
            )?;
            let exp_cnt = ix_rows(
                db,
                &Str::from(format!("SELECT count(*) FROM twr NOT INDEXED WHERE {pred}")),
                &[],
            )?;
            assert_eq!(
                &*ix_rows(
                    db,
                    &Str::from(format!("SELECT id FROM twr WHERE {pred} ORDER BY id")),
                    &[]
                )?,
                &*exp_ids
            );
            assert_eq!(
                &*ix_rows(
                    db,
                    &Str::from(format!("SELECT count(*) FROM twr WHERE {pred}")),
                    &[]
                )?,
                &*exp_cnt
            );
        }
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM twr WHERE x < ?1 AND x LIKE 'a%' ORDER BY id",
                &[OwnedVal::Blob(own_bytes(b"\x50"))]
            )?,
            &*ix_rows(
                db,
                "SELECT id FROM twr NOT INDEXED WHERE x < ?1 AND x LIKE 'a%' ORDER BY id",
                &[OwnedVal::Blob(own_bytes(b"\x50"))]
            )?
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM twr WHERE x BETWEEN ?1 AND ?2 AND x LIKE 'a%' ORDER BY id",
                &[
                    OwnedVal::Text(own_bytes(b"z")),
                    OwnedVal::Text(own_bytes(b"a"))
                ]
            )?,
            ""
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM twr WHERE x > ?1 AND x LIKE 'a%' ORDER BY id",
                &[OwnedVal::Blob(own_bytes(b"\x60"))]
            )?,
            "3\n"
        );
        // Composite equality parameter with literal range and LIKE on second column.
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM tm WHERE a = ?1 AND b LIKE 'a%' AND b < 'a5' ORDER BY id",
                &[OwnedVal::Int(1)]
            )?,
            "1\n3\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM tm WHERE a = ?1 AND b < 'b' AND b LIKE 'a%' ORDER BY id",
                &[OwnedVal::Int(1)]
            )?,
            "1\n3\n4\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT count(*) FROM tm WHERE a = ?1 AND b < X'62' AND b LIKE 'a%'",
                &[OwnedVal::Int(1)]
            )?,
            "5\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT count(*) FROM tm WHERE a = ?1 AND b BETWEEN 'a' AND X'62' AND b LIKE 'a%'",
                &[OwnedVal::Int(1)]
            )?,
            "5\n"
        );
        // Direct plan_for_phase clamp on open, BLOB, and unresolved Param upper bounds (ASC and DESC).
        for &desc in [false, true].iter() {
            let text_phase: u8 = if desc { 1 } else { 0 };
            let spec_base = CompositeSpec {
                has_range: true,
                like_byte: b'a',
                range_key: IndexKey {
                    column: 0,
                    coll: Collation::NoCase,
                    desc,
                },
                range_aff: Affinity::Text,
                range_lo: Some(KeyEdge {
                    value: BoundVal::Lit(Val::LitText { off: 0, len: 1 }),
                    inclusive: true,
                }),
                eq_count: 0,
                eq_keys: [EMPTY_INDEX_KEY; 4],
                eq_affs: [Affinity::None; 4],
                eq_vals: [BoundVal::Lit(Val::Null); 4],
                range_hi: None,
            };
            for &hi in [
                None,
                Some(KeyEdge {
                    value: BoundVal::Lit(Val::LitBlob { off: 0, len: 1 }),
                    inclusive: false,
                }),
                Some(KeyEdge {
                    value: BoundVal::BlobByte(0x62),
                    inclusive: false,
                }),
                Some(KeyEdge {
                    value: BoundVal::Param(0),
                    inclusive: false,
                }),
            ]
            .iter()
            {
                let mut sp = spec_base;
                sp.range_hi = hi;
                let eff = plan_for_phase(
                    &IndexPlan {
                        root: 2,
                        arity: 1,
                        access: IndexAccess::Composite(sp),
                        tail: IndexTail::Rowid,
                        unique_eq: false,
                        all_stripped: false,
                    },
                    text_phase,
                );
                let IndexAccess::Composite(es) = eff.access else {
                    return Err(Error::Corrupt.into());
                };
                assert!(
                    (if let Some(edge) = es.range_hi
                        && !edge.inclusive
                        && let BoundVal::BlobByte(bb) = edge.value
                        && bb == 0
                    {
                        true
                    } else {
                        false
                    })
                );
            }
        }
        // Direct like_match keeps consistent raw-byte NUL handling across fast and general paths.
        assert!(!like_match(b"a\x00b", b"a", b"")?);
        assert!(!like_match(b"a\x00b", b"a_", b"")?);
        assert!(like_match(b"a\x00b", b"a_b", b"")?);
        assert!(like_match(b"a\x00b", b"%b", b"")?);
        assert!(like_match(b"a\x00b", b"a\x00b", b"")?);
        // Exceed probe cap (256) with enough pages so physical scan sorts and checks duplicate rowids.
        let big_db = Database::open_writer("/like_many_blob.db", "")?;
        let mut big_db_scope = Scoped::new(big_db, Database::close);
        let big_db = &mut *big_db_scope;
        let _ = big_db.exec("PRAGMA page_size=512; CREATE TABLE tb(id INTEGER PRIMARY KEY, x TEXT COLLATE NOCASE, pad TEXT); CREATE INDEX ixb ON tb(x); CREATE INDEX ixbd ON tb(x DESC);")?;
        let mut pad = Str::new();
        for _ in 0..420u64 {
            pad.push_str("p");
        }
        let _ = big_db.exec("BEGIN;")?;
        for i in 0..300u64 {
            let b0: u8 = if i < 150 { 0x41 } else { 0x61 };
            let hi_n = ((i >> 8) & 0xff) as u8;
            let lo_n = (i & 0xff) as u8;
            let blob: [u8; 3] = [b0, hi_n, lo_n];
            ix_exec_param(
                big_db,
                "INSERT INTO tb VALUES(?1, ?2, ?3)",
                &[
                    OwnedVal::Int((i + 1) as i64),
                    OwnedVal::Blob(own_bytes(&blob)),
                    OwnedVal::Text(pad.as_bytes().to_vec()),
                ],
            )?;
        }
        for i in 0..20u64 {
            ix_exec_param(
                big_db,
                "INSERT INTO tb VALUES(?1, ?2, ?3)",
                &[
                    OwnedVal::Int((400 + i) as i64),
                    OwnedVal::Text(Str::from(format!("a{i}")).as_bytes().to_vec()),
                    OwnedVal::Text(pad.as_bytes().to_vec()),
                ],
            )?;
        }
        for i in 0..200u64 {
            ix_exec_param(
                big_db,
                "INSERT INTO tb VALUES(?1, 'zzzz', ?2)",
                &[
                    OwnedVal::Int((500 + i) as i64),
                    OwnedVal::Text(pad.as_bytes().to_vec()),
                ],
            )?;
        }
        let _ = big_db.exec("COMMIT;")?;
        for &hint in ["", "INDEXED BY ixb", "INDEXED BY ixbd"].iter() {
            assert_eq!(
                &*ix_rows(
                    big_db,
                    &Str::from(format!(
                        "SELECT count(*) FROM tb {hint} WHERE x < X'62' AND x LIKE 'a%'"
                    )),
                    &[]
                )?,
                "320\n"
            );
            assert_eq!(
                &*ix_rows(
                    big_db,
                    &Str::from(format!(
                        "SELECT count(*) FROM tb {hint} WHERE x < ?1 AND x LIKE 'a%'"
                    )),
                    &[OwnedVal::Blob(own_bytes(b"\x50"))]
                )?,
                "170\n"
            );
        }
        Ok(())
    }
}

#[test]
fn index_exhausted_limit_cursor_returns_done_after_same_connection_index_mutation() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/limit_mut.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA page_size=512; CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT COLLATE NOCASE); CREATE INDEX ix ON t(x);")?;
        let _ = db.exec("INSERT INTO t VALUES(1,'ab'),(2,'ab'),(3,'ab'),(4,'ac');")?;
        // LIMIT 1 with bound parameter and literal, deleting/inserting/updating between row and Done.
        for &use_param in [true, false].iter() {
            let sql = if use_param {
                "SELECT id FROM t WHERE x = ?1 LIMIT 1"
            } else {
                "SELECT id FROM t WHERE x = 'ab' LIMIT 1"
            };
            for mode in 0..3i64 {
                let _ = db.exec(
                    "DELETE FROM t; INSERT INTO t VALUES(1,'ab'),(2,'ab'),(3,'ab'),(4,'ac');",
                )?;
                let mut st = db.prepare(sql)?;
                let run = 'try_16: {
                    if use_param {
                        match st.bind(1, &OwnedVal::Text(own_bytes(b"ab"))) {
                            Ok(v) => v,
                            Err(e) => break 'try_16 Err(e),
                        };
                    }
                    assert!(
                        (match st.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_16 Err(e),
                        }) == StepResult::Row
                            && (match test_integer(&st, 0) {
                                Ok(v) => v,
                                Err(e) => break 'try_16 Err(e),
                            }) == 1
                    );
                    if mode == 0 {
                        let _ = match db.exec("DELETE FROM t WHERE id = 1") {
                            Ok(v) => v,
                            Err(e) => break 'try_16 Err(e),
                        };
                    } else if mode == 1 {
                        let _ = match db.exec("INSERT INTO t VALUES(5,'ab'),(6,'aa')") {
                            Ok(v) => v,
                            Err(e) => break 'try_16 Err(e),
                        };
                    } else {
                        let _ = match db.exec("UPDATE t SET x = 'zz' WHERE id = 1") {
                            Ok(v) => v,
                            Err(e) => break 'try_16 Err(e),
                        };
                    }
                    assert!(
                        (match st.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_16 Err(e),
                        }) == StepResult::Done
                    );
                    Ok(())
                };
                checked_finish(st, db)?;
                if let Err(e) = run {
                    return Err(e.into());
                }
            }
        }
        // LIMIT 2 mutating after both row 1 (reposition) and row 2 (exhausted -> Done).
        let _ =
            db.exec("DELETE FROM t; INSERT INTO t VALUES(1,'ab'),(2,'ab'),(3,'ab'),(4,'ac');")?;
        let mut st2 = db.prepare("SELECT id FROM t WHERE x = ?1 LIMIT 2")?;
        let run2 = 'try_17: {
            match st2.bind(1, &OwnedVal::Text(own_bytes(b"ab"))) {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            };
            assert!(
                (match st2.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st2, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_17 Err(e),
                    }) == 1
            );
            let _ = match db.exec("DELETE FROM t WHERE id = 1") {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            };
            assert!(
                (match st2.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st2, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_17 Err(e),
                    }) == 2
            );
            let _ = match db.exec("DELETE FROM t WHERE id = 2") {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            };
            assert!(
                (match st2.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(st2, db)?;
        if let Err(e) = run2 {
            return Err(e.into());
        }
        // LIMIT 0 returns Done cleanly on both parameterized and literal index plans.
        for &use_param in [false, true].iter() {
            let sql = if use_param {
                "SELECT id FROM t WHERE x = ?1 LIMIT 0"
            } else {
                "SELECT id FROM t WHERE x = 'ab' LIMIT 0"
            };
            let mut st0 = db.prepare(sql)?;
            let run0 = 'try_18: {
                if use_param {
                    match st0.bind(1, &OwnedVal::Text(own_bytes(b"ab"))) {
                        Ok(v) => v,
                        Err(e) => break 'try_18 Err(e),
                    };
                }
                assert!(
                    (match st0.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_18 Err(e),
                    }) == StepResult::Done
                );
                Ok(())
            };
            checked_finish(st0, db)?;
            if let Err(e) = run0 {
                return Err(e.into());
            }
        }
        Ok(())
    }
}

#[test]
fn schema_formats_1_3_normalize_without_rowid_and_secondary_index_directions() -> TestResult {
    {
        let _fs = MemRoot::new();

        // Build physically ascending [1, 2, 3] trees, then rewrite "ASC " -> "DESC"
        // in sqlite_schema (same byte width) and set header schema_format to 1..3.
        {
            let db = Database::open_writer("/wr_fmt.db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("PRAGMA page_size=512; CREATE TABLE w(k INT PRIMARY KEY ASC , v INT, x INT, UNIQUE(v ASC )) WITHOUT ROWID; CREATE INDEX ix_x ON w(x ASC ); INSERT INTO w VALUES(1,10,100),(2,20,200),(3,30,300);")?;
            assert!(matches!(
                db.query("SELECT k FROM w WHERE k = 3")?.outcome.plan,
                Plan::IndexEq
            ));
        }
        {
            let db = Database::open_writer("/wr_uasc.db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("PRAGMA page_size=512; CREATE TABLE w(k INT PRIMARY KEY, v INT UNIQUE) WITHOUT ROWID; INSERT INTO w VALUES(1,10),(2,20),(3,30);")?;
        }
        let mut desc_base = fs::read("/wr_fmt.db")?;
        let mut patched: u64 = 0;
        let mut i: u64 = 0;
        while i + 4 <= 512 {
            if desc_base[i as usize] == b'A'
                && desc_base[(i + 1) as usize] == b'S'
                && desc_base[(i + 2) as usize] == b'C'
                && desc_base[(i + 3) as usize] == b' '
            {
                desc_base[i as usize] = b'D';
                desc_base[(i + 1) as usize] = b'E';
                desc_base[(i + 2) as usize] = b'S';
                desc_base[(i + 3) as usize] = b'C';
                patched += 1;
            }
            i += 1;
        }
        assert_eq!(patched, 3);
        let uasc_base = fs::read("/wr_uasc.db")?;
        for &fmt in [1u8, 2u8, 3u8].iter() {
            let mut img = desc_base.clone();
            img[47] = fmt;
            let db = Database::open_memory(&img, Access::Reader)?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            for &want in [1i64, 2, 3].iter() {
                let r = db.query(&Str::from(format!("SELECT k FROM w WHERE k = {want}")))?;
                assert!(matches!(r.outcome.plan, Plan::IndexEq));
                assert!(
                    r.rows.len() == 1
                        && matches!(&r.rows[0].vals[0], OwnedVal::Int(v) if *v == want)
                );
                let rv = db.query(&Str::from(format!(
                    "SELECT k FROM w WHERE v = {}",
                    want * 10
                )))?;
                assert!(
                    rv.rows.len() == 1
                        && matches!(&rv.rows[0].vals[0], OwnedVal::Int(v) if *v == want)
                );
                let rx = db.query(&Str::from(format!(
                    "SELECT k FROM w WHERE x = {}",
                    want * 100
                )))?;
                assert!(
                    rx.rows.len() == 1
                        && matches!(&rx.rows[0].vals[0], OwnedVal::Int(v) if *v == want)
                );
            }
            let mut st = db.prepare("SELECT k FROM w WHERE k = ?1")?;
            let run = 'try_19: {
                match st.bind(1, &OwnedVal::Int(3)) {
                    Ok(v) => v,
                    Err(e) => break 'try_19 Err(e),
                };
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_19 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_19 Err(e),
                        }) == 3
                );
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_19 Err(e),
                    }) == StepResult::Done
                );
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = run {
                return Err(e.into());
            }
            let mut uimg = uasc_base.clone();
            uimg[47] = fmt;
            let udb = Database::open_memory(&uimg, Access::Reader)?;
            let mut udb_scope = Scoped::new(udb, Database::close);
            let udb = &mut *udb_scope;
            let uv = udb.query("SELECT k FROM w WHERE v = 30")?;
            assert!(
                uv.rows.len() == 1 && matches!(&uv.rows[0].vals[0], OwnedVal::Int(v) if *v == 3)
            );
            let mut ust = udb.prepare("SELECT k FROM w WHERE v = ?1")?;
            let urun = 'try_20: {
                match ust.bind(1, &OwnedVal::Int(30)) {
                    Ok(v) => v,
                    Err(e) => break 'try_20 Err(e),
                };
                assert!(
                    (match ust.step(udb) {
                        Ok(v) => v,
                        Err(e) => break 'try_20 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&ust, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_20 Err(e),
                        }) == 3
                );
                assert!(
                    (match ust.step(udb) {
                        Ok(v) => v,
                        Err(e) => break 'try_20 Err(e),
                    }) == StepResult::Done
                );
                Ok(())
            };
            checked_finish(ust, udb)?;
            if let Err(e) = urun {
                return Err(e.into());
            }
        }
        Ok(())
    }
}

#[test]
fn index_cursor_budget_resets_across_same_extent_page_reuse() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/wr_reuse.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "PRAGMA page_size=512; CREATE TABLE w(k INT PRIMARY KEY, pad BLOB) WITHOUT ROWID;",
        )?;
        let _ = db.exec("BEGIN;")?;
        let mut k: i64 = 100;
        let mut total: i64 = 0;
        while k <= 5000 {
            let _ = db.exec(&Str::from(format!(
                "INSERT INTO w VALUES({k}, zeroblob(20));"
            )))?;
            k += 10;
            total += 1;
        }
        let _ = db.exec("COMMIT;")?;
        let _ = db.exec("BEGIN IMMEDIATE;")?;
        let mut st = db.prepare("SELECT k FROM w WHERE k >= 0")?;
        let run = 'try_21: {
            let mut seen: i64 = 0;
            let mut last: i64 = -1;
            let mut mutated = false;
            let mut rem_before: u64 = 0;
            let mut rem_after: u64 = 0;
            let mut last_rem: u64 = 0;
            let mut added: i64 = 0;
            while (match st.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            }) == StepResult::Row
            {
                let cur: i64 = match test_integer(&st, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                };
                assert!(cur > last);
                last = cur;
                seen += 1;
                if mutated {
                    last_rem = db.session.frame[0].ordered[0].remaining;
                }
                if !mutated && cur >= 2500 && db.session.frame[0].ordered[0].frames.len() >= 3 {
                    let pages_before = page_count(&db.session.pager);
                    rem_before = db.session.frame[0].ordered[0].remaining;
                    // Free one leaf per earlier subtree, then split leaves ahead reusing
                    // those pages while keeping page_count and the parked path unchanged.
                    for &base in [200i64, 1100, 2000].iter() {
                        let _ = match db.exec(&Str::from(format!(
                            "DELETE FROM w WHERE k BETWEEN {base} AND {};",
                            base + 70
                        ))) {
                            Ok(v) => v,
                            Err(e) => break 'try_21 Err(e),
                        };
                    }
                    let freed = header(&db.session.pager).freelist_pages;
                    assert!(freed >= 3 && page_count(&db.session.pager) == pages_before);
                    let mut ik: i64 = 4501;
                    while ik <= 4990 {
                        if ik % 10 != 0 {
                            let _ = match db.exec(&Str::from(format!(
                                "INSERT INTO w VALUES({ik}, zeroblob(20));"
                            ))) {
                                Ok(v) => v,
                                Err(e) => break 'try_21 Err(e),
                            };
                            added += 1;
                            if header(&db.session.pager).freelist_pages == 0 {
                                break;
                            }
                        }
                        ik += 1;
                    }
                    assert_eq!(header(&db.session.pager).freelist_pages, 0);
                    assert_eq!(page_count(&db.session.pager), pages_before);
                    assert!(index_frames_current(
                        &mut db.session.pager,
                        &db.session.frame[0].ordered[0].frames
                    ));
                    assert!(
                        (match st.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_21 Err(e),
                        }) == StepResult::Row
                    );
                    let nxt: i64 = match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_21 Err(e),
                    };
                    assert!(nxt > last);
                    last = nxt;
                    seen += 1;
                    rem_after = db.session.frame[0].ordered[0].remaining;
                    last_rem = rem_after;
                    assert_eq!(rem_after, pages_before);
                    mutated = true;
                }
            }
            // Deleted rows sit behind the cursor; all original plus newly inserted rows are seen,
            // and the remaining scan consumed strictly more descents than rem_before.
            assert!(mutated && seen == total + added);
            assert!(rem_after - last_rem > rem_before);
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        let _ = db.exec("COMMIT;")?;
        let p = test_pager("/wr_reuse.db", 8)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let mut ic = IndexCursor::open(p, 2, None);
        let orig = reachable_pages(p);
        assert!(ic.remaining == orig && orig > 0);
        ic.remaining = 1;
        ic.refresh_budget(p);
        assert_eq!(ic.remaining, orig);
        Ok(())
    }
}

#[test]
fn clustered_prefix_assembly_separates_comparison_demand_from_resume_key_and_like_edge_parity()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/wr_ovf.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "PRAGMA page_size=512; CREATE TABLE w(k INT PRIMARY KEY, v BLOB) WITHOUT ROWID;",
        )?;
        let _ = db.exec("INSERT INTO w VALUES(1, zeroblob(4000)),(2, zeroblob(4000)),(3, zeroblob(4000)),(4, zeroblob(4000));")?;
        assert!(matches!(
            db.query("SELECT k FROM w WHERE k = 3")?.outcome.plan,
            Plan::IndexEq
        ));
        assert_eq!(&*ix_rows(db, "SELECT k FROM w WHERE k = 3", &[])?, "3\n");
        assert_eq!(
            &*ix_rows(db, "SELECT k FROM w WHERE k = ?1", &[OwnedVal::Int(3)])?,
            "3\n"
        );
        // Reposition a clustered cursor across overflowing rows using the saved key prefix.
        let mut st = db.prepare("SELECT k FROM w WHERE k >= ?1")?;
        let run = 'try_22: {
            match st.bind(1, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_22 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_22 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_22 Err(e),
                    }) == 1
            );
            let _ = match db.exec("DELETE FROM w WHERE k = 2") {
                Ok(v) => v,
                Err(e) => break 'try_22 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_22 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_22 Err(e),
                    }) == 3
            );
            let _ = match db.exec("INSERT INTO w VALUES(5, zeroblob(4000))") {
                Ok(v) => v,
                Err(e) => break 'try_22 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_22 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_22 Err(e),
                    }) == 4
            );
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_22 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_22 Err(e),
                    }) == 5
            );
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_22 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        // Composite PK with overflowing unconstrained suffix: comparison reads only k;
        // resume key is saved only when the full PK prefix fits inside cap.
        let _ = db.exec("CREATE TABLE c(k INT, v BLOB, PRIMARY KEY(k, v)) WITHOUT ROWID;")?;
        let _ = db.exec("INSERT INTO c VALUES(1, zeroblob(4000)),(3, zeroblob(4000)),(3, zeroblob(4001)),(3, x'01'),(5, zeroblob(4000));")?;
        assert!(matches!(
            db.query("SELECT k FROM c WHERE k = 3 LIMIT 1")?
                .outcome
                .plan,
            Plan::IndexEq
        ));
        assert_eq!(
            &*ix_rows(db, "SELECT k FROM c WHERE k = 3 LIMIT 1", &[])?,
            "3\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT k FROM c WHERE k = ?1 LIMIT 1",
                &[OwnedVal::Int(3)]
            )?,
            "3\n"
        );
        let mut cs = db.prepare("SELECT k FROM c WHERE k = 3")?;
        let crun = 'try_23: {
            assert!(
                (match cs.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_23 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&cs, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_23 Err(e),
                    }) == 3
            );
            db.session.frame[0].cap = 64;
            assert!(
                (match cs.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_23 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&cs, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_23 Err(e),
                    }) == 3
            );
            assert_eq!(db.session.frame[0].idx_key.len() as u64, 0);
            assert!(
                (match cs.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_23 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&cs, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_23 Err(e),
                    }) == 3
            );
            assert!(
                (match cs.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_23 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(cs, db)?;
        if let Err(e) = crun {
            return Err(e.into());
        }
        // Invalidating the parked page after skipping an over-cap resume key yields Busy.
        let mut cb = db.prepare("SELECT k FROM c WHERE k = 3")?;
        let cbrun = 'try_24: {
            assert!(
                (match cb.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_24 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&cb, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_24 Err(e),
                    }) == 3
            );
            db.session.frame[0].cap = 64;
            assert!(
                (match cb.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_24 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&cb, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_24 Err(e),
                    }) == 3
            );
            assert_eq!(db.session.frame[0].idx_key.len() as u64, 0);
            let _ = match db.exec("DELETE FROM c WHERE k = 3 AND length(v) = 4001") {
                Ok(v) => v,
                Err(e) => break 'try_24 Err(e),
            };
            assert!(matches!(cb.step(db), Err(Error::Busy)));
            Ok(())
        };
        assert!(matches!(checked_finish(cb, db), Err(Error::Busy)));
        if let Err(e) = cbrun {
            return Err(e.into());
        }
        // LIKE pattern length before NUL trim, ESCAPE validation before NULL short-circuit,
        // and SQLite UTF-8 decoding on malformed sequences.
        assert!(matches!(
            db.query("SELECT '' LIKE zeroblob(50001)"),
            Err(Error::ResourceLimit)
        ));
        assert!(matches!(
            db.query("SELECT like(zeroblob(50001), '')"),
            Err(Error::ResourceLimit)
        ));
        assert!(matches!(
            db.query("SELECT '' LIKE zeroblob(50001) ESCAPE '!'"),
            Err(Error::ResourceLimit)
        ));
        assert!(matches!(
            db.query("SELECT NULL LIKE zeroblob(50001)"),
            Err(Error::ResourceLimit)
        ));
        assert!(matches!(
            db.query("SELECT NULL NOT LIKE zeroblob(50001)"),
            Err(Error::ResourceLimit)
        ));
        assert!(matches!(
            db.query("SELECT like(zeroblob(50001), '', NULL)"),
            Err(Error::ResourceLimit)
        ));
        assert!(matches!(
            db.query("SELECT like(zeroblob(50001), NULL, NULL)"),
            Err(Error::ResourceLimit)
        ));
        assert!(matches!(
            db.query("SELECT like(zeroblob(50001), NULL, 'xx')"),
            Err(Error::ResourceLimit)
        ));
        assert!(matches!(
            db.query("SELECT NULL LIKE zeroblob(50000)")?.rows[0].vals[0],
            OwnedVal::Null
        ));
        assert_eq!(&*ix_rows(db, "SELECT '' LIKE zeroblob(50000)", &[])?, "1\n");
        assert_eq!(
            &*ix_rows(db, "SELECT '%a' LIKE '!%a' ESCAPE x'210078'", &[])?,
            "1\n"
        );
        assert_eq!(
            &*ix_rows(db, "SELECT like('!%a', '%a', x'210078')", &[])?,
            "1\n"
        );
        assert!(matches!(
            db.query("SELECT 'a' LIKE 'a' ESCAPE NULL")?.rows[0].vals[0],
            OwnedVal::Null
        ));
        assert!(matches!(
            db.query("SELECT NULL LIKE 'a' ESCAPE x'210078'")?.rows[0].vals[0],
            OwnedVal::Null
        ));
        assert!(matches!(
            db.query("SELECT 'a' LIKE 'a' ESCAPE x'00'"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.query("SELECT like('a', 'a', x'00')"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.query("SELECT 'a' LIKE 'a' ESCAPE x'C261'"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.query("SELECT NULL LIKE 'a' ESCAPE x'00'"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.query("SELECT NULL NOT LIKE 'a' ESCAPE x'00'"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.query("SELECT 'a' LIKE NULL ESCAPE x'00'"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.query("SELECT NULL LIKE NULL ESCAPE 'xx'"),
            Err(Error::Unsupported)
        ));
        assert_eq!(&*ix_rows(db, "SELECT x'C261' LIKE '_a'", &[])?, "1\n");
        assert_eq!(&*ix_rows(db, "SELECT x'C2C3A9' LIKE '%é%'", &[])?, "1\n");
        assert_eq!(&*ix_rows(db, "SELECT x'C2C3A980' LIKE '_é%'", &[])?, "0\n");
        assert_eq!(&*ix_rows(db, "SELECT x'C2C3A980' LIKE '%é%'", &[])?, "0\n");
        assert_eq!(&*ix_rows(db, "SELECT x'6180' LIKE 'a%'", &[])?, "1\n");
        assert_eq!(&*ix_rows(db, "SELECT x'6180' LIKE '%a%'", &[])?, "1\n");
        assert_eq!(&*ix_rows(db, "SELECT x'C3A980' LIKE 'é%'", &[])?, "0\n");
        assert_eq!(&*ix_rows(db, "SELECT x'61C3A980' LIKE '%aé%'", &[])?, "0\n");
        assert_eq!(&*ix_rows(db, "SELECT x'C3A980' LIKE 'é_'", &[])?, "0\n");
        assert_eq!(
            &*ix_rows(db, "SELECT x'C3A980' LIKE x'E3A980'", &[])?,
            "1\n"
        );
        assert_eq!(&*ix_rows(db, "SELECT x'E083A9' LIKE 'é'", &[])?, "1\n");
        assert_eq!(&*ix_rows(db, "SELECT x'C2' LIKE x'C3'", &[])?, "1\n");
        assert_eq!(
            &*ix_rows(db, "SELECT '%' LIKE x'C325' ESCAPE x'C2'", &[])?,
            "1\n"
        );
        assert_eq!(
            &*ix_rows(db, "SELECT '%' LIKE x'C3A98025' ESCAPE 'é'", &[])?,
            "0\n"
        );
        assert_eq!(
            &*ix_rows(db, "SELECT x'EFBFBE' LIKE x'EFBFBD'", &[])?,
            "0\n"
        );
        assert_eq!(
            &*ix_rows(db, "SELECT x'EFBFBF' LIKE x'EFBFBD'", &[])?,
            "0\n"
        );
        assert_eq!(
            &*ix_rows(db, "SELECT x'EFBFBE' LIKE x'EFBFBF'", &[])?,
            "0\n"
        );
        assert_eq!(
            &*ix_rows(db, "SELECT '%' LIKE x'EFBFBE25' ESCAPE x'EFBFBF'", &[])?,
            "0\n"
        );
        assert_eq!(
            &*ix_rows(db, "SELECT '%' LIKE x'EFBFBE25' ESCAPE x'EFBFBD'", &[])?,
            "0\n"
        );
        // Progressive composite-PK comparison during cursor repositioning after mutation:
        // when the leading key resolves order, an over-cap trailing key blob is not assembled.
        let _ = db.exec("CREATE TABLE cp(k INT, v BLOB, PRIMARY KEY(k, v)) WITHOUT ROWID;")?;
        let _ = db.exec("INSERT INTO cp VALUES(1, x'01'),(3, zeroblob(4000));")?;
        let mut cps = db.prepare("SELECT k FROM cp WHERE k >= 1 LIMIT 2")?;
        let cprun = 'try_25: {
            assert!(
                (match cps.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_25 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&cps, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_25 Err(e),
                    }) == 1
            );
            assert!(cps.reading.len() == 1 && !cps.reading[0].cursor.ordered[0].frames.is_empty());
            cps.reading[0].cursor.cap = 64;
            cps.reading[0].cursor.tmp.clear();
            let _ = match db.exec("INSERT INTO cp VALUES(0, x'00')") {
                Ok(v) => v,
                Err(e) => break 'try_25 Err(e),
            };
            assert!(!index_frames_current(
                &mut db.session.pager,
                &cps.reading[0].cursor.ordered[0].frames
            ));
            assert!(
                (match cps.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_25 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&cps, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_25 Err(e),
                    }) == 3
            );
            assert_eq!(cps.reading[0].cursor.tmp.len() as u64, 0);
            assert!(
                (match cps.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_25 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(cps, db)?;
        if let Err(e) = cprun {
            return Err(e.into());
        }
        // Overflowing leading PK column resolves order without assembling an over-cap suffix.
        let _ = db.exec("CREATE TABLE co(k TEXT, v BLOB, PRIMARY KEY(k, v)) WITHOUT ROWID;")?;
        let _ = db.exec("INSERT INTO co VALUES('1'||hex(zeroblob(100)), x'01'),('3'||hex(zeroblob(100)), zeroblob(4000));")?;
        let mut cos = db.prepare("SELECT length(k) FROM co WHERE k >= '1' LIMIT 2")?;
        let corun = 'try_26: {
            assert!(
                (match cos.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_26 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&cos, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_26 Err(e),
                    }) == 201
            );
            assert!(cos.reading.len() == 1 && !cos.reading[0].cursor.ordered[0].frames.is_empty());
            cos.reading[0].cursor.cap = 512;
            cos.reading[0].cursor.tmp.clear();
            let _ = match db.exec("INSERT INTO co VALUES('0', x'00')") {
                Ok(v) => v,
                Err(e) => break 'try_26 Err(e),
            };
            assert!(!index_frames_current(
                &mut db.session.pager,
                &cos.reading[0].cursor.ordered[0].frames
            ));
            assert!(
                (match cos.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_26 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&cos, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_26 Err(e),
                    }) == 201
            );
            assert!(cos.reading[0].cursor.tmp.len() < 512);
            assert!(
                (match cos.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_26 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(cos, db)?;
        if let Err(e) = corun {
            return Err(e.into());
        }
        // Leading-key tie against an over-cap trailing key suffix during repositioning yields Busy.
        let _ = db.exec("CREATE TABLE ct(k INT, v BLOB, PRIMARY KEY(k, v)) WITHOUT ROWID;")?;
        let _ = db.exec("INSERT INTO ct VALUES(3, x''),(3, zeroblob(4000));")?;
        let mut cts = db.prepare("SELECT k FROM ct WHERE k >= 3 LIMIT 2")?;
        let ctrun = 'try_27: {
            assert!(
                (match cts.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_27 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&cts, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_27 Err(e),
                    }) == 3
            );
            assert!(cts.reading.len() == 1 && !cts.reading[0].cursor.ordered[0].frames.is_empty());
            cts.reading[0].cursor.cap = 64;
            let _ = match db.exec("INSERT INTO ct VALUES(0, x'00')") {
                Ok(v) => v,
                Err(e) => break 'try_27 Err(e),
            };
            assert!(!index_frames_current(
                &mut db.session.pager,
                &cts.reading[0].cursor.ordered[0].frames
            ));
            assert!(matches!(cts.step(db), Err(Error::Busy)));
            assert_eq!(db.session.pager.err_primary, ABI_BUSY);
            Ok(())
        };
        assert!(matches!(checked_finish(cts, db), Err(Error::Busy)));
        if let Err(e) = ctrun {
            return Err(e.into());
        }
        // Fast path for valid non-ASCII UTF-8 LIKE patterns plus malformed/noncharacter edges.
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT like('%'||hex(zeroblob(500))||'é', hex(zeroblob(1250))||'é')",
                &[]
            )?,
            "1\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT like('%'||hex(zeroblob(500))||'é', hex(zeroblob(1250))||'x')",
                &[]
            )?,
            "0\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT like(hex(zeroblob(500))||'é%', hex(zeroblob(500))||'é'||hex(zeroblob(500)))",
                &[]
            )?,
            "1\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT like('%'||hex(zeroblob(500))||'é%', hex(zeroblob(600))||'é'||hex(zeroblob(600)))",
                &[]
            )?,
            "1\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT x'80' || hex(zeroblob(1250)) || 'é' LIKE '%' || hex(zeroblob(500)) || 'é'",
                &[]
            )?,
            "1\n"
        );
        assert_eq!(&*ix_rows(db, "SELECT x'C3A9' LIKE x'C389'", &[])?, "0\n");
        assert_eq!(&*ix_rows(db, "SELECT x'C2C3A9' LIKE '%é'", &[])?, "1\n");
        assert_eq!(&*ix_rows(db, "SELECT x'C3A980' LIKE '%é'", &[])?, "0\n");
        assert_eq!(&*ix_rows(db, "SELECT x'C3A980' LIKE 'é%'", &[])?, "0\n");
        assert_eq!(&*ix_rows(db, "SELECT x'E083A9' LIKE '%é'", &[])?, "1\n");
        assert_eq!(
            &*ix_rows(db, "SELECT x'EFBFBE' LIKE '%'||x'EFBFBF'", &[])?,
            "0\n"
        );
        assert_eq!(
            &*ix_rows(db, "SELECT x'EFBFBE' LIKE '%'||x'EFBFBE'", &[])?,
            "1\n"
        );
        assert_eq!(&*ix_rows(db, "SELECT x'E080AF' LIKE '%/'", &[])?, "0\n");
        assert_eq!(
            &*ix_rows(db, "SELECT x'EFBFBD808080808080' LIKE x'EFBFBD'", &[])?,
            "1\n"
        );
        assert_eq!(
            &*ix_rows(db, "SELECT x'C3A9808080808083A9' LIKE x'C3A9'", &[])?,
            "1\n"
        );
        assert_eq!(&*ix_rows(db, "SELECT x'C3A96180' LIKE 'éa%'", &[])?, "1\n");
        assert_eq!(&*ix_rows(db, "SELECT x'C3A9C2' LIKE 'é%'", &[])?, "1\n");
        assert_eq!(&*ix_rows(db, "SELECT x'C3A90080' LIKE 'é'", &[])?, "1\n");
        assert_eq!(&*ix_rows(db, "SELECT x'6100C3A9' LIKE '%é'", &[])?, "0\n");
        assert_eq!(
            &*ix_rows(db, "SELECT x'C2' LIKE '%'||x'EFBFBD'", &[])?,
            "1\n"
        );
        Ok(())
    }
}

#[test]
fn index_cmp_text_fast_swar_and_scalar_boundaries_match_compare_text() -> TestResult {
    let edges: Vec<u8> = vec![
        0x00, 0x01, 0x20, 0x40, 0x41, 0x5a, 0x5b, 0x61, 0x7a, 0x7f, 0x80, 0x81, 0xc1, 0xe1, 0xff,
    ];
    for &coll in [Collation::Binary, Collation::NoCase, Collation::RTrim].iter() {
        for &len in [
            0u64, 1u64, 7u64, 8u64, 9u64, 15u64, 16u64, 17u64, 31u64, 32u64, 33u64,
        ]
        .iter()
        {
            let mut a: Vec<u8> = Vec::new();
            let mut b: Vec<u8> = Vec::new();
            for k in 0..len {
                let ch: u8 = if (k & 1) == 0 {
                    0x41 + (k % 26) as u8
                } else {
                    0x61 + (k % 26) as u8
                };
                a.push(ch);
                b.push(if (k & 1) == 0 { ch + 32 } else { ch - 32 });
            }
            assert!(cmp_text_fast(&a, &b, coll_tag(coll)) == compare_text(&a, &b, coll));
            if len > 0 {
                for &pos in [0u64, len / 2, len - 1].iter() {
                    let saved = a[pos as usize];
                    let saved_b = b[pos as usize];
                    for &ea in edges.iter() {
                        a[pos as usize] = ea;
                        for &eb in edges.iter() {
                            b[pos as usize] = eb;
                            assert!(
                                cmp_text_fast(&a, &b, coll_tag(coll)) == compare_text(&a, &b, coll)
                            );
                        }
                    }
                    a[pos as usize] = saved;
                    b[pos as usize] = saved_b;
                }
            }
        }
        for pair in [
            (own_bytes(b"A\x00Z00000"), own_bytes(b"a\x00X00000")),
            (own_bytes(b"A\x00Z00000"), own_bytes(b"a\x00X000009")),
            (own_bytes(b"keyuser_000001"), own_bytes(b"KEYUSER_000001")),
            (own_bytes(b"keyuser_000001"), own_bytes(b"KEYUSER_000002")),
            (own_bytes(b"keyuser_000001  "), own_bytes(b"keyuser_000001")),
            (own_bytes(b"a\x80\x00bcdef"), own_bytes(b"A\x80\x00XYZ12")),
        ]
        .iter()
        {
            let (sa, sb) = pair;
            assert!(cmp_text_fast(sa, sb, coll_tag(coll)) == compare_text(sa, sb, coll));
        }
    }
    Ok(())
}

#[test]
fn index_scalar_access_col_order_matches_interval_order_across_types_and_serials() -> TestResult {
    let lits: &[u8] = b"alpha042beta";
    let payload: &[u8] = &[
        0x7f, 0xf8, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x40, 0x24, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x0a, 0x41, 0x4c, 0x50, 0x48, 0x41, 0x61, 0x6c, 0x70, 0x68, 0x61, 0x41, 0x00,
    ];
    let samples: Vec<(u64, u64)> = vec![
        (0, 0),
        (8, 0),
        (9, 0),
        (2, 16),
        (7, 0),
        (7, 8),
        (23, 18),
        (23, 23),
        (22, 18),
        (17, 28),
        (16, 28),
        (12, 0),
        (13, 0),
    ];
    for &desc in [false, true].iter() {
        for &coll in [Collation::Binary, Collation::NoCase].iter() {
            let key = IndexKey {
                column: 0,
                coll,
                desc,
            };
            for &aff in [
                Affinity::None,
                Affinity::Integer,
                Affinity::Real,
                Affinity::Text,
            ]
            .iter()
            {
                let cases: Vec<IndexAccess> = vec![
                    IndexAccess::All,
                    IndexAccess::Bounded(
                        key,
                        aff,
                        Bounds {
                            lo: Some(Edge {
                                value: Val::Int(10),
                                inclusive: true,
                            }),
                            hi: None,
                            equal: true,
                        },
                    ),
                    IndexAccess::Bounded(
                        key,
                        aff,
                        Bounds {
                            lo: Some(Edge {
                                value: Val::LitText { off: 0, len: 5 },
                                inclusive: true,
                            }),
                            hi: None,
                            equal: true,
                        },
                    ),
                    IndexAccess::Bounded(
                        key,
                        aff,
                        Bounds {
                            lo: None,
                            hi: None,
                            equal: true,
                        },
                    ),
                    IndexAccess::Bounded(
                        key,
                        aff,
                        Bounds {
                            lo: Some(Edge {
                                value: Val::Int(1),
                                inclusive: false,
                            }),
                            hi: Some(Edge {
                                value: Val::Int(10),
                                inclusive: true,
                            }),
                            equal: false,
                        },
                    ),
                    IndexAccess::Bounded(
                        key,
                        aff,
                        Bounds {
                            lo: None,
                            hi: Some(Edge {
                                value: Val::Int(10),
                                inclusive: false,
                            }),
                            equal: false,
                        },
                    ),
                    IndexAccess::Bounded(
                        key,
                        aff,
                        Bounds {
                            lo: Some(Edge {
                                value: Val::LitText { off: 0, len: 5 },
                                inclusive: true,
                            }),
                            hi: Some(Edge {
                                value: Val::LitText { off: 8, len: 4 },
                                inclusive: false,
                            }),
                            equal: false,
                        },
                    ),
                    IndexAccess::Composite(CompositeSpec {
                        eq_count: 4,
                        has_range: true,
                        eq_keys: [key, key, key, key],
                        eq_affs: [aff, aff, aff, aff],
                        eq_vals: [
                            BoundVal::Lit(Val::Int(10)),
                            BoundVal::Lit(Val::LitText { off: 0, len: 5 }),
                            BoundVal::Lit(Val::Int(0)),
                            BoundVal::Lit(Val::Real(10.0)),
                        ],
                        range_key: key,
                        range_aff: aff,
                        range_lo: Some(KeyEdge {
                            value: BoundVal::Lit(Val::LitText { off: 0, len: 5 }),
                            inclusive: true,
                        }),
                        range_hi: Some(KeyEdge {
                            value: BoundVal::BlobByte(0),
                            inclusive: false,
                        }),
                        like_byte: 0,
                    }),
                    IndexAccess::Composite(CompositeSpec {
                        eq_count: 0,
                        has_range: true,
                        range_key: key,
                        range_aff: aff,
                        range_lo: Some(KeyEdge {
                            value: BoundVal::Lit(Val::LitText { off: 0, len: 5 }),
                            inclusive: true,
                        }),
                        range_hi: Some(KeyEdge {
                            value: BoundVal::PlusByte {
                                off: 0,
                                len: 4,
                                last: 0x62,
                            },
                            inclusive: false,
                        }),
                        like_byte: 0,
                        eq_keys: [EMPTY_INDEX_KEY; 4],
                        eq_affs: [Affinity::None; 4],
                        eq_vals: [BoundVal::Lit(Val::Null); 4],
                    }),
                    IndexAccess::Composite(CompositeSpec {
                        eq_count: 0,
                        has_range: true,
                        range_key: key,
                        range_aff: aff,
                        range_lo: Some(KeyEdge {
                            value: BoundVal::Lit(Val::LitText { off: 0, len: 5 }),
                            inclusive: true,
                        }),
                        range_hi: Some(KeyEdge {
                            value: BoundVal::Concat {
                                a_off: 0,
                                a_len: 5,
                                b_off: 5,
                                b_len: 3,
                            },
                            inclusive: true,
                        }),
                        like_byte: 0,
                        eq_keys: [EMPTY_INDEX_KEY; 4],
                        eq_affs: [Affinity::None; 4],
                        eq_vals: [BoundVal::Lit(Val::Null); 4],
                    }),
                    IndexAccess::Composite(CompositeSpec {
                        eq_count: 0,
                        has_range: true,
                        range_key: key,
                        range_aff: aff,
                        range_lo: Some(KeyEdge {
                            value: BoundVal::BlobByte(0x41),
                            inclusive: true,
                        }),
                        range_hi: Some(KeyEdge {
                            value: BoundVal::BlobByte(0x62),
                            inclusive: false,
                        }),
                        like_byte: 0,
                        eq_keys: [EMPTY_INDEX_KEY; 4],
                        eq_affs: [Affinity::None; 4],
                        eq_vals: [BoundVal::Lit(Val::Null); 4],
                    }),
                ];
                for ci in 0..cases.len() as u64 {
                    let acc = cases[ci as usize];
                    let cols = access_cols(&acc);
                    let max_c = if cols == 0 { 1u64 } else { cols };
                    for col in 0..max_c {
                        for &(ser, off) in samples.iter() {
                            let got = access_col_order(payload, ser, off, col, &acc, lits)?;
                            let want = access_col_order_slow(payload, ser, off, col, &acc, lits)?;
                            assert!(got == want);
                        }
                    }
                }
            }
        }
    }
    let key = IndexKey {
        column: 0,
        coll: Collation::Binary,
        desc: false,
    };
    let eq_none = IndexAccess::Bounded(
        key,
        Affinity::Integer,
        Bounds {
            lo: None,
            hi: None,
            equal: true,
        },
    );
    let eq_int = IndexAccess::Bounded(
        key,
        Affinity::Integer,
        Bounds {
            lo: Some(Edge {
                value: Val::Int(1),
                inclusive: true,
            }),
            hi: None,
            equal: true,
        },
    );
    assert!(matches!(
        access_col_order(payload, 10, 0, 0, &eq_none, lits),
        Err(Error::Unsupported)
    ));
    assert!(matches!(
        access_col_order(payload, 11, 0, 0, &eq_int, lits),
        Err(Error::Unsupported)
    ));
    Ok(())
}

#[test]
fn index_cursor_park_and_reopen_recycle_owned_buffer_and_preserve_like_phase_parity() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/cur_park.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA page_size=512; CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT COLLATE NOCASE, pad TEXT); CREATE INDEX ia ON t(x); CREATE INDEX id ON t(x DESC);")?;
        let _ = db.exec("CREATE TABLE twr(a INT, b TEXT, c INT, d TEXT, e INT, PRIMARY KEY(a, b, c, d)) WITHOUT ROWID;")?;
        let _ = db.exec("BEGIN;")?;
        for i in 0..120i64 {
            let tag = if i < 100 { "aaa_" } else { "zzz_" };
            let rid = i + 1;
            let x = tag.as_bytes().to_vec();
            let p = "payload_".as_bytes().to_vec();
            let b0 = i % 5;
            let bk = "k_".as_bytes().to_vec();
            let dk = "s_".as_bytes().to_vec();
            ix_exec_param(
                db,
                "INSERT INTO t VALUES(?1, ?2 || ?3, ?4 || ?3)",
                &[
                    OwnedVal::Int(rid),
                    OwnedVal::Text(x),
                    OwnedVal::Int(i),
                    OwnedVal::Text(p),
                ],
            )?;
            ix_exec_param(
                db,
                "INSERT INTO twr VALUES(?1, ?2 || ?3, ?4, ?5 || ?6, ?7)",
                &[
                    OwnedVal::Int(i % 3),
                    OwnedVal::Text(bk),
                    OwnedVal::Int(b0),
                    OwnedVal::Int(i % 7),
                    OwnedVal::Text(dk),
                    OwnedVal::Int(i),
                    OwnedVal::Int(i * 2),
                ],
            )?;
        }
        let _ = db.exec("INSERT INTO t VALUES(200, NULL, 'n'),(201, '', 'e'),(202, X'4131', 'b1'),(203, X'7a31', 'b2'); COMMIT;")?;
        // Reuse one prepared statement across 4-column composite PK hits and misses (park + reopen).
        let mut st =
            db.prepare("SELECT e FROM twr WHERE a = ?1 AND b = ?2 AND c = ?3 AND d = ?4")?;
        let run = 'try_28: {
            for i in 0..40i64 {
                let m = i % 5;
                let b1 = Str::from(format!("k_{m}"));
                let d1 = Str::from(format!("s_{i}"));
                match st.bind(1, &OwnedVal::Int(i % 3)) {
                    Ok(v) => v,
                    Err(e) => break 'try_28 Err(e),
                };
                match st.bind(2, &OwnedVal::Text(b1.as_bytes().to_vec())) {
                    Ok(v) => v,
                    Err(e) => break 'try_28 Err(e),
                };
                match st.bind(3, &OwnedVal::Int(i % 7)) {
                    Ok(v) => v,
                    Err(e) => break 'try_28 Err(e),
                };
                match st.bind(4, &OwnedVal::Text(d1.as_bytes().to_vec())) {
                    Ok(v) => v,
                    Err(e) => break 'try_28 Err(e),
                };
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_28 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_28 Err(e),
                        }) == i * 2
                );
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_28 Err(e),
                    }) == StepResult::Done
                );
                match st.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_28 Err(e),
                };
            }
            match st.bind(1, &OwnedVal::Int(0)) {
                Ok(v) => v,
                Err(e) => break 'try_28 Err(e),
            };
            match st.bind(2, &OwnedVal::Text(own_bytes(b"k_0"))) {
                Ok(v) => v,
                Err(e) => break 'try_28 Err(e),
            };
            match st.bind(3, &OwnedVal::Int(0)) {
                Ok(v) => v,
                Err(e) => break 'try_28 Err(e),
            };
            match st.bind(4, &OwnedVal::Text(own_bytes(b"missing"))) {
                Ok(v) => v,
                Err(e) => break 'try_28 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_28 Err(e),
                }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_28 Err(e),
            }
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        // Direct IndexCursor.park / reopen cycle on owned and borrowed cursors plus double-park.
        let p = test_pager("/cur_park.db", 16)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let s = load_schema(p)?;
        let root = s.indexes[0].root;
        let mut ic = IndexCursor::open(p, root, None);
        assert!(matches!(ic.next(p, b"")?, Some(_)));
        assert!(!ic.frames.is_empty() && ic.frames[ic.frames.len() - 1].bytes.capacity() > 0);
        ic.park();
        assert!(ic.frames.is_empty() && !ic.has_seek && ic.spare.capacity() > 0);
        let saved_cap = ic.spare.capacity() as u64;
        ic.park();
        assert!(ic.frames.is_empty() && !ic.has_seek && ic.spare.capacity() as u64 == saved_cap);
        ic.reopen(
            p,
            root,
            Some(IndexPlan {
                root,
                arity: 1,
                access: IndexAccess::All,
                tail: IndexTail::Rowid,
                unique_eq: false,
                all_stripped: false,
            }),
            true,
            0,
        );
        assert!(ic.has_seek && ic.borrowed);
        assert!(matches!(ic.next(p, b"")?, Some(_)));
        assert!(!ic.has_seek);
        while matches!(ic.next(p, b"")?, Some(_)) {}
        assert_eq!(ic.frames.len() as u64, 0);
        ic.park();
        // LIKE phase-1 skip on EOF never drops matching TEXT/BLOB rows in ASC or DESC.
        for &hint in ["", "INDEXED BY ia", "INDEXED BY id"].iter() {
            for &pat in ["aaa%", "zzz%", "nomatch%", "a%"].iter() {
                let want = ix_rows(
                    db,
                    &Str::from(format!(
                        "SELECT id FROM t NOT INDEXED WHERE x LIKE '{pat}' ORDER BY id"
                    )),
                    &[],
                )?;
                assert_eq!(
                    &*ix_rows(
                        db,
                        &Str::from(format!(
                            "SELECT id FROM t {hint} WHERE x LIKE '{pat}' ORDER BY id"
                        )),
                        &[]
                    )?,
                    &*want
                );
            }
        }
        let _ = db.exec("CREATE TABLE to_end(id INTEGER PRIMARY KEY, x TEXT COLLATE NOCASE); CREATE INDEX iea ON to_end(x); CREATE INDEX ied ON to_end(x DESC); INSERT INTO to_end VALUES(1,'m1'),(2,'m2'),(3,'z9');")?;
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT count(*) FROM to_end INDEXED BY iea WHERE x LIKE 'z%'",
                &[]
            )?,
            "1\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT count(*) FROM to_end INDEXED BY ied WHERE x LIKE 'z%'",
                &[]
            )?,
            "1\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT count(*) FROM to_end INDEXED BY iea WHERE x LIKE 'z%' AND x >= X'50'",
                &[]
            )?,
            "0\n"
        );
        Ok(())
    }
}

pub fn ix_insert_raw(path: &str, table: &str, row: WriteRow) -> Result<(), Error> {
    let s = write_session(path, "")?;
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

pub fn ix_make_key(len: u64, fill: u8, diff_pos: u64, diff_byte: u8) -> Vec<u8> {
    let mut b = Vec::with_capacity(len as usize);
    for i in 0..len {
        b.push(if i == diff_pos { diff_byte } else { fill });
    }
    b
}

#[test]
fn index_fast_seek_without_rowid_text_lengths_0_64_high_bit_utf_8_nul_prefix_and_overflow()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/idx_fast_wr_txt.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "PRAGMA page_size=4096; CREATE TABLE wr(k TEXT PRIMARY KEY, v INT) WITHOUT ROWID;",
        )?;
        let _ = db.exec("BEGIN;")?;
        // Lengths 0..=64 crossing 4/8/16/24/32/57/64 byte boundaries.
        for len in 0..65u64 {
            let k = ix_make_key(len, b'm', 999, 0);
            ix_exec_param(
                db,
                "INSERT INTO wr VALUES(?1, ?2)",
                &[OwnedVal::Text(k), OwnedVal::Int(len as i64)],
            )?;
        }
        // Differing at byte 0, 7, 8, 15, 16, final byte for 20-byte and 32-byte keys.
        for &pos in [0u64, 7, 8, 15, 16, 19].iter() {
            let k = ix_make_key(20, b'm', pos, b'n');
            ix_exec_param(
                db,
                "INSERT INTO wr VALUES(?1, ?2)",
                &[OwnedVal::Text(k), OwnedVal::Int(1000 + pos as i64)],
            )?;
        }
        for &pos in [0u64, 7, 8, 15, 16, 23, 24, 31].iter() {
            let k = ix_make_key(32, b'm', pos, b'p');
            ix_exec_param(
                db,
                "INSERT INTO wr VALUES(?1, ?2)",
                &[OwnedVal::Text(k), OwnedVal::Int(2000 + pos as i64)],
            )?;
        }
        // Prefix-equal and high-bit unsigned bytes (0x7f < 0x80 < 0xff) and embedded NUL.
        let _ = db.exec("INSERT INTO wr VALUES('a', 3001), ('ab', 3002), ('abcdefgh', 3003), ('abcdefghi', 3004), ('key_00001234', 3005), ('key_00001234a', 3006);")?;
        let b7f = own_bytes(b"\x7f");
        let b80 = own_bytes(b"\x80");
        let bff = own_bytes(b"\xff");
        let b7f8 = ix_make_key(8, b'a', 7, 0x7f);
        let b808 = ix_make_key(8, b'a', 7, 0x80);
        let bff8 = ix_make_key(8, b'a', 7, 0xff);
        // High-bit comparisons at byte 0 of 4-7 B (load_u32_be MSB) and 8+ B (load_u64_be MSB) keys.
        let b7f5_0 = ix_make_key(5, b'a', 0, 0x7f);
        let b805_0 = ix_make_key(5, b'a', 0, 0x80);
        let bff5_0 = ix_make_key(5, b'a', 0, 0xff);
        let b7f8_0 = ix_make_key(8, b'b', 0, 0x7f);
        let b808_0 = ix_make_key(8, b'b', 0, 0x80);
        let bff8_0 = ix_make_key(8, b'b', 0, 0xff);
        let b7f12_0 = ix_make_key(12, b'c', 0, 0x7f);
        let b8012_0 = ix_make_key(12, b'c', 0, 0x80);
        let bff12_0 = ix_make_key(12, b'c', 0, 0xff);
        let bnul1 = own_bytes(b"xy\x00a");
        let bnul2 = own_bytes(b"xy\x00b");
        let bnul3 = own_bytes(b"xy\x00\x00");
        ix_exec_param(
            db,
            "INSERT INTO wr VALUES(?1, 3010)",
            &[OwnedVal::Text(b7f)],
        )?;
        ix_exec_param(
            db,
            "INSERT INTO wr VALUES(?1, 3011)",
            &[OwnedVal::Text(b80)],
        )?;
        ix_exec_param(
            db,
            "INSERT INTO wr VALUES(?1, 3012)",
            &[OwnedVal::Text(bff)],
        )?;
        ix_exec_param(
            db,
            "INSERT INTO wr VALUES(?1, 3013)",
            &[OwnedVal::Text(b7f8)],
        )?;
        ix_exec_param(
            db,
            "INSERT INTO wr VALUES(?1, 3014)",
            &[OwnedVal::Text(b808)],
        )?;
        ix_exec_param(
            db,
            "INSERT INTO wr VALUES(?1, 3015)",
            &[OwnedVal::Text(bff8)],
        )?;
        ix_exec_param(
            db,
            "INSERT INTO wr VALUES(?1, 3020)",
            &[OwnedVal::Text(b7f5_0)],
        )?;
        ix_exec_param(
            db,
            "INSERT INTO wr VALUES(?1, 3021)",
            &[OwnedVal::Text(b805_0)],
        )?;
        ix_exec_param(
            db,
            "INSERT INTO wr VALUES(?1, 3022)",
            &[OwnedVal::Text(bff5_0)],
        )?;
        ix_exec_param(
            db,
            "INSERT INTO wr VALUES(?1, 3023)",
            &[OwnedVal::Text(b7f8_0)],
        )?;
        ix_exec_param(
            db,
            "INSERT INTO wr VALUES(?1, 3024)",
            &[OwnedVal::Text(b808_0)],
        )?;
        ix_exec_param(
            db,
            "INSERT INTO wr VALUES(?1, 3025)",
            &[OwnedVal::Text(bff8_0)],
        )?;
        ix_exec_param(
            db,
            "INSERT INTO wr VALUES(?1, 3026)",
            &[OwnedVal::Text(b7f12_0)],
        )?;
        ix_exec_param(
            db,
            "INSERT INTO wr VALUES(?1, 3027)",
            &[OwnedVal::Text(b8012_0)],
        )?;
        ix_exec_param(
            db,
            "INSERT INTO wr VALUES(?1, 3028)",
            &[OwnedVal::Text(bff12_0)],
        )?;
        ix_exec_param(
            db,
            "INSERT INTO wr VALUES(?1, 3016)",
            &[OwnedVal::Text(bnul1)],
        )?;
        ix_exec_param(
            db,
            "INSERT INTO wr VALUES(?1, 3017)",
            &[OwnedVal::Text(bnul2)],
        )?;
        ix_exec_param(
            db,
            "INSERT INTO wr VALUES(?1, 3018)",
            &[OwnedVal::Text(bnul3)],
        )?;
        // Overflow key > 4096 B spanning multiple overflow pages.
        let big_a = ix_make_key(4500, b'q', 4499, b'1');
        let big_b = ix_make_key(4500, b'q', 4499, b'2');
        ix_exec_param(
            db,
            "INSERT INTO wr VALUES(?1, 4001)",
            &[OwnedVal::Text(big_a)],
        )?;
        ix_exec_param(
            db,
            "INSERT INTO wr VALUES(?1, 4002)",
            &[OwnedVal::Text(big_b)],
        )?;
        let _ = db.exec("COMMIT;")?;
        for len in 0..65u64 {
            let k1 = ix_make_key(len, b'm', 999, 0);
            let lv = len as i64;
            assert_eq!(
                &*ix_rows(db, "SELECT v FROM wr WHERE k = ?1", &[OwnedVal::Text(k1)])?,
                &*Str::from(format!("{lv}\n"))
            );
            let mut km = ix_make_key(len, b'm', 999, 0);
            km.push(b'!');
            assert_eq!(
                &*ix_rows(db, "SELECT v FROM wr WHERE k = ?1", &[OwnedVal::Text(km)])?,
                ""
            );
        }
        for &pos in [0u64, 7, 8, 15, 16, 19].iter() {
            let k = ix_make_key(20, b'm', pos, b'n');
            let pv = 1000 + pos as i64;
            assert_eq!(
                &*ix_rows(db, "SELECT v FROM wr WHERE k = ?1", &[OwnedVal::Text(k)])?,
                &*Str::from(format!("{pv}\n"))
            );
            let km = ix_make_key(20, b'm', pos, b'o');
            assert_eq!(
                &*ix_rows(db, "SELECT v FROM wr WHERE k = ?1", &[OwnedVal::Text(km)])?,
                ""
            );
        }
        for &pos in [0u64, 7, 8, 15, 16, 23, 24, 31].iter() {
            let k = ix_make_key(32, b'm', pos, b'p');
            let pv = 2000 + pos as i64;
            assert_eq!(
                &*ix_rows(db, "SELECT v FROM wr WHERE k = ?1", &[OwnedVal::Text(k)])?,
                &*Str::from(format!("{pv}\n"))
            );
        }
        assert_eq!(&*ix_rows(db, "SELECT v FROM wr WHERE k = ''", &[])?, "0\n");
        assert_eq!(
            &*ix_rows(db, "SELECT v FROM wr WHERE k = 'a'", &[])?,
            "3001\n"
        );
        assert_eq!(
            &*ix_rows(db, "SELECT v FROM wr WHERE k = 'ab'", &[])?,
            "3002\n"
        );
        assert_eq!(&*ix_rows(db, "SELECT v FROM wr WHERE k = 'abc'", &[])?, "");
        assert_eq!(
            &*ix_rows(db, "SELECT v FROM wr WHERE k = 'abcdefgh'", &[])?,
            "3003\n"
        );
        assert_eq!(
            &*ix_rows(db, "SELECT v FROM wr WHERE k = 'abcdefghi'", &[])?,
            "3004\n"
        );
        assert_eq!(
            &*ix_rows(db, "SELECT v FROM wr WHERE k = 'key_00001234'", &[])?,
            "3005\n"
        );
        assert_eq!(
            &*ix_rows(db, "SELECT v FROM wr WHERE k = 'key_00001234a'", &[])?,
            "3006\n"
        );
        assert_eq!(
            &*ix_rows(db, "SELECT v FROM wr WHERE k = 'key_00001235'", &[])?,
            ""
        );
        let q7f = own_bytes(b"\x7f");
        let q80 = own_bytes(b"\x80");
        let qff = own_bytes(b"\xff");
        let q7f2 = own_bytes(b"\x7f");
        let qff2 = own_bytes(b"\xff");
        assert_eq!(
            &*ix_rows(db, "SELECT v FROM wr WHERE k = ?1", &[OwnedVal::Text(q7f)])?,
            "3010\n"
        );
        assert_eq!(
            &*ix_rows(db, "SELECT v FROM wr WHERE k = ?1", &[OwnedVal::Text(q80)])?,
            "3011\n"
        );
        assert_eq!(
            &*ix_rows(db, "SELECT v FROM wr WHERE k = ?1", &[OwnedVal::Text(qff)])?,
            "3012\n"
        );
        // Byte-0 0x7f/0x80/0xff keys across 1 B, 5 B (4-7 B), 8 B, and 12 B (8+ B) sort strictly unsigned.
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT v FROM wr WHERE k >= ?1 AND k <= ?2 ORDER BY k",
                &[OwnedVal::Text(q7f2), OwnedVal::Text(qff2)]
            )?,
            "3010\n3020\n3023\n3026\n3011\n3021\n3024\n3027\n3012\n"
        );
        let q7f5 = ix_make_key(5, b'a', 0, 0x7f);
        let q805 = ix_make_key(5, b'a', 0, 0x80);
        let qff5 = ix_make_key(5, b'a', 0, 0xff);
        let q7f8_0 = ix_make_key(8, b'b', 0, 0x7f);
        let q808_0 = ix_make_key(8, b'b', 0, 0x80);
        let qff8_0 = ix_make_key(8, b'b', 0, 0xff);
        let q7f12_0 = ix_make_key(12, b'c', 0, 0x7f);
        let q8012_0 = ix_make_key(12, b'c', 0, 0x80);
        let qff12_0 = ix_make_key(12, b'c', 0, 0xff);
        let q815_miss = ix_make_key(5, b'a', 0, 0x81);
        let q8112_miss = ix_make_key(12, b'c', 0, 0x81);
        assert_eq!(
            &*ix_rows(db, "SELECT v FROM wr WHERE k = ?1", &[OwnedVal::Text(q7f5)])?,
            "3020\n"
        );
        assert_eq!(
            &*ix_rows(db, "SELECT v FROM wr WHERE k = ?1", &[OwnedVal::Text(q805)])?,
            "3021\n"
        );
        assert_eq!(
            &*ix_rows(db, "SELECT v FROM wr WHERE k = ?1", &[OwnedVal::Text(qff5)])?,
            "3022\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT v FROM wr WHERE k = ?1",
                &[OwnedVal::Text(q7f8_0)]
            )?,
            "3023\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT v FROM wr WHERE k = ?1",
                &[OwnedVal::Text(q808_0)]
            )?,
            "3024\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT v FROM wr WHERE k = ?1",
                &[OwnedVal::Text(qff8_0)]
            )?,
            "3025\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT v FROM wr WHERE k = ?1",
                &[OwnedVal::Text(q7f12_0)]
            )?,
            "3026\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT v FROM wr WHERE k = ?1",
                &[OwnedVal::Text(q8012_0)]
            )?,
            "3027\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT v FROM wr WHERE k = ?1",
                &[OwnedVal::Text(qff12_0)]
            )?,
            "3028\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT v FROM wr WHERE k = ?1",
                &[OwnedVal::Text(q815_miss)]
            )?,
            ""
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT v FROM wr WHERE k = ?1",
                &[OwnedVal::Text(q8112_miss)]
            )?,
            ""
        );
        let qff_lo = own_bytes(b"\xff");
        let qff_hi = ix_make_key(12, b'c', 0, 0xff);
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT v FROM wr WHERE k >= ?1 AND k <= ?2 ORDER BY k",
                &[OwnedVal::Text(qff_lo), OwnedVal::Text(qff_hi)]
            )?,
            "3012\n3022\n3025\n3028\n"
        );
        let q808 = ix_make_key(8, b'a', 7, 0x80);
        assert_eq!(
            &*ix_rows(db, "SELECT v FROM wr WHERE k = ?1", &[OwnedVal::Text(q808)])?,
            "3014\n"
        );
        let qn1 = own_bytes(b"xy\x00a");
        let qn2 = own_bytes(b"xy\x00b");
        let qn3 = own_bytes(b"xy\x00\x00");
        assert_eq!(
            &*ix_rows(db, "SELECT v FROM wr WHERE k = ?1", &[OwnedVal::Text(qn1)])?,
            "3016\n"
        );
        assert_eq!(
            &*ix_rows(db, "SELECT v FROM wr WHERE k = ?1", &[OwnedVal::Text(qn2)])?,
            "3017\n"
        );
        assert_eq!(
            &*ix_rows(db, "SELECT v FROM wr WHERE k = ?1", &[OwnedVal::Text(qn3)])?,
            "3018\n"
        );
        let qb1 = ix_make_key(4500, b'q', 4499, b'1');
        let qb2 = ix_make_key(4500, b'q', 4499, b'2');
        let qbm = ix_make_key(4500, b'q', 4499, b'3');
        assert_eq!(
            &*ix_rows(db, "SELECT v FROM wr WHERE k = ?1", &[OwnedVal::Text(qb1)])?,
            "4001\n"
        );
        assert_eq!(
            &*ix_rows(db, "SELECT v FROM wr WHERE k = ?1", &[OwnedVal::Text(qb2)])?,
            "4002\n"
        );
        assert_eq!(
            &*ix_rows(db, "SELECT v FROM wr WHERE k = ?1", &[OwnedVal::Text(qbm)])?,
            ""
        );
        Ok(())
    }
}

#[test]
fn index_fast_seek_int_numeric_boundaries_cross_class_keys_null_unique_nocase_rtrim_desc()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let p = "/idx_fast_num.db";
        {
            let db = Database::open_writer(p, "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("CREATE TABLE wri(k INTEGER PRIMARY KEY, v INT) WITHOUT ROWID;")?;
            let _ = db.exec("CREATE TABLE wrn(k NUMERIC PRIMARY KEY, v INT) WITHOUT ROWID;")?;
            let _ = db.exec("CREATE TABLE ui(id INTEGER PRIMARY KEY, k INT UNIQUE, v INT);")?;
            let _ = db.exec("CREATE TABLE ut(id INTEGER PRIMARY KEY, k TEXT UNIQUE, v INT);")?;
            let _ = db.exec("CREATE TABLE un(id INTEGER PRIMARY KEY, k TEXT UNIQUE, v INT);")?;
            let _ = db.exec(
                "CREATE TABLE unc(id INTEGER PRIMARY KEY, k TEXT COLLATE NOCASE UNIQUE, v INT);",
            )?;
            let _ = db.exec(
                "CREATE TABLE urt(id INTEGER PRIMARY KEY, k TEXT COLLATE RTRIM UNIQUE, v INT);",
            )?;
            let _ = db.exec("CREATE TABLE ud(id INTEGER PRIMARY KEY, k INT); CREATE UNIQUE INDEX iud ON ud(k DESC);")?;
            let _ = db.exec("BEGIN;")?;
            let vals: Vec<i64> = vec![
                -9223372036854775807 - 1,
                -140737488355329,
                -140737488355328,
                -2147483649,
                -2147483648,
                -8388609,
                -8388608,
                -32769,
                -32768,
                -129,
                -128,
                -1,
                0,
                1,
                12,
                127,
                128,
                32767,
                32768,
                8388607,
                8388608,
                2147483647,
                2147483648,
                140737488355327,
                140737488355328,
                9223372036854775807,
            ];
            for i in 0..vals.len() as u64 {
                let x = vals[i as usize];
                let tag = i as i64 + 1;
                ix_exec_param(
                    db,
                    "INSERT INTO wri VALUES(?1, ?2)",
                    &[OwnedVal::Int(x), OwnedVal::Int(tag)],
                )?;
                ix_exec_param(
                    db,
                    "INSERT INTO wrn VALUES(?1, ?2)",
                    &[OwnedVal::Int(x), OwnedVal::Int(tag)],
                )?;
                ix_exec_param(
                    db,
                    "INSERT INTO ud VALUES(?1, ?2)",
                    &[OwnedVal::Int(tag), OwnedVal::Int(x)],
                )?;
            }
            let _ = db.exec(
                "INSERT INTO wrn VALUES(12.5, 901), (-0.5, 902), (9223372036854775808.0, 903);",
            )?;
            let _ = db.exec("INSERT INTO ui VALUES(1, 12, 10), (2, 13, 20);")?;
            let _ = db.exec("INSERT INTO ut VALUES(1, '12', 10), (2, 'alpha', 20);")?;
            let _ = db.exec(
                "INSERT INTO un VALUES(1, NULL, 1), (2, NULL, 2), (3, NULL, 3), (4, 'a', 4);",
            )?;
            let _ = db.exec("INSERT INTO unc VALUES(1, 'Key_00001234', 11), (2, 'MiXeD_Long_Key_12345', 22), (3, 'short', 33);")?;
            let nc_n1 = own_bytes(b"ab\x00x");
            let nc_n2 = own_bytes(b"ab\x00xy");
            ix_exec_param(
                db,
                "INSERT INTO unc VALUES(4, ?1, 44)",
                &[OwnedVal::Text(nc_n1)],
            )?;
            ix_exec_param(
                db,
                "INSERT INTO unc VALUES(5, ?1, 55)",
                &[OwnedVal::Text(nc_n2)],
            )?;
            let _ = db.exec("INSERT INTO urt VALUES(1, 'pad', 77), (2, 'other', 88);")?;
            let _ = db.exec("COMMIT;")?;
        }
        // Coexisting raw TEXT '12' / INT 12 in UNIQUE indexes (must not trigger premature 1-row stop).
        ix_insert_raw(
            p,
            "ui",
            WriteRow {
                id: 3,
                vals: vec![
                    OwnedVal::Int(3),
                    OwnedVal::Text(own_bytes(b"12")),
                    OwnedVal::Int(30),
                ],
            },
        )?;
        ix_insert_raw(
            p,
            "ut",
            WriteRow {
                id: 3,
                vals: vec![OwnedVal::Int(3), OwnedVal::Int(12), OwnedVal::Int(30)],
            },
        )?;
        {
            let db = Database::open_writer(p, "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert_eq!(
                &*ix_rows(db, "SELECT v FROM wri WHERE k = -9223372036854775808", &[])?,
                "1\n"
            );
            assert_eq!(
                &*ix_rows(db, "SELECT v FROM wri WHERE k = 9223372036854775807", &[])?,
                "26\n"
            );
            assert_eq!(&*ix_rows(db, "SELECT v FROM wri WHERE k = 0", &[])?, "13\n");
            assert_eq!(
                &*ix_rows(db, "SELECT v FROM wri WHERE k = -0.0", &[])?,
                "13\n"
            );
            assert_eq!(
                &*ix_rows(db, "SELECT v FROM wri WHERE k = 12.0", &[])?,
                "15\n"
            );
            assert_eq!(
                &*ix_rows(db, "SELECT v FROM wri WHERE k = -8388608", &[])?,
                "7\n"
            );
            assert_eq!(
                &*ix_rows(db, "SELECT v FROM wri WHERE k = 8388607", &[])?,
                "20\n"
            );
            assert_eq!(
                &*ix_rows(db, "SELECT v FROM wri WHERE k = 140737488355327", &[])?,
                "24\n"
            );
            assert_eq!(
                &*ix_rows(db, "SELECT v FROM wri WHERE k = 140737488355328", &[])?,
                "25\n"
            );
            assert_eq!(&*ix_rows(db, "SELECT v FROM wri WHERE k = 42", &[])?, "");
            assert_eq!(
                &*ix_rows(
                    db,
                    "SELECT v FROM wri WHERE k = ?1",
                    &[OwnedVal::Real(f64::NAN)]
                )?,
                ""
            );
            assert_eq!(
                &*ix_rows(
                    db,
                    "SELECT v FROM wrn WHERE k = ?1",
                    &[OwnedVal::Real(f64::NAN)]
                )?,
                ""
            );
            assert_eq!(
                &*ix_rows(db, "SELECT v FROM wrn WHERE k = 9223372036854775808.0", &[])?,
                "903\n"
            );
            assert_eq!(
                &*ix_rows(db, "SELECT v FROM wrn WHERE k = 9223372036854775807", &[])?,
                "26\n"
            );
            assert_eq!(
                &*ix_rows(db, "SELECT v FROM wrn WHERE k = 12.5", &[])?,
                "901\n"
            );
            assert_eq!(
                &*ix_rows(db, "SELECT id FROM ud WHERE k = -9223372036854775808", &[])?,
                "1\n"
            );
            assert_eq!(
                &*ix_rows(db, "SELECT id FROM ud WHERE k = 9223372036854775807", &[])?,
                "26\n"
            );
            assert_eq!(
                &*ix_rows(db, "SELECT id FROM ud WHERE k = 12", &[])?,
                "15\n"
            );
            assert_eq!(&*ix_rows(db, "SELECT id FROM ud WHERE k = 999", &[])?, "");
            assert_eq!(
                &*ix_rows(db, "SELECT v FROM un WHERE k IS NULL ORDER BY v", &[])?,
                "1\n2\n3\n"
            );
            assert_eq!(&*ix_rows(db, "SELECT v FROM un WHERE k = NULL", &[])?, "");
            assert_eq!(&*ix_rows(db, "SELECT v FROM un WHERE k = 'a'", &[])?, "4\n");
            // Delete 13 so TEXT '12' sits directly adjacent to INT 12 in ui's UNIQUE index.
            let _ = db.exec("DELETE FROM ui WHERE id = 2;")?;
            assert_eq!(
                &*ix_rows(db, "SELECT v FROM ui WHERE k = 12 ORDER BY v", &[])?,
                "10\n30\n"
            );
            assert_eq!(
                &*ix_rows(db, "SELECT v FROM ut WHERE k = '12' ORDER BY v", &[])?,
                "10\n30\n"
            );
            assert_eq!(
                &*ix_rows(db, "SELECT v FROM ut WHERE k = 'alpha'", &[])?,
                "20\n"
            );
            assert_eq!(
                &*ix_rows(db, "SELECT v FROM unc WHERE k = 'key_00001234'", &[])?,
                "11\n"
            );
            assert_eq!(
                &*ix_rows(db, "SELECT v FROM unc WHERE k = 'KEY_00001234'", &[])?,
                "11\n"
            );
            assert_eq!(
                &*ix_rows(db, "SELECT v FROM unc WHERE k = 'key_00001235'", &[])?,
                ""
            );
            assert_eq!(
                &*ix_rows(
                    db,
                    "SELECT v FROM unc WHERE k = 'mixed_long_key_12345'",
                    &[]
                )?,
                "22\n"
            );
            assert_eq!(
                &*ix_rows(db, "SELECT v FROM unc WHERE k = 'SHORT'", &[])?,
                "33\n"
            );
            let qnc = own_bytes(b"AB\x00Z");
            let qnc_want = ix_rows(
                db,
                "SELECT v FROM unc NOT INDEXED WHERE k = ?1",
                &[OwnedVal::Text(own_bytes(b"AB\x00Z"))],
            )?;
            assert_eq!(
                &*ix_rows(db, "SELECT v FROM unc WHERE k = ?1", &[OwnedVal::Text(qnc)])?,
                &*qnc_want
            );
            assert_eq!(
                &*ix_rows(db, "SELECT v FROM urt WHERE k = 'pad   '", &[])?,
                "77\n"
            );
            assert_eq!(
                &*ix_rows(db, "SELECT v FROM urt WHERE k = 'pad'", &[])?,
                "77\n"
            );
            assert_eq!(&*ix_rows(db, "SELECT v FROM urt WHERE k = 'pa'", &[])?, "");
            Ok(())
        }
    }
}

#[test]
fn index_fast_seek_composite_multi_leaf_range_alter_table_add_column_eviction_and_corrupt_index()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let p = "/idx_fast_comp.db";
        {
            let db = Database::open_writer(p, "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("PRAGMA page_size=512; PRAGMA cache_size=-50;")?;
            let _ = db.exec("CREATE TABLE c(id INTEGER PRIMARY KEY, a INT, b INT, v INT);")?;
            let _ = db.exec("CREATE INDEX ic_ab ON c(a, b);")?;
            let _ = db.exec("CREATE INDEX ic_da ON c(a DESC, b ASC);")?;
            let _ = db.exec("BEGIN;")?;
            for i in 0..600i64 {
                ix_exec_param(
                    db,
                    "INSERT INTO c VALUES(?1, ?2, ?3, ?4)",
                    &[
                        OwnedVal::Int(i + 1),
                        OwnedVal::Int(1),
                        OwnedVal::Int(i),
                        OwnedVal::Int(i * 3),
                    ],
                )?;
            }
            for i in 0..100i64 {
                ix_exec_param(
                    db,
                    "INSERT INTO c VALUES(?1, ?2, ?3, ?4)",
                    &[
                        OwnedVal::Int(1000 + i),
                        OwnedVal::Int(2),
                        OwnedVal::Int(i),
                        OwnedVal::Int(i),
                    ],
                )?;
                ix_exec_param(
                    db,
                    "INSERT INTO c VALUES(?1, ?2, ?3, ?4)",
                    &[
                        OwnedVal::Int(2000 + i),
                        OwnedVal::Int(0),
                        OwnedVal::Int(i),
                        OwnedVal::Int(i),
                    ],
                )?;
            }
            let _ = db.exec("CREATE TABLE wra(k TEXT PRIMARY KEY, v INT) WITHOUT ROWID;")?;
            let _ = db.exec("INSERT INTO wra VALUES('old1', 10), ('old2', 20);")?;
            let _ = db.exec("ALTER TABLE wra ADD COLUMN extra TEXT DEFAULT 'def';")?;
            let _ = db.exec("INSERT INTO wra VALUES('new1', 30, 'custom');")?;
            let _ = db.exec(
                "CREATE TABLE ov(id INTEGER PRIMARY KEY, k TEXT); CREATE INDEX iov ON ov(k);",
            )?;
            for i in 0..16u64 {
                let ok = ix_make_key(1200, b'x', 1199, (0x61 + i as u8));
                ix_exec_param(
                    db,
                    "INSERT INTO ov VALUES(?1, ?2)",
                    &[OwnedVal::Int(i as i64 + 1), OwnedVal::Text(ok)],
                )?;
            }
            let _ = db.exec("COMMIT;")?;
        }
        {
            let db = Database::open_writer(p, "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("PRAGMA cache_size=-50;")?;
            for &hint in ["INDEXED BY ic_ab", "INDEXED BY ic_da"].iter() {
                assert_eq!(
                    &*ix_rows(
                        db,
                        &Str::from(format!(
                            "SELECT count(*), sum(v) FROM c {hint} WHERE a = 1 AND b = 333"
                        )),
                        &[]
                    )?,
                    "1\t999\n"
                );
                assert_eq!(
                    &*ix_rows(
                        db,
                        &Str::from(format!("SELECT count(*) FROM c {hint} WHERE a = 1")),
                        &[]
                    )?,
                    "600\n"
                );
                assert_eq!(
                    &*ix_rows(
                        db,
                        &Str::from(format!(
                            "SELECT count(*) FROM c {hint} WHERE a = 1 AND b BETWEEN 50 AND 549"
                        )),
                        &[]
                    )?,
                    "500\n"
                );
                assert_eq!(
                    &*ix_rows(
                        db,
                        &Str::from(format!(
                            "SELECT count(*) FROM c {hint} WHERE a = 1 AND b > 50 AND b < 549"
                        )),
                        &[]
                    )?,
                    "498\n"
                );
                assert_eq!(
                    &*ix_rows(
                        db,
                        &Str::from(format!(
                            "SELECT count(*) FROM c {hint} WHERE a = 1 AND b > 600"
                        )),
                        &[]
                    )?,
                    "0\n"
                );
                assert_eq!(
                    &*ix_rows(
                        db,
                        &Str::from(format!(
                            "SELECT count(*) FROM c {hint} WHERE a = 1 AND b < 0"
                        )),
                        &[]
                    )?,
                    "0\n"
                );
                assert_eq!(
                    &*ix_rows(
                        db,
                        &Str::from(format!("SELECT count(*) FROM c {hint} WHERE a = 99")),
                        &[]
                    )?,
                    "0\n"
                );
            }
            assert_eq!(
                &*ix_rows(db, "SELECT v, extra FROM wra WHERE k = 'old1'", &[])?,
                "10\tdef\n"
            );
            assert_eq!(
                &*ix_rows(db, "SELECT v, extra FROM wra WHERE k = 'old2'", &[])?,
                "20\tdef\n"
            );
            assert_eq!(
                &*ix_rows(db, "SELECT v, extra FROM wra WHERE k = 'new1'", &[])?,
                "30\tcustom\n"
            );
            assert_eq!(
                &*ix_rows(db, "SELECT v, extra FROM wra WHERE k = 'miss'", &[])?,
                ""
            );
            for i in 0..16u64 {
                let q = ix_make_key(1200, b'x', 1199, (0x61 + i as u8));
                let want = i as i64 + 1;
                assert_eq!(
                    &*ix_rows(db, "SELECT id FROM ov WHERE k = ?1", &[OwnedVal::Text(q)])?,
                    &*Str::from(format!("{want}\n"))
                );
            }
            let qm = ix_make_key(1200, b'x', 1199, b'z');
            assert_eq!(
                &*ix_rows(db, "SELECT id FROM ov WHERE k = ?1", &[OwnedVal::Text(qm)])?,
                ""
            );
        }
        // Corrupt index cell (0-length payload) still returns Corrupt.
        let mut bad = numbered_pages(4)?;
        let hdr = *b"\x0a\x00\x00\x00\x01\x01\xfc\x00\x01\xfc";
        for i in 0..hdr.len() as u64 {
            bad[(512 + i) as usize] = hdr[i as usize];
        }
        bad[512 + 508] = 0;
        fs::write("/bad_idx0.db", &bad)?;
        {
            let pg = test_pager("/bad_idx0.db", 4)?;
            let mut pg_scope = Scoped::new(pg, Pager::close);
            let pg = &mut *pg_scope;
            let edge = Edge {
                value: Val::Int(5),
                inclusive: true,
            };
            let plan = IndexPlan {
                root: 2,
                arity: 1,
                access: IndexAccess::Bounded(
                    IndexKey {
                        column: 0,
                        coll: Collation::Binary,
                        desc: false,
                    },
                    Affinity::Integer,
                    Bounds {
                        lo: Some(edge),
                        hi: Some(edge),
                        equal: true,
                    },
                ),
                tail: IndexTail::Rowid,
                unique_eq: false,
                all_stripped: false,
            };
            let mut ic = IndexCursor::open_borrowed(pg, 2, Some(plan));
            assert!(
                (match 'try_29: {
                    let _ = match ic.next(pg, b"") {
                        Ok(v) => v,
                        Err(e) => break 'try_29 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::Corrupt),
                })
            );
        }
        // Corrupt Greater cell (payload len 4, hdr=3, t0=1 (int 99 > 5), t1=13 (TEXT rowid = Corrupt!), body 0x63).
        let mut bad2 = numbered_pages(4)?;
        let hdr2 = *b"\x0a\x00\x00\x00\x01\x01\xfb\x00\x01\xfb";
        for i in 0..hdr2.len() as u64 {
            bad2[(512 + i) as usize] = hdr2[i as usize];
        }
        let cell2 = *b"\x04\x03\x01\x0d\x63";
        for i in 0..cell2.len() as u64 {
            bad2[(512 + 507 + i) as usize] = cell2[i as usize];
        }
        fs::write("/bad_idx1.db", &bad2)?;
        {
            let pg = test_pager("/bad_idx1.db", 4)?;
            let mut pg_scope = Scoped::new(pg, Pager::close);
            let pg = &mut *pg_scope;
            let edge = Edge {
                value: Val::Int(5),
                inclusive: true,
            };
            let plan = IndexPlan {
                root: 2,
                arity: 1,
                access: IndexAccess::Bounded(
                    IndexKey {
                        column: 0,
                        coll: Collation::Binary,
                        desc: false,
                    },
                    Affinity::Integer,
                    Bounds {
                        lo: Some(edge),
                        hi: Some(edge),
                        equal: true,
                    },
                ),
                tail: IndexTail::Rowid,
                unique_eq: false,
                all_stripped: false,
            };
            let mut ic = IndexCursor::open_borrowed(pg, 2, Some(plan));
            let slot = ic.next(pg, b"")?;
            assert!(matches!(slot, Some(0)));
            let mut tgt: Vec<OwnedVal> = Vec::new();
            assert!(
                (match 'try_30: {
                    let _ = match ic.entry(pg, 0, &plan, b"", &[], &mut tgt) {
                        Ok(v) => v,
                        Err(e) => break 'try_30 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::Corrupt),
                })
            );
        }
        // Corrupt truncated varint at end of leaf page returns Truncated.
        let mut bad3 = numbered_pages(4)?;
        let hdr3 = *b"\x0a\x00\x00\x00\x01\x01\xfc\x00\x01\xfc";
        for i in 0..hdr3.len() as u64 {
            bad3[(512 + i) as usize] = hdr3[i as usize];
        }
        bad3[512 + 508] = 0x81;
        bad3[512 + 509] = 0x81;
        bad3[512 + 510] = 0x81;
        bad3[512 + 511] = 0x81;
        fs::write("/bad_idx2.db", &bad3)?;
        {
            let pg = test_pager("/bad_idx2.db", 4)?;
            let mut pg_scope = Scoped::new(pg, Pager::close);
            let pg = &mut *pg_scope;
            let edge = Edge {
                value: Val::Int(5),
                inclusive: true,
            };
            let plan = IndexPlan {
                root: 2,
                arity: 1,
                access: IndexAccess::Bounded(
                    IndexKey {
                        column: 0,
                        coll: Collation::Binary,
                        desc: false,
                    },
                    Affinity::Integer,
                    Bounds {
                        lo: Some(edge),
                        hi: Some(edge),
                        equal: true,
                    },
                ),
                tail: IndexTail::Rowid,
                unique_eq: false,
                all_stripped: false,
            };
            let mut ic = IndexCursor::open_borrowed(pg, 2, Some(plan));
            assert!(
                (match 'try_31: {
                    let _ = match ic.next(pg, b"") {
                        Ok(v) => v,
                        Err(e) => break 'try_31 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::Truncated),
                })
            );
            Ok(())
        }
    }
}

#[test]
fn index_fast_seek_unique_mutation_rewind_preserves_replacement_row() -> TestResult {
    {
        let _fs = MemRoot::new();

        let p = "/idx_fast_mut_rewind.db";
        let db = Database::open_writer(p, "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE ut(id INTEGER PRIMARY KEY, k TEXT UNIQUE, v INT);")?;
        let _ = db.exec("CREATE TABLE ui(id INTEGER PRIMARY KEY, k INT UNIQUE, v INT);")?;
        let _ = db.exec("CREATE TABLE ub(id INTEGER PRIMARY KEY, k UNIQUE, v INT);")?;
        let _ = db.exec(
            "CREATE TABLE unc(id INTEGER PRIMARY KEY, k TEXT COLLATE NOCASE UNIQUE, v INT);",
        )?;
        let _ = db.exec("CREATE TABLE wr(k TEXT PRIMARY KEY, v INT) WITHOUT ROWID;")?;
        // TEXT UNIQUE: literal and bound parameter, interleaved DELETE + INSERT with higher rowid.
        for &use_param in [false, true].iter() {
            let _ = db.exec("DELETE FROM ut; INSERT INTO ut VALUES(2, 'alpha', 20);")?;
            let sql = if use_param {
                "SELECT id, v FROM ut WHERE k = ?1"
            } else {
                "SELECT id, v FROM ut WHERE k = 'alpha'"
            };
            let mut st = db.prepare(sql)?;
            let run = 'try_32: {
                if use_param {
                    match st.bind(1, &OwnedVal::Text(own_bytes(b"alpha"))) {
                        Ok(v) => v,
                        Err(e) => break 'try_32 Err(e),
                    };
                }
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_32 Err(e),
                    }) == StepResult::Row
                );
                assert!(
                    (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_32 Err(e),
                    }) == 2
                        && (match test_integer(&st, 1) {
                            Ok(v) => v,
                            Err(e) => break 'try_32 Err(e),
                        }) == 20
                );
                let _ = match db
                    .exec("DELETE FROM ut WHERE id = 2; INSERT INTO ut VALUES(99, 'alpha', 999);")
                {
                    Ok(v) => v,
                    Err(e) => break 'try_32 Err(e),
                };
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_32 Err(e),
                    }) == StepResult::Row
                );
                assert!(
                    (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_32 Err(e),
                    }) == 99
                        && (match test_integer(&st, 1) {
                            Ok(v) => v,
                            Err(e) => break 'try_32 Err(e),
                        }) == 999
                );
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_32 Err(e),
                    }) == StepResult::Done
                );
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = run {
                return Err(e.into());
            }
        }
        // TEXT UNIQUE without interleaved mutation still terminates cleanly after 1 row.
        {
            let mut st = db.prepare("SELECT id, v FROM ut WHERE k = 'alpha'")?;
            let run = 'try_33: {
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_33 Err(e),
                    }) == StepResult::Row
                );
                assert!(
                    (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_33 Err(e),
                    }) == 99
                        && (match test_integer(&st, 1) {
                            Ok(v) => v,
                            Err(e) => break 'try_33 Err(e),
                        }) == 999
                );
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_33 Err(e),
                    }) == StepResult::Done
                );
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = run {
                return Err(e.into());
            }
        }
        // INT UNIQUE with greater adjacent integer key (triggers peek_next_int_gt exhaust).
        {
            let _ = db.exec("INSERT INTO ui VALUES(2, 10, 20), (3, 20, 30);")?;
            let mut st = db.prepare("SELECT id, v FROM ui WHERE k = 10")?;
            let run = 'try_34: {
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_34 Err(e),
                    }) == StepResult::Row
                );
                assert!(
                    (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_34 Err(e),
                    }) == 2
                        && (match test_integer(&st, 1) {
                            Ok(v) => v,
                            Err(e) => break 'try_34 Err(e),
                        }) == 20
                );
                let _ = match db
                    .exec("DELETE FROM ui WHERE id = 2; INSERT INTO ui VALUES(99, 10, 999);")
                {
                    Ok(v) => v,
                    Err(e) => break 'try_34 Err(e),
                };
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_34 Err(e),
                    }) == StepResult::Row
                );
                assert!(
                    (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_34 Err(e),
                    }) == 99
                        && (match test_integer(&st, 1) {
                            Ok(v) => v,
                            Err(e) => break 'try_34 Err(e),
                        }) == 999
                );
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_34 Err(e),
                    }) == StepResult::Done
                );
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = run {
                return Err(e.into());
            }
        }
        // NONE/BLOB affinity INT UNIQUE (exhaust without adjacent integer key).
        {
            let _ = db.exec("INSERT INTO ub VALUES(2, 10, 20);")?;
            let mut st = db.prepare("SELECT id, v FROM ub WHERE k = 10")?;
            let run = 'try_35: {
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_35 Err(e),
                    }) == StepResult::Row
                );
                assert!(
                    (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_35 Err(e),
                    }) == 2
                        && (match test_integer(&st, 1) {
                            Ok(v) => v,
                            Err(e) => break 'try_35 Err(e),
                        }) == 20
                );
                let _ = match db
                    .exec("DELETE FROM ub WHERE id = 2; INSERT INTO ub VALUES(99, 10, 999);")
                {
                    Ok(v) => v,
                    Err(e) => break 'try_35 Err(e),
                };
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_35 Err(e),
                    }) == StepResult::Row
                );
                assert!(
                    (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_35 Err(e),
                    }) == 99
                        && (match test_integer(&st, 1) {
                            Ok(v) => v,
                            Err(e) => break 'try_35 Err(e),
                        }) == 999
                );
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_35 Err(e),
                    }) == StepResult::Done
                );
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = run {
                return Err(e.into());
            }
        }
        // NOCASE UNIQUE interleaved replacement with higher rowid.
        {
            let _ = db.exec("INSERT INTO unc VALUES(2, 'Alpha', 20);")?;
            let mut st = db.prepare("SELECT id, v FROM unc WHERE k = 'alpha'")?;
            let run = 'try_36: {
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_36 Err(e),
                    }) == StepResult::Row
                );
                assert!(
                    (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_36 Err(e),
                    }) == 2
                        && (match test_integer(&st, 1) {
                            Ok(v) => v,
                            Err(e) => break 'try_36 Err(e),
                        }) == 20
                );
                let _ = match db
                    .exec("DELETE FROM unc WHERE id = 2; INSERT INTO unc VALUES(99, 'ALPHA', 999);")
                {
                    Ok(v) => v,
                    Err(e) => break 'try_36 Err(e),
                };
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_36 Err(e),
                    }) == StepResult::Row
                );
                assert!(
                    (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_36 Err(e),
                    }) == 99
                        && (match test_integer(&st, 1) {
                            Ok(v) => v,
                            Err(e) => break 'try_36 Err(e),
                        }) == 999
                );
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_36 Err(e),
                    }) == StepResult::Done
                );
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = run {
                return Err(e.into());
            }
        }
        // WITHOUT ROWID: identical primary key ('alpha') is not strictly greater, so step 2 is Done.
        {
            let _ = db.exec("INSERT INTO wr VALUES('alpha', 20);")?;
            let mut st = db.prepare("SELECT v FROM wr WHERE k = 'alpha'")?;
            let run = 'try_37: {
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_37 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_37 Err(e),
                        }) == 20
                );
                let _ = match db
                    .exec("DELETE FROM wr WHERE k = 'alpha'; INSERT INTO wr VALUES('alpha', 999);")
                {
                    Ok(v) => v,
                    Err(e) => break 'try_37 Err(e),
                };
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_37 Err(e),
                    }) == StepResult::Done
                );
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = run {
                return Err(e.into());
            }
        }
        // Add a valid successor so 'alpha' is not at end-of-leaf and enables unique exhaustion.
        let _ = db.exec("INSERT INTO ut VALUES(100, 'beta', 1000);")?;
        // Direct IndexCursor rewind on both owned (finish_leaf_owned) and borrowed unique cursor.
        let pg = test_pager(p, 16)?;
        let mut pg_scope = Scoped::new(pg, Pager::close);
        let pg = &mut *pg_scope;
        let sc = load_schema(pg)?;
        let mut ut_root = 0u32;
        for idx in 0..sc.indexes.len() as u64 {
            if sc.indexes[idx as usize].table == "ut" {
                ut_root = sc.indexes[idx as usize].root;
            }
        }
        assert!(ut_root != 0);
        for &borrowed in [false, true].iter() {
            let edge = Edge {
                value: Val::LitText { off: 0, len: 5 },
                inclusive: true,
            };
            let plan = IndexPlan {
                root: ut_root,
                unique_eq: true,
                arity: 1,
                access: IndexAccess::Bounded(
                    IndexKey {
                        column: 0,
                        coll: Collation::Binary,
                        desc: false,
                    },
                    Affinity::Text,
                    Bounds {
                        lo: Some(edge),
                        hi: Some(edge),
                        equal: true,
                    },
                ),
                tail: IndexTail::Rowid,
                all_stripped: false,
            };
            let mut ic = if borrowed {
                IndexCursor::open_borrowed(pg, ut_root, Some(plan))
            } else {
                IndexCursor::open(pg, ut_root, Some(plan))
            };
            let Some(i) = ic.next(pg, b"alpha")? else {
                return Err(Error::Corrupt.into());
            };
            assert!(ic.exhausted);
            let d = ic.frames.len() as u64 - 1;
            ic.frames[d as usize].at = i;
            ic.frames[d as usize].child_next = false;
            let Some(i2) = ic.next(pg, b"alpha")? else {
                return Err(Error::Corrupt.into());
            };
            assert_eq!(i2, i);
            assert!(!ic.exhausted);
            ic.park();
        }
        // NOCASE unique cursor never sets exhausted (early 1-row termination is strictly BINARY).
        let mut unc_root = 0u32;
        for idx in 0..sc.indexes.len() as u64 {
            if sc.indexes[idx as usize].table == "unc" {
                unc_root = sc.indexes[idx as usize].root;
            }
        }
        assert!(unc_root != 0);
        {
            let edge = Edge {
                value: Val::LitText { off: 0, len: 5 },
                inclusive: true,
            };
            let plan = IndexPlan {
                root: unc_root,
                unique_eq: true,
                arity: 1,
                access: IndexAccess::Bounded(
                    IndexKey {
                        column: 0,
                        coll: Collation::NoCase,
                        desc: false,
                    },
                    Affinity::Text,
                    Bounds {
                        lo: Some(edge),
                        hi: Some(edge),
                        equal: true,
                    },
                ),
                tail: IndexTail::Rowid,
                all_stripped: false,
            };
            let mut ic = IndexCursor::open_borrowed(pg, unc_root, Some(plan));
            assert!(matches!(ic.next(pg, b"alpha")?, Some(_)));
            assert!(!ic.exhausted);
            ic.park();
            Ok(())
        }
    }
}

#[test]
fn index_fast_seek_text_collate_rtrim_with_int_bounds_preserves_collation() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/idx_fast_rtrim_int.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, k TEXT COLLATE RTRIM);")?;
        let _ = db.exec("CREATE INDEX ik ON t(k DESC);")?;
        let _ = db.exec("INSERT INTO t VALUES(1, '12   ');")?;
        // DESC equality & range with literal and bound integer.
        assert_eq!(
            &*ix_rows(db, "SELECT id FROM t INDEXED BY ik WHERE k = 12", &[])?,
            "1\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t INDEXED BY ik WHERE k = ?1",
                &[OwnedVal::Int(12)]
            )?,
            "1\n"
        );
        assert_eq!(
            &*ix_rows(db, "SELECT id FROM t INDEXED BY ik WHERE k <= 12", &[])?,
            "1\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t INDEXED BY ik WHERE k <= ?1",
                &[OwnedVal::Int(12)]
            )?,
            "1\n"
        );
        assert_eq!(
            &*ix_rows(db, "SELECT id FROM t INDEXED BY ik WHERE k >= 12", &[])?,
            "1\n"
        );
        assert_eq!(
            &*ix_rows(db, "SELECT id FROM t INDEXED BY ik WHERE k < 12", &[])?,
            ""
        );
        assert_eq!(
            &*ix_rows(db, "SELECT id FROM t INDEXED BY ik WHERE k > 12", &[])?,
            ""
        );
        // ASC range must not raise Error.Corrupt or return '12   ' for k > 12.
        let _ = db.exec("CREATE INDEX ik_asc ON t(k);")?;
        let _ = db.exec("INSERT INTO t VALUES(2, '13');")?;
        assert_eq!(
            &*ix_rows(db, "SELECT id FROM t INDEXED BY ik_asc WHERE k > 12", &[])?,
            "2\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t INDEXED BY ik_asc WHERE k > ?1",
                &[OwnedVal::Int(12)]
            )?,
            "2\n"
        );
        assert_eq!(
            &*ix_rows(db, "SELECT id FROM t INDEXED BY ik_asc WHERE k = 12", &[])?,
            "1\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM t INDEXED BY ik_asc WHERE k >= 12 ORDER BY id",
                &[]
            )?,
            "1\n2\n"
        );
        // Composite (a TEXT COLLATE RTRIM DESC, b INT) eq-key RTRIM and (a INT, b TEXT COLLATE RTRIM) range-key RTRIM.
        let _ = db.exec("CREATE TABLE tc(id INTEGER PRIMARY KEY, a TEXT COLLATE RTRIM, b INT);")?;
        let _ = db.exec("CREATE INDEX ikc ON tc(a DESC, b);")?;
        let _ = db.exec(
            "INSERT INTO tc VALUES(1, '12   ', 0), (2, '12   ', 1), (3, '12   ', 5), (4, '13', 2);",
        )?;
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM tc INDEXED BY ikc WHERE a = 12 AND b >= 1 ORDER BY id",
                &[]
            )?,
            "2\n3\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM tc INDEXED BY ikc WHERE a = ?1 AND b >= ?2 ORDER BY id",
                &[OwnedVal::Int(12), OwnedVal::Int(1)]
            )?,
            "2\n3\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM tc INDEXED BY ikc WHERE a = 12 ORDER BY id",
                &[]
            )?,
            "1\n2\n3\n"
        );
        let _ =
            db.exec("CREATE TABLE tc2(id INTEGER PRIMARY KEY, a INT, b TEXT COLLATE RTRIM);")?;
        let _ = db.exec("CREATE INDEX ikc2 ON tc2(a, b);")?;
        let _ = db.exec("INSERT INTO tc2 VALUES(1, 7, '12   '), (2, 7, '13');")?;
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM tc2 INDEXED BY ikc2 WHERE a = 7 AND b > 12",
                &[]
            )?,
            "2\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM tc2 INDEXED BY ikc2 WHERE a = 7 AND b = 12",
                &[]
            )?,
            "1\n"
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM tc2 INDEXED BY ikc2 WHERE a = ?1 AND b > ?2",
                &[OwnedVal::Int(7), OwnedVal::Int(12)]
            )?,
            "2\n"
        );
        Ok(())
    }
}

pub fn ix_write_leaf1(path: &str, c0: &[u8]) -> Result<(), AnyError> {
    let mut raw = numbered_pages(4)?;
    for z in 0..16u64 {
        raw[(512 + z) as usize] = 0;
    }
    let off0: u64 = 512 - c0.len() as u64;
    raw[512 + 0] = 0x0a;
    raw[512 + 4] = 1;
    raw[512 + 5] = (off0 >> 8) as u8;
    raw[512 + 6] = (off0 & 0xff) as u8;
    raw[512 + 8] = (off0 >> 8) as u8;
    raw[512 + 9] = (off0 & 0xff) as u8;
    for i in 0..c0.len() as u64 {
        raw[(512 + off0 + i) as usize] = c0[i as usize];
    }
    fs::write(path, &raw)?;
    Ok(())
}

pub fn ix_write_leaf2(path: &str, c0: &[u8], c1: &[u8]) -> Result<(), AnyError> {
    let mut raw = numbered_pages(4)?;
    for z in 0..16u64 {
        raw[(512 + z) as usize] = 0;
    }
    let off0: u64 = 512 - c0.len() as u64;
    let off1: u64 = off0 - c1.len() as u64;
    raw[512 + 0] = 0x0a;
    raw[512 + 4] = 2;
    raw[512 + 5] = (off1 >> 8) as u8;
    raw[512 + 6] = (off1 & 0xff) as u8;
    raw[512 + 8] = (off0 >> 8) as u8;
    raw[512 + 9] = (off0 & 0xff) as u8;
    raw[512 + 10] = (off1 >> 8) as u8;
    raw[512 + 11] = (off1 & 0xff) as u8;
    for i in 0..c0.len() as u64 {
        raw[(512 + off0 + i) as usize] = c0[i as usize];
    }
    for i in 0..c1.len() as u64 {
        raw[(512 + off1 + i) as usize] = c1[i as usize];
    }
    fs::write(path, &raw)?;
    Ok(())
}

pub fn ix_write_leaf3(path: &str, c0: &[u8], c1: &[u8], c2: &[u8]) -> Result<(), AnyError> {
    let mut raw = numbered_pages(4)?;
    for z in 0..16u64 {
        raw[(512 + z) as usize] = 0;
    }
    let off0: u64 = 512 - c0.len() as u64;
    let off1: u64 = off0 - c1.len() as u64;
    let off2: u64 = off1 - c2.len() as u64;
    raw[512 + 0] = 0x0a;
    raw[512 + 4] = 3;
    raw[512 + 5] = (off2 >> 8) as u8;
    raw[512 + 6] = (off2 & 0xff) as u8;
    raw[512 + 8] = (off0 >> 8) as u8;
    raw[512 + 9] = (off0 & 0xff) as u8;
    raw[512 + 10] = (off1 >> 8) as u8;
    raw[512 + 11] = (off1 & 0xff) as u8;
    raw[512 + 12] = (off2 >> 8) as u8;
    raw[512 + 13] = (off2 & 0xff) as u8;
    for i in 0..c0.len() as u64 {
        raw[(512 + off0 + i) as usize] = c0[i as usize];
    }
    for i in 0..c1.len() as u64 {
        raw[(512 + off1 + i) as usize] = c1[i as usize];
    }
    for i in 0..c2.len() as u64 {
        raw[(512 + off2 + i) as usize] = c2[i as usize];
    }
    fs::write(path, &raw)?;
    Ok(())
}

pub fn ix_write_two_leaf(
    path: &str,
    div_cell: &[u8],
    left_cell: &[u8],
    right_cell: &[u8],
) -> Result<(), AnyError> {
    let mut raw = numbered_pages(4)?;
    for z in 0..16u64 {
        raw[(512 + z) as usize] = 0;
        raw[(1024 + z) as usize] = 0;
        raw[(1536 + z) as usize] = 0;
    }
    let doff: u64 = 512 - (4 + div_cell.len() as u64);
    raw[512 + 0] = 0x02;
    raw[512 + 4] = 1;
    raw[512 + 5] = (doff >> 8) as u8;
    raw[512 + 6] = (doff & 0xff) as u8;
    raw[512 + 11] = 4;
    raw[512 + 12] = (doff >> 8) as u8;
    raw[512 + 13] = (doff & 0xff) as u8;
    raw[(512 + doff + 3) as usize] = 3;
    for i in 0..div_cell.len() as u64 {
        raw[(512 + doff + 4 + i) as usize] = div_cell[i as usize];
    }
    let loff: u64 = 512 - left_cell.len() as u64;
    raw[1024 + 0] = 0x0a;
    raw[1024 + 4] = 1;
    raw[1024 + 5] = (loff >> 8) as u8;
    raw[1024 + 6] = (loff & 0xff) as u8;
    raw[1024 + 8] = (loff >> 8) as u8;
    raw[1024 + 9] = (loff & 0xff) as u8;
    for i in 0..left_cell.len() as u64 {
        raw[(1024 + loff + i) as usize] = left_cell[i as usize];
    }
    let roff: u64 = 512 - right_cell.len() as u64;
    raw[1536 + 0] = 0x0a;
    raw[1536 + 4] = 1;
    raw[1536 + 5] = (roff >> 8) as u8;
    raw[1536 + 6] = (roff & 0xff) as u8;
    raw[1536 + 8] = (roff >> 8) as u8;
    raw[1536 + 9] = (roff & 0xff) as u8;
    for i in 0..right_cell.len() as u64 {
        raw[(1536 + roff + i) as usize] = right_cell[i as usize];
    }
    fs::write(path, &raw)?;
    Ok(())
}

pub fn ix_step_int_reseek(
    path: &str,
    fp: i64,
    insert_sql: &str,
    use_param: bool,
) -> Result<(i64, i64), Error> {
    {
        let db = Database::open_writer(path, "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(&Str::from(format!(
            "PRAGMA bsqlite_fast_paths={fp}; CREATE TABLE t(id INTEGER PRIMARY KEY, k INT UNIQUE);"
        )))?;
    }
    ix_insert_raw(
        path,
        "t",
        WriteRow {
            id: 1,
            vals: vec![OwnedVal::Int(1), OwnedVal::Text(own_bytes(b"12"))],
        },
    )?;
    ix_insert_raw(
        path,
        "t",
        WriteRow {
            id: 2,
            vals: vec![OwnedVal::Int(2), OwnedVal::Text(own_bytes(b"12.0"))],
        },
    )?;
    let db = Database::open_writer(path, "")?;
    let mut db_scope = Scoped::new(db, Database::close);
    let db = &mut *db_scope;
    let _ = db.exec(&Str::from(format!("PRAGMA bsqlite_fast_paths={fp};")))?;
    let sql = if use_param {
        "SELECT id FROM t WHERE k = ?1"
    } else {
        "SELECT id FROM t WHERE k = 12"
    };
    let mut st = db.prepare(sql)?;
    let mut r1 = 0i64;
    let mut r2 = 0i64;
    let run = 'try_38: {
        if use_param {
            match st.bind(1, &OwnedVal::Int(12)) {
                Ok(v) => v,
                Err(e) => break 'try_38 Err(e),
            };
        }
        if (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_38 Err(e),
        }) != StepResult::Row
        {
            break 'try_38 Err(Error::Corrupt);
        }
        r1 = match test_integer(&st, 0) {
            Ok(v) => v,
            Err(e) => break 'try_38 Err(e),
        };
        let _ = match db.exec(insert_sql) {
            Ok(v) => v,
            Err(e) => break 'try_38 Err(e),
        };
        if (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_38 Err(e),
        }) != StepResult::Row
        {
            break 'try_38 Err(Error::Corrupt);
        }
        r2 = match test_integer(&st, 0) {
            Ok(v) => v,
            Err(e) => break 'try_38 Err(e),
        };
        if (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_38 Err(e),
        }) != StepResult::Done
        {
            break 'try_38 Err(Error::Corrupt);
        }
        Ok(())
    };
    checked_finish(st, db)?;
    if let Err(e) = run {
        return Err(e);
    }
    Ok((r1, r2))
}

#[test]
fn index_fast_seek_mutation_re_seek_preserves_numeric_affinity_text_keys() -> TestResult {
    {
        let _fs = MemRoot::new();

        // Case A: [13, 14, 15, '12', '12.0'] (previously dropped '12.0' via early_miss).
        let ins_a = "INSERT INTO t VALUES(3, 13), (4, 14), (5, 15);";
        let a_base = ix_step_int_reseek("/reseek_a_0.db", 0, ins_a, false)?;
        let a_fast = ix_step_int_reseek("/reseek_a_1.db", 1, ins_a, false)?;
        let a_param = ix_step_int_reseek("/reseek_a_p.db", 1, ins_a, true)?;
        assert!(a_base.0 == 1 && a_base.1 == 2);
        assert!(a_fast.0 == a_base.0 && a_fast.1 == a_base.1);
        assert!(a_param.0 == a_base.0 && a_param.1 == a_base.1);
        // Case B: [12, 13, 14, '12', '12.0'] (previously dropped '12.0' via peek_next_int_gt exhaust).
        let ins_b = "INSERT INTO t VALUES(3, 12), (4, 13), (5, 14);";
        let b_base = ix_step_int_reseek("/reseek_b_0.db", 0, ins_b, false)?;
        let b_fast = ix_step_int_reseek("/reseek_b_1.db", 1, ins_b, false)?;
        let b_param = ix_step_int_reseek("/reseek_b_p.db", 1, ins_b, true)?;
        assert!(b_base.0 == 1 && b_base.1 == 2);
        assert!(b_fast.0 == b_base.0 && b_fast.1 == b_base.1);
        assert!(b_param.0 == b_base.0 && b_param.1 == b_base.1);
        // Verify no_shortcut lifecycle on open/advance_phase/reopen/park.
        ix_write_leaf1("/reseek_flag.db", b"\x04\x03\x0f\x09\x61")?;
        let pg = test_pager("/reseek_flag.db", 4)?;
        let mut pg_scope = Scoped::new(pg, Pager::close);
        let pg = &mut *pg_scope;
        let mut ic = IndexCursor::open_borrowed(pg, 2, None);
        assert!(!ic.no_shortcut);
        ic.no_shortcut = true;
        let sp = CompositeSpec {
            eq_count: 0,
            has_range: true,
            like_byte: b'a',
            eq_keys: [EMPTY_INDEX_KEY; 4],
            eq_affs: [Affinity::None; 4],
            eq_vals: [BoundVal::Lit(Val::Null); 4],
            range_key: EMPTY_INDEX_KEY,
            range_aff: Affinity::None,
            range_lo: None,
            range_hi: None,
        };
        let like_plan = IndexPlan {
            root: 2,
            arity: 1,
            access: IndexAccess::Composite(sp),
            tail: IndexTail::Rowid,
            unique_eq: false,
            all_stripped: false,
        };
        assert!(ic.advance_phase(pg, &like_plan));
        assert!(ic.phase == 1 && ic.no_shortcut);
        ic.reopen(pg, 2, None, true, 0);
        assert!(!ic.no_shortcut);
        ic.no_shortcut = true;
        ic.park();
        assert!(!ic.no_shortcut);
        Ok(())
    }
}

#[test]
fn index_fast_seek_unique_termination_validates_successor_and_end_of_leaf() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut tgt: Vec<OwnedVal> = Vec::new();
        // 1. BINARY TEXT UNIQUE leaf: ('a', rowid 1), ('b', invalid TEXT rowid 0x0d).
        ix_write_leaf2(
            "/bad_succ_tb.db",
            b"\x04\x03\x0f\x09\x61",
            b"\x04\x03\x0f\x0d\x62",
        )?;
        {
            let pg = test_pager("/bad_succ_tb.db", 4)?;
            let mut pg_scope = Scoped::new(pg, Pager::close);
            let pg = &mut *pg_scope;
            let edge = Edge {
                value: Val::LitText { off: 0, len: 1 },
                inclusive: true,
            };
            let plan = IndexPlan {
                root: 2,
                unique_eq: true,
                arity: 1,
                access: IndexAccess::Bounded(
                    IndexKey {
                        column: 0,
                        coll: Collation::Binary,
                        desc: false,
                    },
                    Affinity::Text,
                    Bounds {
                        lo: Some(edge),
                        hi: Some(edge),
                        equal: true,
                    },
                ),
                tail: IndexTail::Rowid,
                all_stripped: false,
            };
            for &borrowed in [false, true].iter() {
                let mut ic = if borrowed {
                    IndexCursor::open_borrowed(pg, 2, Some(plan))
                } else {
                    IndexCursor::open(pg, 2, Some(plan))
                };
                let s0 = ic.next(pg, b"a")?;
                assert!(matches!(s0, Some(0)) && !ic.exhausted);
                let (o0, r0) = ic.entry(pg, 0, &plan, b"a", &[], &mut tgt)?;
                assert!(matches!(o0, Ordering::Equal) && matches!(r0, Some(1)));
                let s1 = ic.next(pg, b"a")?;
                assert!(matches!(s1, Some(1)));
                assert!(
                    (match 'try_39: {
                        let _ = match ic.entry(pg, 1, &plan, b"a", &[], &mut tgt) {
                            Ok(v) => v,
                            Err(e) => break 'try_39 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(e) => matches!(e, Error::Corrupt),
                    })
                );
            }
        }
        // 2. BINARY TEXT UNIQUE DESC with malformed successor ('b', 1), ('a', TEXT rowid).
        ix_write_leaf2(
            "/bad_succ_tbd.db",
            b"\x04\x03\x0f\x09\x62",
            b"\x04\x03\x0f\x0d\x61",
        )?;
        {
            let pg = test_pager("/bad_succ_tbd.db", 4)?;
            let mut pg_scope = Scoped::new(pg, Pager::close);
            let pg = &mut *pg_scope;
            let edge = Edge {
                value: Val::LitText { off: 0, len: 1 },
                inclusive: true,
            };
            let plan = IndexPlan {
                root: 2,
                unique_eq: true,
                arity: 1,
                access: IndexAccess::Bounded(
                    IndexKey {
                        column: 0,
                        coll: Collation::Binary,
                        desc: true,
                    },
                    Affinity::Text,
                    Bounds {
                        lo: Some(edge),
                        hi: Some(edge),
                        equal: true,
                    },
                ),
                tail: IndexTail::Rowid,
                all_stripped: false,
            };
            let mut ic = IndexCursor::open_borrowed(pg, 2, Some(plan));
            assert!(matches!(ic.next(pg, b"b")?, Some(0)) && !ic.exhausted);
            assert!(matches!(ic.next(pg, b"b")?, Some(1)));
            assert!(
                (match 'try_40: {
                    let _ = match ic.entry(pg, 1, &plan, b"b", &[], &mut tgt) {
                        Ok(v) => v,
                        Err(e) => break 'try_40 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::Corrupt),
                })
            );
        }
        // 3. BINARY TEXT UNIQUE duplicate ('a', 1), ('a', 2) and valid ('a', 1), ('b', 2).
        ix_write_leaf2(
            "/dup_succ_tb.db",
            b"\x04\x03\x0f\x09\x61",
            b"\x05\x03\x0f\x01\x61\x02",
        )?;
        ix_write_leaf2(
            "/ok_succ_tb.db",
            b"\x04\x03\x0f\x09\x61",
            b"\x05\x03\x0f\x01\x62\x02",
        )?;
        {
            let edge = Edge {
                value: Val::LitText { off: 0, len: 1 },
                inclusive: true,
            };
            let plan = IndexPlan {
                root: 2,
                unique_eq: true,
                arity: 1,
                access: IndexAccess::Bounded(
                    IndexKey {
                        column: 0,
                        coll: Collation::Binary,
                        desc: false,
                    },
                    Affinity::Text,
                    Bounds {
                        lo: Some(edge),
                        hi: Some(edge),
                        equal: true,
                    },
                ),
                tail: IndexTail::Rowid,
                all_stripped: false,
            };
            let pg_dup = test_pager("/dup_succ_tb.db", 4)?;
            let mut pg_dup_scope = Scoped::new(pg_dup, Pager::close);
            let pg_dup = &mut *pg_dup_scope;
            let mut ic_dup = IndexCursor::open_borrowed(pg_dup, 2, Some(plan));
            assert!(matches!(ic_dup.next(pg_dup, b"a")?, Some(0)) && !ic_dup.exhausted);
            assert!(matches!(ic_dup.next(pg_dup, b"a")?, Some(1)));
            let (od, rd) = ic_dup.entry(pg_dup, 1, &plan, b"a", &[], &mut tgt)?;
            assert!(matches!(od, Ordering::Equal) && matches!(rd, Some(2)));
            let pg_ok = test_pager("/ok_succ_tb.db", 4)?;
            let mut pg_ok_scope = Scoped::new(pg_ok, Pager::close);
            let pg_ok = &mut *pg_ok_scope;
            let mut ic_ok = IndexCursor::open_borrowed(pg_ok, 2, Some(plan));
            assert!(matches!(ic_ok.next(pg_ok, b"a")?, Some(0)) && ic_ok.exhausted);
            assert!(matches!(ic_ok.next(pg_ok, b"a")?, None));
        }
        // 4. Read-only Database.open full SQL probe with malformed successor ('b', invalid TEXT rowid).
        {
            let ro_p = "/ro_bad_succ_sql.db";
            {
                let w = Database::open_writer(ro_p, "")?;
                let mut w_scope = Scoped::new(w, Database::close);
                let w = &mut *w_scope;
                let _ = w.exec("PRAGMA page_size=4096; PRAGMA journal_mode=DELETE; CREATE TABLE ut(id INTEGER PRIMARY KEY, k TEXT UNIQUE); INSERT INTO ut VALUES(1, 'a'), (2, 'b');")?;
            }
            let mut bytes = fs::read(ro_p)?;
            let mut patched = 0u64;
            let needle = *b"\x05\x03\x0f\x01\x62\x02";
            let mut mut_pos = 4096u64;
            while (mut_pos + needle.len() as u64) <= bytes.len() as u64 {
                if bytes[mut_pos as usize] == needle[0]
                    && bytes[(mut_pos + 1) as usize] == needle[1]
                    && bytes[(mut_pos + 2) as usize] == needle[2]
                    && bytes[(mut_pos + 3) as usize] == needle[3]
                    && bytes[(mut_pos + 4) as usize] == needle[4]
                    && bytes[(mut_pos + 5) as usize] == needle[5]
                {
                    bytes[mut_pos as usize] = 0x04;
                    bytes[(mut_pos + 3) as usize] = 0x0d;
                    patched += 1;
                }
                mut_pos += 1;
            }
            assert_eq!(patched, 1);
            fs::write(ro_p, &bytes)?;
            let ro = Database::open(ro_p)?;
            let mut ro_scope = Scoped::new(ro, Database::close);
            let ro = &mut *ro_scope;
            let mut st = ro.prepare("SELECT id FROM ut WHERE k = 'a'")?;
            let run = 'try_41: {
                assert!(
                    (match st.step(ro) {
                        Ok(v) => v,
                        Err(e) => break 'try_41 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_41 Err(e),
                        }) == 1
                );
                assert!(
                    (match 'try_42: {
                        let _ = match st.step(ro) {
                            Ok(v) => v,
                            Err(e) => break 'try_42 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(e) => matches!(e, Error::Corrupt),
                    })
                );
                Ok(())
            };
            let fin = checked_finish(st, ro);
            assert!((matches!(fin, Ok(_)) || matches!(fin, Err(Error::Corrupt))));
            if let Err(e) = run {
                return Err(e.into());
            }
        }
        // 5. INT UNIQUE across Integer, Numeric, Blob, None: malformed, duplicate, valid, end-of-leaf.
        ix_write_leaf2(
            "/bad_succ_int.db",
            b"\x04\x03\x01\x09\x0a",
            b"\x04\x03\x01\x0d\x14",
        )?;
        ix_write_leaf2(
            "/dup_succ_int.db",
            b"\x04\x03\x01\x09\x0a",
            b"\x05\x03\x01\x01\x0a\x02",
        )?;
        ix_write_leaf2(
            "/ok_succ_int.db",
            b"\x04\x03\x01\x09\x0a",
            b"\x05\x03\x01\x01\x14\x02",
        )?;
        ix_write_leaf1("/eol_succ_int.db", b"\x04\x03\x01\x09\x0a")?;
        {
            let pg_bad = test_pager("/bad_succ_int.db", 4)?;
            let mut pg_bad_scope = Scoped::new(pg_bad, Pager::close);
            let pg_bad = &mut *pg_bad_scope;
            let pg_dup = test_pager("/dup_succ_int.db", 4)?;
            let mut pg_dup_scope = Scoped::new(pg_dup, Pager::close);
            let pg_dup = &mut *pg_dup_scope;
            let pg_ok = test_pager("/ok_succ_int.db", 4)?;
            let mut pg_ok_scope = Scoped::new(pg_ok, Pager::close);
            let pg_ok = &mut *pg_ok_scope;
            let pg_eol = test_pager("/eol_succ_int.db", 4)?;
            let mut pg_eol_scope = Scoped::new(pg_eol, Pager::close);
            let pg_eol = &mut *pg_eol_scope;
            let edge = Edge {
                value: Val::Int(10),
                inclusive: true,
            };
            for &aff in [
                Affinity::Integer,
                Affinity::Numeric,
                Affinity::Blob,
                Affinity::None,
            ]
            .iter()
            {
                let plan = IndexPlan {
                    root: 2,
                    unique_eq: true,
                    arity: 1,
                    access: IndexAccess::Bounded(
                        IndexKey {
                            column: 0,
                            coll: Collation::Binary,
                            desc: false,
                        },
                        aff,
                        Bounds {
                            lo: Some(edge),
                            hi: Some(edge),
                            equal: true,
                        },
                    ),
                    tail: IndexTail::Rowid,
                    all_stripped: false,
                };
                let mut ib = IndexCursor::open_borrowed(pg_bad, 2, Some(plan));
                assert!(matches!(ib.next(pg_bad, b"")?, Some(0)) && !ib.exhausted);
                assert!(matches!(ib.next(pg_bad, b"")?, Some(1)));
                assert!(
                    (match 'try_43: {
                        let _ = match ib.entry(pg_bad, 1, &plan, b"", &[], &mut tgt) {
                            Ok(v) => v,
                            Err(e) => break 'try_43 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(e) => matches!(e, Error::Corrupt),
                    })
                );
                let mut idup = IndexCursor::open_borrowed(pg_dup, 2, Some(plan));
                assert!(matches!(idup.next(pg_dup, b"")?, Some(0)) && !idup.exhausted);
                assert!(matches!(idup.next(pg_dup, b"")?, Some(1)));
                let (od, rd) = idup.entry(pg_dup, 1, &plan, b"", &[], &mut tgt)?;
                assert!(matches!(od, Ordering::Equal) && matches!(rd, Some(2)));
                let mut iok = IndexCursor::open_borrowed(pg_ok, 2, Some(plan));
                assert!(matches!(iok.next(pg_ok, b"")?, Some(0)) && iok.exhausted);
                assert!(matches!(iok.next(pg_ok, b"")?, None));
                let mut ieol = IndexCursor::open_borrowed(pg_eol, 2, Some(plan));
                assert!(matches!(ieol.next(pg_eol, b"")?, Some(0)) && !ieol.exhausted);
                assert!(matches!(ieol.next(pg_eol, b"")?, None));
            }
        }
        // 6. Clustered (WITHOUT ROWID) arity=1 TEXT and INT successor validation.
        // Use 3 cells so binary search lands on slot 1 ('a' / 10) without probing malformed slot 2.
        ix_write_leaf3(
            "/bad_succ_ct.db",
            b"\x03\x02\x0f\x30",
            b"\x03\x02\x0f\x61",
            b"\x04\x02\x0f\x62\x00",
        )?;
        ix_write_leaf2("/ok_succ_ct.db", b"\x03\x02\x0f\x61", b"\x03\x02\x0f\x62")?;
        ix_write_leaf2(
            "/ok_succ_ct2.db",
            b"\x04\x03\x0f\x09\x61",
            b"\x04\x03\x0f\x09\x62",
        )?;
        ix_write_leaf3(
            "/bad_succ_ci.db",
            b"\x03\x02\x01\x01",
            b"\x03\x02\x01\x0a",
            b"\x04\x02\x01\x14\x00",
        )?;
        ix_write_leaf2("/ok_succ_ci.db", b"\x03\x02\x01\x0a", b"\x03\x02\x01\x14")?;
        {
            let et = Edge {
                value: Val::LitText { off: 0, len: 1 },
                inclusive: true,
            };
            let pt = IndexPlan {
                tail: IndexTail::Clustered(0),
                root: 2,
                unique_eq: true,
                arity: 1,
                access: IndexAccess::Bounded(
                    IndexKey {
                        column: 0,
                        coll: Collation::Binary,
                        desc: false,
                    },
                    Affinity::Text,
                    Bounds {
                        lo: Some(et),
                        hi: Some(et),
                        equal: true,
                    },
                ),
                all_stripped: false,
            };
            let p1 = test_pager("/bad_succ_ct.db", 4)?;
            let mut p1_scope = Scoped::new(p1, Pager::close);
            let p1 = &mut *p1_scope;
            let mut c1 = IndexCursor::open_borrowed(p1, 2, Some(pt));
            assert!(matches!(c1.next(p1, b"a")?, Some(1)) && !c1.exhausted);
            assert!(matches!(c1.next(p1, b"a")?, Some(2)));
            assert!(
                (match 'try_44: {
                    let _ = match c1.entry(p1, 2, &pt, b"a", &[], &mut tgt) {
                        Ok(v) => v,
                        Err(e) => break 'try_44 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::Corrupt),
                })
            );
            let p2 = test_pager("/ok_succ_ct.db", 4)?;
            let mut p2_scope = Scoped::new(p2, Pager::close);
            let p2 = &mut *p2_scope;
            let mut c2 = IndexCursor::open_borrowed(p2, 2, Some(pt));
            assert!(matches!(c2.next(p2, b"a")?, Some(0)) && c2.exhausted);
            let p3 = test_pager("/ok_succ_ct2.db", 4)?;
            let mut p3_scope = Scoped::new(p3, Pager::close);
            let p3 = &mut *p3_scope;
            let mut c3 = IndexCursor::open_borrowed(p3, 2, Some(pt));
            assert!(matches!(c3.next(p3, b"a")?, Some(0)) && c3.exhausted);
            let ei = Edge {
                value: Val::Int(10),
                inclusive: true,
            };
            let pi = IndexPlan {
                tail: IndexTail::Clustered(0),
                root: 2,
                unique_eq: true,
                arity: 1,
                access: IndexAccess::Bounded(
                    IndexKey {
                        column: 0,
                        coll: Collation::Binary,
                        desc: false,
                    },
                    Affinity::Integer,
                    Bounds {
                        lo: Some(ei),
                        hi: Some(ei),
                        equal: true,
                    },
                ),
                all_stripped: false,
            };
            let p4 = test_pager("/bad_succ_ci.db", 4)?;
            let mut p4_scope = Scoped::new(p4, Pager::close);
            let p4 = &mut *p4_scope;
            let mut c4 = IndexCursor::open_borrowed(p4, 2, Some(pi));
            assert!(matches!(c4.next(p4, b"")?, Some(1)) && !c4.exhausted);
            assert!(matches!(c4.next(p4, b"")?, Some(2)));
            assert!(
                (match 'try_45: {
                    let _ = match c4.entry(p4, 2, &pi, b"", &[], &mut tgt) {
                        Ok(v) => v,
                        Err(e) => break 'try_45 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::Corrupt),
                })
            );
            let p5 = test_pager("/ok_succ_ci.db", 4)?;
            let mut p5_scope = Scoped::new(p5, Pager::close);
            let p5 = &mut *p5_scope;
            let mut c5 = IndexCursor::open_borrowed(p5, 2, Some(pi));
            assert!(matches!(c5.next(p5, b"")?, Some(0)) && c5.exhausted);
        }
        // 7. End-of-leaf (at + 1 == h.count) 2-leaf B-tree: valid divider, malformed divider, malformed right leaf.
        ix_write_two_leaf(
            "/eol2_ok.db",
            b"\x05\x03\x0f\x01\x6d\x02",
            b"\x04\x03\x0f\x09\x61",
            b"\x05\x03\x0f\x01\x7a\x03",
        )?;
        ix_write_two_leaf(
            "/eol2_bad_div.db",
            b"\x04\x03\x0f\x0d\x6d",
            b"\x04\x03\x0f\x09\x61",
            b"\x05\x03\x0f\x01\x7a\x03",
        )?;
        ix_write_two_leaf(
            "/eol2_bad_right.db",
            b"\x05\x03\x0f\x01\x61\x02",
            b"\x04\x03\x0f\x09\x61",
            b"\x04\x03\x0f\x0d\x7a",
        )?;
        {
            let edge = Edge {
                value: Val::LitText { off: 0, len: 1 },
                inclusive: true,
            };
            let plan = IndexPlan {
                root: 2,
                unique_eq: true,
                arity: 1,
                access: IndexAccess::Bounded(
                    IndexKey {
                        column: 0,
                        coll: Collation::Binary,
                        desc: false,
                    },
                    Affinity::Text,
                    Bounds {
                        lo: Some(edge),
                        hi: Some(edge),
                        equal: true,
                    },
                ),
                tail: IndexTail::Rowid,
                all_stripped: false,
            };
            let pok = test_pager("/eol2_ok.db", 4)?;
            let mut pok_scope = Scoped::new(pok, Pager::close);
            let pok = &mut *pok_scope;
            let mut cok = IndexCursor::open_borrowed(pok, 2, Some(plan));
            assert!(matches!(cok.next(pok, b"a")?, Some(0)) && !cok.exhausted);
            let s_div = cok.next(pok, b"a")?;
            assert!(matches!(s_div, Some(0)));
            let (od, _) = cok.entry(pok, 0, &plan, b"a", &[], &mut tgt)?;
            assert!(matches!(od, Ordering::Greater));
            let pbd = test_pager("/eol2_bad_div.db", 4)?;
            let mut pbd_scope = Scoped::new(pbd, Pager::close);
            let pbd = &mut *pbd_scope;
            let mut cbd = IndexCursor::open_borrowed(pbd, 2, Some(plan));
            assert!(matches!(cbd.next(pbd, b"a")?, Some(0)) && !cbd.exhausted);
            assert!(matches!(cbd.next(pbd, b"a")?, Some(0)));
            assert!(
                (match 'try_46: {
                    let _ = match cbd.entry(pbd, 0, &plan, b"a", &[], &mut tgt) {
                        Ok(v) => v,
                        Err(e) => break 'try_46 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::Corrupt),
                })
            );
            let pbr = test_pager("/eol2_bad_right.db", 4)?;
            let mut pbr_scope = Scoped::new(pbr, Pager::close);
            let pbr = &mut *pbr_scope;
            let mut cbr = IndexCursor::open_borrowed(pbr, 2, Some(plan));
            assert!(matches!(cbr.next(pbr, b"a")?, Some(0)) && !cbr.exhausted);
            assert!(matches!(cbr.next(pbr, b"a")?, Some(0)));
            let (or1, rr1) = cbr.entry(pbr, 0, &plan, b"a", &[], &mut tgt)?;
            assert!(matches!(or1, Ordering::Equal) && matches!(rr1, Some(2)));
            assert!(matches!(cbr.next(pbr, b"a")?, Some(0)));
            assert!(
                (match 'try_47: {
                    let _ = match cbr.entry(pbr, 0, &plan, b"a", &[], &mut tgt) {
                        Ok(v) => v,
                        Err(e) => break 'try_47 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::Corrupt),
                })
            );
            Ok(())
        }
    }
}

pub fn ix_check_param_reuse(
    db: &mut Database,
    st: &mut Statement,
    val: &OwnedVal,
    want: &str,
) -> Result<(), Error> {
    st.reset(db)?;
    st.clear_bindings()?;
    st.bind(1, val)?;
    let mut out = Str::new();
    while st.step(db)? == StepResult::Row {
        let id = test_integer(st, 0)?;
        out.push_str(&Str::from(format!("{id}\n")));
    }
    assert_eq!(&*out, &*want);
    Ok(())
}

#[test]
fn index_fast_seek_unforced_parameterized_queries_and_rebuild_seek_plan_columns() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/idx_fast_param_unforced.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE ti(id INTEGER PRIMARY KEY, k INT UNIQUE); CREATE TABLE tr(id INTEGER PRIMARY KEY, k REAL); CREATE INDEX ir ON tr(k); CREATE TABLE tt(id INTEGER PRIMARY KEY, k TEXT COLLATE RTRIM); CREATE INDEX it ON tt(k); CREATE TABLE ttd(id INTEGER PRIMARY KEY, k TEXT COLLATE RTRIM); CREATE INDEX itd ON ttd(k DESC); CREATE TABLE tb(id INTEGER PRIMARY KEY, k TEXT UNIQUE);")?;
        let _ = db.exec("INSERT INTO ti VALUES(1, 0), (2, 12), (3, -5);")?;
        let _ = db.exec("INSERT INTO tr VALUES(1, 0.0), (2, -0.0), (3, 1.5);")?;
        let _ = db.exec("INSERT INTO tt VALUES(1, '12   '), (2, 'abc'), (3, '13');")?;
        let _ = db.exec("INSERT INTO ttd VALUES(1, '12   '), (2, 'abc'), (3, '13');")?;
        let _ = db.exec("INSERT INTO tb VALUES(1, 'alpha'), (2, 'beta');")?;
        // Unforced SELECT (no INDEXED BY) exercises plan_param_index + bind_index_plan 1-param fast path.
        {
            let mut st = db.prepare("SELECT id FROM ti WHERE k = ?1")?;
            let run = 'try_48: {
                match ix_check_param_reuse(db, &mut st, &OwnedVal::Null, "") {
                    Ok(v) => v,
                    Err(e) => break 'try_48 Err(e),
                };
                match ix_check_param_reuse(db, &mut st, &OwnedVal::Real(f64::NAN), "") {
                    Ok(v) => v,
                    Err(e) => break 'try_48 Err(e),
                };
                match ix_check_param_reuse(db, &mut st, &OwnedVal::Real(-0.0), "1\n") {
                    Ok(v) => v,
                    Err(e) => break 'try_48 Err(e),
                };
                match ix_check_param_reuse(db, &mut st, &OwnedVal::Real(0.0), "1\n") {
                    Ok(v) => v,
                    Err(e) => break 'try_48 Err(e),
                };
                match ix_check_param_reuse(db, &mut st, &OwnedVal::Int(0), "1\n") {
                    Ok(v) => v,
                    Err(e) => break 'try_48 Err(e),
                };
                match ix_check_param_reuse(db, &mut st, &OwnedVal::Int(12), "2\n") {
                    Ok(v) => v,
                    Err(e) => break 'try_48 Err(e),
                };
                match ix_check_param_reuse(db, &mut st, &OwnedVal::Int(99), "") {
                    Ok(v) => v,
                    Err(e) => break 'try_48 Err(e),
                };
                match ix_check_param_reuse(db, &mut st, &OwnedVal::Text(own_bytes(b"12")), "2\n") {
                    Ok(v) => v,
                    Err(e) => break 'try_48 Err(e),
                };
                match ix_check_param_reuse(db, &mut st, &OwnedVal::Blob(own_bytes(b"\x01")), "") {
                    Ok(v) => v,
                    Err(e) => break 'try_48 Err(e),
                }
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = run {
                return Err(e.into());
            }
        }
        {
            let mut st = db.prepare("SELECT id FROM tr WHERE k = ?1")?;
            let run = 'try_49: {
                match ix_check_param_reuse(db, &mut st, &OwnedVal::Null, "") {
                    Ok(v) => v,
                    Err(e) => break 'try_49 Err(e),
                };
                match ix_check_param_reuse(db, &mut st, &OwnedVal::Real(f64::NAN), "") {
                    Ok(v) => v,
                    Err(e) => break 'try_49 Err(e),
                };
                let want_z = match ix_rows(
                    db,
                    "SELECT id FROM tr NOT INDEXED WHERE k = ?1 ORDER BY id",
                    &[OwnedVal::Real(-0.0)],
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_49 Err(e),
                };
                match ix_check_param_reuse(db, &mut st, &OwnedVal::Real(-0.0), &want_z) {
                    Ok(v) => v,
                    Err(e) => break 'try_49 Err(e),
                };
                match ix_check_param_reuse(db, &mut st, &OwnedVal::Int(0), &want_z) {
                    Ok(v) => v,
                    Err(e) => break 'try_49 Err(e),
                };
                match ix_check_param_reuse(db, &mut st, &OwnedVal::Real(1.5), "3\n") {
                    Ok(v) => v,
                    Err(e) => break 'try_49 Err(e),
                }
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = run {
                return Err(e.into());
            }
        }
        {
            let mut st = db.prepare("SELECT id FROM tt WHERE k = ?1")?;
            let run = 'try_50: {
                match ix_check_param_reuse(db, &mut st, &OwnedVal::Null, "") {
                    Ok(v) => v,
                    Err(e) => break 'try_50 Err(e),
                };
                match ix_check_param_reuse(db, &mut st, &OwnedVal::Real(f64::NAN), "") {
                    Ok(v) => v,
                    Err(e) => break 'try_50 Err(e),
                };
                match ix_check_param_reuse(db, &mut st, &OwnedVal::Int(12), "1\n") {
                    Ok(v) => v,
                    Err(e) => break 'try_50 Err(e),
                };
                match ix_check_param_reuse(db, &mut st, &OwnedVal::Text(own_bytes(b"12")), "1\n") {
                    Ok(v) => v,
                    Err(e) => break 'try_50 Err(e),
                };
                match ix_check_param_reuse(
                    db,
                    &mut st,
                    &OwnedVal::Text(own_bytes(b"12     ")),
                    "1\n",
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_50 Err(e),
                };
                match ix_check_param_reuse(
                    db,
                    &mut st,
                    &OwnedVal::Text(own_bytes(b"abc   ")),
                    "2\n",
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_50 Err(e),
                };
                match ix_check_param_reuse(db, &mut st, &OwnedVal::Text(own_bytes(b"14")), "") {
                    Ok(v) => v,
                    Err(e) => break 'try_50 Err(e),
                }
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = run {
                return Err(e.into());
            }
        }
        {
            let mut st = db.prepare("SELECT id FROM ttd WHERE k = ?1")?;
            let run = 'try_51: {
                match ix_check_param_reuse(db, &mut st, &OwnedVal::Null, "") {
                    Ok(v) => v,
                    Err(e) => break 'try_51 Err(e),
                };
                match ix_check_param_reuse(db, &mut st, &OwnedVal::Real(f64::NAN), "") {
                    Ok(v) => v,
                    Err(e) => break 'try_51 Err(e),
                };
                match ix_check_param_reuse(db, &mut st, &OwnedVal::Int(12), "1\n") {
                    Ok(v) => v,
                    Err(e) => break 'try_51 Err(e),
                };
                match ix_check_param_reuse(db, &mut st, &OwnedVal::Text(own_bytes(b"12  ")), "1\n")
                {
                    Ok(v) => v,
                    Err(e) => break 'try_51 Err(e),
                }
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = run {
                return Err(e.into());
            }
        }
        {
            let mut st = db.prepare("SELECT id FROM tb WHERE k = ?1")?;
            let run = 'try_52: {
                match ix_check_param_reuse(db, &mut st, &OwnedVal::Text(own_bytes(b"alpha")), "1\n")
                {
                    Ok(v) => v,
                    Err(e) => break 'try_52 Err(e),
                };
                match ix_check_param_reuse(db, &mut st, &OwnedVal::Null, "") {
                    Ok(v) => v,
                    Err(e) => break 'try_52 Err(e),
                };
                match ix_check_param_reuse(db, &mut st, &OwnedVal::Real(f64::NAN), "") {
                    Ok(v) => v,
                    Err(e) => break 'try_52 Err(e),
                };
                match ix_check_param_reuse(db, &mut st, &OwnedVal::Text(own_bytes(b"beta")), "2\n")
                {
                    Ok(v) => v,
                    Err(e) => break 'try_52 Err(e),
                };
                match ix_check_param_reuse(db, &mut st, &OwnedVal::Int(1), "") {
                    Ok(v) => v,
                    Err(e) => break 'try_52 Err(e),
                }
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = run {
                return Err(e.into());
            }
        }
        // Verify store_seek_plan + rebuild_seek_plan preserve original column IDs across modes 1..=5.
        ix_write_leaf1("/col_rt.db", b"\x04\x03\x0f\x09\x61")?;
        let pg = test_pager("/col_rt.db", 4)?;
        let mut pg_scope = Scoped::new(pg, Pager::close);
        let pg = &mut *pg_scope;
        let mut ic = IndexCursor::open_borrowed(pg, 2, None);
        let et = Edge {
            value: Val::LitText { off: 0, len: 3 },
            inclusive: true,
        };
        let p1 = IndexPlan {
            root: 2,
            arity: 1,
            access: IndexAccess::Bounded(
                IndexKey {
                    column: 7,
                    coll: Collation::Binary,
                    desc: false,
                },
                Affinity::Text,
                Bounds {
                    lo: Some(et),
                    hi: Some(et),
                    equal: true,
                },
            ),
            tail: IndexTail::Rowid,
            unique_eq: false,
            all_stripped: false,
        };
        store_seek_plan(&mut ic, &p1);
        assert_eq!(ic.seek_mode, 1);
        assert!(
            (match rebuild_seek_plan(&ic).access {
                IndexAccess::Bounded(k, _, _) => k.column == 7,
                _ => false,
            })
        );
        let p2 = IndexPlan {
            root: 2,
            arity: 1,
            access: IndexAccess::Bounded(
                IndexKey {
                    column: 9,
                    coll: Collation::NoCase,
                    desc: true,
                },
                Affinity::Text,
                Bounds {
                    lo: Some(et),
                    hi: Some(et),
                    equal: true,
                },
            ),
            tail: IndexTail::Rowid,
            unique_eq: false,
            all_stripped: false,
        };
        store_seek_plan(&mut ic, &p2);
        assert_eq!(ic.seek_mode, 2);
        assert!(
            (match rebuild_seek_plan(&ic).access {
                IndexAccess::Bounded(k, _, _) => k.column == 9 && k.desc,
                _ => false,
            })
        );
        let ei = Edge {
            value: Val::Int(42),
            inclusive: true,
        };
        let p3 = IndexPlan {
            root: 2,
            arity: 1,
            access: IndexAccess::Bounded(
                IndexKey {
                    column: 5,
                    coll: Collation::Binary,
                    desc: false,
                },
                Affinity::Integer,
                Bounds {
                    lo: Some(ei),
                    hi: Some(ei),
                    equal: true,
                },
            ),
            tail: IndexTail::Rowid,
            unique_eq: false,
            all_stripped: false,
        };
        store_seek_plan(&mut ic, &p3);
        assert_eq!(ic.seek_mode, 3);
        assert!(
            (match rebuild_seek_plan(&ic).access {
                IndexAccess::Bounded(k, _, _) => k.column == 5,
                _ => false,
            })
        );
        let p4 = IndexPlan {
            root: 2,
            arity: 1,
            access: IndexAccess::Bounded(
                IndexKey {
                    column: 6,
                    coll: Collation::Binary,
                    desc: false,
                },
                Affinity::Integer,
                Bounds {
                    lo: Some(ei),
                    hi: None,
                    equal: false,
                },
            ),
            tail: IndexTail::Rowid,
            unique_eq: false,
            all_stripped: false,
        };
        store_seek_plan(&mut ic, &p4);
        assert_eq!(ic.seek_mode, 4);
        assert!(
            (match rebuild_seek_plan(&ic).access {
                IndexAccess::Bounded(k, _, _) => k.column == 6,
                _ => false,
            })
        );
        let mut sp0 = CompositeSpec {
            eq_count: 1,
            has_range: false,
            like_byte: 0,
            eq_keys: [EMPTY_INDEX_KEY; 4],
            eq_affs: [Affinity::None; 4],
            eq_vals: [BoundVal::Lit(Val::Null); 4],
            range_key: EMPTY_INDEX_KEY,
            range_aff: Affinity::None,
            range_lo: None,
            range_hi: None,
        };
        sp0.eq_keys[0] = IndexKey {
            column: 13,
            coll: Collation::Binary,
            desc: false,
        };
        sp0.eq_affs[0] = Affinity::Integer;
        sp0.eq_vals[0] = BoundVal::Lit(Val::Int(10));
        let p5a = IndexPlan {
            root: 2,
            arity: 2,
            access: IndexAccess::Composite(sp0),
            tail: IndexTail::Rowid,
            unique_eq: false,
            all_stripped: false,
        };
        store_seek_plan(&mut ic, &p5a);
        assert_eq!(ic.seek_mode, 5);
        assert!(
            (match rebuild_seek_plan(&ic).access {
                IndexAccess::Composite(rs) => rs.eq_keys[0].column == 13 && !rs.has_range,
                _ => false,
            })
        );
        let mut sp = CompositeSpec {
            eq_count: 1,
            has_range: true,
            like_byte: 0,
            eq_keys: [EMPTY_INDEX_KEY; 4],
            eq_affs: [Affinity::None; 4],
            eq_vals: [BoundVal::Lit(Val::Null); 4],
            range_key: EMPTY_INDEX_KEY,
            range_aff: Affinity::None,
            range_lo: None,
            range_hi: None,
        };
        sp.eq_keys[0] = IndexKey {
            column: 7,
            coll: Collation::Binary,
            desc: false,
        };
        sp.eq_affs[0] = Affinity::Integer;
        sp.eq_vals[0] = BoundVal::Lit(Val::Int(10));
        sp.range_key = IndexKey {
            column: 11,
            coll: Collation::Binary,
            desc: true,
        };
        sp.range_aff = Affinity::Integer;
        sp.range_lo = Some(KeyEdge {
            value: BoundVal::Lit(Val::Int(1)),
            inclusive: true,
        });
        let p5 = IndexPlan {
            root: 2,
            arity: 2,
            access: IndexAccess::Composite(sp),
            tail: IndexTail::Rowid,
            unique_eq: false,
            all_stripped: false,
        };
        store_seek_plan(&mut ic, &p5);
        assert_eq!(ic.seek_mode, 5);
        assert!(
            (match rebuild_seek_plan(&ic).access {
                IndexAccess::Composite(rs) =>
                    rs.eq_keys[0].column == 7
                        && rs.has_range
                        && rs.range_key.column == 11
                        && rs.range_key.desc,
                _ => false,
            })
        );
        Ok(())
    }
}

pub fn check_table_child_target(
    page: &[u8],
    layout: PageLayout,
    hpack: u64,
    low: i64,
    high: i64,
    target: i64,
) -> Result<bool, Error> {
    let init = RowRange {
        lo: i64::MIN,
        hi: i64::MAX,
    };
    let mut fast_bounds = init;
    let mut want_bounds = init;
    let want = table_child_fallback(page, layout, low, high, target, &mut want_bounds)?;
    let got = table_child_fast(page, hpack, low, high, target, &mut fast_bounds);
    if got == 0 {
        assert_eq!(fast_bounds.lo, init.lo);
        assert_eq!(fast_bounds.hi, init.hi);
        return Ok(false);
    }
    assert_eq!(got, want);
    assert_eq!(fast_bounds.lo, want_bounds.lo);
    assert_eq!(fast_bounds.hi, want_bounds.hi);
    Ok(true)
}

pub fn check_table_child_parity(keys: &[i64], extra: &[i64]) -> Result<u64, Error> {
    let (page, content) = w9_build_branch(1024, keys);
    let count = keys.len() as u64;
    let layout = PageLayout {
        kind: PAGE_INTERIOR_TABLE,
        first: 12,
        count,
        content,
    };
    let hpack = 12 | (count << 16u64) | (content << 32u64);
    let low = keys[0];
    let high = keys[(count - 1) as usize];
    let mut hits = 0u64;
    for &key in keys.iter() {
        for &target in [key - 1, key, key + 1].iter() {
            if check_table_child_target(&page, layout, hpack, low, high, target)? {
                hits += 1;
            }
        }
    }
    for &target in extra.iter() {
        if check_table_child_target(&page, layout, hpack, low, high, target)? {
            hits += 1;
        }
    }
    Ok(hits)
}

pub fn check_near_probe_corruption(keys: &[i64], slot: u64, target: i64) {
    let usable = 1024u64;
    let count = keys.len() as u64;
    let low = keys[0];
    let high = keys[(count - 1) as usize];
    let sentinel = RowRange {
        lo: -77,
        hi: 99_999,
    };
    let (mut page, content) = w9_build_branch(usable, keys);
    let hpack = 12 | (count << 16u64) | (content << 32u64);
    let mut clean_bounds = sentinel;
    assert!(table_child_fast(&page, hpack, low, high, target, &mut clean_bounds) >= 2);
    store_u16_be(&mut page, 12 + 2 * slot, (content - 1) as u16);
    let mut corrupt_bounds = sentinel;
    assert_eq!(
        table_child_fast(&page, hpack, low, high, target, &mut corrupt_bounds),
        1
    );
    assert_eq!(corrupt_bounds.lo, sentinel.lo);
    assert_eq!(corrupt_bounds.hi, sentinel.hi);
    store_u16_be(&mut page, 12 + 2 * slot, (usable - 7) as u16);
    let mut tail_bounds = sentinel;
    assert_eq!(
        table_child_fast(&page, hpack, low, high, target, &mut tail_bounds),
        0
    );
    assert_eq!(tail_bounds.lo, sentinel.lo);
    assert_eq!(tail_bounds.hi, sentinel.hi);
}

#[test]
fn table_child_fast_matches_fallback_on_drifted_skewed_wide_and_small_pages_and_preserves_bounds_on_invalid_probes()
-> TestResult {
    // Piecewise-linear left drift (interpolation overshoots right, exercising the hi - 2 probe).
    let mut left_drift = Vec::new();
    let mut v = 100i64;
    for k in 0u64..32 {
        left_drift.push(v);
        v += if k < 10 { 220 } else { 120 };
    }
    assert!(check_table_child_parity(&left_drift, &[90, 1050, 5000])? >= 90);
    // Piecewise-linear right drift (interpolation undershoots left, exercising the lo + 1 probe).
    let mut right_drift = Vec::new();
    v = 100;
    for k in 0u64..32 {
        right_drift.push(v);
        v += if k < 10 { 120 } else { 220 };
    }
    assert!(check_table_child_parity(&right_drift, &[90, 5000])? >= 90);
    // Bimodal gap exercises both far-miss bisection and near-edge misses.
    let mut bimodal = Vec::new();
    for k in 0i64..32 {
        let base = if k < 16 { 0i64 } else { 10_000_000 };
        bimodal.push(base + 100 * (k + 1));
    }
    assert!(check_table_child_parity(&bimodal, &[5_000_000])? >= 90);
    // Negative low and negative targets exercise wrapping unsigned distance across zero.
    let mut neg_low = Vec::new();
    neg_low.push(-1000);
    for k in 1i64..16 {
        neg_low.push(100 * k);
    }
    assert!(check_table_child_parity(&neg_low, &[-999, -500, -100, -1, 0])? >= 45);
    // Span wider than 0xffff_ffff skips interpolation and enters binary search at the midpoint.
    let mut wide = Vec::new();
    wide.push(1);
    for k in 1i64..15 {
        wide.push(100 * k);
    }
    wide.push(5_000_000_000);
    assert!(check_table_child_parity(&wide, &[2_000_000_000])? >= 40);
    // Small pages cover count == 1, empty remaining intervals, and hi - lo <= 4.
    let small_left = [100i64, 500, 600, 700, 800, 900, 1000];
    let small_right = [100i64, 200, 300, 400, 500, 600, 2000];
    for n in 1u64..=7 {
        assert!(check_table_child_parity(&small_left[..n as usize], &[])? >= n);
        assert!(check_table_child_parity(&small_right[..n as usize], &[])? >= n);
    }
    // Corrupt (below content) and near-end (> usable - 8) pointers at the chosen near-probe
    // slot (slot 4 for left_drift at 1199, slot 5 for right_drift at 461) leave bounds untouched.
    check_near_probe_corruption(&left_drift, 4, 1199);
    check_near_probe_corruption(&right_drift, 5, 461);
    Ok(())
}
