use super::*;

pub fn w8_has(p: &mut Pager, n: u32, at: u64, want: &[u8]) -> Result<bool, Error> {
    let t = fetch(p, pg(n), VisibilityAt::Current, ReadHint::Seek)?;
    Ok(&page_view(p, t)?[at as usize..(at + want.len() as u64) as usize] == want)
}

pub fn w8_be32(p: &mut Pager, n: u32, at: u64) -> Result<u32, Error> {
    let t = fetch(p, pg(n), VisibilityAt::Current, ReadHint::Seek)?;
    be32(page_view(p, t)?, at)
}

pub fn w8_query_str(db: &mut Database, sql: &str) -> Result<Str, Error> {
    let mut st = db.prepare(sql)?;
    let mut out = Bytes::new();
    let ran = 'try_1: {
        let mut first = true;
        loop {
            match match st.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            } {
                StepResult::Done => break,
                StepResult::Row => {
                    if !first {
                        out.push(124);
                    }
                    first = false;
                    let n = st.column_count();
                    for c in 0..n {
                        if c != 0 {
                            out.push(44);
                        }
                        let v = match st.column(c) {
                            Ok(v) => v,
                            Err(e) => break 'try_1 Err(e),
                        };
                        match v {
                            OwnedVal::Null => out.extend_from_slice("NULL".as_bytes()),
                            OwnedVal::Int(x) => {
                                out.extend_from_slice(Str::from(format!("{x}")).as_bytes())
                            }
                            OwnedVal::Real(r) => {
                                out.extend_from_slice(Str::from(format!("{r:?}")).as_bytes())
                            }
                            OwnedVal::Text(bs) => out.extend_from_slice(bs),
                            OwnedVal::Blob(bs) => out.extend_from_slice(bs),
                        }
                    }
                }
            }
        }
        Ok(true)
    };
    checked_finish(st, db)?;
    if let Err(e) = ran {
        return Err(e);
    }
    match bytes_to_str(&out) {
        Ok(s) => Ok(s),
        Err(_) => Err(Error::Corrupt),
    }
}

pub fn w8_write_bytes(p: &mut Pager, n: u32, at: u32, data: &[u8]) -> Result<(), Error> {
    let permit = permit_page(p, pg(n), WriteCause::Existing)?;
    let w = writable(p, permit)?;
    patch_page(p, w, Patch::Replace(at, data))
}

pub fn w8_read_slice(p: &mut Pager, n: u32, at: u64, len: u64) -> Result<Vec<u8>, Error> {
    let t = fetch(p, pg(n), VisibilityAt::Current, ReadHint::Seek)?;
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(&page_view(p, t)?[at as usize..(at + len) as usize]);
    Ok(out)
}

#[test]
fn pager_versionkey_and_tag_equality_covers_every_variant_and_rejects_mismatches() -> TestResult {
    let e1 = Epoch { raw: 1 };
    let e2 = Epoch { raw: 2 };
    let keys: Vec<VersionKey> = vec![
        VersionKey::Virtual(e1),
        VersionKey::Virtual(e2),
        VersionKey::Main(e1),
        VersionKey::Main(e2),
        VersionKey::Hot(e1, 0),
        VersionKey::Hot(e1, 512),
        VersionKey::Hot(e2, 0),
        VersionKey::Wal(e1, WalFrame { raw: 1 }),
        VersionKey::Wal(e1, WalFrame { raw: 2 }),
        VersionKey::Wal(e2, WalFrame { raw: 1 }),
        VersionKey::Private(VersionId { raw: 1 }),
        VersionKey::Private(VersionId { raw: 2 }),
    ];
    for i in 0..keys.len() as u64 {
        for j in 0..keys.len() as u64 {
            let eq = keys[i as usize] == keys[j as usize];
            assert!(eq == (i == j));
            let ta = Tag {
                page: pg(7),
                version: keys[i as usize],
            };
            let tb = Tag {
                page: pg(7),
                version: keys[j as usize],
            };
            let tc = Tag {
                page: pg(8),
                version: keys[j as usize],
            };
            assert!((ta == tb) == (i == j));
            assert!(ta != tc);
        }
    }
    Ok(())
}

#[test]
fn edit_memo_transitions_cleanly_from_clean_to_dirty_preserves_committed_and_survives_overwrite_usable()
-> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/w8-dirty", &numbered_pages(32)?)?;
        let p = test_pager("/w8-dirty", 32)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        p.proof = Proof::Closed(p.lease.id, p.snap.id);
        // Warm committed page 2 and page 3 before editing.
        let c2 = fetch(p, pg(2), VisibilityAt::Current, ReadHint::Seek)?;
        let c3 = fetch(p, pg(3), VisibilityAt::Current, ReadHint::Seek)?;
        assert_eq!(be32(page_view(p, c2)?, 0)?, 2);
        assert_eq!(be32(page_view(p, c3)?, 0)?, 3);
        begin(p, Transaction::Explicit)?;
        // Dirty page 4 so heads.count != 0 activates edit_memo.
        w8_write_bytes(p, 4, 8, b"FOUR")?;
        // Fetch clean page 2 during editing (caches clean frame under edit_gen).
        let clean2 = fetch(p, pg(2), VisibilityAt::Current, ReadHint::Seek)?;
        assert!(p.memo.edit_gen != 0 && p.memo.pages.len() as u64 == memo_slots(p.pool.ceiling));
        assert!(!matches!(clean2.tag.version, VersionKey::Private(_)));
        let req_before = p.requests;
        let clean2_again = fetch(p, pg(2), VisibilityAt::Current, ReadHint::Seek)?;
        assert_eq!(p.requests, req_before + 1);
        assert!(clean2_again.slot == clean2.slot && clean2_again.incarnation == clean2.incarnation);
        // Dirty page 2 while its clean frame stays resident in the pool (pool has 32 frames).
        w8_write_bytes(p, 2, 8, b"DIRTY2")?;
        assert!(matches!(resident(&p.pool, c2.tag), Some(_)));
        let cur2 = fetch(p, pg(2), VisibilityAt::Current, ReadHint::Seek)?;
        assert!(matches!(cur2.tag.version, VersionKey::Private(_)));
        assert!(&page_view(p, cur2)?[8..14] == b"DIRTY2");
        // .Committed must never hit edit_memo's private entry.
        let comm2 = fetch(p, pg(2), VisibilityAt::Committed, ReadHint::Seek)?;
        assert!(!matches!(comm2.tag.version, VersionKey::Private(_)));
        assert!(!(&page_view(p, comm2)?[8..14] == b"DIRTY2"));
        // overwrite_usable replaces a clean cached page without leaving a stale edit_memo entry.
        let _ = fetch(p, pg(3), VisibilityAt::Current, ReadHint::Seek)?;
        let mut replacement = vec![0; 512];
        copy_bytes(&mut replacement, 8, b"OVER3!", 0, 6);
        overwrite_usable(p, pg(3), &replacement)?;
        let cur3 = fetch(p, pg(3), VisibilityAt::Current, ReadHint::Seek)?;
        assert!(&page_view(p, cur3)?[8..14] == b"OVER3!");
        // scan_page memo fast path sees dirty bytes and still reports Truncated for out-of-range pages.
        let sp = scan_page(p, pg(2))?;
        assert!(&scan_view(p, sp)?[8..14] == b"DIRTY2");
        assert!(
            (match 'try_2: {
                let _ = match scan_page(p, pg(0)) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Truncated),
            })
        );
        assert!(
            (match 'try_3: {
                let _ = match scan_page(p, pg(33)) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Truncated),
            })
        );
        // Toggle fast_paths off -> write -> toggle back on: no stale slot.
        p.fast_paths = false;
        w8_write_bytes(p, 5, 8, b"OFF5")?;
        p.fast_paths = true;
        assert!(w8_has(p, 5, 8, b"OFF5")?);
        // Same-as-committed reverts page 4 and lets seal drop it (when others are aborted).
        abort(p)?;
        assert_eq!(p.memo.edit_gen, 0);
        assert_eq!(w8_be32(p, 2, 0)?, 2);
        assert!(!w8_has(p, 2, 8, b"DIRTY2")?);
        assert!(!w8_has(p, 3, 8, b"OVER3!")?);
        Ok(())
    }
}

#[test]
fn patch_page_small_copies_multi_op_program_shift_fill_writable_known_and_set_extent() -> TestResult
{
    {
        let _fs = MemRoot::new();

        fs::write("/w8-patch", &numbered_pages(16)?)?;
        let p = test_pager("/w8-patch", 16)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        p.proof = Proof::Closed(p.lease.id, p.snap.id);
        begin(p, Transaction::Explicit)?;
        // Small Replace sizes 1, 2, 4, 8 and >8.
        let t0 = fetch(p, pg(2), VisibilityAt::Current, ReadHint::Seek)?;
        // writable_known on a committed ticket must fall back and fork.
        let w0 = {
            let permit = permit_page(p, pg(2), WriteCause::Existing)?;
            writable_known(p, permit, t0)
        }?;
        patch_page(p, w0, Patch::Replace(16, b"A"))?;
        let t1 = fetch(p, pg(2), VisibilityAt::Current, ReadHint::Seek)?;
        assert!(matches!(t1.tag.version, VersionKey::Private(_)) && t1.slot != t0.slot);
        // writable_known on current private ticket reuses it in place.
        let w1 = {
            let permit = permit_page(p, pg(2), WriteCause::Existing)?;
            writable_known(p, permit, t1)
        }?;
        patch_page(p, w1, Patch::Replace(18, b"BC"))?;
        // writable_known on stale-content ticket t1 falls back cleanly without failing.
        let w2 = {
            let permit = permit_page(p, pg(2), WriteCause::Existing)?;
            writable_known(p, permit, t1)
        }?;
        patch_page(p, w2, Patch::Replace(20, b"DEFG"))?;
        let t3 = fetch(p, pg(2), VisibilityAt::Current, ReadHint::Seek)?;
        let w3 = {
            let permit = permit_page(p, pg(2), WriteCause::Existing)?;
            writable_known(p, permit, t3)
        }?;
        patch_page(p, w3, Patch::Replace(24, b"HIJKLMNO"))?;
        let t4 = fetch(p, pg(2), VisibilityAt::Current, ReadHint::Seek)?;
        let w4 = {
            let permit = permit_page(p, pg(2), WriteCause::Existing)?;
            writable_known(p, permit, t4)
        }?;
        let ops_single: Vec<Op> = vec![Op::Copy(40, 0, 4)];
        patch_page(p, w4, Patch::Program(&ops_single, b"1234"))?;
        // Multi-op program with Copy (1,2,4,8,5), Shift, and Fill.
        let t5 = fetch(p, pg(2), VisibilityAt::Current, ReadHint::Seek)?;
        let w5 = {
            let permit = permit_page(p, pg(2), WriteCause::Existing)?;
            writable_known(p, permit, t5)
        }?;
        let src = *b"ZXYPQRS01234567hello";
        let ops: Vec<Op> = vec![
            Op::Copy(48, 0, 1),
            Op::Copy(50, 1, 2),
            Op::Copy(52, 3, 4),
            Op::Copy(56, 7, 8),
            Op::Copy(64, 15, 5),
            Op::Shift(80, 52, 4),
            Op::Fill(90, 11, 0x5a),
        ];
        patch_page(p, w5, Patch::Program(&ops, &src))?;
        let t6 = fetch(p, pg(2), VisibilityAt::Current, ReadHint::Seek)?;
        let pv = page_view(p, t6)?;
        assert!(&pv[16..17] == b"A" && &pv[18..20] == b"BC" && &pv[20..24] == b"DEFG");
        assert!(&pv[24..32] == b"HIJKLMNO" && &pv[40..44] == b"1234");
        assert!(&pv[48..49] == b"Z" && &pv[50..52] == b"XY" && &pv[52..56] == b"PQRS");
        assert!(&pv[56..64] == b"01234567" && &pv[64..69] == b"hello" && &pv[80..84] == b"PQRS");
        for i in 90u64..101 {
            assert_eq!(pv[i as usize], 0x5a);
        }
        // set_extent invalidates cached edit_memo entries past the new extent.
        let _ = fetch(p, pg(12), VisibilityAt::Current, ReadHint::Seek)?;
        set_extent(p, 8)?;
        assert_eq!(p.memo.edit_gen, 0);
        assert!(
            (match 'try_4: {
                let _ = match fetch(p, pg(12), VisibilityAt::Current, ReadHint::Seek) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Corrupt),
            })
        );
        abort(p)?;
        // Invalid second op in Program rejects without exposing partial first op, and poisons.
        begin(p, Transaction::Explicit)?;
        let bad_w = {
            let permit = permit_page(p, pg(3), WriteCause::Existing)?;
            writable(p, permit)
        }?;
        let bad_ops: Vec<Op> = vec![Op::Copy(16, 0, 4), Op::Copy(510, 0, 4)];
        assert!(
            (match 'try_5: {
                match patch_page(p, bad_w, Patch::Program(&bad_ops, b"BOOM")) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Corrupt),
            })
        );
        assert!(matches!(p.phase, Phase::Poisoned));
        assert!(
            (match 'try_6: {
                let _ = match fetch(p, pg(3), VisibilityAt::Current, ReadHint::Seek) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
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
fn pager_savepoint_rollback_release_and_retag_slot_preserve_isolation_and_error_semantics()
-> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/w8-sp", &numbered_pages(24)?)?;
        let p = test_pager("/w8-sp", 24)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        p.proof = Proof::Closed(p.lease.id, p.snap.id);
        begin(p, Transaction::Explicit)?;
        w8_write_bytes(p, 2, 8, b"ROOT")?;
        assert!(w8_has(p, 2, 8, b"ROOT")?);
        let s1 = push_mark(p, LevelName::Named(Str::lit("s1")))?;
        w8_write_bytes(p, 2, 8, b"SP01")?;
        w8_write_bytes(p, 3, 8, b"NEW3")?;
        assert!(w8_has(p, 2, 8, b"SP01")?);
        assert!(w8_has(p, 3, 8, b"NEW3")?);
        let s2 = push_mark(p, LevelName::Named(Str::lit("s2")))?;
        w8_write_bytes(p, 2, 8, b"SP02")?;
        assert!(w8_has(p, 2, 8, b"SP02")?);
        // Roll back inner savepoint: page 2 reverts to SP01, page 3 stays NEW3.
        rollback_to(p, s2)?;
        assert_eq!(p.memo.edit_gen, 0);
        assert!(w8_has(p, 2, 8, b"SP01")?);
        assert!(w8_has(p, 3, 8, b"NEW3")?);
        // Release s2 then s1: folds into root via retag_frame.
        assert!(matches!(release_to(p, s2)?, ReleaseAction::Continue));
        assert!(matches!(release_to(p, s1)?, ReleaseAction::Continue));
        assert_eq!(p.memo.edit_gen, 0);
        assert!(w8_has(p, 2, 8, b"SP01")?);
        assert!(w8_has(p, 3, 8, b"NEW3")?);
        // Roll back to fresh savepoint after re-editing reverts cleanly to committed for page 5.
        let s3 = push_mark(p, LevelName::Named(Str::lit("s3")))?;
        w8_write_bytes(p, 5, 8, b"TMP5")?;
        assert!(w8_has(p, 5, 8, b"TMP5")?);
        rollback_to(p, s3)?;
        assert!(!w8_has(p, 5, 8, b"TMP5")?);
        // retag_slot with drop_if_present=false fails Corrupt and leaves `from` intact when `to` exists.
        let t2 = fetch(p, pg(2), VisibilityAt::Current, ReadHint::Seek)?;
        let t3 = fetch(p, pg(3), VisibilityAt::Current, ReadHint::Seek)?;
        let stamp = tick(&mut p.clock)?;
        assert!(
            (match 'try_7: {
                let _ = match retag_slot(&mut p.pool, t2.tag, t3.tag, stamp, false) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Corrupt),
            })
        );
        assert!(matches!(resident(&p.pool, t2.tag), Some(_)));
        assert!(matches!(resident(&p.pool, t3.tag), Some(_)));
        // Reverting a single dirty page back to its committed bytes makes seal return .None.
        abort(p)?;
        let orig = w8_read_slice(p, 6, 8, 4)?;
        begin(p, Transaction::Explicit)?;
        w8_write_bytes(p, 6, 8, b"TEMP")?;
        w8_write_bytes(p, 6, 8, &orig)?;
        assert!(vt_noop(p)?);
        assert!(matches!(p.phase, Phase::Snapshot) && p.memo.edit_gen == 0);
        Ok(())
    }
}

#[test]
fn pager_memo_aliasing_cache_size_eviction_shrink_lock_page_and_gen_saturation_stay_bounded_and_exact()
-> TestResult {
    let tmp = TempDir::with_prefix("w8-pager")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let path = Str::from(format!("{dir}/db"));
    // 100 pages with a 16-frame pool -> memo_slots(16) == 16; pages 2, 18, 34, 50 alias the same slot.
    fs::write(&path, &numbered_pages(100)?)?;
    let p = vt_pager(&path, dir, 16)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    begin(p, Transaction::Explicit)?;
    w8_write_bytes(p, 2, 8, b"P002")?;
    w8_write_bytes(p, 18, 8, b"P018")?;
    w8_write_bytes(p, 34, 8, b"P034")?;
    w8_write_bytes(p, 50, 8, b"P050")?;
    assert_eq!(p.memo.pages.len() as u64, 16);
    for _ in 0u64..8 {
        assert!(w8_has(p, 2, 8, b"P002")?);
        assert!(w8_has(p, 18, 8, b"P018")?);
        assert!(w8_has(p, 34, 8, b"P034")?);
        assert!(w8_has(p, 50, 8, b"P050")?);
    }
    // Grow pool to 64, warm memo, then shrink to 4 frames (forces spill and eviction of dirty pages).
    resize_pool(p, 64)?;
    p.memo.pages = Vec::new();
    for k in 10u32..40 {
        let _ = fetch(p, pg(k), VisibilityAt::Current, ReadHint::Seek)?;
    }
    assert_eq!(p.memo.pages.len() as u64, 64);
    resize_pool(p, 4)?;
    assert!(p.pool.frames.len() == 4 && p.pool.ceiling == 4);
    assert!(p.memo.edit_gen == 0 && p.memo.pages.len() <= 16);
    // Re-fetch every aliased dirty page (must fault from spill cleanly) plus an untouched page.
    assert!(w8_has(p, 2, 8, b"P002")?);
    assert!(w8_has(p, 18, 8, b"P018")?);
    assert!(w8_has(p, 34, 8, b"P034")?);
    assert!(w8_has(p, 50, 8, b"P050")?);
    assert_eq!(w8_be32(p, 77, 0)?, 77);
    assert!(p.memo.pages.len() <= 16);
    // Lock page for 512-byte geometry (0x4000_0000 / 512 + 1 = 2097153) is rejected, and large
    // page numbers never allocate an unbounded memo table (bounded by memo_slots <= 1024).
    assert!(
        (match 'try_8: {
            let _ = match fetch(p, pg(2097153), VisibilityAt::Current, ReadHint::Seek) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    assert!(
        (match 'try_9: {
            let _ = match fetch(p, pg(999999), VisibilityAt::Current, ReadHint::Seek) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    assert!(p.memo.pages.len() <= 1024);
    assert_eq!(memo_slots(32768), 1024);
    // Saturate memo.gen at u64::MAX: memo safely disables instead of wrapping to 1.
    p.memo.gen_ = u64::MAX;
    p.memo.edit_gen = 0;
    w8_write_bytes(p, 2, 8, b"SAT2")?;
    assert_eq!(p.memo.edit_gen, 0);
    assert!(w8_has(p, 2, 8, b"SAT2")?);
    abort(p)?;
    assert_eq!(memo_gen(p), 0);
    assert_eq!(w8_be32(p, 2, 0)?, 2);
    Ok(())
}

#[test]
fn pager_concurrent_parked_reader_wal_commit_vacuum_shrink_and_fast_paths_1_0_parity() -> TestResult
{
    let tmp = TempDir::with_prefix("w8-sql")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let mut results: Vec<Str> = Vec::new();
    for &flag in [1i64, 0].iter() {
        let path = Str::from(format!("{dir}/db_{flag}"));
        let mut db = Database::open_writer(&path, dir)?;
        let ran = 'try_10: {
            let _ = match db.exec(&Str::from(format!("PRAGMA page_size=512; PRAGMA journal_mode=WAL; PRAGMA bsqlite_fast_paths={flag}; CREATE TABLE t(k INTEGER PRIMARY KEY, v INT, pad TEXT);"))) { Ok(v) => v, Err(e) => break 'try_10 Err(e) };
            let _ = match db.exec("BEGIN; INSERT INTO t VALUES(1, 10, 'aaaaaaaaaaaaaaaaaaaa');") {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            for i in 2i64..401 {
                let _ = match db.exec(&Str::from(format!(
                    "INSERT INTO t VALUES({i}, {}, 'pppppppppppppppppppp');",
                    i * 10
                ))) {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                };
            }
            let _ = match db.exec("COMMIT;") {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            // 1) Autocommit parked reader interleaved with autocommit DML on same pages (B10c).
            let mut st0 = match db.prepare("SELECT k, v FROM t WHERE k <= 5 ORDER BY k") {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            let r0 = 'try_11: {
                assert!(
                    (match st0.step(&mut db) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    }) == StepResult::Row
                );
                assert_eq!(
                    match test_integer(&st0, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    },
                    1
                );
                let _ = match db.exec("UPDATE t SET v = v + 1 WHERE k = 3;") {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                };
                while (match st0.step(&mut db) {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                }) == StepResult::Row
                {}
                Ok(true)
            };
            match checked_finish(st0, &mut db) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            if let Err(e) = r0 {
                break 'try_10 Err(e);
            }
            // 2) Parked reader inside an explicit transaction while writer dirties same table pages
            //    and exercises savepoints + mid-transaction fast_paths toggle (B10c).
            let _ = match db.exec("BEGIN;") {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            let mut st = match db.prepare("SELECT k, v FROM t WHERE k <= 5 ORDER BY k") {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            let mut seen_rows = Bytes::new();
            let r_res = 'try_12: {
                assert!(
                    (match st.step(&mut db) {
                        Ok(v) => v,
                        Err(e) => break 'try_12 Err(e),
                    }) == StepResult::Row
                );
                let k0 = match test_integer(&st, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_12 Err(e),
                };
                let v0 = match test_integer(&st, 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_12 Err(e),
                };
                seen_rows.extend_from_slice(Str::from(format!("{k0}:{v0}")).as_bytes());
                let _ = match db
                    .exec("UPDATE t SET v = v + 1 WHERE k <= 50; DELETE FROM t WHERE k > 300;")
                {
                    Ok(v) => v,
                    Err(e) => break 'try_12 Err(e),
                };
                loop {
                    match match st.step(&mut db) {
                        Ok(v) => v,
                        Err(e) => break 'try_12 Err(e),
                    } {
                        StepResult::Done => break,
                        StepResult::Row => {
                            let ki = match test_integer(&st, 0) {
                                Ok(v) => v,
                                Err(e) => break 'try_12 Err(e),
                            };
                            let vi = match test_integer(&st, 1) {
                                Ok(v) => v,
                                Err(e) => break 'try_12 Err(e),
                            };
                            seen_rows
                                .extend_from_slice(Str::from(format!(",{ki}:{vi}")).as_bytes());
                        }
                    }
                }
                Ok(true)
            };
            match checked_finish(st, &mut db) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            if let Err(e) = r_res {
                let _ = db.exec("ROLLBACK;");
                break 'try_10 Err(e);
            }
            let _ = match db.exec("SAVEPOINT sp; UPDATE t SET v = -999 WHERE k <= 50; DELETE FROM t WHERE k > 150; ROLLBACK TO sp; RELEASE sp; DELETE FROM t WHERE k > 200; COMMIT;") { Ok(v) => v, Err(e) => break 'try_10 Err(e) };
            // Shrink cache_size, update inside explicit txn, then rollback and commit.
            let _ = match db.exec("PRAGMA cache_size=12;") {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            let _ = match db.exec("BEGIN; UPDATE t SET v = 0 WHERE k % 3 = 0; ROLLBACK;") {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            let _ = match db.exec("BEGIN; UPDATE t SET v = v + 100 WHERE k % 7 = 0; COMMIT;") {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            let before_pages = match cache_setting(&mut db, "PRAGMA page_count") {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            let _ = match db.exec("VACUUM MAIN;") {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            let after_pages = match cache_setting(&mut db, "PRAGMA page_count") {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            let free_pages = match cache_setting(&mut db, "PRAGMA freelist_count") {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            assert!(after_pages < before_pages && free_pages == 0);
            let ic = match w8_query_str(&mut db, "PRAGMA integrity_check") {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            assert_eq!(&*ic, "ok");
            let agg = match w8_query_str(&mut db, "SELECT COUNT(*), SUM(v), MIN(k), MAX(k) FROM t")
            {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            let head = match bytes_to_str(&seen_rows) {
                Ok(s) => s,
                Err(_) => break 'try_10 Err(Error::Corrupt),
            };
            Ok(Str::from(format!("{head}|{agg}|{after_pages}")))
        };
        Database::close(db);
        match &ran {
            Ok(s) => results.push(s.to_text()),
            Err(e) => return Err((*e).into()),
        }
    }
    assert!(results.len() == 2 && results[0] == results[1]);
    // Two-connection WAL reader pin: c1 parks on row 1 while c2 commits updates on the same page.
    let wpath = Str::from(format!("{dir}/wal_pin"));
    let c2 = Database::open_writer(&wpath, dir)?;
    let mut c2_scope = Scoped::new(c2, Database::close);
    let c2 = &mut *c2_scope;
    let _ = c2.exec("PRAGMA page_size=512; PRAGMA journal_mode=WAL; CREATE TABLE u(k INTEGER PRIMARY KEY, v INT); INSERT INTO u VALUES(1, 100),(2, 200),(3, 300);")?;
    let c1 = Database::open(&wpath)?;
    let mut c1_scope = Scoped::new(c1, Database::close);
    let c1 = &mut *c1_scope;
    let mut rs = c1.prepare("SELECT k, v FROM u ORDER BY k")?;
    let pin_res = 'try_13: {
        assert!(
            (match rs.step(c1) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            }) == StepResult::Row
        );
        assert!(
            (match test_integer(&rs, 0) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            }) == 1
                && (match test_integer(&rs, 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                }) == 100
        );
        let _ = match c2.exec("UPDATE u SET v = v + 50;") {
            Ok(v) => v,
            Err(e) => break 'try_13 Err(e),
        };
        assert!(
            (match rs.step(c1) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            }) == StepResult::Row
        );
        assert!(
            (match test_integer(&rs, 0) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            }) == 2
                && (match test_integer(&rs, 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                }) == 200
        );
        assert!(
            (match rs.step(c1) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            }) == StepResult::Row
        );
        assert!(
            (match test_integer(&rs, 0) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            }) == 3
                && (match test_integer(&rs, 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                }) == 300
        );
        assert!(
            (match rs.step(c1) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            }) == StepResult::Done
        );
        Ok(true)
    };
    checked_finish(rs, c1)?;
    if let Err(e) = pin_res {
        return Err(e.into());
    }
    assert_eq!(connection_int(c1, "SELECT SUM(v) FROM u")?, 750);
    Ok(())
}

#[test]
fn seekbranchhint_reuses_3_level_interior_page_crosses_dividers_and_guards_request_overflow()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/seek_branch_hint.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA page_size=512; PRAGMA cache_size=2000; CREATE TABLE t(id INTEGER PRIMARY KEY, k INT, v INT, pad TEXT); CREATE INDEX ix_k ON t(k); BEGIN;")?;
        let mut ins = db.prepare("INSERT INTO t VALUES(?1, ?2, ?3, '0123456789012345678901234567890123456789012345678901234567890123456789012345678901234567890123456789')")?;
        let seeded = 'try_14: {
            for i in 1i64..401 {
                match ins.bind(1, &OwnedVal::Int(i)) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                };
                match ins.bind(2, &OwnedVal::Int(i % 5)) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                };
                match ins.bind(3, &OwnedVal::Int(i * 17 - 3)) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                };
                assert!(
                    (match ins.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_14 Err(e),
                    }) == StepResult::Done
                );
                match ins.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                };
            }
            Ok(true)
        };
        checked_finish(ins, db)?;
        if let Err(e) = seeded {
            return Err(e.into());
        }
        let _ = db.exec("COMMIT;")?;
        // Warm every table leaf and interior page into the pool (v is not in ix_k)
        // and verify fast_paths 1/0 parity on 2-int and wider indexed lookups.
        assert_eq!(connection_int(db, "SELECT SUM(v) FROM t")?, 1_362_200);
        db.session.pager.fast_paths = true;
        let fast_int2 = w8_query_str(db, "SELECT id, v FROM t WHERE k = 2")?;
        let fast_wide = w8_query_str(db, "SELECT id, v, pad FROM t WHERE k = 2")?;
        db.session.pager.fast_paths = false;
        let slow_int2 = w8_query_str(db, "SELECT id, v FROM t WHERE k = 2")?;
        let slow_wide = w8_query_str(db, "SELECT id, v, pad FROM t WHERE k = 2")?;
        db.session.pager.fast_paths = true;
        assert_eq!(&*fast_int2, &*slow_int2);
        assert_eq!(&*fast_wide, &*slow_wide);
        // Exercise resume_index_int2 directly (via try_resume_range) on the
        // 3-level table and verify the in-place rb_vals prefetch matches.
        let mut rst = db.prepare("SELECT id, v FROM t WHERE k = 2")?;
        let r_ok = 'try_15: {
            assert!(
                (match rst.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                }) == StepResult::Row
            );
            assert!(
                (match test_integer(&rst, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                }) == 2
                    && (match test_integer(&rst, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_15 Err(e),
                    }) == 2 * 17 - 3
            );
            assert!(try_resume_range(db, &mut rst));
            assert!(
                (match test_integer(&rst, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                }) == 7
                    && (match test_integer(&rst, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_15 Err(e),
                    }) == 7 * 17 - 3
            );
            let rbl = rst.rb_len as u64;
            assert!(rbl > 0);
            for j in 0..rbl {
                let eid = 12 + j as i64 * 5;
                assert!(
                    rst.rb_vals[(j * 2) as usize] == eid
                        && rst.rb_vals[(j * 2 + 1) as usize] == eid * 17 - 3
                );
            }
            Ok(true)
        };
        checked_finish(rst, db)?;
        if let Err(e) = r_ok {
            return Err(e.into());
        }
        let Some(cat) = &db.session.catalog else {
            return Err(Error::Corrupt.into());
        };
        let Some(ti) = cat.schema.table_index("t") else {
            return Err(Error::Corrupt.into());
        };
        let root = cat.trees[cat.tables[ti as usize].primary.raw as usize]
            .root
            .raw;
        // Reset the page memo (keeping pool frames resident) so the first seek
        // exercises the interior memo-miss path as well as the memo-hit path.
        memo_reset_all(&mut db.session.pager);
        let gen_ = memo_gen(&mut db.session.pager);
        assert!(gen_ != 0);
        let limit = main_seek_limit(&db.session.pager);
        let rmark = seek_mark(&db.session.pager);
        let Some((root_slot, root_sl, root_inc)) =
            seek_resident_slot(&mut db.session.pager, root, gen_, limit)?
        else {
            return Err(Error::Corrupt.into());
        };
        seek_undo(&mut db.session.pager, rmark);
        assert_eq!(root_sl.header.kind, PAGE_INTERIOR_TABLE);
        let mut branch = SeekBranchHint {
            slot: 0,
            depth: 0,
            lo: 0,
            hi: -1,
            sl: EMPTY_SEEK_LAYOUT,
        };
        let mut hit = SeekLeafHit {
            slot: 0,
            pgno: 0,
            inc: Epoch { raw: 0 },
            lo: 0,
            hi: -1,
            sl: EMPTY_SEEK_LAYOUT,
        };
        let r0 = db.session.pager.requests;
        let s1 = seek_resident_rowid_from_root(
            &mut db.session.pager,
            root,
            gen_,
            limit,
            root_slot,
            root_inc,
            root_sl,
            1,
            &mut branch,
            &mut hit,
        );
        let d1 = db.session.pager.requests - r0;
        assert!(s1 != 0);
        assert!(branch.depth >= 1);
        assert!(branch.lo <= 1 && 1 <= branch.hi && branch.hi < 400);
        assert_eq!(d1, branch.depth as u64 + 2);
        let b1_slot = branch.slot;
        let b1_depth = branch.depth;
        let b1_hi = branch.hi;
        assert!(
            matches!(db.session.pager.pool.frames[b1_slot as u64 as usize], Some(bf1) if matches!(bf1.heat, Heat::Branch))
        );
        // Hit the cached branch at its exact upper divider, cross into the
        // sibling interior page at b1_hi + 1, reach row 400, and cross back to 1
        // (now via memo_table_probe), checking span, leaf hit, and request parity.
        let probes = [b1_hi, b1_hi + 1, 400i64, 1i64];
        for pi in 0..probes.len() as u64 {
            let key = probes[pi as usize];
            let rh0 = db.session.pager.requests;
            let sh = seek_resident_rowid_from_root(
                &mut db.session.pager,
                root,
                gen_,
                limit,
                root_slot,
                root_inc,
                root_sl,
                key,
                &mut branch,
                &mut hit,
            );
            let dh = db.session.pager.requests - rh0;
            let mut fresh_branch = SeekBranchHint {
                slot: 0,
                depth: 0,
                lo: 0,
                hi: -1,
                sl: EMPTY_SEEK_LAYOUT,
            };
            let mut fresh_hit = SeekLeafHit {
                slot: 0,
                pgno: 0,
                inc: Epoch { raw: 0 },
                lo: 0,
                hi: -1,
                sl: EMPTY_SEEK_LAYOUT,
            };
            let rf0 = db.session.pager.requests;
            let sf = seek_resident_rowid_from_root(
                &mut db.session.pager,
                root,
                gen_,
                limit,
                root_slot,
                root_inc,
                root_sl,
                key,
                &mut fresh_branch,
                &mut fresh_hit,
            );
            let df = db.session.pager.requests - rf0;
            assert!(sh != 0 && sh == sf && dh == df);
            assert!(
                hit.slot == fresh_hit.slot
                    && hit.pgno == fresh_hit.pgno
                    && hit.inc == fresh_hit.inc
            );
            assert!(hit.lo == fresh_hit.lo && hit.hi == fresh_hit.hi);
            if pi == 0 {
                assert!(branch.slot == b1_slot && branch.depth == b1_depth);
            }
            if pi == 1 {
                assert!(branch.slot != b1_slot && branch.lo == b1_hi + 1);
            }
            if pi == 3 {
                assert!(branch.slot == b1_slot && branch.depth == b1_depth);
            }
            assert!(
                matches!(db.session.pager.pool.frames[branch.slot as u64 as usize], Some(bf) if matches!(bf.heat, Heat::Branch))
            );
        }
        // Missing rowid inside the cached leftmost branch interval returns 0 and
        // seek_undo restores the request counter.
        let m_miss = seek_mark(&db.session.pager);
        let s_miss = seek_resident_rowid_from_root(
            &mut db.session.pager,
            root,
            gen_,
            limit,
            root_slot,
            root_inc,
            root_sl,
            0,
            &mut branch,
            &mut hit,
        );
        assert_eq!(s_miss, 0);
        seek_undo(&mut db.session.pager, m_miss);
        assert_eq!(db.session.pager.requests, m_miss.requests);
        // Overflow guards on charge_requests near std.u64.MAX.
        let saved_req = db.session.pager.requests;
        let charge = branch.depth as u64 + 1;
        db.session.pager.requests = u64::MAX - (charge - 1);
        let s_ov1 = seek_resident_rowid_from_root(
            &mut db.session.pager,
            root,
            gen_,
            limit,
            root_slot,
            root_inc,
            root_sl,
            1,
            &mut branch,
            &mut hit,
        );
        assert!(s_ov1 == 0 && db.session.pager.requests == u64::MAX - (charge - 1));
        db.session.pager.requests = u64::MAX - charge;
        let m_ov2 = seek_mark(&db.session.pager);
        let s_ov2 = seek_resident_rowid_from_root(
            &mut db.session.pager,
            root,
            gen_,
            limit,
            root_slot,
            root_inc,
            root_sl,
            1,
            &mut branch,
            &mut hit,
        );
        assert!(s_ov2 == 0 && db.session.pager.requests == u64::MAX);
        seek_undo(&mut db.session.pager, m_ov2);
        assert_eq!(db.session.pager.requests, u64::MAX - charge);
        let mut empty_branch = SeekBranchHint {
            slot: 0,
            depth: 0,
            lo: 0,
            hi: -1,
            sl: EMPTY_SEEK_LAYOUT,
        };
        db.session.pager.requests = u64::MAX;
        let s_ov3 = seek_resident_rowid_from_root(
            &mut db.session.pager,
            root,
            gen_,
            limit,
            root_slot,
            root_inc,
            root_sl,
            1,
            &mut empty_branch,
            &mut hit,
        );
        assert!(s_ov3 == 0 && db.session.pager.requests == u64::MAX);
        db.session.pager.requests = saved_req;
        Ok(())
    }
}

#[test]
fn memo_gen_reuses_and_invalidates_generations_during_clean_editing_transactions() -> TestResult {
    let tmp = TempDir::with_prefix("memo-edit")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    for &is_wal in [false, true].iter() {
        let tag = if is_wal { "wal" } else { "main" };
        let db = Database::open_writer(&Str::from(format!("{dir}/{tag}.db")), dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        if is_wal {
            let _ = db.exec(
                "PRAGMA page_size=512; PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0;",
            )?;
        } else {
            let _ = db.exec("PRAGMA page_size=512; PRAGMA journal_mode=DELETE;")?;
        }
        let _ =
            db.exec("CREATE TABLE t(k INTEGER PRIMARY KEY, v INT); INSERT INTO t VALUES(1, 10);")?;
        if is_wal {
            assert!(matches!(db.session.pager.snap.base, Base::Wal(_)));
        } else {
            assert!(matches!(db.session.pager.snap.base, Base::Main));
        }
        assert!(matches!(db.session.pager.phase, Phase::Snapshot));
        let g0 = memo_gen(&mut db.session.pager);
        assert!(g0 != 0);
        // Enter a clean explicit transaction on a writer connection: phase is
        // Editing with edits.live populated and no private page versions yet.
        let _ = db.exec("BEGIN;")?;
        assert!(matches!(db.session.pager.phase, Phase::Editing));
        assert_eq!(db.session.pager.edits.heads.count, 0);
        let Some(saved_live) = db.session.pager.edits.live else {
            return Err(Error::Corrupt.into());
        };
        let g1 = memo_gen(&mut db.session.pager);
        assert_eq!(g1, g0);
        // A changed live visible extent must invalidate and then hit on the new extent.
        let Extent::Stored(orig_pages) = saved_live.extent else {
            return Err(Error::Corrupt.into());
        };
        let mut grown = saved_live;
        grown.extent = Extent::Stored(orig_pages + 1);
        db.session.pager.edits.live = Some(grown);
        let g2 = memo_gen(&mut db.session.pager);
        assert!(g2 != 0);
        assert!(g2 != g1);
        assert_eq!(memo_gen(&mut db.session.pager), g2);
        db.session.pager.edits.live = Some(saved_live);
        let mut prev = memo_gen(&mut db.session.pager);
        assert!(prev != 0);
        assert!(prev != g2);
        // Every field compared by memo_key_matches must force a fresh generation on mismatch.
        db.session.pager.memo.key.snap.raw += 1;
        let mut gn = memo_gen(&mut db.session.pager);
        assert!(gn != 0);
        assert!(gn != prev);
        prev = gn;
        db.session.pager.memo.key.main.raw += 1;
        gn = memo_gen(&mut db.session.pager);
        assert!(gn != 0);
        assert!(gn != prev);
        prev = gn;
        db.session.pager.memo.key.main_bytes += 1;
        gn = memo_gen(&mut db.session.pager);
        assert!(gn != 0);
        assert!(gn != prev);
        prev = gn;
        db.session.pager.memo.key.extent += 1;
        gn = memo_gen(&mut db.session.pager);
        assert!(gn != 0);
        assert!(gn != prev);
        prev = gn;
        db.session.pager.memo.key.base = 0;
        gn = memo_gen(&mut db.session.pager);
        assert!(gn != 0);
        assert!(gn != prev);
        prev = gn;
        if is_wal {
            db.session.pager.memo.key.log.raw += 1;
            gn = memo_gen(&mut db.session.pager);
            assert!(gn != 0);
            assert!(gn != prev);
            prev = gn;
            db.session.pager.memo.key.frames += 1;
            gn = memo_gen(&mut db.session.pager);
            assert!(gn != 0);
            assert!(gn != prev);
            prev = gn;
            db.session.pager.memo.key.pages += 1;
            gn = memo_gen(&mut db.session.pager);
            assert!(gn != 0);
            assert!(gn != prev);
            prev = gn;
            db.session.pager.memo.key.shared = !db.session.pager.memo.key.shared;
            gn = memo_gen(&mut db.session.pager);
            assert!(gn != 0);
            assert!(gn != prev);
        }
        // Editing without edits.live disables the memo.
        db.session.pager.edits.live = None;
        assert_eq!(memo_gen(&mut db.session.pager), 0);
        db.session.pager.edits.live = Some(saved_live);
        // Once a private page version exists, memo_gen returns 0.
        let _ = db.exec("INSERT INTO t VALUES(2, 20);")?;
        assert!(db.session.pager.edits.heads.count > 0);
        assert_eq!(memo_gen(&mut db.session.pager), 0);
        let _ = db.exec("ROLLBACK;")?;
    }
    Ok(())
}

#[test]
fn is_lock_page_matches_the_pending_byte_page_across_page_size_boundaries() -> TestResult {
    let g64 = Geometry {
        size: MAX_PAGE_SIZE,
        usable: MAX_PAGE_SIZE,
    };
    assert!(!is_lock_page(g64, 0));
    assert!(!is_lock_page(g64, 1));
    assert!(!is_lock_page(g64, 16384));
    assert!(is_lock_page(g64, 16385));
    assert!(!is_lock_page(g64, 16386));
    assert!(!is_lock_page(g64, MAX_DB_PAGES));
    let g4 = Geometry {
        size: 4096,
        usable: 4096,
    };
    assert!(!is_lock_page(g4, 0));
    assert!(!is_lock_page(g4, 16384));
    assert!(!is_lock_page(g4, 16385));
    assert!(!is_lock_page(g4, 262144));
    assert!(is_lock_page(g4, 262145));
    assert!(!is_lock_page(g4, 262146));
    assert!(!is_lock_page(g4, MAX_DB_PAGES));
    let g512 = Geometry {
        size: MIN_PAGE_SIZE,
        usable: MIN_PAGE_SIZE,
    };
    assert!(!is_lock_page(g512, 0));
    assert!(!is_lock_page(g512, 16385));
    assert!(!is_lock_page(g512, 2097152));
    assert!(is_lock_page(g512, 2097153));
    assert!(!is_lock_page(g512, 2097154));
    assert!(!is_lock_page(g512, MAX_DB_PAGES));
    let sizes: [u64; 5] = [1024, 2048, 8192, 16384, 32768];
    for &size in sizes.iter() {
        let g = Geometry { size, usable: size };
        let pending_page = lock_page(g);
        assert!(!is_lock_page(g, 0));
        assert!(!is_lock_page(g, pending_page - 1));
        assert!(is_lock_page(g, pending_page));
        assert!(!is_lock_page(g, pending_page + 1));
        assert!(!is_lock_page(g, MAX_DB_PAGES));
    }
    let g0 = Geometry { size: 0, usable: 0 };
    assert!(!is_lock_page(g0, 0));
    assert!(!is_lock_page(g0, 1));
    assert!(!is_lock_page(g0, MAX_DB_PAGES));
    Ok(())
}
